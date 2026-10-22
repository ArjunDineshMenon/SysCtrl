param([Parameter(Mandatory=$true)][string]$ServicedWim,[string]$Output='.tools/recovery-probe-media',[ValidateSet('probe','deploy','deploy-automated','storage','storage-interrupted','storage-vm-power-cut')][string]$Mode='probe')
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function Inside-Tools([string]$path){$p=[IO.Path]::GetFullPath((Join-Path $workspaceTask $path));if(-not $p.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)){throw 'Recovery lab artifacts must remain in workspace .tools'};return $p}
$wim=Inside-Tools $ServicedWim;$outputPath=Inside-Tools $Output
if(Test-Path -LiteralPath $outputPath){throw 'Use a fresh probe media directory'}
$header=[IO.File]::OpenRead($wim);try{$b=New-Object byte[] 24;if($header.Read($b,0,24)-ne 24-or [Text.Encoding]::ASCII.GetString($b,0,8)-ne "MSWIM`0`0`0"-or ([BitConverter]::ToUInt32($b,16)-band 0x40)){throw 'WIM header is invalid or an interrupted write remains in progress'}}finally{$header.Dispose()}
$adk=$workspaceTask+'\.tools\winpe-extracted\Windows Kits\10\Assessment and Deployment Kit'
$pe=$adk+'\Windows Preinstallation Environment\amd64';$deploy=$adk+'\Deployment Tools\amd64\Oscdimg';$wimlib=$workspaceTask+'\.tools\wimlib\wimlib-imagex.exe'
New-Item -ItemType Directory -Path $outputPath|Out-Null;$media=$outputPath+'\media';New-Item -ItemType Directory -Path $media|Out-Null
Copy-Item -LiteralPath ($pe+'\Media\Boot'),($pe+'\Media\EFI') -Destination $media -Recurse
foreach($f in @('bootmgr','bootmgr.efi')){if(Test-Path -LiteralPath ($pe+'\Media\'+$f)){Copy-Item -LiteralPath ($pe+'\Media\'+$f) -Destination $media}}
New-Item -ItemType Directory -Path ($media+'\sources'),($outputPath+'\SysCtrl')|Out-Null
Copy-Item -LiteralPath $wim -Destination ($media+'\sources\boot.wim')
Copy-Item -LiteralPath ($workspaceTask+'\disk-engine\target\release\sysctrl-disk-engine.exe') -Destination ($outputPath+'\SysCtrl\worker.exe')
Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\probe.ps1'),($workspaceTask+'\tests\recovery\offline-all.xml') -Destination ($outputPath+'\SysCtrl')
Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\probe-startnet.cmd') -Destination ($outputPath+'\startnet.cmd')
if($Mode-in @('deploy','deploy-automated')){
  Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\deploy-windows.cmd') -Destination ($outputPath+'\startnet.cmd') -Force
  Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\deploy-windows.ps1'),($workspaceTask+'\tests\recovery\audit-unattend.xml') -Destination ($outputPath+'\SysCtrl')
  if($Mode-eq 'deploy-automated'){
    Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\audit-roundtrip.ps1'),($workspaceTask+'\tests\recovery\audit-roundtrip-unattend.xml') -Destination ($outputPath+'\SysCtrl')
    $startup=(Get-Content -LiteralPath ($outputPath+'\startnet.cmd') -Raw).Replace('-File X:\Windows\System32\SysCtrl\deploy-windows.ps1','-File X:\Windows\System32\SysCtrl\deploy-windows.ps1 -AutomateRoundTrip')
    [IO.File]::WriteAllText(($outputPath+'\startnet.cmd'),$startup,[Text.ASCIIEncoding]::new())
  }
}
if($Mode-in @('storage','storage-interrupted','storage-vm-power-cut')){
  Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\storage-startnet.cmd') -Destination ($outputPath+'\startnet.cmd') -Force
  Copy-Item -LiteralPath ($workspaceTask+'\tests\recovery\storage.ps1'),($workspaceTask+'\disk-engine\target\release\sysctrl-storage-lab.exe') -Destination ($outputPath+'\SysCtrl')
  Move-Item -LiteralPath ($outputPath+'\SysCtrl\sysctrl-storage-lab.exe') -Destination ($outputPath+'\SysCtrl\storage-lab.exe')
  if($Mode-eq 'storage-interrupted'){
    $startup=Get-Content -LiteralPath ($outputPath+'\startnet.cmd') -Raw
    $startup=$startup.Replace('-File X:\Windows\System32\SysCtrl\storage.ps1','-File X:\Windows\System32\SysCtrl\storage.ps1 -InterruptWorker')
    [IO.File]::WriteAllText(($outputPath+'\startnet.cmd'),$startup,[Text.ASCIIEncoding]::new())
  }
  if($Mode-eq 'storage-vm-power-cut'){
    $startup=Get-Content -LiteralPath ($outputPath+'\startnet.cmd') -Raw
    $startup=$startup.Replace('-File X:\Windows\System32\SysCtrl\storage.ps1','-File X:\Windows\System32\SysCtrl\storage.ps1 -VmPowerCut')
    [IO.File]::WriteAllText(($outputPath+'\startnet.cmd'),$startup,[Text.ASCIIEncoding]::new())
  }
}
$update='add "'+$outputPath+'\SysCtrl" "\Windows\System32\SysCtrl"'+"`n"+'add "'+$outputPath+'\startnet.cmd" "\Windows\System32\startnet.cmd"'+"`n"
$update|& $wimlib update ($media+'\sources\boot.wim') 1 --check
if($LASTEXITCODE-ne 0){throw 'Probe WIM update failed'}
& $wimlib verify ($media+'\sources\boot.wim') *> ($outputPath+'\wim-verify.log')
if($LASTEXITCODE-ne 0){throw 'Serviced WIM verification failed'}
& ($deploy+'\oscdimg.exe') -m -o -u2 -udfver102 ('-bootdata:1#pEF,e,b'+$deploy+'\efisys_noprompt.bin') $media ($outputPath+'\recovery-probe.iso')
if($LASTEXITCODE-ne 0){throw 'Probe ISO creation failed'}
[pscustomobject]@{Iso=$outputPath+'\recovery-probe.iso';Hash=(Get-FileHash -LiteralPath ($outputPath+'\recovery-probe.iso') -Algorithm SHA256).Hash}
