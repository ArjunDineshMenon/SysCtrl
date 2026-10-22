# Deliberately terminate only the recorded disposable QEMU storage fixture.
# Invoke after visually observing its durable READY_FOR_VM_POWER_CUT message.
param([Parameter(Mandatory=$true)][string]$Directory,[Parameter(Mandatory=$true)][string]$Python,[Parameter(Mandatory=$true)][ValidateSet('READY_FOR_VM_POWER_CUT')][string]$ObservedCheckpoint)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'));$toolsRoot=Join-Path $workspaceTask '.tools'
$candidate=$Directory;if(-not[IO.Path]::IsPathRooted($candidate)){$candidate=Join-Path $workspaceTask $candidate}
$directoryPath=[IO.Path]::GetFullPath($candidate)
if(-not $directoryPath.StartsWith($toolsRoot+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Power-cut evidence must remain inside workspace .tools'}
$probe=$directoryPath
while($probe.Length-ge $toolsRoot.Length){if((Get-Item -LiteralPath $probe -Force).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Power-cut paths cannot traverse reparse points'};$probe=[IO.Path]::GetDirectoryName($probe)}
$record=Get-Content -LiteralPath ($directoryPath+'\vm.json') -Raw|ConvertFrom-Json
if($record.StorageLab-isnot [bool]-or -not $record.StorageLab-or $record.VmName-cnotmatch '^SysCtrlLab-[a-f0-9]{32}$'-or $record.Pid-le 0){throw 'Power cuts are restricted to an owned disposable storage VM'}
if(Test-Path -LiteralPath ($directoryPath+'\power-cut.json')){throw 'This fixture already has a recorded power cut; retain it and use another fresh fixture'}
$process=Get-Process -Id $record.Pid
$null=$process.Handle
$expectedExe=[IO.Path]::GetFullPath((Join-Path $toolsRoot 'qemu\qemu-system-x86_64.exe'))
if(-not [string]::Equals($process.MainModule.FileName,$expectedExe,[StringComparison]::OrdinalIgnoreCase)){throw 'Recorded PID is not the owned QEMU executable'}
$observed=Get-CimInstance Win32_Process -Filter ('ProcessId='+[uint32]$record.Pid)
if(-not $observed.CommandLine.Contains([string]$record.VmName)-or -not $observed.CommandLine.Contains('serial=SYSCTRL_LAB_DATA')){throw 'Process command line differs from the owned storage fixture'}
& $Python ($PSScriptRoot+'\lab-qmp.py') $directoryPath diagnostics > ($directoryPath+'\power-cut-diagnostics-output.json')
if($LASTEXITCODE-ne 0){throw 'QMP VM identity check failed; no process was terminated'}
$diagnostics=Get-Content -LiteralPath ($directoryPath+'\diagnostics.json') -Raw|ConvertFrom-Json
if(-not $diagnostics.status.running-or @($diagnostics.cpus).Count-ne 2){throw 'The observed fixture is not running its two expected virtual CPUs'}
function Owned-File([string]$value){
  $path=[IO.Path]::GetFullPath($value)
  if(-not $path.StartsWith($toolsRoot+'\',[StringComparison]::OrdinalIgnoreCase)-or -not(Test-Path -LiteralPath $path -PathType Leaf)){throw 'QMP exposed a non-workspace or non-file block device'}
  $probe=$path
  while($probe.Length-ge $toolsRoot.Length){if((Get-Item -LiteralPath $probe -Force).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Block device paths cannot traverse reparse points'};$probe=[IO.Path]::GetDirectoryName($probe)}
  return $path
}
$expectedBlocks=@{pflash0=(Join-Path $toolsRoot 'qemu\share\edk2-x86_64-code.fd');pflash1=($directoryPath+'\uefi-vars.fd');scratch=($directoryPath+'\scratch.qcow2');data=($directoryPath+'\data.qcow2');bootcd=(Owned-File $record.Iso)}
if(@($diagnostics.blocks).Count-ne $expectedBlocks.Count){throw 'Unexpected extra or missing VM block devices'}
foreach($block in $diagnostics.blocks){
  if(-not $expectedBlocks.ContainsKey([string]$block.device)){throw 'Unexpected VM block device'}
  $path=Owned-File $block.inserted.image.filename
  if(-not [string]::Equals($path,$expectedBlocks[[string]$block.device],[StringComparison]::OrdinalIgnoreCase)){throw 'QMP block paths differ from the owned fixture'}
  $node=$block.inserted.image
  while($null-ne $node){$null=Owned-File $node.filename;$next=$node.PSObject.Properties['backing-image'];$node=if($null-ne $next){$next.Value}else{$null}}
}
if(-not [string]::Equals([IO.Path]::GetFullPath($record.DataDisk),$expectedBlocks.data,[StringComparison]::OrdinalIgnoreCase)-or -not [string]::Equals([IO.Path]::GetFullPath($record.Disk),$expectedBlocks.scratch,[StringComparison]::OrdinalIgnoreCase)){throw 'Recorded power-cut image coordinates differ'}
foreach($cpu in $diagnostics.cpus){
  $threadId=[uint32]$cpu.'thread-id'
  $owner=Get-CimInstance Win32_Thread -Filter ("Handle='"+$threadId+"'")
  if($null-eq $owner-or [uint32]$owner.ProcessHandle-ne [uint32]$record.Pid){throw 'QMP CPU threads do not belong to the recorded process'}
}
& $Python ($PSScriptRoot+'\lab-qmp.py') $directoryPath screenshot > $null
if($LASTEXITCODE-ne 0){throw 'Checkpoint screenshot could not be retained'}
Copy-Item -LiteralPath ($directoryPath+'\screen.png') -Destination ($directoryPath+'\power-cut-screen.png')
function Save-New([string]$path,$value){$bytes=[Text.UTF8Encoding]::new($false).GetBytes(($value|ConvertTo-Json -Depth 6));$file=[IO.File]::Open($path,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None);try{$file.Write($bytes,0,$bytes.Length);$file.Flush($true)}finally{$file.Dispose()}}
$evidence=@{kind='abrupt_host_termination';scope='disposable-storage-vm';vm_name=$record.VmName;pid=[uint32]$record.Pid;target=$record.DataDisk;journal=$record.Disk;observed_checkpoint=$ObservedCheckpoint;requested_utc=[DateTime]::UtcNow.ToString('o');screenshot_sha256=(Get-FileHash -LiteralPath ($directoryPath+'\power-cut-screen.png') -Algorithm SHA256).Hash}
Save-New ($directoryPath+'\power-cut-request.json') $evidence
# Kill the already opened process object, after binding its QMP threads to it.
# No graceful QMP quit or guest shutdown is used for this specific fault test.
$process.Kill()
if(-not $process.WaitForExit(10000)){throw 'The owned QEMU process did not exit; power-cut completion is unverified'}
$evidence.terminated=$true;$evidence.terminated_utc=[DateTime]::UtcNow.ToString('o')
Save-New ($directoryPath+'\power-cut.json') $evidence
$evidence|ConvertTo-Json
