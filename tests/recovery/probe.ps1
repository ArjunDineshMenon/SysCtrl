$ErrorActionPreference='Stop'
Set-StrictMode -Version 3.0
Import-Module Storage
$worker='X:\Windows\System32\SysCtrl\worker.exe'
& $worker probe-qemu-context
if($LASTEXITCODE-ne 0){throw 'Native QEMU recovery guard failed'}
foreach($command in @('Get-Disk','Get-Partition','Get-PartitionSupportedSize','Resize-Partition','Format-Volume')){Get-Command -Name $command -Module Storage -ErrorAction Stop|Out-Null}
$disk=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_SCRATCH'})
if($disk.Count-ne 1 -or $disk[0].Size-ne 4GB){throw 'Disposable scratch identity does not match'}
$guid=([Guid]$disk[0].Guid).ToString('D')
if(-not $disk[0].IsOffline){throw 'OfflineAll policy was not applied before storage inspection'}
$snapshot=& $worker probe-recovery $guid
if($LASTEXITCODE-ne 0){throw 'Native recovery/storage probe failed'}
if($disk[0].IsReadOnly){Set-Disk -InputObject $disk[0] -IsReadOnly $false}
Set-Disk -InputObject $disk[0] -IsOffline $false
$part=@(Get-Partition -DiskNumber $disk[0].Number|Where-Object{$v=$_|Get-Volume -ErrorAction SilentlyContinue;$v -and $v.FileSystemLabel-eq 'SYSCTRLVMTOOLS'})
if($part.Count-ne 1){throw 'VM tools volume is missing'}
if(-not $part[0].DriveLetter){$part[0]|Add-PartitionAccessPath -AccessPath 'S:\'|Out-Null}
$part=Get-Partition -DiskNumber $disk[0].Number -PartitionNumber $part[0].PartitionNumber
$root=([string]$part.DriveLetter)+':\'
[IO.File]::WriteAllText($root+'recovery-probe.json',($snapshot -join "`n"),[Text.UTF8Encoding]::new($false))
$volumeProbe=& $worker probe-volume $guid (([Guid]$part.Guid).ToString('D'))
if($LASTEXITCODE-ne 0){throw 'Native volume probe failed'}
[IO.File]::WriteAllText($root+'volume-probe.json',($volumeProbe -join "`n"),[Text.UTF8Encoding]::new($false))
$bootProbe=& $worker probe-boot
if($LASTEXITCODE-ne 0){throw 'Native BCD inspection failed'}
[IO.File]::WriteAllText($root+'boot-probe.json',($bootProbe -join "`n"),[Text.UTF8Encoding]::new($false))
