param([Parameter(Mandatory=$true)][string]$Run,[Parameter(Mandatory=$true)][string]$Output,[Parameter(Mandatory=$true)][string]$Python,[switch]$RequireWorkerResume,[switch]$RequireVmPowerCut,[string]$NtfsReaderPath='')
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function ToolsPath([string]$value){
    $candidate=$value;if(-not [IO.Path]::IsPathRooted($value)){$candidate=Join-Path $workspaceTask $value}
    $path=[IO.Path]::GetFullPath($candidate)
    if(-not $path.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)){throw 'Evidence must remain inside workspace .tools'}
    return $path
}
$runPath=ToolsPath $Run;$outPath=ToolsPath $Output
if(Test-Path -LiteralPath $outPath){throw 'Use a fresh output directory; previous evidence is preserved'}
$record=Get-Content -LiteralPath ($runPath+'\vm.json') -Raw|ConvertFrom-Json
if(-not $record.StorageLab){throw 'This collector accepts only the owned storage fixture'}
if(Get-Process -Id $record.Pid -ErrorAction SilentlyContinue){throw 'Recorded VM process is still present; do not inspect live images'}
foreach($file in @($record.Disk,$record.DataDisk)){
    $path=ToolsPath $file
    if((Get-Item -LiteralPath $path).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Virtual disks must be regular workspace files'}
    $handle=[IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$handle.Dispose()
}
New-Item -ItemType Directory -Path $outPath|Out-Null
$img=$workspaceTask+'\.tools\qemu\qemu-img.exe';$seven=$workspaceTask+'\.tools\7zip\Files\7-Zip\7z.exe'
foreach($conversion in @(@($record.Disk,'journal.raw'),@($record.DataDisk,'data.raw'))){
    & $img convert -f qcow2 -O raw $conversion[0] ($outPath+'\'+$conversion[1])
    if($LASTEXITCODE-ne 0){throw 'Closed virtual-disk conversion failed'}
}
$results=$outPath+'\results'
& $seven x ($outPath+'\journal.raw') ('-o'+$results) storage-fixture-complete.json storage-baseline.json storage-transcript.txt storage-vm-resume-transcript.txt 'SysCtrlStorageLab/approved-job.json' 'SysCtrlStorageLab/trust.json' 'SysCtrlStorageLab/storage-report.json' 'SysCtrlStorageLab/filesystem-limit-probe.json' 'SysCtrlStorageLab/job.journal' 'SysCtrlStorageLab/worker-exit-checkpoint.json' 'SysCtrlStorageLab/vm-power-cut-armed.json' -y *> ($outPath+'\extract-journal.log')
if($LASTEXITCODE-ne 0){throw 'Journal evidence extraction failed'}
# Validate reciprocal GPT, NTFS geometry and redundant checkpoints before using
# the observed byte range. The installed archive reader rejects the 4K fixture.
& $Python ($workspaceTask+'\scripts\verify-storage-lab-evidence.py') $results ($outPath+'\data.raw') --geometry-only | Out-File -LiteralPath ($outPath+'\geometry-verification.json') -Encoding utf8
if($LASTEXITCODE-ne 0){throw 'Pre-extraction image and journal verification failed'}
New-Item -ItemType Directory -Path ($outPath+'\partitions')|Out-Null
New-Item -ItemType Directory -Path ($outPath+'\files')|Out-Null
$extractArgs=@(($workspaceTask+'\scripts\extract-storage-lab-partition.py'),($outPath+'\data.raw'),($outPath+'\partitions\0.Basic data partition.ntfs'),($outPath+'\geometry-verification.json'),($results+'\storage-baseline.json'))
if($NtfsReaderPath){$extractArgs+=@('--sentinel-output',($outPath+'\files\sentinel.bin'),'--ntfs-reader-path',(ToolsPath $NtfsReaderPath))}
& $Python @extractArgs
if($LASTEXITCODE-ne 0){throw 'Verified data partition extraction failed'}
if(-not $NtfsReaderPath){
    & $seven x ($outPath+'\partitions\0.Basic data partition.ntfs') ('-o'+$outPath+'\files') sentinel.bin -y *> ($outPath+'\extract-file.log')
    if($LASTEXITCODE-ne 0){throw 'Independent test-file extraction failed; native-4K fixtures require the optional NtfsReaderPath'}
}
& ($workspaceTask+'\disk-engine\target\debug\sysctrl-disk-engine.exe') verify-job ($results+'\SysCtrlStorageLab\approved-job.json') ($results+'\SysCtrlStorageLab\trust.json') | Out-File -LiteralPath ($outPath+'\approval-verification.json') -Encoding utf8
if($LASTEXITCODE-ne 0){throw 'Extracted approval failed signature verification'}
$verifyArgs=@(($workspaceTask+'\scripts\verify-storage-lab-evidence.py'),$results,($outPath+'\data.raw'),'--sentinel',($outPath+'\files\sentinel.bin'))
if($RequireWorkerResume){$verifyArgs+='--require-worker-resume'}
if($RequireVmPowerCut){$verifyArgs+=@('--require-vm-power-cut','--vm-cut-record',($runPath+'\power-cut.json'),'--vm-record',($runPath+'\vm.json'))}
& $Python @verifyArgs | Out-File -LiteralPath ($outPath+'\verification.json') -Encoding utf8
if($LASTEXITCODE-ne 0){throw 'Independent image/journal/file verification failed'}
Get-Content -LiteralPath ($outPath+'\verification.json') -Raw
