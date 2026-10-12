$ErrorActionPreference='Stop'
Set-StrictMode -Version 3.0
$PSModuleAutoLoadingPreference='None'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Import-Module ($PSHOME+'\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')
Import-Module ($PSHOME+'\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')
Import-Module ($PSHOME+'\Modules\Storage\Storage.psd1')
$r=[Console]::In.ReadToEnd()|ConvertFrom-Json
if(-not(Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\MiniNT')){throw 'Storage resolution requires recovery'}
if([string]$r.trust.job_id-cnotmatch '^[a-fA-F0-9]{32}$'){throw 'Invalid trusted job identifier'}
$id=([Guid]::Parse([string]$r.trust.storage.disk_guid)).ToString('D')
if($id-eq ([Guid]::Parse([string]$r.trust.target_disk_guid)).ToString('D')){throw 'Same-disk raw checkpoint storage is not yet implemented; an untouched separate internal disk or optional USB is required for this VM milestone.'}
$disks=@(Storage\Get-Disk|Where-Object{$_.PartitionStyle-eq 'GPT' -and ([Guid]::Parse([string]$_.Guid)).ToString('D')-eq $id})
if($disks.Count-ne 1){throw 'Trusted storage disk missing or ambiguous'}
$id=([Guid]::Parse([string]$r.trust.storage.partition_guid)).ToString('D')
$parts=@(Storage\Get-Partition -DiskNumber $disks[0].Number|Where-Object{([Guid]::Parse([string]$_.Guid)).ToString('D')-eq $id})
if($parts.Count-ne 1){throw 'Trusted storage partition missing or ambiguous'}
$p=$parts[0]
if([uint64]$p.Offset-ne [uint64]$r.trust.storage.range.offset -or [uint64]$p.Size-ne [uint64]$r.trust.storage.range.length){throw 'Trusted storage extents changed'}
if($disks[0].IsReadOnly){$policy=Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\partmgr\Parameters';if(-not $disks[0].IsOffline-or [uint32]$policy.SanPolicy-ne 4){throw 'Journal disk is read-only outside the expected recovery policy'};Storage\Set-Disk -InputObject $disks[0] -IsReadOnly $false}
if($disks[0].IsOffline){Storage\Set-Disk -InputObject $disks[0] -IsOffline $false}
$p=Storage\Get-Partition -DiskNumber $p.DiskNumber -PartitionNumber $p.PartitionNumber
if(-not $p.DriveLetter){$used=@(Storage\Get-Partition|ForEach-Object{[string]$_.DriveLetter});$letter=@('S','T','U','V','R','Q','P')|Where-Object{$_-notin $used}|Select-Object -First 1;if(-not $letter){throw 'No storage access letter available'};$p|Storage\Add-PartitionAccessPath -AccessPath ($letter+':\')|Out-Null;$p=Storage\Get-Partition -DiskNumber $p.DiskNumber -PartitionNumber $p.PartitionNumber}
(([string]$p.DriveLetter)+':\.SysCtrl\RecoveryJobs\'+[string]$r.trust.job_id)|ConvertTo-Json -Compress
