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
$part=@(Get-Partition -DiskNumber $disk[0].Number|Where-Object{([Guid]$_.GptType).ToString('D')-eq 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7'-and $_.Size-gt 3GB})
if($part.Count-ne 1){throw 'VM tools volume is missing'}
if(-not $part[0].DriveLetter){$part[0]|Add-PartitionAccessPath -AccessPath 'S:\'|Out-Null}
$part=Get-Partition -DiskNumber $disk[0].Number -PartitionNumber $part[0].PartitionNumber
$volume=$part|Get-Volume
if($volume.FileSystem-ne 'NTFS'-or $volume.FileSystemLabel-ne 'SYSCTRLVMTOOLS'){throw 'Mounted VM tools filesystem differs from the approved fixture'}
$root=([string]$part.DriveLetter)+':\'
[IO.File]::WriteAllText($root+'recovery-probe.json',($snapshot -join "`n"),[Text.UTF8Encoding]::new($false))
$volumeProbe=& $worker probe-volume $guid (([Guid]$part.Guid).ToString('D'))
if($LASTEXITCODE-ne 0){throw 'Native volume probe failed'}
[IO.File]::WriteAllText($root+'volume-probe.json',($volumeProbe -join "`n"),[Text.UTF8Encoding]::new($false))
# A DVD-only VM has no installed Windows BCD store. Exercise the same native
# provider against an isolated store with known defaults, never the system store.
$fixture=$root+'probe-bcd.fixture'
$loader='{11111111-2222-3333-4444-555555555555}'
function Fixture-Bcd($arguments){& "$env:SystemRoot\System32\bcdedit.exe" @arguments|Out-Null;if($LASTEXITCODE-ne 0){throw 'Disposable BCD fixture setup failed'}}
Fixture-Bcd @('/createstore',$fixture)
Fixture-Bcd @('/store',$fixture,'/create','{bootmgr}','/d','SysCtrl fixture')
Fixture-Bcd @('/store',$fixture,'/create',$loader,'/d','SysCtrl fixture loader','/application','osloader')
Fixture-Bcd @('/store',$fixture,'/default',$loader)
Fixture-Bcd @('/store',$fixture,'/timeout','7')
$bootProbe=& $worker probe-boot-fixture $fixture
if($LASTEXITCODE-ne 0){throw 'Native BCD inspection failed'}
$bootReadback=($bootProbe -join "`n")|ConvertFrom-Json
if($bootReadback.default_entry-ne $loader.Trim('{}')-or $bootReadback.timeout-ne 7){throw 'Native BCD fixture readback mismatch'}
[IO.File]::WriteAllText($root+'boot-probe.json',($bootProbe -join "`n"),[Text.UTF8Encoding]::new($false))
