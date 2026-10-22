# Opt-in disposable-VM audit hook. Never installed by the desktop application.
# WillReboot=OnRequest: 2 repeats this command after recovery; 3 stops on error.
param([switch]$ConfirmDisposableFixture)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
try {
    if(-not $ConfirmDisposableFixture){throw 'Automatic recovery testing requires explicit ConfirmDisposableFixture'}
    if(Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\MiniNT'){throw 'The audit hook requires installed evaluation Windows'}
    $bios=Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS'
    if(([string]$bios.SystemManufacturer -notmatch '^(QEMU|Bochs)$')-or ([string]$bios.SystemProductName -notmatch '(QEMU|Standard PC|Bochs)')){throw 'The audit hook refuses a physical/non-QEMU PC'}
    if(-not([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'The disposable audit hook needs administrator access'}
    Import-Module Storage
    $media=@(Get-Volume|Where-Object{$_.DriveType-eq 'CD-ROM'-and $_.DriveLetter-and [IO.File]::Exists(([string]$_.DriveLetter)+':\sysctrl-lab-tools.json')})
    if($media.Count-ne 1){throw 'Exactly one local read-only SysCtrl tools CD is required'}
    $cd=([string]$media[0].DriveLetter)+':\'
    $manifest=Get-Content -LiteralPath ($cd+'sysctrl-lab-tools.json') -Raw|ConvertFrom-Json
    $script=$cd+'sysctrl-lab.ps1'
    if($manifest.schema_version-ne 1-or $manifest.purpose-cne 'disposable-windows-recovery-test'-or (Get-FileHash -LiteralPath $script -Algorithm SHA256).Hash.ToLowerInvariant()-cne [string]$manifest.script_sha256){throw 'Disposable tools manifest or script hash mismatch'}
    $root=[IO.Path]::Combine([IO.Path]::GetPathRoot($env:SystemRoot),'SysCtrlLab')
    # The normal fixture independently verifies exact 64/8 GiB disk serials,
    # media hashes, approved job and native completion before it can succeed.
    if(Test-Path -LiteralPath ($root+'\RoundTrip')){
        & $script -Verify -ConfirmDisposableFixture
        Write-Output 'AUTOMATED_NATIVE_ROUNDTRIP_VERIFIED: app UI and physical hardware remain unverified.'
        exit 0
    }
    & $script -Prepare -ConfirmDisposableFixture -DeferRestart
    Write-Output 'AUTOMATED_RECOVERY_SCHEDULED: audit setup will reboot and repeat this command after recovery.'
    exit 2
} catch {
    Write-Error -ErrorAction Continue ('AUTOMATED_ROUNDTRIP_STOPPED: '+$_.Exception.Message)
    # Code 1 would mean successful reboot/advance. Never use it for a failure.
    exit 3
}
