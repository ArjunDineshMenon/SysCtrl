param([string]$ExtractedAdk='.tools/winpe-extracted',[string]$Output='.tools/vm-bootstrap')
$ErrorActionPreference='Stop'
Set-StrictMode -Version 3.0
$workspaceRootTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$outputPath=[IO.Path]::GetFullPath((Join-Path $workspaceRootTask $Output))
if(-not $outputPath.StartsWith($workspaceRootTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)){throw 'VM media output must stay inside workspace .tools'}
if(Test-Path -LiteralPath $outputPath){throw 'Use a new output directory; existing VM evidence is preserved'}
$adk=[IO.Path]::GetFullPath((Join-Path $workspaceRootTask $ExtractedAdk))
$pe=$adk+'\Windows Kits\10\Assessment and Deployment Kit\Windows Preinstallation Environment\amd64'
$deploy=$adk+'\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg'
$worker=$workspaceRootTask+'\disk-engine\target\release\sysctrl-disk-engine.exe'
$wimlib=$workspaceRootTask+'\.tools\wimlib\wimlib-imagex.exe'
foreach($file in @($worker,$wimlib,($pe+'\en-us\winpe.wim'),($deploy+'\oscdimg.exe'),($deploy+'\efisys_noprompt.bin'))){if(-not(Test-Path -LiteralPath $file -PathType Leaf)){throw ('Missing build input: '+$file)}}
New-Item -ItemType Directory -Path $outputPath|Out-Null
$media=$outputPath+'\media';New-Item -ItemType Directory -Path $media|Out-Null;Copy-Item -LiteralPath ($pe+'\Media\Boot'),($pe+'\Media\EFI') -Destination $media -Recurse
foreach($file in @('bootmgr','bootmgr.efi')){if(Test-Path -LiteralPath ($pe+'\Media\'+$file)){Copy-Item -LiteralPath ($pe+'\Media\'+$file) -Destination $media}}
New-Item -ItemType Directory -Path ($media+'\sources'),($media+'\SysCtrlLab'),($outputPath+'\SysCtrl')|Out-Null
Copy-Item -LiteralPath ($pe+'\en-us\winpe.wim') -Destination ($media+'\sources\boot.wim')
Copy-Item -LiteralPath $worker -Destination ($outputPath+'\SysCtrl\worker.exe')
Copy-Item -LiteralPath ($workspaceRootTask+'\tests\recovery\bootstrap.cmd') -Destination ($outputPath+'\startnet.cmd')
$update='add "'+$outputPath+'\SysCtrl" "\Windows\System32\SysCtrl"'+"`n"+'add "'+$outputPath+'\startnet.cmd" "\Windows\System32\startnet.cmd"'+"`n"
$update|& $wimlib update ($media+'\sources\boot.wim') 1 --check
if($LASTEXITCODE-ne 0){throw 'File-only bootstrap WIM update failed'}
$lab=$media+'\SysCtrlLab';[IO.File]::WriteAllText($lab+'\lab.marker','SysCtrl disposable VM bootstrap')
Copy-Item -LiteralPath ($pe+'\en-us\winpe.wim') -Destination ($lab+'\original-winpe.wim')
Copy-Item -LiteralPath ($pe+'\Media\Boot'),($pe+'\Media\EFI') -Destination (New-Item -ItemType Directory -Path ($lab+'\media')).FullName -Recurse
foreach($file in @('bootmgr','bootmgr.efi')){if(Test-Path -LiteralPath ($pe+'\Media\'+$file)){Copy-Item -LiteralPath ($pe+'\Media\'+$file) -Destination ($lab+'\media')}}
Copy-Item -LiteralPath $worker -Destination ($lab+'\worker.exe');Copy-Item -LiteralPath ($deploy+'\oscdimg.exe'),($deploy+'\efisys_noprompt.bin') -Destination $lab
Copy-Item -LiteralPath ($workspaceRootTask+'\tests\recovery\probe.ps1'),($workspaceRootTask+'\tests\recovery\probe-startnet.cmd'),($workspaceRootTask+'\tests\recovery\offline-all.xml') -Destination $lab
New-Item -ItemType Directory -Path ($lab+'\packages\en-us') -Force|Out-Null
foreach($package in @('WinPE-WMI','WinPE-NetFx','WinPE-Scripting','WinPE-PowerShell','WinPE-StorageWMI','WinPE-SecureStartup','WinPE-WinReCfg')){Copy-Item -LiteralPath ($pe+'\WinPE_OCs\'+$package+'.cab') -Destination ($lab+'\packages');$localized=$pe+'\WinPE_OCs\en-us\'+$package+'_en-us.cab';if(Test-Path -LiteralPath $localized){Copy-Item -LiteralPath $localized -Destination ($lab+'\packages\en-us')}}
[IO.File]::WriteAllText($lab+'\scratch-layout.txt',"select disk 0`r`nconvert gpt`r`ncreate partition primary`r`nformat fs=ntfs quick label=SYSCTRLVMTOOLS`r`nassign letter=S`r`nexit`r`n",[Text.Encoding]::ASCII)
$iso=$outputPath+'\bootstrap.iso'
& ($deploy+'\oscdimg.exe') -m -o -u2 -udfver102 ('-bootdata:1#pEF,e,b'+$deploy+'\efisys_noprompt.bin') $media $iso
if($LASTEXITCODE-ne 0){throw 'Bootstrap ISO creation failed'}
[pscustomobject]@{Iso=$iso;Hash=(Get-FileHash -LiteralPath $iso -Algorithm SHA256).Hash;WorkerHash=(Get-FileHash -LiteralPath $worker -Algorithm SHA256).Hash}
