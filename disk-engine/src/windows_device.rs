//! Raw access is restricted to a signed job running in a disposable QEMU WinPE.
//! No production physical-write capability is compiled into this provider.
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
                input.as_ptr().cast(),
                input.len() as u32,
                output.as_mut_ptr().cast(),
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
            if !snapshot.recovery || !snapshot.qemu || snapshot.disk != *expected {
                return Err(bad(
                    "Approved QEMU recovery context or disk identity does not match",
                ));
            }
            let mut locks = Vec::new();
            for volume in &snapshot.volumes {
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
#[cfg(windows)]
pub use native::{ReadOnlyDisk, WindowsDisk};
