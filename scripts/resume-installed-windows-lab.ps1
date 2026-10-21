# Resume only an owned, closed evaluation VM; never rebuild or replace its disks.
param([Parameter(Mandatory=$true)][string]$Directory,[switch]$ValidateOnly)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$toolsRoot=Join-Path $workspaceTask '.tools'
function Owned-Path([string]$value){
  if([string]::IsNullOrWhiteSpace($value)-or $value.IndexOfAny([char[]]",`"`r`n")-ge 0){throw 'Invalid local lab path'}
  $candidate=$value;if(-not[IO.Path]::IsPathRooted($candidate)){$candidate=Join-Path $workspaceTask $candidate}
  $path=[IO.Path]::GetFullPath($candidate).TrimEnd('\')
  if(-not $path.StartsWith($toolsRoot+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Lab files must remain inside workspace .tools'}
  # Check every existing ancestor too: a regular leaf under a junction is not safe.
  $probe=$path
  while($probe.Length-ge $toolsRoot.Length){
    if(Test-Path -LiteralPath $probe){if((Get-Item -LiteralPath $probe -Force).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Lab paths cannot traverse reparse points'}}
    $probe=[IO.Path]::GetDirectoryName($probe)
  }
  return $path
}
function Require-File([string]$path){if(-not(Test-Path -LiteralPath $path -PathType Leaf)){throw ('Required regular lab file missing: '+$path)}}
function Same-Path([string]$left,[string]$right){return [string]::Equals($left,$right,[StringComparison]::OrdinalIgnoreCase)}
function Load-Record([string]$path){
  Require-File $path
  if((Get-Item -LiteralPath $path).Length-gt 65536){throw 'Lab VM record exceeds its limit'}
  return Get-Content -LiteralPath $path -Raw|ConvertFrom-Json
}
$directoryPath=Owned-Path $Directory
$recordPath=Owned-Path ($directoryPath+'\vm.json');$record=Load-Record $recordPath
if($record.EvaluationLicenseAccepted-isnot [bool]-or -not $record.EvaluationLicenseAccepted-or $record.VmName-cnotmatch '^SysCtrlWindowsBootLab-[a-f0-9]{32}$'-or $record.MemoryMiB-ne 4096){throw 'Only an authorized 4 GiB installed Windows evaluation lab can resume'}
$accelerator=if($record.PSObject.Properties.Name-contains 'Accelerator'){$record.Accelerator}else{'tcg'}
if($accelerator-isnot [string]-or @('tcg','whpx','whpx-userspace-apic','whpx-compat')-cnotcontains $accelerator){throw 'Unsupported recorded VM accelerator'}
$accelArgument=switch -CaseSensitive($accelerator){'whpx'{'whpx'} 'whpx-userspace-apic'{'whpx,kernel-irqchip=off'} 'whpx-compat'{'whpx,hyperv=off,kernel-irqchip=off'} default{'tcg,thread=multi'}}
$cpu=if($record.PSObject.Properties.Name-contains 'Cpu'){$record.Cpu}else{'max'}
if($cpu-isnot [string]-or @('max','Nehalem')-cnotcontains $cpu){throw 'Unsupported recorded VM CPU'}
if($record.Pid-isnot [long]-and $record.Pid-isnot [int]){throw 'Invalid recorded process identity'}
if($record.Pid-le 0-or (Get-Process -Id $record.Pid -ErrorAction SilentlyContinue)){throw 'Recorded lab process is still present; do not resume live images'}
if($record.QmpPort-lt 1024-or $record.QmpPort-gt 65535){throw 'Invalid local QMP port'}
$sourcePath=Owned-Path $record.Source;$source=Load-Record (Owned-Path ($sourcePath+'\vm.json'))
if($source.EvaluationLicenseAccepted-isnot [bool]-or -not $source.EvaluationLicenseAccepted-or $source.VmName-cnotmatch '^SysCtrlWindowsLab-[a-f0-9]{32}$'){throw 'The original evaluation deployment identity is invalid'}
if(Get-Process -Id $source.Pid -ErrorAction SilentlyContinue){throw 'The immutable deployment source is still in use'}
$target=Owned-Path $record.Target;$journal=Owned-Path $record.Journal;$vars=Owned-Path $record.Vars
$targetSource=Owned-Path $source.Target;$journalSource=Owned-Path $source.Journal;$varsSource=Owned-Path $source.Vars
foreach($pair in @(@($target,($directoryPath+'\windows.qcow2')),@($journal,($directoryPath+'\journal.qcow2')),@($vars,($directoryPath+'\uefi-vars.fd')),@($targetSource,($sourcePath+'\windows.qcow2')),@($journalSource,($sourcePath+'\journal.qcow2')),@($varsSource,($sourcePath+'\uefi-vars.fd')))){if(-not(Same-Path $pair[0] $pair[1])){throw 'Recorded image paths do not match their owned VM directory'}}
$qemuRoot=Owned-Path ($toolsRoot+'\qemu');$qemu=Owned-Path ($qemuRoot+'\qemu-system-x86_64.exe');$img=Owned-Path ($qemuRoot+'\qemu-img.exe')
$firmware=Owned-Path ($qemuRoot+'\share\edk2-x86_64-code.fd');$toolsIso=Owned-Path $record.ToolsIso
$files=@($target,$journal,$vars,$targetSource,$journalSource,$varsSource,$qemu,$img,$firmware,$toolsIso)
foreach($path in $files){Require-File $path}
foreach($path in @($target,$journal,$vars,$targetSource,$journalSource,$varsSource)){
  $handle=[IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
}
if((Get-Item -LiteralPath $vars).Length-ne (Get-Item -LiteralPath $varsSource).Length){throw 'UEFI variables image has an unexpected size'}
foreach($pair in @(@($target,$targetSource,64GB),@($journal,$journalSource,8GB))){
  $chain=& $img info --output=json --backing-chain $pair[0]|ConvertFrom-Json
  if($LASTEXITCODE-ne 0-or @($chain).Count-ne 2){throw 'Expected exactly one overlay and its original qcow2 backing file'}
  for($index=0;$index-lt 2;$index++){
    $item=$chain[$index];$observedPath=Owned-Path $item.filename
    if(-not(Same-Path $observedPath $pair[$index])-or $item.format-cne 'qcow2'-or $item.'virtual-size'-ne $pair[2]-or $item.'dirty-flag'-or $item.'format-specific'.data.corrupt){throw 'Unexpected, dirty or corrupt evaluation disk backing chain'}
  }
  if(-not(Same-Path (Owned-Path $chain[0].'full-backing-filename') $pair[1])){throw 'Overlay backing identity changed'}
}
$osTask=Get-CimInstance Win32_OperatingSystem
if([double]$osTask.FreePhysicalMemory/1024-lt 1024-or [double]$osTask.FreeVirtualMemory/1024-lt 5120){throw 'The guest requires 1 GiB initially free physical memory and 5 GiB available virtual memory'}
if(([IO.DriveInfo]::new([IO.Path]::GetPathRoot($workspaceTask))).AvailableFreeSpace-lt 20GB){throw 'Preserve 20 GiB free workspace storage before resuming recovery tests'}
if(@([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners()|Where-Object{$_.Port-eq $record.QmpPort}).Count){throw 'Recorded QMP port is already in use'}
$arguments=@('-name',$record.VmName,'-machine','q35','-accel',$accelArgument,'-cpu',$cpu,'-smp','2','-m','4096',
 '-drive',('if=pflash,format=raw,readonly=on,file="'+$firmware+'"'),'-drive',('if=pflash,format=raw,file="'+$vars+'"'),
 '-device','ich9-ahci,id=labahci','-drive',('if=none,id=windows,format=qcow2,detect-zeroes=on,file="'+$target+'"'),'-device','ide-hd,drive=windows,bus=labahci.0,serial=SYSCTRL_LAB_WINDOWS',
 '-drive',('if=none,id=journal,format=qcow2,detect-zeroes=on,file="'+$journal+'"'),'-device','ide-hd,drive=journal,bus=labahci.1,serial=SYSCTRL_LAB_JOURNAL',
 '-drive',('if=none,id=tools,format=raw,media=cdrom,readonly=on,file="'+$toolsIso+'"'),'-device','ide-cd,drive=tools,bus=labahci.2',
 '-boot','order=c','-smbios','"type=1,manufacturer=QEMU,product=Standard PC"','-nic','none','-display','none','-vga','std','-qmp',('tcp:127.0.0.1:'+$record.QmpPort+',server=on,wait=off'))
if($ValidateOnly){[pscustomobject]@{Valid=$true;VmName=$record.VmName;Target=$target;Journal=$journal;Network=$false;HostDevices=$false;WritesPerformed=$false};return}
$runPath=Owned-Path ($directoryPath+'\resume-'+[DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ'))
New-Item -ItemType Directory -Path $runPath|Out-Null
Copy-Item -LiteralPath $recordPath -Destination ($runPath+'\previous-vm.json')
$process=$null
try{
  $process=Start-Process -FilePath $qemu -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput ($runPath+'\stdout.log') -RedirectStandardError ($runPath+'\stderr.log')
  if($process.WaitForExit(1000)){throw ('Resumed lab exited: '+(Get-Content -LiteralPath ($runPath+'\stderr.log') -Raw))}
  $record|Add-Member -NotePropertyName PreviousPid -NotePropertyValue $record.Pid -Force
  $record.Pid=$process.Id
  $record|Add-Member -NotePropertyName ResumedUtc -NotePropertyValue ([DateTime]::UtcNow.ToString('o')) -Force
  $record|Add-Member -NotePropertyName RunDirectory -NotePropertyValue $runPath -Force
  $temporary=$runPath+'\vm.json'
  [IO.File]::WriteAllText($temporary,($record|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
  # Windows PowerShell coerces a null string argument to an empty path here.
  [IO.File]::Replace($temporary,$recordPath,($runPath+'\replaced-vm.json'))
}catch{
  # Only stop the process this invocation created if recording it failed.
  if($null-ne $process-and -not $process.HasExited){$process.Kill();$process.WaitForExit()}
  throw
}
$record
