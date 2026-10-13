$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
$ProgressPreference = 'SilentlyContinue'
$PSModuleAutoLoadingPreference = 'None'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Import-Module ($PSHOME + '\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')
Import-Module ($PSHOME + '\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')
Import-Module ($PSHOME + '\Modules\CimCmdlets\CimCmdlets.psd1')
Import-Module ($PSHOME + '\Modules\Storage\Storage.psd1')
$r = [Console]::In.ReadToEnd() | ConvertFrom-Json
function Canonical-Guid($text) { ([Guid]::Parse([string]$text)).ToString('D').ToLowerInvariant() }
function Is-Recovery { Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\MiniNT' }
function Is-Qemu {
    $bios = Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS'
    ([string]$bios.SystemManufacturer -match '^(QEMU|Bochs)$') -and ([string]$bios.SystemProductName -match '(QEMU|Standard PC|Bochs)')
}
function Require-Recovery {
    if (-not (Is-Recovery) -or -not (Is-Qemu)) { throw 'Writes are restricted to the approved disposable QEMU recovery VM. Physical hardware validation is pending.' }
    if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Recovery storage operations require administrator access.' }
}
function Target-Disk {
    $id = Canonical-Guid $r.disk_guid
    $disks = @(Storage\Get-Disk | Where-Object { $_.PartitionStyle -eq 'GPT' -and (Canonical-Guid $_.Guid) -eq $id })
    if ($disks.Count -ne 1) { throw 'Disk identity is missing or ambiguous.' }
    $d = $disks[0]
    $inspection=$r.mode-eq 'inspect'
    $policyOperation=$r.mode-in @('online','offline','refresh','clear_recovery_policy_readonly')
    if (($d.IsOffline -and -not $inspection -and -not $policyOperation) -or ($d.IsReadOnly -and -not $inspection -and $r.mode-ne 'clear_recovery_policy_readonly') -or $d.IsClustered -or ($d.HealthStatus-ne 'Healthy' -and -not $inspection -and -not($policyOperation-and $d.IsOffline-and $d.HealthStatus-eq 'Unknown')) -or $d.BusType -in @('Spaces','RAID') -or $d.LogicalSectorSize -notin @(512,4096)) { throw ('Unsupported disk state: offline='+$d.IsOffline+'; read-only='+$d.IsReadOnly+'; clustered='+$d.IsClustered+'; health='+$d.HealthStatus+'; bus='+$d.BusType+'; logical sector='+$d.LogicalSectorSize) }
    return $d
}
function Target-Partition($disk) {
    $id = Canonical-Guid $r.partition_guid
    $parts = @(Storage\Get-Partition -DiskNumber $disk.Number | Where-Object { (Canonical-Guid $_.Guid) -eq $id })
    if ($parts.Count -ne 1) { throw 'Partition identity is missing or ambiguous.' }
    $p=$parts[0]
    if ((Canonical-Guid $p.GptType) -notin @('ebd0a0a2-b9e5-4433-87c0-68b6b72699c7','de94bba4-06d1-4d40-a16a-bfd50179d6ac') -or $p.IsReadOnly -or $p.IsOffline -or $p.IsSystem) { throw 'Protected partition cannot be changed.' }
    return $p
}
function Encryption($volume) {
    try {
        $encrypted=@(CimCmdlets\Get-CimInstance -Namespace 'root/CIMV2/Security/MicrosoftVolumeEncryption' -ClassName Win32_EncryptableVolume -OperationTimeoutSec 10)
        foreach ($item in $encrypted) { if ($item.DeviceID -eq $volume.Path) { $state=CimCmdlets\Invoke-CimMethod -InputObject $item -MethodName GetConversionStatus; if ($state.ReturnValue -ne 0) {return 'unknown'}; if ($state.ConversionStatus -ne 0) {return 'encrypted'} } }
        return 'unencrypted'
    } catch { return 'unknown' }
}
function Hibernated($volume) {
    if (-not $volume.Path) { return $true }
    $path=([string]$volume.Path).TrimEnd('\') + '\hiberfil.sys'
    if (-not [IO.File]::Exists($path)) {return $false}
    try { $file=[IO.File]::Open($path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite); try { $bytes=New-Object byte[] 4; if($file.Read($bytes,0,4)-ne 4){return $true}; return [Text.Encoding]::ASCII.GetString($bytes) -match '^(hibr|wake)' } finally {$file.Dispose()} } catch {return $true}
}
function Healthy-Volume($partition) {
    $v=$partition | Storage\Get-Volume
    if ($v.FileSystem -ne 'NTFS' -or $v.HealthStatus -ne 'Healthy' -or (Encryption $v) -ne 'unencrypted' -or (Hibernated $v)) {throw 'NTFS volume is unhealthy, encrypted, hibernated or its state cannot be verified.'}
    return $v
}
function Snapshot($disk) {
    $volumes=@()
    foreach($p in @(Storage\Get-Partition -DiskNumber $disk.Number)) {
        $v=$null; if(-not $disk.IsOffline) {try {$v=$p | Storage\Get-Volume} catch {}}
        $bounds=$null
        if ($r.mode -eq 'inspect' -and $r.assess_partition -and (Canonical-Guid $p.Guid) -eq (Canonical-Guid $r.assess_partition) -and $v -and $v.FileSystem -eq 'NTFS') { $bounds=$p | Storage\Get-PartitionSupportedSize }
        # MSFT_Partition exposes the GPT flags as individual booleans. Preserve
        # the actual raw attributes in the native GPT read before relocation.
        [uint64]$attributes=0
        if($p.IsReadOnly){$attributes=$attributes -bor [uint64]0x1000000000000000}
        if($p.IsHidden){$attributes=$attributes -bor [uint64]0x4000000000000000}
        if($p.NoDefaultDriveLetter){$attributes=$attributes -bor [uint64]::Parse('8000000000000000',[Globalization.NumberStyles]::HexNumber)}
        $volumes+=@{partition=@{guid=(Canonical-Guid $p.Guid);type_guid=(Canonical-Guid $p.GptType);offset=[uint64]$p.Offset;size=[uint64]$p.Size;attributes=$attributes};path=$(if($v){[string]$v.Path}else{$null});drive_letter=$(if($p.DriveLetter){[string]$p.DriveLetter}else{$null});filesystem=$(if($v){[string]$v.FileSystem}else{$null});health=$(if($v){[string]$v.HealthStatus}else{'Unknown'});encryption=$(if($v){Encryption $v}else{'unknown'});hibernated=$(if($v){Hibernated $v}else{$true});volume_size=$(if($v){[uint64]$v.Size}else{$null});min_size=$(if($bounds){[uint64]$bounds.SizeMin}else{$null});max_size=$(if($bounds){[uint64]$bounds.SizeMax}else{$null})}
    }
    return @{disk=@{guid=(Canonical-Guid $disk.Guid);size=[uint64]$disk.Size;logical_sector=[uint32]$disk.LogicalSectorSize;serial=$(if($disk.SerialNumber){([string]$disk.SerialNumber).Trim()}else{$null})};number=[uint32]$disk.Number;volumes=$volumes;recovery=(Is-Recovery);qemu=(Is-Qemu);offline=[bool]$disk.IsOffline;read_only=[bool]$disk.IsReadOnly;health=[string]$disk.HealthStatus}
}
$disk=Target-Disk
switch ([string]$r.mode) {
    'finalize_created' {
        if((Is-Recovery)-or -not(Is-Qemu)-or -not([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'New-volume letter finalization requires the approved running Windows VM'}
        $p=Target-Partition $disk;$v=Healthy-Volume $p
        if([uint64]$p.Offset-ne [uint64]$r.offset-or [uint64]$p.Size-ne [uint64]$r.size-or $v.FileSystemLabel-cne [string]$r.label){throw 'Created volume identity, geometry or label changed before Windows finalization'}
        if($r.drive_letter){
            if([string]$r.drive_letter-cnotmatch '^[D-Z]$'){throw 'Invalid approved Windows drive letter'}
            $occupied=@(Storage\Get-Partition -DriveLetter ([char]$r.drive_letter) -ErrorAction SilentlyContinue)
            if($occupied.Count-gt 0-and (Canonical-Guid $occupied[0].Guid)-ne (Canonical-Guid $p.Guid)){throw 'Requested Windows drive letter is in use; the created partition remains intact'}
            if([string]$p.DriveLetter-cne [string]$r.drive_letter){$p|Storage\Set-Partition -NewDriveLetter ([char]$r.drive_letter)|Out-Null}
            $p=Target-Partition $disk;if([string]$p.DriveLetter-cne [string]$r.drive_letter){throw 'Windows did not confirm the requested new-volume drive letter'}
        }
        @{verified=$true;message='New volume label and Windows drive letter verified.'}|ConvertTo-Json -Compress;exit 0
    }
    'clear_recovery_policy_readonly' {
        Require-Recovery
        $policy=Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\partmgr\Parameters'
        if(-not $disk.IsOffline-or [uint32]$policy.SanPolicy-ne 4-or (Canonical-Guid $disk.Guid)-ne (Canonical-Guid $r.expected_disk.guid)-or [uint64]$disk.Size-ne [uint64]$r.expected_disk.size-or [uint32]$disk.LogicalSectorSize-ne [uint32]$r.expected_disk.logical_sector-or ([string]$disk.SerialNumber).Trim()-cne [string]$r.expected_disk.serial){throw 'The approved offline disk does not match the recovery-policy read-only transition'}
        if($disk.IsReadOnly){Storage\Set-Disk -InputObject $disk -IsReadOnly $false}
        $fresh=Target-Disk;if($fresh.IsReadOnly){throw 'Recovery policy read-only flag could not be cleared'}
        @{verified=$true;message='Approved offline disk recovery-policy flag cleared.'}|ConvertTo-Json -Compress;exit 0
    }
    'offline' {Require-Recovery;if(-not $disk.IsOffline){Storage\Set-Disk -InputObject $disk -IsOffline $true};$fresh=Target-Disk;if(-not $fresh.IsOffline){throw 'Exclusive offline disk readback failed'};@{verified=$true;message='Target disk is offline.'}|ConvertTo-Json -Compress;exit 0}
    'online' {
        Require-Recovery;if($disk.IsOffline){Storage\Set-Disk -InputObject $disk -IsOffline $false};$fresh=Target-Disk;if($fresh.IsOffline){throw 'Disk online readback failed'}
        # NoAutoMount protects partly moved filesystems across reboot. Only
        # after verified GPT/copy checkpoints may the approved NTFS partitions
        # receive explicit temporary access paths. EFI/MSR remain unmounted.
        $approved=@($r.mount_partition_guids|ForEach-Object{Canonical-Guid $_})
        if($approved.Count-gt 128){throw 'Too many approved mount identities'}
        foreach($p in @(Storage\Get-Partition -DiskNumber $fresh.Number)){
            if((Canonical-Guid $p.Guid)-notin $approved){continue}
            if((Canonical-Guid $p.GptType)-notin @('ebd0a0a2-b9e5-4433-87c0-68b6b72699c7','de94bba4-06d1-4d40-a16a-bfd50179d6ac')){throw 'Protected partition cannot be mounted by this recovery operation'}
            if(-not $p.DriveLetter){$used=@(Storage\Get-Partition|Where-Object{$_.DriveLetter}|ForEach-Object{[string]$_.DriveLetter});$letter=@('W','V','U','T','R','Q','P','O','N','M','L','K','J','I','H','G','F','E','D')|Where-Object{$_-notin $used}|Select-Object -First 1;if(-not $letter){throw 'No safe temporary NTFS mount letter is available'};$p|Storage\Add-PartitionAccessPath -AccessPath ($letter+':\')|Out-Null}
        }
        @{verified=$true;message='Approved disk and NTFS access paths are online.'}|ConvertTo-Json -Compress;exit 0
    }
    'inspect' { Snapshot $disk | ConvertTo-Json -Depth 12 -Compress; exit 0 }
    'resize' {
        Require-Recovery; $p=Target-Partition $disk; $v=Healthy-Volume $p
        if ([uint64]$p.Offset -ne [uint64]$r.offset -or [uint64]$p.Size -notin @([uint64]$r.before_size,[uint64]$r.size)) { throw 'Resize geometry changed.' }
        $bounds=$p | Storage\Get-PartitionSupportedSize
        if ([uint64]$r.size -lt [uint64]$bounds.SizeMin -or [uint64]$r.size -gt [uint64]$bounds.SizeMax) {throw 'Requested size is outside the current NTFS allocation limits.'}
        # A prior interrupted grow can enlarge GPT before growing NTFS. Retry
        # the provider when filesystem readback is still short; equal partition
        # geometry alone must never be mistaken for completed resizing.
        $filesystemShort=[uint64]$v.Size-lt [uint64]$r.size-and ([uint64]$r.size-[uint64]$v.Size)-gt 1MB
        if ([uint64]$p.Size -ne [uint64]$r.size-or $filesystemShort) {Storage\Resize-Partition -InputObject $p -Size ([uint64]$r.size) -Confirm:$false | Out-Null}
        $p=Target-Partition $disk; $v=Healthy-Volume $p
        if ([uint64]$p.Size -ne [uint64]$r.size -or [uint64]$v.Size -gt [uint64]$p.Size -or ([uint64]$p.Size-[uint64]$v.Size) -gt 1MB) {throw 'Partition/filesystem readback does not match the approved resize. Recovery must stop.'}
        @{verified=$true;message='NTFS and partition size readback matched.'} | ConvertTo-Json -Compress;exit 0
    }
    'format_created' {
        Require-Recovery; $p=Target-Partition $disk
        if ([uint64]$p.Offset -ne [uint64]$r.offset -or [uint64]$p.Size -ne [uint64]$r.size) {throw 'New partition geometry changed.'}
        $v=$null;try{$v=$p | Storage\Get-Volume}catch{}
        if ($v -and $v.FileSystem -eq 'NTFS') {if($v.FileSystemLabel -cne [string]$r.label){throw 'An existing filesystem cannot be reformatted as a retry.'}}
        elseif(-not $v -or $v.FileSystem -in @('RAW','')) {Storage\Format-Volume -Partition $p -FileSystem NTFS -NewFileSystemLabel ([string]$r.label) -Confirm:$false | Out-Null}
        else {throw 'Existing data cannot be formatted by a creation operation.'}
        # WinPE access letters belong to its own MountedDevices database.
        # Apply the approved user-facing letter after verified Windows startup.
        $p=Target-Partition $disk;$v=$p | Storage\Get-Volume
        if($v.FileSystem -ne 'NTFS' -or $v.FileSystemLabel -cne [string]$r.label){throw 'New filesystem verification failed'}
        @{verified=$true;message='New NTFS filesystem verified.'} | ConvertTo-Json -Compress;exit 0
    }
    'refresh' {Require-Recovery;Storage\Update-Disk -InputObject $disk | Out-Null;@{verified=$true;message='Storage layout refreshed.'}|ConvertTo-Json -Compress;exit 0}
    'verify_boot' {
        Require-Recovery
        $windows=@(Storage\Get-Partition | Where-Object {$_.Guid -and (Canonical-Guid $_.Guid) -eq (Canonical-Guid $r.windows_partition_guid)})
        if($windows.Count-ne 1){throw 'Windows partition is missing'};$v=Healthy-Volume $windows[0];$root=([string]$v.Path).TrimEnd('\')+'\'
        foreach($relative in @('Windows\System32\winload.efi','Windows\System32\Config\SYSTEM')) {if(-not [IO.File]::Exists($root+$relative)){throw 'Windows boot files are missing'}}
        $efi=@(Storage\Get-Partition -DiskNumber $windows[0].DiskNumber | Where-Object {(Canonical-Guid $_.GptType)-eq 'c12a7328-f81f-11d2-ba4b-00a0c93ec93b'})
        if($efi.Count-ne 1){throw 'EFI system partition is missing or ambiguous'}
        @{verified=$true;message='Windows boot files and EFI partition present.'}|ConvertTo-Json -Compress;exit 0
    }
    'restore_boot' {throw 'Boot restoration is handled by the native boot manager after complete batch verification.'}
    default {throw 'Unsupported fixed storage request.'}
}
