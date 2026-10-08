$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
$ProgressPreference = 'SilentlyContinue'
$PSModuleAutoLoadingPreference = 'None'
# The fixed loader sets UTF-8 before reading the script line. Do not reset
# Console.In here: its reader may already have buffered part of the JSON.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Import-Module ($PSHOME + '\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')
Import-Module (Join-Path $PSHOME 'Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')
Import-Module (Join-Path $PSHOME 'Modules\CimCmdlets\CimCmdlets.psd1')
Import-Module (Join-Path $PSHOME 'Modules\Storage\Storage.psd1')

function Get-Snapshot($resizeDiskId, $resizePartitionId) {
    $script:NativeDisks = @{}; $script:NativePartitions = @{}
    $elevated = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $encrypted = @(); $encryptionKnown = $false
    [Console]::Error.WriteLine('Checking volume encryption status.')
    try { $encrypted = @(CimCmdlets\Get-CimInstance -Namespace 'root/CIMV2/Security/MicrosoftVolumeEncryption' -ClassName Win32_EncryptableVolume -OperationTimeoutSec 10); $encryptionKnown = $true } catch {}
    [Console]::Error.WriteLine('Reading physical disk layouts.')
    $result = @()
    foreach ($d in @(Storage\Get-Disk)) {
        $diskId = '{0}|{1}|{2}|{3}' -f ([string]$d.UniqueId).Trim(), [string]$d.Guid, [string]$d.Signature, [string]$d.Size
        $script:NativeDisks[$diskId] = $d
        $parts = @(); $nativeParts = @(); $partsKnown = $true
        try { $nativeParts = @(Storage\Get-Partition -DiskNumber $d.Number) } catch { $partsKnown = $false }
        foreach ($p in $nativeParts) {
            $v = $null; try { $v = $p | Storage\Get-Volume } catch {}
            $enc = 'unknown'
            if ($encryptionKnown) {
                $enc = 'unencrypted'
                foreach ($item in $encrypted) {
                    if ($v -and $item.DeviceID -eq $v.Path) {
                        try { $state = CimCmdlets\Invoke-CimMethod -InputObject $item -MethodName GetConversionStatus; if ($state.ReturnValue -ne 0) { $enc = 'unknown' } elseif ($state.ConversionStatus -ne 0) { $enc = 'encrypted' } } catch { $enc = 'unknown' }
                    }
                }
            }
            $partitionId = '{0}|{1}|{2}' -f [string]$p.Guid, [string]$p.Offset, [string]$p.PartitionNumber
            $bounds = $null
            if ($resizeDiskId -ceq $diskId -and $resizePartitionId -ceq $partitionId -and $v -and $v.FileSystem -eq 'NTFS') {
                [Console]::Error.WriteLine('Calculating the selected NTFS partition resize limits.')
                try { $bounds = $p | Storage\Get-PartitionSupportedSize } catch {}
            }
            $script:NativePartitions[($diskId + '|' + $partitionId)] = $p
            $gpt = ([string]$p.GptType).Trim('{}').ToLowerInvariant()
            $data = ($d.PartitionStyle -eq 'GPT' -and $gpt -eq 'ebd0a0a2-b9e5-4433-87c0-68b6b72699c7') -or ($d.PartitionStyle -eq 'MBR' -and [int]$p.MbrType -eq 7)
            $parts += [ordered]@{
                id=$partitionId; number=[uint32]$p.PartitionNumber; offset_bytes=[uint64]$p.Offset; size_bytes=[uint64]$p.Size
                drive_letter=$(if ($p.DriveLetter -and [int][char]$p.DriveLetter -ne 0) { [string]$p.DriveLetter } else { $null })
                label=$(if ($v) { [string]$v.FileSystemLabel } else { $null }); filesystem=$(if ($v) { [string]$v.FileSystem } else { $null })
                free_bytes=$(if ($v) { [uint64]$v.SizeRemaining } else { $null }); volume_id=$(if ($v) { [string]$v.Path } else { $null })
                gpt_type=$(if ($gpt) { $gpt } else { $null }); mbr_type=[uint16]$p.MbrType
                is_boot=[bool]$p.IsBoot; is_system=[bool]$p.IsSystem; is_hidden=[bool]$p.IsHidden; is_read_only=[bool]$p.IsReadOnly; is_offline=[bool]$p.IsOffline; is_active=[bool]$p.IsActive
                health_status=$(if ($v) { [string]$v.HealthStatus } else { 'Unknown' }); encryption_status=$enc; is_data=[bool]$data
                min_size_bytes=$(if ($bounds) { [uint64]$bounds.SizeMin } else { $null }); max_size_bytes=$(if ($bounds) { [uint64]$bounds.SizeMax } else { $null }); readonly_reason=$null
            }
        }
        $reason = $null
        if (-not $partsKnown) { $reason = 'The complete partition layout could not be read.' }
        if (-not $d.UniqueId -and -not $d.Guid -and -not $d.Signature) { $reason = 'A stable disk identity is unavailable.' }
        $result += [ordered]@{
            id=$diskId; number=[uint32]$d.Number; name=[string]$d.FriendlyName; serial=$(if ($d.SerialNumber) { ([string]$d.SerialNumber).Trim() } else { $null })
            partition_style=[string]$d.PartitionStyle; bus_type=[string]$d.BusType; size_bytes=[uint64]$d.Size; largest_free_extent=[uint64]$d.LargestFreeExtent
            is_boot=[bool]$d.IsBoot; is_system=[bool]$d.IsSystem; is_read_only=[bool]$d.IsReadOnly; is_offline=[bool]$d.IsOffline; is_clustered=[bool]$d.IsClustered
            status=[string]$d.HealthStatus; readonly_reason=$reason; partitions=@($parts); unallocated_ranges=@()
        }
    }
    return [ordered]@{ supported=$true; elevated=$elevated; disks=@($result); notice='Only supported basic disks are shown. Dynamic disks are not managed.' }
}

