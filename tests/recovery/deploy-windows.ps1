# Only the owned new 64 GiB Windows image and 8 GiB journal image may be changed.
# Microsoft DISM/BCDBoot deployment is used; no requirement-bypass registry keys.
param([switch]$AutomateRoundTrip)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
Import-Module Storage
$worker='X:\Windows\System32\SysCtrl\worker.exe'
& $worker probe-blank-windows-lab-disk
if($LASTEXITCODE-ne 0){throw 'Native blank Windows disk guard failed'}
$target=Get-Disk -Number 0
if(([string]$target.SerialNumber).Trim()-ne 'SYSCTRL_LAB_WINDOWS'-or $target.Size-ne 64GB-or $target.PartitionStyle-ne 'RAW'){throw 'Windows test target is not the expected new virtual disk'}
$journal=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_JOURNAL'})
if($journal.Count-ne 1-or $journal[0].Size-ne 8GB-or $journal[0].PartitionStyle-ne 'RAW'-or $journal[0].Number-eq 0){throw 'Journal target is not the expected new virtual disk'}
$media=@(Get-Volume|Where-Object{$_.DriveType-eq 'CD-ROM'-and $_.DriveLetter-and [IO.File]::Exists(([string]$_.DriveLetter)+':\sources\install.wim')})
if($media.Count-ne 1){throw 'The selected Microsoft Windows evaluation installation media is missing or ambiguous'}
$source=([string]$media[0].DriveLetter)+':\sources\install.wim'
if($target.IsReadOnly){$target|Set-Disk -IsReadOnly $false}
if($target.IsOffline){$target|Set-Disk -IsOffline $false}
if($journal[0].IsReadOnly){$journal[0]|Set-Disk -IsReadOnly $false}
if($journal[0].IsOffline){$journal[0]|Set-Disk -IsOffline $false}
Initialize-Disk -Number $journal[0].Number -PartitionStyle GPT|Out-Null
$store=New-Partition -DiskNumber $journal[0].Number -UseMaximumSize -DriveLetter S
$store|Format-Volume -FileSystem NTFS -NewFileSystemLabel SYSCTRLJOURNAL -Confirm:$false|Out-Null
New-Item -ItemType Directory -Path 'S:\SysCtrlLab','S:\dism-scratch'|Out-Null
Start-Transcript -Path 'S:\SysCtrlLab\deployment.log'|Out-Null
try {
  Initialize-Disk -Number 0 -PartitionStyle GPT|Out-Null
  $efi=New-Partition -DiskNumber 0 -Size 512MB -GptType '{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}' -DriveLetter Z
  $efi|Format-Volume -FileSystem FAT32 -NewFileSystemLabel SYSCTRLEFI -Confirm:$false|Out-Null
  New-Partition -DiskNumber 0 -Size 16MB -GptType '{e3c9e316-0b5c-4db8-817d-f92df00215ae}'|Out-Null
  # Leave an intentional gap before Windows for a later approved left move.
  # EFI/MSR remain fixed; the fixture does not require moving boot metadata.
  $windows=New-Partition -DiskNumber 0 -Offset 1GB -Size 40GB -DriveLetter W
  $windows|Format-Volume -FileSystem NTFS -NewFileSystemLabel SYSCTRLWINDOWS -Confirm:$false|Out-Null
  $recovery=New-Partition -DiskNumber 0 -Size 1536MB -DriveLetter R
  $recovery|Format-Volume -FileSystem NTFS -NewFileSystemLabel SYSCTRLWINRE -Confirm:$false|Out-Null
  & "$env:SystemRoot\System32\dism.exe" /Apply-Image ('/ImageFile:'+$source) /Index:1 /ApplyDir:W:\ /ScratchDir:S:\dism-scratch /CheckIntegrity
  if($LASTEXITCODE-ne 0){throw 'Evaluation Windows image deployment failed'}
  New-Item -ItemType Directory -Path 'R:\Recovery\WindowsRE','W:\Windows\Panther','W:\SysCtrlLab' -Force|Out-Null
  Copy-Item -LiteralPath 'W:\Windows\System32\Recovery\Winre.wim' -Destination 'R:\Recovery\WindowsRE\Winre.wim'
  if($AutomateRoundTrip){
    Copy-Item -LiteralPath 'X:\Windows\System32\SysCtrl\audit-roundtrip-unattend.xml' -Destination 'W:\Windows\Panther\unattend.xml'
    Copy-Item -LiteralPath 'X:\Windows\System32\SysCtrl\audit-roundtrip.ps1' -Destination 'W:\SysCtrlLab\audit-roundtrip.ps1'
  }else{
    Copy-Item -LiteralPath 'X:\Windows\System32\SysCtrl\audit-unattend.xml' -Destination 'W:\Windows\Panther\unattend.xml'
  }
  Copy-Item -LiteralPath $worker -Destination 'W:\SysCtrlLab\worker.exe'
  Copy-Item -LiteralPath 'X:\Windows\System32\SysCtrl\offline-all.xml' -Destination 'W:\SysCtrlLab\offline-all.xml'
  & 'W:\Windows\System32\bcdboot.exe' W:\Windows /s Z: /f UEFI
  if($LASTEXITCODE-ne 0){throw 'Evaluation Windows EFI boot preparation failed'}
  & 'W:\Windows\System32\reagentc.exe' /setreimage /path R:\Recovery\WindowsRE /target W:\Windows
  if($LASTEXITCODE-ne 0){throw 'Offline WinRE registration failed'}
  # Protect the WinRE partition after registering its persistent identity.
  $layout="select disk 0`r`nselect partition $($recovery.PartitionNumber)`r`nset id=de94bba4-06d1-4d40-a16a-bfd50179d6ac`r`ngpt attributes=0x8000000000000001`r`nexit`r`n"
  [IO.File]::WriteAllText('S:\SysCtrlLab\recovery-attributes.txt',$layout,[Text.Encoding]::ASCII)
  & "$env:SystemRoot\System32\diskpart.exe" /s S:\SysCtrlLab\recovery-attributes.txt
  if($LASTEXITCODE-ne 0){throw 'WinRE partition metadata setup failed'}
  [IO.File]::WriteAllText('S:\SysCtrlLab\deployment-complete.txt','Microsoft evaluation Windows prepared for first audit-mode boot.')
} finally {Stop-Transcript|Out-Null}
