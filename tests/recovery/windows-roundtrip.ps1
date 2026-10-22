# Manual entry point from the read-only local tools CD in the disposable VM.
param([switch]$Prepare,[switch]$Verify,[switch]$ConfirmDisposableFixture,[switch]$DeferRestart)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$OutputEncoding=[Console]::OutputEncoding
if(($Prepare-and $Verify)-or (-not $Prepare-and -not $Verify)-or -not $ConfirmDisposableFixture){throw 'Choose exactly -Prepare or -Verify and explicitly supply -ConfirmDisposableFixture. This is a destructive disposable-VM test, not a production installer.'}
if($DeferRestart-and -not $Prepare){throw 'DeferRestart applies only to preparation under the disposable audit hook'}
$bios=Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS'
if(Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\MiniNT'){throw 'Run this phase in the installed evaluation Windows, not WinPE'}
if(([string]$bios.SystemManufacturer -notmatch '^(QEMU|Bochs)$')-or ([string]$bios.SystemProductName -notmatch '(QEMU|Standard PC|Bochs)')){throw 'The round-trip fixture refuses this physical/non-QEMU PC'}
if(-not([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'The disposable Windows fixture needs administrator access'}
Import-Module Storage
$target=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_WINDOWS'-and $_.Size-eq 64GB})
$journal=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_JOURNAL'-and $_.Size-eq 8GB})
if($target.Count-ne 1-or $journal.Count-ne 1-or $target[0].Number-eq $journal[0].Number){throw 'Owned Windows/journal identities are missing or ambiguous'}
$data=@(Get-Partition -DiskNumber $journal[0].Number|Where-Object{([string]$_.GptType).Trim('{}')-eq 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7'})
if($data.Count-ne 1){throw 'Untouched journal partition missing'}
if(-not $data[0].DriveLetter){$data[0]|Add-PartitionAccessPath -AssignDriveLetter|Out-Null;$data=@(Get-Partition -DiskNumber $journal[0].Number -PartitionNumber $data[0].PartitionNumber)}
$volume=$data[0]|Get-Volume
if($volume.FileSystem-ne 'NTFS'-or $volume.FileSystemLabel-ne 'SYSCTRLJOURNAL'-or $volume.HealthStatus-ne 'Healthy'){throw 'Journal filesystem differs from the approved fixture'}
$store=([string]$data[0].DriveLetter)+':\SysCtrlLab'
$root=[IO.Path]::Combine([IO.Path]::GetPathRoot($env:SystemRoot),'SysCtrlLab');$job=$root+'\RoundTrip'
$control=Join-Path $PSScriptRoot 'SysCtrlTools\control.exe';$worker=Join-Path $PSScriptRoot 'SysCtrlTools\worker.exe'
$media=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'sysctrl-lab-tools.json') -Raw|ConvertFrom-Json
if($media.schema_version-ne 1-or $media.purpose-cne 'disposable-windows-recovery-test'){throw 'Local test media manifest missing or incompatible'}
foreach($entry in @(@($control,$media.control_sha256),@($worker,$media.worker_sha256),@($PSCommandPath,$media.script_sha256))){if((Get-FileHash -LiteralPath $entry[0] -Algorithm SHA256).Hash.ToLowerInvariant()-cne [string]$entry[1]){throw 'Tools media hash mismatch'}}
function Native([string]$exe,[string[]]$parameters){$text=& $exe @parameters;if($LASTEXITCODE-ne 0){throw ('Native fixture phase failed: '+($parameters-join ' '))};return (($text-join "`n")|ConvertFrom-Json)}
function Files-ToCheck {
  @(($root+'\sentinel.bin'),($env:SystemRoot+'\System32\ntdll.dll'),($env:SystemRoot+'\System32\kernel32.dll'),($env:SystemRoot+'\System32\winload.efi'))
}
function Current-Hashes {
  $result=@{};foreach($file in (Files-ToCheck)){$result[$file]=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash};return $result
}
New-Item -ItemType Directory -Path $store -Force|Out-Null
Start-Transcript -Path ($store+$(if($Prepare){'\roundtrip-prepare.log'}else{'\roundtrip-verify.log'}))|Out-Null
try {
  if($Prepare){
    if(Test-Path -LiteralPath $job){throw 'Use a fresh first-boot overlay; previous round-trip evidence already exists'}
    New-Item -ItemType Directory -Path $job|Out-Null
    $base=$store+'\RecoveryBase';if(Test-Path -LiteralPath $base){throw 'Preserve the existing recovery base; use a fresh fixture overlay'}
    New-Item -ItemType Directory -Path ($base+'\sources'),($base+'\Boot')|Out-Null
    $source=Join-Path $PSScriptRoot 'RecoveryBase\sources\boot.wim'
    if((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant()-cne [string]$media.base_wim_sha256){throw 'Recovery base hash mismatch'}
    Copy-Item -LiteralPath $source -Destination ($base+'\sources\boot.wim')
    $sdi=Join-Path $PSScriptRoot 'RecoveryBase\Boot\boot.sdi'
    if((Get-FileHash -LiteralPath $sdi -Algorithm SHA256).Hash.ToLowerInvariant()-cne [string]$media.boot_sdi_sha256){throw 'Recovery boot storage hash mismatch'}
    Copy-Item -LiteralPath $sdi -Destination ($base+'\Boot\boot.sdi')
    $bytes=[Text.Encoding]::UTF8.GetBytes('SysCtrl Windows relocation fixture'+('0123456789abcdef'*50000))
    $stream=[IO.File]::Open(($root+'\sentinel.bin'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try{$stream.Write($bytes,0,$bytes.Length);$stream.Flush($true)}finally{$stream.Dispose()}
    Set-Content -LiteralPath ($root+'\sentinel.bin') -Stream sysctrl-fixture -Value 'SysCtrl full recovery round trip' -Encoding UTF8 -NoNewline
    $baseline=@{hashes=(Current-Hashes);acl=(Get-Acl -LiteralPath ($root+'\sentinel.bin')).Sddl;stream=[string](Get-Content -LiteralPath ($root+'\sentinel.bin') -Stream sysctrl-fixture -Raw)}
    [IO.File]::WriteAllText(($job+'\file-baseline.json'),($baseline|ConvertTo-Json -Depth 6),[Text.UTF8Encoding]::new($false))
    # Template requires a genuinely empty output directory. Baseline stays in
    # its parent so no pre-existing approval can be overwritten.
    $approval=$job+'\Approval';New-Item -ItemType Directory -Path $approval|Out-Null
    $plan=Native $control @('template',([guid]$target[0].Guid).ToString('D'),([guid]$journal[0].Guid).ToString('D'),$approval)
    Write-Output 'Proposed disposable batch: shrink Windows, move WinRE right, move Windows left, expand Windows, create NTFS. EFI/MSR stay fixed. A full batch rollback is not promised.'
    $plan.operations|ConvertTo-Json -Depth 8|Write-Output
    $prepared=Native $control @('prepare',$approval,$base,$worker,'CONFIRM-QEMU-RECOVERY')
    $prepared|ConvertTo-Json|Write-Output
    # Separate exact-digest confirmation. No draft or revised job is submitted.
    $scheduleCommand=if($DeferRestart){'schedule-deferred'}else{'schedule'}
    $scheduled=Native $control @($scheduleCommand,$approval,[string]$prepared.digest)
    $scheduled|ConvertTo-Json|Write-Output
    if($DeferRestart){Write-Output 'Recovery is scheduled. The audit hook must return its documented reboot code.'}else{Write-Output 'Recovery is scheduled. This disposable guest will restart; keep its evidence images.'}
  }else{
    $baseline=Get-Content -LiteralPath ($job+'\file-baseline.json') -Raw|ConvertFrom-Json
    foreach($entry in $baseline.hashes.PSObject.Properties){if((Get-FileHash -LiteralPath $entry.Name -Algorithm SHA256).Hash-cne [string]$entry.Value){throw ('File hash changed after relocation: '+$entry.Name)}}
    if((Get-Acl -LiteralPath ($root+'\sentinel.bin')).Sddl-cne [string]$baseline.acl-or [string](Get-Content -LiteralPath ($root+'\sentinel.bin') -Stream sysctrl-fixture -Raw)-cne [string]$baseline.stream){throw 'Sentinel ACL or alternate stream differs after recovery'}
    $verified=Native $control @('verify',($job+'\Approval'))
    if(-not $verified.boot_and_layout_verified){throw 'Native final boot/layout verifier did not pass'}
    [IO.File]::WriteAllText(($store+'\roundtrip-complete.json'),(@{boot_and_layout_verified=$true;file_hashes_verified=$true;acl_verified=$true;stream_verified=$true;physical_hardware_verified=$false;app_ui_flow_verified=$false}|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
    Write-Output 'NATIVE_WINDOWS_RECOVERY_ROUNDTRIP_VERIFIED: no physical-hardware or app-UI validation claim.'
  }
} finally {Stop-Transcript|Out-Null}
