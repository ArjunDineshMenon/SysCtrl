param([string]$Iso='.tools/vm-bootstrap/bootstrap.iso',[string]$Output='.tools/vm-bootstrap-run',[int]$QmpPort=4455,[string]$ExistingDisk='',[ValidateSet('max','Nehalem')][string]$Cpu='Nehalem',[switch]$StorageLab,[ValidateSet(512,4096)][int]$DataSector=512,[ValidateSet(2048,4096)][int]$MemoryMiB=4096)
$ErrorActionPreference='Stop'
Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function WorkspaceFile([string]$relative){
  $resolved=[IO.Path]::GetFullPath((Join-Path $workspaceTask $relative))
  if(-not $resolved.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)){throw 'Lab inputs and outputs must remain inside workspace .tools'}
  if($resolved.Contains(',')){throw 'Comma is not supported in QEMU lab paths'}
  return $resolved
}
$isoPath=WorkspaceFile $Iso
$outputPath=WorkspaceFile $Output
if(-not(Test-Path -LiteralPath $isoPath -PathType Leaf)){throw 'Boot ISO missing'}
if(Test-Path -LiteralPath $outputPath){throw 'Use a fresh VM directory; existing evidence is preserved'}
if($QmpPort-lt 1024-or $QmpPort-gt 65535){throw 'Invalid local QMP port'}
if(-not $StorageLab-and $DataSector-ne 512){throw 'A custom data sector size applies only to disposable storage validation'}
if($MemoryMiB-ne 4096-and -not $StorageLab){throw 'Reduced guest memory applies only to the storage-only WinPE fixture'}
# Preserve at least 1 GiB for the host. This is an availability check, not a
# promise that the customized WinPE image will boot under this memory budget.
$osTask=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
$freeMiB=[double]$osTask.FreePhysicalMemory/1024
if($freeMiB-lt ($MemoryMiB+1024)){throw ('Insufficient free memory for the '+$MemoryMiB+' MiB guest plus 1 GiB host reserve; available '+[math]::Round($freeMiB)+' MiB')}
$qemuRoot=$workspaceTask+'\.tools\qemu'
foreach($relative in @('qemu-system-x86_64.exe','qemu-img.exe','share\edk2-x86_64-code.fd','share\edk2-i386-vars.fd')){if(-not(Test-Path -LiteralPath ($qemuRoot+'\'+$relative))){throw ('Missing portable QEMU component '+$relative)}}
New-Item -ItemType Directory -Path $outputPath|Out-Null
$disk=$outputPath+'\scratch.qcow2';$vars=$outputPath+'\uefi-vars.fd'
$vmName='SysCtrlLab-'+[Guid]::NewGuid().ToString('N')
if($ExistingDisk){
  $source=WorkspaceFile $ExistingDisk
  $handle=[IO.File]::Open($source,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
  $chain=& ($qemuRoot+'\qemu-img.exe') info --output=json --backing-chain $source|ConvertFrom-Json
  if($LASTEXITCODE-ne 0){throw 'Backing image inspection failed'}
  foreach($image in @($chain)){
    $location=[IO.Path]::GetFullPath([string]$image.filename)
    if(-not $location.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)-or -not(Test-Path -LiteralPath $location -PathType Leaf)-or (Get-Item -LiteralPath $location).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Only workspace regular-file backing images are allowed'}
  }
  if(@($chain)[0].'virtual-size'-ne 4GB-or @($chain)[0].format-ne 'qcow2'){throw 'Probe backing disk must be the owned 4 GiB qcow2 image'}
  & ($qemuRoot+'\qemu-img.exe') create -f qcow2 -F qcow2 -b $source $disk
}else{& ($qemuRoot+'\qemu-img.exe') create -f qcow2 $disk 4G}
if($LASTEXITCODE-ne 0){throw 'Virtual scratch creation failed'}
Copy-Item -LiteralPath ($qemuRoot+'\share\edk2-i386-vars.fd') -Destination $vars
$scratchBus='labahci.0';$bootBus='labahci.1';$dataDisk=$null
if($StorageLab){
  if(-not $ExistingDisk){throw 'Storage validation requires the owned journal/tools backing image'}
  $dataDisk=$outputPath+'\data.qcow2'
  & ($qemuRoot+'\qemu-img.exe') create -f qcow2 $dataDisk 8G
  if($LASTEXITCODE-ne 0){throw 'Fresh disposable data image creation failed'}
  $scratchBus='labahci.1';$bootBus='labahci.2'
}
# This launcher intentionally accepts no device passthrough, arbitrary QEMU arguments,
# shared folders or networking. The only writable guest disks are new regular files.
$arguments=@('-name',$vmName,'-machine','q35','-accel','tcg,thread=multi','-cpu',$Cpu,'-smp','2','-m',([string]$MemoryMiB),
 '-drive',('if=pflash,format=raw,readonly=on,file="'+$qemuRoot+'\share\edk2-x86_64-code.fd"'),
 '-drive',('if=pflash,format=raw,file="'+$vars+'"'),
 '-device','ich9-ahci,id=labahci',
 '-drive',('if=none,id=scratch,format=qcow2,file="'+$disk+'"'),
 '-device',('ide-hd,drive=scratch,bus='+$scratchBus+',serial=SYSCTRL_LAB_SCRATCH'),
 '-drive',('if=none,id=bootcd,format=raw,media=cdrom,readonly=on,file="'+$isoPath+'"'),
 '-device',('ide-cd,drive=bootcd,bus='+$bootBus),'-boot','order=d',
 '-smbios','type=1,manufacturer=QEMU,product=Standard PC',
 '-nic','none','-display','none','-vga','std',
 '-qmp',('tcp:127.0.0.1:'+$QmpPort+',server=on,wait=off'))
if($StorageLab){
  $arguments+=@('-drive',('if=none,id=data,format=qcow2,file="'+$dataDisk+'"'))
  if($DataSector-eq 4096){
    $arguments+=@('-device','nvme,id=labnvme,serial=SYSCTRL_LAB_DATA','-device','nvme-ns,drive=data,bus=labnvme,logical_block_size=4096,physical_block_size=4096,discard_granularity=4096')
  }else{$arguments+=@('-device','ide-hd,drive=data,bus=labahci.0,serial=SYSCTRL_LAB_DATA')}
}
# Quote the SMBIOS product as one argument under Windows process parsing.
$arguments[$arguments.IndexOf('type=1,manufacturer=QEMU,product=Standard PC')]='"type=1,manufacturer=QEMU,product=Standard PC"'
$process=Start-Process -FilePath ($qemuRoot+'\qemu-system-x86_64.exe') -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput ($outputPath+'\stdout.log') -RedirectStandardError ($outputPath+'\stderr.log')
$record=[pscustomobject]@{Pid=$process.Id;QmpPort=$QmpPort;VmName=$vmName;Cpu=$Cpu;MemoryMiB=$MemoryMiB;Disk=$disk;DataDisk=$dataDisk;DataLogicalSector=$DataSector;StorageLab=[bool]$StorageLab;Vars=$vars;Iso=$isoPath;IsoSha256=(Get-FileHash -LiteralPath $isoPath -Algorithm SHA256).Hash;StartedUtc=[DateTime]::UtcNow.ToString('o')}
$record|ConvertTo-Json|Set-Content -LiteralPath ($outputPath+'\vm.json')
if($process.WaitForExit(1000)){
  $detail=Get-Content -LiteralPath ($outputPath+'\stderr.log') -Raw
  throw ('The disposable VM exited during startup with code '+$process.ExitCode+': '+$detail)
}
$record
