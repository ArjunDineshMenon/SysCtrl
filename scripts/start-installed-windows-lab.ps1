# Boot only a completed, closed SysCtrl evaluation deployment using fresh overlays.
# No host devices, network, shared folders, or arbitrary QEMU arguments are accepted.
param([Parameter(Mandatory=$true)][string]$Source,[Parameter(Mandatory=$true)][string]$Output,[int]$QmpPort=4456,[string]$ToolsIso='',[ValidateSet('tcg','whpx','whpx-userspace-apic','whpx-compat')][string]$Accelerator='tcg',[ValidateSet('max','Nehalem')][string]$Cpu='Nehalem')
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function ToolsPath([string]$value){
  $candidate=$value;if(-not[IO.Path]::IsPathRooted($candidate)){$candidate=Join-Path $workspaceTask $candidate}
  $path=[IO.Path]::GetFullPath($candidate)
  if(-not $path.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)-or $path.Contains(',')){throw 'Windows lab files must remain inside workspace .tools'}
  return $path
}
$sourcePath=ToolsPath $Source;$outputPath=ToolsPath $Output
$toolsPath=$null;if($ToolsIso){$toolsPath=ToolsPath $ToolsIso;if(-not(Test-Path -LiteralPath $toolsPath -PathType Leaf)-or (Get-Item -LiteralPath $toolsPath).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Read-only local tools CD missing or not a regular file'}}
if(Test-Path -LiteralPath $outputPath){throw 'Use a fresh boot directory; previous evidence is preserved'}
if($QmpPort-lt 1024-or $QmpPort-gt 65535){throw 'Invalid local QMP port'}
$record=Get-Content -LiteralPath ($sourcePath+'\vm.json') -Raw|ConvertFrom-Json
if(-not $record.EvaluationLicenseAccepted-or $record.VmName-cnotmatch '^SysCtrlWindowsLab-[a-f0-9]{32}$'){throw 'The source is not an authorized evaluation deployment'}
if(Get-Process -Id $record.Pid -ErrorAction SilentlyContinue){throw 'The deployment VM must stop before its disks can be used as immutable backing files'}
$targetSource=ToolsPath $record.Target;$journalSource=ToolsPath $record.Journal;$varsSource=ToolsPath $record.Vars
if($targetSource-cne ($sourcePath+'\windows.qcow2')-or $journalSource-cne ($sourcePath+'\journal.qcow2')-or $varsSource-cne ($sourcePath+'\uefi-vars.fd')){throw 'Deployment image paths do not match the owned source directory'}
foreach($path in @($targetSource,$journalSource,$varsSource)){
  if(-not(Test-Path -LiteralPath $path -PathType Leaf)-or (Get-Item -LiteralPath $path).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Source images must be regular workspace files'}
  $handle=[IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
}
$osTask=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
if([double]$osTask.FreePhysicalMemory/1024-lt 1024-or [double]$osTask.FreeVirtualMemory/1024-lt 5120){throw 'The 4 GiB guest requires 1 GiB initially free physical memory and 5 GiB available virtual memory including headroom'}
$driveTask=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($workspaceTask))
$storageBudget=[math]::Max(12GB,((Get-Item -LiteralPath $targetSource).Length+8GB))
if($driveTask.AvailableFreeSpace-lt $storageBudget){throw 'Keep free workspace storage at least equal to the original Windows image allocation plus 8 GiB for overlays, recovery preparation and host headroom'}
$qemuRoot=$workspaceTask+'\.tools\qemu';$img=$qemuRoot+'\qemu-img.exe';$seven=$workspaceTask+'\.tools\7zip\Files\7-Zip\7z.exe'
foreach($pair in @(@($targetSource,64GB),@($journalSource,8GB))){
  $chain=@(& $img info --output=json --backing-chain $pair[0]|ConvertFrom-Json)
  if($LASTEXITCODE-ne 0-or $chain.Count-ne 1-or $chain[0].format-ne 'qcow2'-or $chain[0].'virtual-size'-ne $pair[1]){throw 'Source must be the expected original closed 64/8 GiB qcow2 deployment, without a backing chain'}
}
New-Item -ItemType Directory -Path $outputPath|Out-Null
# Verify guest-written completion evidence from the closed journal image.
# Extracting this 8 GiB disk avoids converting the 64 GiB Windows disk.
& $img convert -f qcow2 -O raw $journalSource ($outputPath+'\initial-journal.raw')
if($LASTEXITCODE-ne 0){throw 'Deployment journal conversion failed'}
& $seven x ($outputPath+'\initial-journal.raw') ('-o'+$outputPath+'\deployment-evidence') 'SysCtrlLab/deployment-complete.txt' 'SysCtrlLab/deployment.log' -y *> ($outputPath+'\extract-deployment.log')
if($LASTEXITCODE-ne 0){throw 'Deployment evidence extraction failed'}
$marker=Get-Content -LiteralPath ($outputPath+'\deployment-evidence\SysCtrlLab\deployment-complete.txt') -Raw
if($marker-cne 'Microsoft evaluation Windows prepared for first audit-mode boot.'){throw 'The source deployment did not record successful completion; do not boot it as a completed fixture'}
$target=$outputPath+'\windows.qcow2';$journal=$outputPath+'\journal.qcow2';$vars=$outputPath+'\uefi-vars.fd'
foreach($pair in @(@($targetSource,$target),@($journalSource,$journal))){
  & $img create -f qcow2 -F qcow2 -b $pair[0] $pair[1]
  if($LASTEXITCODE-ne 0){throw 'First-boot overlay creation failed'}
}
Copy-Item -LiteralPath $varsSource -Destination $vars
$vmName='SysCtrlWindowsBootLab-'+[Guid]::NewGuid().ToString('N')
$accelArgument=switch($Accelerator){'whpx'{'whpx'} 'whpx-userspace-apic'{'whpx,kernel-irqchip=off'} 'whpx-compat'{'whpx,hyperv=off,kernel-irqchip=off'} default{'tcg,thread=multi'}}
$arguments=@('-name',$vmName,'-machine','q35','-accel',$accelArgument,'-cpu',$Cpu,'-smp','2','-m','4096',
 '-drive',('if=pflash,format=raw,readonly=on,file="'+$qemuRoot+'\share\edk2-x86_64-code.fd"'),'-drive',('if=pflash,format=raw,file="'+$vars+'"'),
 '-device','ich9-ahci,id=labahci','-drive',('if=none,id=windows,format=qcow2,detect-zeroes=on,file="'+$target+'"'),'-device','ide-hd,drive=windows,bus=labahci.0,serial=SYSCTRL_LAB_WINDOWS',
 '-drive',('if=none,id=journal,format=qcow2,detect-zeroes=on,file="'+$journal+'"'),'-device','ide-hd,drive=journal,bus=labahci.1,serial=SYSCTRL_LAB_JOURNAL',
 '-boot','order=c','-smbios','"type=1,manufacturer=QEMU,product=Standard PC"','-nic','none','-display','none','-vga','std','-qmp',('tcp:127.0.0.1:'+$QmpPort+',server=on,wait=off'))
if($toolsPath){$arguments+=@('-drive',('if=none,id=tools,format=raw,media=cdrom,readonly=on,file="'+$toolsPath+'"'),'-device','ide-cd,drive=tools,bus=labahci.2')}
$process=Start-Process -FilePath ($qemuRoot+'\qemu-system-x86_64.exe') -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput ($outputPath+'\stdout.log') -RedirectStandardError ($outputPath+'\stderr.log')
$bootRecord=[pscustomobject]@{Pid=$process.Id;QmpPort=$QmpPort;VmName=$vmName;MemoryMiB=4096;Accelerator=$Accelerator;Cpu=$Cpu;EvaluationLicenseAccepted=$true;Source=$sourcePath;Target=$target;Journal=$journal;Vars=$vars;ToolsIso=$toolsPath;StartedUtc=[DateTime]::UtcNow.ToString('o')}
$bootRecord|ConvertTo-Json|Set-Content -LiteralPath ($outputPath+'\vm.json')
if($process.WaitForExit(1000)){throw ('Installed Windows lab exited during startup: '+(Get-Content -LiteralPath ($outputPath+'\stderr.log') -Raw))}
$bootRecord
