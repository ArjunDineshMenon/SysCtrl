# Restart the exact disposable data fixture after a guest power interruption.
# Existing images are retained; no new partition/job is initialized by this host script.
param([Parameter(Mandatory=$true)][string]$Directory,[switch]$ValidateOnly)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$toolsRoot=Join-Path $workspaceTask '.tools'
function Owned([string]$value){
  if([string]::IsNullOrWhiteSpace($value)-or $value.IndexOfAny([char[]]",`"`r`n")-ge 0){throw 'Invalid local lab path'}
  $candidate=$value;if(-not[IO.Path]::IsPathRooted($candidate)){$candidate=Join-Path $workspaceTask $candidate}
  $path=[IO.Path]::GetFullPath($candidate).TrimEnd('\')
  if(-not $path.StartsWith($toolsRoot+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Storage lab paths must remain inside workspace .tools'}
  $probe=$path
  while($probe.Length-ge $toolsRoot.Length){
    if((Test-Path -LiteralPath $probe)-and ((Get-Item -LiteralPath $probe -Force).Attributes-band [IO.FileAttributes]::ReparsePoint)){throw 'Storage lab paths cannot traverse reparse points'}
    $probe=[IO.Path]::GetDirectoryName($probe)
  }
  return $path
}
function Same([string]$left,[string]$right){[string]::Equals($left,$right,[StringComparison]::OrdinalIgnoreCase)}
function File([string]$path){if(-not(Test-Path -LiteralPath $path -PathType Leaf)){throw ('Required regular lab file missing: '+$path)}}
$directoryPath=Owned $Directory;$recordPath=Owned ($directoryPath+'\vm.json');File $recordPath
if((Get-Item -LiteralPath $recordPath).Length-gt 65536){throw 'Lab VM record exceeds its limit'}
$record=Get-Content -LiteralPath $recordPath -Raw|ConvertFrom-Json
if($record.StorageLab-isnot [bool]-or -not $record.StorageLab-or $record.VmName-cnotmatch '^SysCtrlLab-[a-f0-9]{32}$'){throw 'Only an owned disposable storage lab can resume'}
if($record.Pid-isnot [long]-and $record.Pid-isnot [int]){throw 'Invalid recorded process identity'}
if($record.Pid-le 0-or (Get-Process -Id $record.Pid -ErrorAction SilentlyContinue)){throw 'Recorded storage VM is still present'}
if($record.Cpu-isnot [string]-or @('max','Nehalem')-cnotcontains $record.Cpu-or @('2048','4096')-notcontains [string]$record.MemoryMiB-or @('512','4096')-notcontains [string]$record.DataLogicalSector-or $record.QmpPort-lt 1024-or $record.QmpPort-gt 65535){throw 'Unsupported storage VM configuration'}
if($record.IsoSha256-isnot [string]-or $record.IsoSha256-cnotmatch '^[a-fA-F0-9]{64}$'){throw 'A pinned recovery ISO hash is required'}
$disk=Owned $record.Disk;$data=Owned $record.DataDisk;$vars=Owned $record.Vars;$iso=Owned $record.Iso
foreach($pair in @(@($disk,($directoryPath+'\scratch.qcow2')),@($data,($directoryPath+'\data.qcow2')),@($vars,($directoryPath+'\uefi-vars.fd')))){if(-not(Same $pair[0] $pair[1])){throw 'Recorded storage images escaped their owned VM directory'}}
$qemuRoot=Owned ($toolsRoot+'\qemu');$qemu=Owned ($qemuRoot+'\qemu-system-x86_64.exe');$img=Owned ($qemuRoot+'\qemu-img.exe');$firmware=Owned ($qemuRoot+'\share\edk2-x86_64-code.fd')
foreach($path in @($disk,$data,$vars,$iso,$qemu,$img,$firmware)){File $path}
if(-not(Same (Get-FileHash -LiteralPath $iso -Algorithm SHA256).Hash $record.IsoSha256)){throw 'Recovery ISO changed after the interrupted run'}
foreach($spec in @(@($disk,4GB,2),@($data,8GB,1))){
  $chain=& $img info --output=json --backing-chain $spec[0]|ConvertFrom-Json
  if($LASTEXITCODE-ne 0-or @($chain).Count-ne $spec[2]){throw 'Unexpected storage image backing chain'}
  $index=0
  foreach($item in $chain){
    $path=Owned $item.filename;File $path
    if(($index-eq 0-and -not(Same $path $spec[0]))-or $item.format-cne 'qcow2'-or $item.'virtual-size'-ne $spec[1]-or $item.'dirty-flag'-or $item.'format-specific'.data.corrupt){throw 'Unexpected, dirty or corrupt storage image'}
    $handle=[IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
    $index++
  }
}
$handle=[IO.File]::Open($vars,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
$osTask=Get-CimInstance Win32_OperatingSystem
if([double]$osTask.FreePhysicalMemory/1024-lt ([int]$record.MemoryMiB+1024)){throw 'Insufficient free memory for the recorded guest and host reserve'}
if(@([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners()|Where-Object{$_.Port-eq $record.QmpPort}).Count){throw 'Recorded QMP port is already in use'}
if($ValidateOnly){[pscustomobject]@{Valid=$true;VmName=$record.VmName;WritesPerformed=$false};return}
$runPath=Owned ($directoryPath+'\resume-'+[DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ'));New-Item -ItemType Directory -Path $runPath|Out-Null
Copy-Item -LiteralPath $recordPath -Destination ($runPath+'\previous-vm.json')
$arguments=@('-name',$record.VmName,'-machine','q35','-accel','tcg,thread=multi','-cpu',$record.Cpu,'-smp','2','-m',([string]$record.MemoryMiB),
 '-drive',('if=pflash,format=raw,readonly=on,file="'+$firmware+'"'),'-drive',('if=pflash,format=raw,file="'+$vars+'"'),
 '-device','ich9-ahci,id=labahci','-drive',('if=none,id=scratch,format=qcow2,file="'+$disk+'"'),'-device','ide-hd,drive=scratch,bus=labahci.1,serial=SYSCTRL_LAB_SCRATCH',
 '-drive',('if=none,id=bootcd,format=raw,media=cdrom,readonly=on,file="'+$iso+'"'),'-device','ide-cd,drive=bootcd,bus=labahci.2',
 '-drive',('if=none,id=data,format=qcow2,file="'+$data+'"'),'-boot','order=d','-smbios','"type=1,manufacturer=QEMU,product=Standard PC"',
 '-nic','none','-display','none','-vga','std','-qmp',('tcp:127.0.0.1:'+$record.QmpPort+',server=on,wait=off'))
if($record.DataLogicalSector-eq 4096){$arguments+=@('-device','nvme,id=labnvme,serial=SYSCTRL_LAB_DATA','-device','nvme-ns,drive=data,bus=labnvme,logical_block_size=4096,physical_block_size=4096,discard_granularity=4096')}
else{$arguments+=@('-device','ide-hd,drive=data,bus=labahci.0,serial=SYSCTRL_LAB_DATA')}
$process=$null
try{
  $process=Start-Process -FilePath $qemu -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput ($runPath+'\stdout.log') -RedirectStandardError ($runPath+'\stderr.log')
  if($process.WaitForExit(1000)){throw ('Resumed storage VM exited: '+(Get-Content -LiteralPath ($runPath+'\stderr.log') -Raw))}
  $record|Add-Member -NotePropertyName PreviousPid -NotePropertyValue $record.Pid -Force;$record.Pid=$process.Id
  $record|Add-Member -NotePropertyName ResumedUtc -NotePropertyValue ([DateTime]::UtcNow.ToString('o')) -Force
  $record|Add-Member -NotePropertyName RunDirectory -NotePropertyValue $runPath -Force
  $temporary=$runPath+'\vm.json';[IO.File]::WriteAllText($temporary,($record|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
  [IO.File]::Replace($temporary,$recordPath,($runPath+'\replaced-vm.json'))
}catch{if($null-ne $process-and -not $process.HasExited){$process.Kill();$process.WaitForExit()};throw}
$record
