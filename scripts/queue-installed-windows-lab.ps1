# One-shot handoff from a running disposable deployment to its first audit boot.
# This waits only for our owned VM; it never stops a process or repairs a disk.
param([Parameter(Mandatory=$true)][string]$Source,[Parameter(Mandatory=$true)][string]$Output,[Parameter(Mandatory=$true)][string]$ToolsIso,[switch]$ValidateOnly)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
# A background Windows PowerShell 5.1 process can inherit PowerShell 7 module
# directories. Pin the system module path in this process before auto-loading
# Utility/Storage/CIM commands; do not modify machine or user environment values.
$env:PSModulePath=Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\Modules'
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'));$toolsRoot=$workspaceTask+'\.tools'
function Owned([string]$value){
    if([string]::IsNullOrWhiteSpace($value)-or $value.IndexOfAny([char[]]",`"`r`n")-ge 0){throw 'Invalid local lab path'}
    $candidate=$value;if(-not [IO.Path]::IsPathRooted($candidate)){$candidate=Join-Path $workspaceTask $candidate}
    $path=[IO.Path]::GetFullPath($candidate).TrimEnd('\')
    if(-not $path.StartsWith($toolsRoot+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Queued lab files must remain inside workspace .tools'}
    $probe=$path
    while($probe.Length-ge $toolsRoot.Length){if((Test-Path -LiteralPath $probe)-and ((Get-Item -LiteralPath $probe -Force).Attributes-band [IO.FileAttributes]::ReparsePoint)){throw 'Queued lab files cannot traverse reparse points'};$probe=[IO.Path]::GetDirectoryName($probe)}
    return $path
}
$sourcePath=Owned $Source;$outputPath=Owned $Output;$isoPath=Owned $ToolsIso
if(Test-Path -LiteralPath $outputPath){throw 'First boot output must be a fresh directory'}
if($outputPath.StartsWith($sourcePath+'\',[StringComparison]::OrdinalIgnoreCase)-or $sourcePath.StartsWith($outputPath+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Deployment and first boot directories must be separate'}
$record=Get-Content -LiteralPath (Owned ($sourcePath+'\vm.json')) -Raw|ConvertFrom-Json
if($record.EvaluationLicenseAccepted-isnot [bool]-or -not $record.EvaluationLicenseAccepted-or $record.VmName-cnotmatch '^SysCtrlWindowsLab-[a-f0-9]{32}$'-or $record.Pid-le 0-or $record.QmpPort-lt 1024-or $record.QmpPort-gt 65535){throw 'Only an authorized disposable evaluation deployment may be queued'}
if(-not(Test-Path -LiteralPath $isoPath -PathType Leaf)){throw 'The verified local tools CD is missing'}
$process=Get-Process -Id $record.Pid -ErrorAction SilentlyContinue
if($null-ne $process){
    $null=$process.Handle
    $expected=Owned ($toolsRoot+'\qemu\qemu-system-x86_64.exe')
    if(-not [string]::Equals($process.MainModule.FileName,$expected,[StringComparison]::OrdinalIgnoreCase)){throw 'Recorded deployment PID is not the owned QEMU process'}
    $observed=Get-CimInstance Win32_Process -Filter ('ProcessId='+[uint32]$record.Pid)
    if(-not $observed.CommandLine.Contains([string]$record.VmName)){throw 'Recorded deployment PID is not the owned QEMU process'}
}
$isoHash=(Get-FileHash -LiteralPath $isoPath -Algorithm SHA256).Hash
$statePath=Owned ($sourcePath+'\first-boot-queue.json')
if(Test-Path -LiteralPath $statePath){throw 'A first-boot handoff is already recorded; inspect its status instead of queueing twice'}
if($ValidateOnly){[pscustomobject]@{Valid=$true;WaitingForPid=$record.Pid;Output=$outputPath;ToolsIsoSha256=$isoHash;WritesPerformed=$false};return}
$state=@{state='waiting_for_deployment';source=$sourcePath;output=$outputPath;source_vm=$record.VmName;source_pid=$record.Pid;tools_iso=$isoPath;tools_iso_sha256=$isoHash;queued_utc=[DateTime]::UtcNow.ToString('o')}
function Save-State {
    $temporary=$statePath+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
    $bytes=[Text.UTF8Encoding]::new($false).GetBytes(($state|ConvertTo-Json -Depth 5))
    $file=[IO.File]::Open($temporary,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try{$file.Write($bytes,0,$bytes.Length);$file.Flush($true)}finally{$file.Dispose()}
    if(Test-Path -LiteralPath $statePath){[IO.File]::Replace($temporary,$statePath,($statePath+'.'+[Guid]::NewGuid().ToString('N')+'.previous'))}else{[IO.File]::Move($temporary,$statePath)}
}
Save-State
try {
    $deadline=[DateTime]::UtcNow.AddHours(4)
    while($null-ne $process-and -not $process.WaitForExit(1000)){
        if([DateTime]::UtcNow-ge $deadline){throw 'Deployment did not stop within four hours; its VM remains running and unchanged'}
    }
    if((Get-FileHash -LiteralPath $isoPath -Algorithm SHA256).Hash-cne $isoHash){throw 'Tools CD changed while waiting for deployment'}
    $current=Get-Content -LiteralPath ($sourcePath+'\vm.json') -Raw|ConvertFrom-Json
    if($current.VmName-cne $record.VmName-or $current.Pid-ne $record.Pid){throw 'Deployment identity changed while waiting'}
    $state.state='validating_closed_deployment';Save-State
    # The existing launcher independently verifies closure, completion marker,
    # image identity/backing chains, memory/storage reserves and a fresh output.
    & ($PSScriptRoot+'\start-installed-windows-lab.ps1') -Source $sourcePath -Output $outputPath -ToolsIso $isoPath -QmpPort $record.QmpPort *> ($sourcePath+'\first-boot-launch.log')
    $started=Get-Content -LiteralPath ($outputPath+'\vm.json') -Raw|ConvertFrom-Json
    $state.state='first_boot_started';$state.first_boot_pid=$started.Pid;$state.started_utc=[DateTime]::UtcNow.ToString('o');Save-State
} catch {
    $state.state='failed';$state.error=$_.Exception.Message;Save-State
    throw
}
