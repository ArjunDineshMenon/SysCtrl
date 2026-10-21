//! Raw access is restricted to a signed job running in a disposable QEMU WinPE.
//! No production physical-write capability is compiled into this provider.
/// Fixed serial forms observed for the explicitly labelled disposable fixture.
/// StorNVMe appends namespace 1 to QEMU's space-padded controller serial.
#[cfg(feature = "recovery-lab")]
pub fn storage_lab_serial_matches(serial: &str, logical_sector: u32) -> bool {
    match logical_sector {
        512 => serial == "SYSCTRL_LAB_DATA",
        4096 => matches!(
            serial,
            "SYSCTRL_LAB_DATA" | "SYSCTRL_LAB_DATA    _00000001."
        ),
        _ => false,
    }
}
#[cfg(windows)]
mod native {
    use crate::{
        copy::ImageIdentity,
        gpt,
        job::{Range, VerifiedJob},
        provider::BlockDevice,
        windows_storage, EngineError,
    };
    use std::{
        alloc::{alloc_zeroed, dealloc, Layout},
        fs::{File, OpenOptions},
        io::{Read, Seek, SeekFrom, Write},
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        ptr::NonNull,
    };
    fn bad(s: impl Into<String>) -> EngineError {
        EngineError::RecoveryRequired(s.into())
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn DeviceIoControl(
            handle: *mut std::ffi::c_void,
            code: u32,
            input: *const std::ffi::c_void,
            input_len: u32,
            output: *mut std::ffi::c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut std::ffi::c_void,
        ) -> i32;
    }
    fn control(
        file: &File,
        code: u32,
        input: &[u8],
        output: &mut [u8],
    ) -> Result<usize, EngineError> {
        let mut returned = 0;
        let ok = unsafe {
            DeviceIoControl(
                file.as_raw_handle(),
                code,
                if input.is_empty() {
                    std::ptr::null()
                } else {
                    input.as_ptr().cast()
                },
                input.len() as u32,
                if output.is_empty() {
                    std::ptr::null_mut()
                } else {
                    output.as_mut_ptr().cast()
                },
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(returned as usize)
    }
    struct Aligned {
        pointer: NonNull<u8>,
        layout: Layout,
    }
    impl Aligned {
        fn new(size: usize) -> Result<Self, EngineError> {
            let layout = Layout::from_size_align(size.max(1), 65536)
                .map_err(|_| bad("Invalid aligned I/O size"))?;
            let pointer = NonNull::new(unsafe { alloc_zeroed(layout) })
                .ok_or_else(|| bad("Aligned I/O allocation failed"))?;
            Ok(Self { pointer, layout })
        }
        fn bytes(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.pointer.as_ptr(), self.layout.size()) }
        }
        fn bytes_mut(&mut self) -> &mut [u8] {
            unsafe { std::slice::from_raw_parts_mut(self.pointer.as_ptr(), self.layout.size()) }
        }
    }
    impl Drop for Aligned {
        fn drop(&mut self) {
            unsafe { dealloc(self.pointer.as_ptr(), self.layout) }
        }
    }
    pub struct ReadOnlyDisk {
        file: File,
        identity: ImageIdentity,
        sector: u32,
    }
    impl ReadOnlyDisk {
        pub fn open(number: u32) -> Result<Self, EngineError> {
            Self::open_inner(number, false)
        }
        fn open_inner(number: u32, write: bool) -> Result<Self, EngineError> {
            if number > 4095 {
                return Err(bad("Invalid resolved disk number"));
            }
            let file = OpenOptions::new()
                .read(true)
                .write(write)
                .share_mode(3)
                .custom_flags(0x20000000 | 0x80000000)
                .open(format!("\\\\.\\PhysicalDrive{number}"))?;
            let mut geometry = vec![0; 4096];
            let n = control(&file, 0x000700a0, &[], &mut geometry)?;
            if n < 32 {
                return Err(bad("Disk geometry response is incomplete"));
            }
            let sector = u32::from_le_bytes(geometry[20..24].try_into().unwrap());
            let length = u64::from_le_bytes(geometry[24..32].try_into().unwrap());
            if !matches!(sector, 512 | 4096) || length < 64 * 1_048_576 {
                return Err(bad("Unsupported raw sector geometry"));
            }
            let identity = ImageIdentity {
                canonical_path: String::new(),
                volume: 0,
                file: 0,
                length,
            };
            let mut disk = Self {
                file,
                identity,
                sector,
            };
            // A valid reciprocal GPT is needed for a fresh open. Metadata resume
            // uses the separately checked device GUID below, not guessed geometry.
            let mut layout = vec![0; 1024 * 1024];
            let n = control(&disk.file, 0x00070050, &[], &mut layout)?;
            if n < 48 || u32::from_le_bytes(layout[..4].try_into().unwrap()) != 1 {
                return Err(bad("Only basic GPT disks are supported"));
            }
            disk.identity.canonical_path = format!("gpt:{}", gpt::guid(&layout[8..24]));
            Ok(disk)
        }
        pub fn sector_size(&self) -> u32 {
            self.sector
        }
    }
    pub fn require_qemu_recovery_context() -> Result<(), EngineError> {
        #[link(name = "advapi32")]
        extern "system" {
            fn RegOpenKeyExW(
                key: *mut std::ffi::c_void,
                subkey: *const u16,
                options: u32,
                access: u32,
                result: *mut *mut std::ffi::c_void,
            ) -> i32;
            fn RegCloseKey(key: *mut std::ffi::c_void) -> i32;
            fn RegGetValueW(
                key: *mut std::ffi::c_void,
                subkey: *const u16,
                value: *const u16,
                flags: u32,
                kind: *mut u32,
                data: *mut std::ffi::c_void,
                size: *mut u32,
            ) -> i32;
        }
        let key = (0x80000002u32 as i32 as isize) as *mut std::ffi::c_void;
        let subkey: Vec<u16> = "SYSTEM\\CurrentControlSet\\Control\\MiniNT\0"
            .encode_utf16()
            .collect();
        let mut opened = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(key, subkey.as_ptr(), 0, 0x20019, &mut opened) } != 0 {
            return Err(bad("The worker is not running in Windows PE"));
        }
        unsafe { RegCloseKey(opened) };
        let subkey: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\BIOS\0"
            .encode_utf16()
            .collect();
        let value: Vec<u16> = "SystemManufacturer\0".encode_utf16().collect();
        let mut buffer = vec![0u16; 1024];
        let mut bytes = (buffer.len() * 2) as u32;
        if unsafe {
            RegGetValueW(
                key,
                subkey.as_ptr(),
                value.as_ptr(),
                2,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        } != 0
        {
            return Err(bad("QEMU platform identity unavailable"));
        }
        let text = String::from_utf16_lossy(
            &buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len())],
        );
        if !matches!(text.as_str(), "QEMU" | "Bochs") {
            return Err(bad("The worker requires a disposable QEMU VM"));
        }
        Ok(())
    }
    /// Startup must establish these policies before any affected filesystem
    /// can mount. Merely finding MiniNT or an offline disk is insufficient.
    pub fn require_recovery_storage_policy() -> Result<(), EngineError> {
        require_qemu_recovery_context()?;
        #[link(name = "advapi32")]
        extern "system" {
            fn RegGetValueW(
                key: *mut std::ffi::c_void,
                subkey: *const u16,
                value: *const u16,
                flags: u32,
                kind: *mut u32,
                data: *mut std::ffi::c_void,
                size: *mut u32,
            ) -> i32;
        }
        let key = (0x80000002u32 as i32 as isize) as *mut std::ffi::c_void;
        for (path, name, expected) in [
            (
                "SYSTEM\\CurrentControlSet\\Services\\partmgr\\Parameters",
                "SanPolicy",
                4u32,
            ),
            (
                "SYSTEM\\CurrentControlSet\\Services\\mountmgr",
                "NoAutoMount",
                1u32,
            ),
        ] {
            let path = format!("{path}\0").encode_utf16().collect::<Vec<_>>();
            let value_name = format!("{name}\0").encode_utf16().collect::<Vec<_>>();
            let mut value = 0u32;
            let mut size = 4;
            let result = unsafe {
                RegGetValueW(
                    key,
                    path.as_ptr(),
                    value_name.as_ptr(),
                    0x10,
                    std::ptr::null_mut(),
                    (&mut value as *mut u32).cast(),
                    &mut size,
                )
            };
            if result != 0 || size != 4 || value != expected {
                return Err(bad("The prepared recovery image has not established OfflineAll and disabled automatic mounting. No job may execute."));
            }
        }
        Ok(())
    }
    pub fn require_blank_lab_disk() -> Result<(), EngineError> {
        require_blank_virtual_disk(4 * 1024 * 1024 * 1024, "SYSCTRL_LAB_SCRATCH")
    }
    pub fn require_blank_windows_lab_disk() -> Result<(), EngineError> {
        require_blank_virtual_disk(64 * 1024 * 1024 * 1024, "SYSCTRL_LAB_WINDOWS")
    }
    #[cfg(feature = "recovery-lab")]
    pub fn require_blank_storage_lab_disk(number: u32) -> Result<(), EngineError> {
        if number > 63 {
            return Err(bad("Invalid disposable data-disk number"));
        }
        require_blank_virtual_disk_on(number, 8 * 1024 * 1024 * 1024, "SYSCTRL_LAB_DATA")
    }
    fn require_blank_virtual_disk(
        expected_size: u64,
        expected_serial: &str,
    ) -> Result<(), EngineError> {
        require_blank_virtual_disk_on(0, expected_size, expected_serial)
    }
    fn require_blank_virtual_disk_on(
        number: u32,
        expected_size: u64,
        expected_serial: &str,
    ) -> Result<(), EngineError> {
        require_qemu_recovery_context()?;
        let file = OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(format!("\\\\.\\PhysicalDrive{number}"))?;
        let mut geometry = vec![0u8; 4096];
        let n = control(&file, 0x000700a0, &[], &mut geometry)?;
        if n < 32 || u64::from_le_bytes(geometry[24..32].try_into().unwrap()) != expected_size {
            return Err(bad(
                "Lab disk must be the newly created virtual image with the approved size",
            ));
        }
        let mut descriptor = vec![0u8; 4096];
        let n = control(&file, 0x002d1400, &[0u8; 12], &mut descriptor)?;
        if n < 36 {
            return Err(bad("Virtual disk descriptor is absent"));
        }
        let serial = u32::from_le_bytes(descriptor[24..28].try_into().unwrap()) as usize;
        if serial >= n {
            return Err(bad("Virtual disk serial is absent"));
        }
        let serial_bytes = &descriptor[serial..n];
        let serial = String::from_utf8_lossy(
            &serial_bytes[..serial_bytes
                .iter()
                .position(|b| *b == 0)
                .unwrap_or(serial_bytes.len())],
        );
        let logical_sector = u32::from_le_bytes(geometry[20..24].try_into().unwrap());
        let serial_matches = serial.trim() == expected_serial;
        #[cfg(feature = "recovery-lab")]
        let serial_matches = serial_matches
            || (expected_serial == "SYSCTRL_LAB_DATA"
                && expected_size == 8 * 1024 * 1024 * 1024
                && super::storage_lab_serial_matches(serial.trim(), logical_sector));
        if !serial_matches {
            return Err(bad(
                "Bootstrap must use the explicitly labelled disposable scratch image",
            ));
        }
        // A 512-byte read is invalid on a 4096-byte logical-sector device.
        // The entire first MiB is aligned for either supported sector size.
        if !matches!(logical_sector, 512 | 4096) {
            return Err(bad("Unsupported virtual-disk logical sector size"));
        }
        let mut first = vec![0u8; 1024 * 1024];
        let mut read = file;
        read.read_exact(&mut first)?;
        // WinPE may assign the four-byte MBR disk signature before startnet.
        // It does not authorize an existing MBR, partition entry or boot code.
        if first
            .iter()
            .enumerate()
            .any(|(i, b)| !(440..444).contains(&i) && *b != 0)
        {
            return Err(bad(
                "Bootstrap disk already contains metadata; refusing to format it",
            ));
        }
        read.seek(SeekFrom::Start(expected_size - 1024 * 1024))?;
        let mut tail = vec![0u8; 1024 * 1024];
        read.read_exact(&mut tail)?;
        if tail.iter().any(|b| *b != 0) {
            return Err(bad("Bootstrap disk contains GPT or filesystem metadata"));
        }
        Ok(())
    }
    pub fn volume_nt_device_path(path: &str) -> Result<String, EngineError> {
        if !path.starts_with("\\\\?\\Volume{") || !path.ends_with("}\\") {
            return Err(bad(
                "Expected a volume GUID path for boot binding verification",
            ));
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn QueryDosDeviceW(name: *const u16, target: *mut u16, size: u32) -> u32;
        }
        let name = format!("{}\0", &path[4..path.len() - 1])
            .encode_utf16()
            .collect::<Vec<_>>();
        let mut buffer = vec![0u16; 32768];
        let count =
            unsafe { QueryDosDeviceW(name.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
        if count == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let end = buffer
            .iter()
            .position(|c| *c == 0)
            .ok_or_else(|| bad("Volume device binding is incomplete"))?;
        let device =
            String::from_utf16(&buffer[..end]).map_err(|_| bad("Invalid volume device binding"))?;
        if !device.starts_with("\\Device\\HarddiskVolume") {
            return Err(bad("Unsupported boot volume device type"));
        }
        Ok(device)
    }
    /// Read NTFS's actual dirty-volume flag; HealthStatus alone is insufficient.
    pub fn volume_is_clean(path: &str) -> Result<bool, EngineError> {
        if !path.starts_with("\\\\?\\Volume{") || !path.ends_with("}\\") {
            return Err(bad("Expected a Storage-provider volume GUID path"));
        }
        let file = OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(path.trim_end_matches('\\'))?;
        let mut flags = [0u8; 4];
        if control(&file, 0x00090078, &[], &mut flags)? != 4 {
            return Err(bad("NTFS dirty-state response is incomplete"));
        }
        Ok(u32::from_le_bytes(flags) & 1 == 0)
    }
    impl BlockDevice for ReadOnlyDisk {
        fn identity(&self) -> &ImageIdentity {
            &self.identity
        }
        fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>, EngineError> {
            if offset
                .checked_add(length as u64)
                .is_none_or(|end| end > self.len())
                || length > 16 * 1024 * 1024
            {
                return Err(bad("Raw read outside disk bounds"));
            }
            let sector = u64::from(self.sector);
            let first = offset / sector * sector;
            let end = (offset + length as u64).div_ceil(sector) * sector;
            let mut aligned = Aligned::new((end - first) as usize)?;
            self.file.seek(SeekFrom::Start(first))?;
            self.file.read_exact(aligned.bytes_mut())?;
            Ok(
                aligned.bytes()[(offset - first) as usize..(offset - first) as usize + length]
                    .to_vec(),
            )
        }
        fn write_at(&mut self, _offset: u64, _bytes: &[u8]) -> Result<(), EngineError> {
            Err(bad("Read-only device provider cannot write"))
        }
        fn sync(&self) -> Result<(), EngineError> {
            Ok(())
        }
    }
    struct VolumeLock {
        file: File,
    }
    impl Drop for VolumeLock {
        fn drop(&mut self) {
            let _ = control(&self.file, 0x0009001c, &[], &mut []);
        }
    }
    pub struct WindowsDisk {
        disk: ReadOnlyDisk,
        locks: Vec<VolumeLock>,
        ranges: Vec<Range>,
    }
    impl WindowsDisk {
        pub fn open(approval: &VerifiedJob) -> Result<Self, EngineError> {
            let expected = &approval.job().disk;
            let snapshot = windows_storage::inspect(&expected.guid, None)?;
            if !snapshot.recovery
                || !snapshot.qemu
                || !snapshot.offline
                || snapshot.read_only
                || snapshot.disk != *expected
                || approval.job().storage.disk_guid == expected.guid
            {
                return Err(bad(
                    "Approved QEMU recovery context or disk identity does not match",
                ));
            }
            let mut locks = Vec::new();
            for volume in &snapshot.volumes {
                // OfflineAll recovery policy and an offline target prevent an
                // interrupted NTFS relocation from being mounted. Sidecars must
                // currently live on a separate untouched internal/USB disk.
                if snapshot.offline {
                    continue;
                }
                let range = Range {
                    offset: volume.partition.offset,
                    length: volume.partition.size,
                };
                if !approval
                    .ranges()
                    .iter()
                    .any(|r| r.overlaps(&range).unwrap_or(true))
                {
                    continue;
                }
                if volume.filesystem.as_deref() != Some("NTFS")
                    || volume.health != "Healthy"
                    || volume.encryption != "unencrypted"
                    || volume.hibernated
                {
                    return Err(bad(
                        "An affected volume is unhealthy, encrypted, hibernated or unknown",
                    ));
                }
                let path = volume
                    .path
                    .as_deref()
                    .ok_or_else(|| bad("Affected volume path is missing"))?;
                if !path.starts_with("\\\\?\\Volume{") || !path.ends_with("}\\") {
                    return Err(bad("Unexpected volume path"));
                }
                let file = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .share_mode(3)
                    .open(path.trim_end_matches('\\'))?;
                let mut extents = vec![0; 1024];
                let n = control(&file, 0x00560000, &[], &mut extents)?;
                if n < 32
                    || u32::from_le_bytes(extents[..4].try_into().unwrap()) != 1
                    || u32::from_le_bytes(extents[8..12].try_into().unwrap()) != snapshot.number
                    || u64::from_le_bytes(extents[16..24].try_into().unwrap()) != range.offset
                    || u64::from_le_bytes(extents[24..32].try_into().unwrap()) != range.length
                {
                    return Err(bad("Volume extents do not match approved disk geometry"));
                }
                let mut dirty = [0u8; 4];
                control(&file, 0x00090078, &[], &mut dirty)?;
                if u32::from_le_bytes(dirty) & 1 != 0 {
                    return Err(bad("Affected NTFS volume is dirty"));
                }
                control(&file, 0x00090018, &[], &mut [])?;
                let lock = VolumeLock { file };
                lock.file.sync_all()?;
                control(&lock.file, 0x00090020, &[], &mut [])?;
                locks.push(lock);
            }
            let disk = ReadOnlyDisk::open_inner(snapshot.number, true)?;
            if disk.identity.canonical_path != format!("gpt:{}", expected.guid)
                || disk.len() != expected.size
                || disk.sector != expected.logical_sector
            {
                return Err(bad("Disk identity changed before raw access"));
            }
            Ok(Self {
                disk,
                locks,
                ranges: approval.ranges().to_vec(),
            })
        }
        pub fn locked_volume_count(&self) -> usize {
            self.locks.len()
        }
        /// Synchronize the kernel's partition cache after an approved raw GPT
        /// commit, while the recovery target is still offline.
        pub fn refresh_partition_cache(&self) -> Result<(), EngineError> {
            self.disk.file.sync_all()?;
            // IOCTL_DISK_UPDATE_PROPERTIES: invalidate and re-enumerate after
            // raw partition-table changes; Update-Disk alone only refreshes
            // the Storage provider's cached disk object.
            const IOCTL_DISK_UPDATE_PROPERTIES: u32 = 0x00070140;
            control(&self.disk.file, IOCTL_DISK_UPDATE_PROPERTIES, &[], &mut [])?;
            Ok(())
        }
    }
    impl BlockDevice for WindowsDisk {
        fn identity(&self) -> &ImageIdentity {
            self.disk.identity()
        }
        fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>, EngineError> {
            self.disk.read_at(offset, length)
        }
        fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<(), EngineError> {
            if !offset.is_multiple_of(u64::from(self.disk.sector))
                || !bytes.len().is_multiple_of(self.disk.sector as usize)
                || !self
                    .ranges
                    .iter()
                    .any(|r| r.contains(offset, bytes.len() as u64))
            {
                return Err(bad(
                    "Raw write is unaligned or outside the signed permission ranges",
                ));
            }
            let mut aligned = Aligned::new(bytes.len())?;
            aligned.bytes_mut().copy_from_slice(bytes);
            self.disk.file.seek(SeekFrom::Start(offset))?;
            self.disk.file.write_all(aligned.bytes())?;
            Ok(())
        }
        fn sync(&self) -> Result<(), EngineError> {
            self.disk.file.sync_all()?;
            Ok(())
        }
        fn integrity_ranges(&self) -> Vec<(u64, u64)> {
            self.ranges.iter().map(|r| (r.offset, r.length)).collect()
        }
    }
}
#[cfg(all(windows, feature = "recovery-lab"))]
pub use native::require_blank_storage_lab_disk;
#[cfg(windows)]
pub use native::{
    require_blank_lab_disk, require_blank_windows_lab_disk, require_qemu_recovery_context,
    require_recovery_storage_policy, volume_is_clean, volume_nt_device_path, ReadOnlyDisk,
    WindowsDisk,
};
