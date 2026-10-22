param([Parameter(Mandatory=$true)][string]$ServicedWim,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function ToolsPath([string]$relative){$path=[IO.Path]::GetFullPath((Join-Path $workspaceTask $relative));if(-not $path.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)){throw 'Local tools media must remain inside workspace .tools'};return $path}
$wim=ToolsPath $ServicedWim;$outputPath=ToolsPath $Output
if(Test-Path -LiteralPath $outputPath){throw 'Use a fresh media directory'}
New-Item -ItemType Directory -Path $outputPath|Out-Null
# wimlib uses stderr for progress, including blank lines. Windows PowerShell
# must not turn that informational stream into a terminating NativeCommandError.
$verification=Start-Process -FilePath ($workspaceTask+'\.tools\wimlib\wimlib-imagex.exe') -ArgumentList @('verify',('"'+$wim+'"')) -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput ($outputPath+'\base-verify.log') -RedirectStandardError ($outputPath+'\base-verify-stderr.log')
if($verification.ExitCode-ne 0){throw 'Base recovery image failed integrity verification; inspect the retained verifier logs'}
$media=$outputPath+'\media'
New-Item -ItemType Directory -Path ($media+'\RecoveryBase\sources'),($media+'\RecoveryBase\Boot'),($media+'\SysCtrlTools')|Out-Null
Copy-Item -LiteralPath $wim -Destination ($media+'\RecoveryBase\sources\boot.wim')
$adk=$workspaceTask+'\.tools\winpe-extracted\Windows Kits\10\Assessment and Deployment Kit'
Copy-Item -LiteralPath ($adk+'\Windows Preinstallation Environment\amd64\Media\Boot\boot.sdi') -Destination ($media+'\RecoveryBase\Boot\boot.sdi')
Copy-Item -LiteralPath ($workspaceTask+'\disk-engine\target\release\sysctrl-disk-engine.exe') -Destination ($media+'\SysCtrlTools\worker.exe')
Copy-Item -LiteralPath ($workspaceTask+'\disk-engine\target\release\sysctrl-recovery-lab-control.exe') -Destination ($media+'\SysCtrlTools\control.exe')
Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\windows-roundtrip.ps1') -Destination ($media+'\sysctrl-lab.ps1')
function Hash([string]$relative){(Get-FileHash -LiteralPath ($media+'\'+$relative) -Algorithm SHA256).Hash.ToLowerInvariant()}
@{schema_version=1;purpose='disposable-windows-recovery-test';worker_sha256=(Hash 'SysCtrlTools\worker.exe');control_sha256=(Hash 'SysCtrlTools\control.exe');script_sha256=(Hash 'sysctrl-lab.ps1');base_wim_sha256=(Hash 'RecoveryBase\sources\boot.wim');boot_sdi_sha256=(Hash 'RecoveryBase\Boot\boot.sdi')}|ConvertTo-Json|Set-Content -LiteralPath ($media+'\sysctrl-lab-tools.json') -Encoding UTF8
# Data-only local CD. It cannot replace Windows' boot loader; it carries no
# network bootstrapper, payment activation, host shares, or production gate.
& ($adk+'\Deployment Tools\amd64\Oscdimg\oscdimg.exe') -m -o -u2 -udfver102 $media ($outputPath+'\windows-lab-tools.iso')
if($LASTEXITCODE-ne 0){throw 'Local tools CD creation failed'}
@{Iso=$outputPath+'\windows-lab-tools.iso';Sha256=(Get-FileHash -LiteralPath ($outputPath+'\windows-lab-tools.iso') -Algorithm SHA256).Hash}|ConvertTo-Json
