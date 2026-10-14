# Executed only in the explicitly labelled, newly created disposable QEMU VM.
param([switch]$InterruptWorker)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
Import-Module Storage
$worker='X:\Windows\System32\SysCtrl\storage-lab.exe'
$data=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_DATA'})
$storage=@(Get-Disk|Where-Object{([string]$_.SerialNumber).Trim()-eq 'SYSCTRL_LAB_SCRATCH'})
if($data.Count-ne 1-or $data[0].Size-ne 8GB-or $data[0].PartitionStyle-ne 'RAW'-or $storage.Count-ne 1-or $storage[0].Size-ne 4GB-or $storage[0].Number-eq $data[0].Number){throw 'Owned virtual-disk identity check failed'}
& $worker probe-blank ([string]$data[0].Number)
if($LASTEXITCODE-ne 0){throw 'Blank labelled data-disk guard refused initialization'}
foreach($d in @($data[0],$storage[0])){if($d.IsReadOnly){Set-Disk -InputObject $d -IsReadOnly $false};if($d.IsOffline){Set-Disk -InputObject $d -IsOffline $false}}
$journal=@(Get-Partition -DiskNumber $storage[0].Number|Where-Object{([Guid]$_.GptType).ToString('D')-eq 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7'})
if($journal.Count-ne 1){throw 'Untouched journal partition absent'}
if(-not $journal[0].DriveLetter){$journal[0]|Add-PartitionAccessPath -AccessPath 'S:\'|Out-Null}
$journal=Get-Partition -DiskNumber $storage[0].Number -PartitionNumber $journal[0].PartitionNumber
$jv=$journal|Get-Volume
if($jv.FileSystem-ne 'NTFS'-or $jv.FileSystemLabel-ne 'SYSCTRLVMTOOLS'){throw 'Untouched tools/journal volume differs from the approved fixture'}
$evidence=([string]$journal.DriveLetter)+':\'
Start-Transcript -Path ($evidence+'storage-transcript.txt')|Out-Null
try {
    Write-Output 'Initializing only the blank labelled 8 GiB data fixture.'
    $data[0]|Initialize-Disk -PartitionStyle GPT|Out-Null
    $p=New-Partition -DiskNumber $data[0].Number -Offset 512MB -Size 512MB
    # With NoAutoMount, create an explicit access path before formatting, as
    # the native recovery creator does after its verified GPT/cache refresh.
    $p|Add-PartitionAccessPath -AccessPath 'T:\'|Out-Null
    $p=Get-Partition -DiskNumber $data[0].Number -PartitionNumber $p.PartitionNumber
    Format-Volume -Partition $p -FileSystem NTFS -NewFileSystemLabel SYSCTRL_LAB_DATA -Confirm:$false|Out-Null
    # Generate the fixture in .NET rather than a million interpreted iterations
    # under TCG. Distinct endpoints and the full SHA256 detect file corruption.
    $bytes=[Text.Encoding]::UTF8.GetBytes("SysCtrl fixture header`n"+('SysCtrl 0123456789abcdef'+"`n")*50000+"SysCtrl fixture tail`n")
    [IO.File]::WriteAllBytes('T:\sentinel.bin',$bytes)
    Set-Content -LiteralPath 'T:\sentinel.bin' -Stream sysctrl-test-stream -Value 'SysCtrl NTFS alternate stream' -NoNewline -Encoding UTF8
    $before=@{hash=(Get-FileHash -LiteralPath 'T:\sentinel.bin' -Algorithm SHA256).Hash;acl=(Get-Acl -LiteralPath 'T:\sentinel.bin').Sddl;stream=(Get-Content -LiteralPath 'T:\sentinel.bin' -Stream sysctrl-test-stream -Raw);partition_guid=([Guid]$p.Guid).ToString('D')}
    [IO.File]::WriteAllText($evidence+'storage-baseline.json',($before|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
    $target=Get-Disk -Number $data[0].Number;$storage=Get-Disk -Number $storage[0].Number
    Write-Output 'Running actual NTFS shrink, overlapping right/left moves, left relocation, growth and new-partition creation.'
    $fixtureMode='run';if($InterruptWorker){$fixtureMode='run-crash-copy'}
    & $worker $fixtureMode (([Guid]$target.Guid).ToString('D')) (([Guid]$storage.Guid).ToString('D')) CONFIRM-DISPOSABLE-FIXTURE
    if($InterruptWorker){
        if($LASTEXITCODE-ne 86-or -not(Test-Path -LiteralPath ($evidence+'SysCtrlStorageLab\worker-exit-checkpoint.json'))){throw 'Expected abrupt worker exit at the durable copy checkpoint was not observed'}
        Write-Output 'Worker exited during an overlapping move. Resuming the same approved job without reinitializing or mounting the unfinished data partition.'
        & $worker resume (([Guid]$target.Guid).ToString('D')) (([Guid]$storage.Guid).ToString('D')) CONFIRM-DISPOSABLE-FIXTURE
    }
    if($LASTEXITCODE-ne 0){throw 'Native storage fixture failed; preserve journal and virtual disks'}
    $final=@(Get-Partition -DiskNumber $target.Number|Where-Object{([Guid]$_.Guid).ToString('D')-eq $before.partition_guid})
    if($final.Count-ne 1-or $final[0].Offset-ne 256MB-or $final[0].Size-ne 512MB){throw 'Final data geometry differs from the approved operations'}
    if(-not $final[0].DriveLetter){throw 'Verified data fixture has no current access letter'}
    $file=([string]$final[0].DriveLetter)+':\sentinel.bin'
    if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash-ne $before.hash-or (Get-Acl -LiteralPath $file).Sddl-cne $before.acl-or (Get-Content -LiteralPath $file -Stream sysctrl-test-stream -Raw)-cne $before.stream){throw 'File content, security descriptor or alternate stream changed'}
    $created=@(Get-Partition -DiskNumber $target.Number|Where-Object{([Guid]$_.Guid).ToString('D')-eq '12345678-1234-4567-8123-123456789abc'})
    if($created.Count-ne 1-or ($created[0]|Get-Volume).FileSystemLabel-ne 'SYSCTRL_LAB_CREATED'){throw 'Created NTFS partition label readback failed'}
    [IO.File]::WriteAllText($evidence+'storage-fixture-complete.json',(@{storage_verified=$true;file_hash_verified=$true;acl_verified=$true;stream_verified=$true;windows_boot_verified=$false;abrupt_worker_exit_resumed=[bool]$InterruptWorker}|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
} catch {
    [IO.File]::WriteAllText($evidence+'storage-fixture-error.txt',($_|Format-List * -Force|Out-String -Width 240),[Text.UTF8Encoding]::new($false))
    throw
} finally {Stop-Transcript|Out-Null}