function Assert-Guard($actual, $expected) {
    foreach ($key in @('id','number','size_bytes','partition_style','bus_type','is_boot','is_system','is_read_only','is_offline','is_clustered')) {
        if ([string]$actual[$key] -cne [string]$expected.$key) { throw 'The disk changed. Refresh and create a new operation preview.' }
    }
    if ($actual.partitions.Count -ne $expected.partitions.Count) { throw 'The partition layout changed. Refresh before applying.' }
    foreach ($p in $actual.partitions) {
        $matches = @($expected.partitions | Where-Object { $_.id -ceq $p.id })
        if ($matches.Count -ne 1) { throw 'The partition identity changed.' }
        foreach ($key in @('id','number','offset_bytes','size_bytes','drive_letter','filesystem','volume_id','gpt_type','mbr_type','is_boot','is_system','is_hidden','is_read_only','is_offline','is_active')) {
            if ([string]$p[$key] -cne [string]$matches[0].$key) { throw 'The partition changed. Refresh before applying.' }
        }
    }
}

function Assert-NotInUse([string]$volumePath) {
    if (-not $volumePath) { throw 'Cannot verify exclusive volume access.' }
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SysCtrlVolumeLock {
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateFileW(string p,uint a,uint s,IntPtr sec,uint c,uint f,IntPtr t);
 [DllImport("kernel32.dll", SetLastError=true)] static extern bool DeviceIoControl(IntPtr h,uint c,IntPtr i,uint n,IntPtr o,uint z,out uint r,IntPtr v);
 [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
 public static bool CanLock(string path) {
  IntPtr h=CreateFileW(path.TrimEnd((char)92),0xC0000000,3,IntPtr.Zero,3,0,IntPtr.Zero);
  if(h==new IntPtr(-1)) return false;
  try { uint n; return DeviceIoControl(h,0x90018,IntPtr.Zero,0,IntPtr.Zero,0,out n,IntPtr.Zero); } finally { CloseHandle(h); }
 }
}
'@
    if (-not [SysCtrlVolumeLock]::CanLock($volumePath)) { throw 'The volume is in use or cannot be locked. Close apps and files on it before trying again.' }
}

$createdPartition = $false
$operationWarnings = @()
try {
    $inputData = [Console]::In.ReadToEnd() | ConvertFrom-Json
    if ($inputData.mode -eq 'inventory') { Get-Snapshot $inputData.resize_disk_id $inputData.resize_partition_id | ConvertTo-Json -Compress -Depth 12; exit 0 }
    if ($inputData.mode -ne 'apply') { throw 'Unsupported disk command.' }
    $r = $inputData.request
    $resizeDisk = $null; $resizePartition = $null
    if ($r.operation -eq 'resize') { $resizeDisk = $r.disk_id; $resizePartition = $r.partition_id }
    $snapshot = Get-Snapshot $resizeDisk $resizePartition
    if (-not $snapshot.elevated) { throw 'Administrator access is required.' }
    $found = @($snapshot.disks | Where-Object { $_.id -ceq $r.disk_id })
    if ($found.Count -ne 1) { throw 'The disk identity is missing or ambiguous.' }
    $d = $found[0]; Assert-Guard $d $inputData.guard
    if ($d.is_read_only -or $d.is_offline -or $d.is_clustered -or $d.bus_type -eq 'Spaces' -or $d.partition_style -notin @('GPT','MBR') -or $d.readonly_reason -or $d.status -ne 'Healthy') { throw 'This disk is not eligible for changes.' }
    if (@($d.partitions | Where-Object { $_.mbr_type -in @(5,15,133,66) -or $_.gpt_type -in @('af9b60a0-1431-4f62-bc68-3311714a69ad','5808c8aa-7e8f-42e0-85d2-e1e90434cfb3') }).Count -gt 0) { throw 'Dynamic disks and extended/logical layouts are not supported.' }
    $p = $null
    if ($r.operation -ne 'create') {
        $parts = @($d.partitions | Where-Object { $_.id -ceq $r.partition_id })
        if ($parts.Count -ne 1) { throw 'The partition identity is missing or ambiguous.' }
        $p = $parts[0]
        if (-not $p.is_data -or $p.is_hidden -or $p.is_read_only -or $p.is_offline -or $p.encryption_status -ne 'unencrypted' -or $p.health_status -ne 'Healthy') { throw 'Only healthy unencrypted basic data partitions can be changed.' }
        if ($r.operation -notin @('resize','optimize','check_filesystem','rename') -and ($p.is_boot -or $p.is_system -or $p.is_active)) { throw 'Windows and boot partitions are protected from this operation.' }
        if ($r.operation -eq 'resize' -and $p.is_system -and -not $p.is_boot) { throw 'System-reserved partitions cannot be resized.' }
        if ($r.operation -in @('optimize','check_filesystem')) {
            if ($null -ne $r.size_bytes -or $null -ne $r.offset_bytes -or $null -ne $r.drive_letter -or $null -ne $r.filesystem -or $null -ne $r.label) { throw 'Maintenance accepts no layout or formatting options.' }
            if (($p.is_system -or $p.is_active) -and -not $p.is_boot) { throw 'Boot-reserved partitions are protected.' }
            if ($p.filesystem -ne 'NTFS' -or -not $p.volume_id) { throw 'Maintenance requires an eligible NTFS volume.' }
        }
    }
    if ($r.operation -eq 'rename') {
        if ($null -ne $r.size_bytes -or $null -ne $r.offset_bytes -or $null -ne $r.drive_letter -or $null -ne $r.filesystem -or $null -eq $r.label) { throw 'Rename accepts only the new label.' }
        if (($p.is_system -or $p.is_active) -and -not $p.is_boot) { throw 'Boot-reserved partitions are protected.' }
        if ($p.filesystem -notin @('NTFS','exFAT') -or -not $p.volume_id) { throw 'Rename requires a supported volume.' }
        $limit = 32; if ($p.filesystem -eq 'exFAT') { $limit = 15 }
        if ([string]$r.label -match '[\\/:*?"<>|\x00-\x1F\x7F-\x9F]' -or ([string]$r.label).Length -gt $limit) { throw 'Invalid filesystem label.' }
    }
    if ($r.drive_letter -and $r.drive_letter -cnotmatch '^[D-Z]$') { throw 'Choose a drive letter from D to Z.' }
    if ($r.drive_letter -and @([IO.Directory]::GetLogicalDrives() | Where-Object { $_.Substring(0,1) -eq $r.drive_letter }).Count -gt 0) { throw 'The drive letter is already in use.' }
    $nativePartition = $null
    if ($p) { $nativePartition = $script:NativePartitions[($d.id + '|' + $p.id)] }
    $completionMessage = 'The Windows storage operation completed. Refresh storage to inspect the result.'
    if ($r.operation -in @('optimize','check_filesystem','rename')) {
        $volumes = @($nativePartition | Storage\Get-Volume)
        if ($volumes.Count -ne 1 -or [string]$volumes[0].Path -cne $p.volume_id -or $volumes[0].FileSystem -ne $p.filesystem) { throw 'The volume identity changed. Refresh and review again.' }
        $nativeVolume = $volumes[0]
    }
    switch ($r.operation) {
        'rename' {
            Storage\Set-Volume -InputObject $nativeVolume -NewFileSystemLabel ([string]$r.label) -WarningAction SilentlyContinue -WarningVariable operationWarnings | Out-Null
            $readback = @($nativePartition | Storage\Get-Volume)
            if ($readback.Count -ne 1 -or [string]$readback[0].Path -cne $p.volume_id -or [string]$readback[0].FileSystemLabel -cne [string]$r.label) { throw 'Windows did not confirm the new volume label. Refresh and inspect the result before retrying.' }
            $completionMessage = 'The volume label was changed without formatting and confirmed by Windows.'
        }
        'optimize' {
            # With no strategy flags, Windows chooses maintenance for the media.
            # Do not force defragmentation on SSDs or request normal/high priority.
            Storage\Optimize-Volume -InputObject $nativeVolume -Confirm:$false -WarningAction SilentlyContinue -WarningVariable operationWarnings | Out-Null
            $completionMessage = 'Windows finished the optimization request. Depending on the drive, it may have performed maintenance or determined no action was needed.'
        }
        'check_filesystem' {
            # Scan only: never schedule repair, take the volume offline, or reboot.
            $scanResult = @(Storage\Repair-Volume -InputObject $nativeVolume -Scan -Confirm:$false -WarningAction SilentlyContinue -WarningVariable operationWarnings)
            $scanText = [string]($scanResult -join ', ')
            if ($scanText.Length -gt 512) { $scanText = $scanText.Substring(0,512) }
            if ([string]::IsNullOrWhiteSpace($scanText)) { $scanText = 'Windows returned no diagnostic summary; a clean filesystem has not been confirmed.' }
            $completionMessage = 'NTFS scan completed. Windows result: ' + $scanText + ' No repair or reboot was requested.'
        }
        'resize' {
            if ($p.filesystem -ne 'NTFS' -or $null -eq $p.min_size_bytes -or $null -eq $p.max_size_bytes -or [uint64]$r.size_bytes -lt $p.min_size_bytes -or [uint64]$r.size_bytes -gt $p.max_size_bytes -or [uint64]$r.size_bytes -lt 33554432 -or [uint64]$r.size_bytes % 1048576 -ne 0) { throw 'The requested NTFS size is outside the current supported bounds.' }
            Storage\Resize-Partition -InputObject $nativePartition -Size ([uint64]$r.size_bytes) -Confirm:$false | Out-Null
        }
        'create' {
            if (($d.is_boot -or $d.is_system) -and $d.partition_style -ne 'GPT') { throw 'Creation on Windows disks requires GPT.' }
            if ([uint64]$r.size_bytes -lt 33554432 -or [uint64]$r.size_bytes % 1048576 -ne 0 -or [uint64]$r.offset_bytes % 1048576 -ne 0 -or [uint64]$r.offset_bytes -lt 1048576 -or [decimal]$r.offset_bytes + [decimal]$r.size_bytes -gt [decimal]$d.size_bytes - 1048576) { throw 'The requested extent is invalid.' }
            foreach ($existing in $d.partitions) { if ([decimal]$r.offset_bytes -lt [decimal]$existing.offset_bytes + [decimal]$existing.size_bytes -and [decimal]$r.offset_bytes + [decimal]$r.size_bytes -gt [decimal]$existing.offset_bytes) { throw 'The requested extent overlaps an existing partition.' } }
            if ($d.partition_style -eq 'MBR' -and ($d.partitions.Count -ge 4 -or [decimal]$r.offset_bytes + [decimal]$r.size_bytes -gt 2199023255552)) { throw 'The MBR layout cannot accept this partition.' }
            if ($r.filesystem -notin @('NTFS','exFAT')) { throw 'Choose NTFS or exFAT for the new partition.' }
            $arguments = @{ InputObject=$script:NativeDisks[$d.id]; Size=[uint64]$r.size_bytes; Offset=[uint64]$r.offset_bytes; Alignment=1048576 }
            if ($r.drive_letter) { $arguments.DriveLetter=[char]$r.drive_letter }
            $newPartition = Storage\New-Partition @arguments
            $createdPartition = $true
            Storage\Format-Volume -Partition $newPartition -FileSystem $r.filesystem -NewFileSystemLabel ([string]$r.label) -Confirm:$false | Out-Null
        }
        'drive_letter' { Assert-NotInUse $p.volume_id; Storage\Set-Partition -InputObject $nativePartition -NewDriveLetter ([char]$r.drive_letter) -Confirm:$false | Out-Null }
        'format' {
            if ($r.filesystem -notin @('NTFS','exFAT')) { throw 'Unsupported filesystem.' }
            Assert-NotInUse $p.volume_id
            Storage\Format-Volume -Partition $nativePartition -FileSystem $r.filesystem -NewFileSystemLabel ([string]$r.label) -Confirm:$false | Out-Null
        }
        'delete' { Assert-NotInUse $p.volume_id; Storage\Remove-Partition -InputObject $nativePartition -Confirm:$false | Out-Null }
        default { throw 'Unsupported operation.' }
    }
    # Storage CIM cmdlets reject WarningAction Stop. Capture warnings instead of
    # mixing them into stdout JSON or claiming that a warning means success.
    $warningText = @($operationWarnings | Select-Object -First 8 | ForEach-Object { $text = [string]$_; $text.Substring(0, [Math]::Min(512, $text.Length)) })
    @{ok=$true; message=$completionMessage; warnings=$warningText} | ConvertTo-Json -Compress
} catch {
    $message = $_.Exception.Message
    if ($createdPartition) { $message = 'A new partition was created, but formatting did not complete. Do not repeat creation; refresh the layout and inspect the new partition. ' + $message }
    @{ok=$false; message=$message} | ConvertTo-Json -Compress
    exit 1
}
