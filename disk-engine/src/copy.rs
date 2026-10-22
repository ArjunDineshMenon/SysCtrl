//! A restartable, direction-aware byte mover for an exclusively opened regular
//! image file. Every active chunk has durable source and old-destination bytes.
//! This is a correctness-first image prototype, not a physical disk engine.

use crate::provider::BlockDevice;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

const SLOT_SIZE: usize = 32 * 1024;
const MAGIC: &[u8; 8] = b"SCTLMOV1";
const MAX_CHUNK: u32 = 8 * 1024 * 1024;
const RESERVED: &[u8; 8] = b"SCRATCH2";

#[derive(Debug)]
pub enum EngineError {
    Io(std::io::Error),
    Invalid(String),
    RecoveryRequired(String),
    Interrupted(String),
}
impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Invalid(s) | Self::RecoveryRequired(s) | Self::Interrupted(s) => f.write_str(s),
        }
    }
}
impl std::error::Error for EngineError {}
impl From<std::io::Error> for EngineError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
type Result<T> = std::result::Result<T, EngineError>;
fn invalid(s: impl Into<String>) -> EngineError {
    EngineError::Invalid(s.into())
}
fn recovery(s: impl Into<String>) -> EngineError {
    EngineError::RecoveryRequired(s.into())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MoveSpec {
    pub source_offset: u64,
    pub target_offset: u64,
    pub length: u64,
    pub chunk_size: u32,
}
impl MoveSpec {
    pub fn validate(&self, image_length: u64) -> Result<()> {
        if self.length == 0 || self.source_offset == self.target_offset {
            return Err(invalid(
                "A move must have nonzero length and different source and target offsets",
            ));
        }
        if self.chunk_size == 0 || self.chunk_size > MAX_CHUNK {
            return Err(invalid("Chunk size must be between 1 byte and 8 MiB"));
        }
        for start in [self.source_offset, self.target_offset] {
            if start
                .checked_add(self.length)
                .filter(|end| *end <= image_length)
                .is_none()
            {
                return Err(invalid("Move range exceeds the image or overflows"));
            }
        }
        Ok(())
    }
    pub(crate) fn chunk(&self, completed: u64) -> Result<(u64, u64, usize)> {
        if completed >= self.length {
            return Err(invalid("Invalid move checkpoint"));
        }
        let amount = (self.length - completed).min(u64::from(self.chunk_size));
        let relative = if self.target_offset > self.source_offset {
            self.length - completed - amount
        } else {
            completed
        };
        Ok((
            self.source_offset + relative,
            self.target_offset + relative,
            amount as usize,
        ))
    }
}

#[derive(Debug, Clone)]
pub struct CopyPaths {
    pub image: PathBuf,
    pub journal: PathBuf,
    pub scratch: PathBuf,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ImageIdentity {
    pub canonical_path: String,
    pub volume: u64,
    pub file: u64,
    pub length: u64,
}

/// Exclusive regular-file handle. No raw disks, named streams, hard links,
/// symbolic links, Windows reparse points, or network paths are accepted.
pub struct SafeImage {
    file: File,
    identity: ImageIdentity,
}
impl SafeImage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = checked_path(path.as_ref(), false)?;
        let file = open_exclusive(&path, false)?;
        let identity = identity(&file, &path)?;
        Ok(Self { file, identity })
    }
    pub fn identity(&self) -> &ImageIdentity {
        &self.identity
    }
    pub fn len(&self) -> u64 {
        self.identity.length
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>> {
        check_range(offset, length as u64, self.len())?;
        let mut bytes = vec![0; length];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    pub fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<()> {
        check_range(offset, bytes.len() as u64, self.len())?;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(bytes)?;
        Ok(())
    }
    pub fn sync(&self) -> Result<()> {
        self.file.sync_all()?;
        Ok(())
    }
    pub fn sha256(&mut self) -> Result<String> {
        self.digest_with_override(None)
    }
    fn digest_with_override(&mut self, replacement: Option<(u64, &[u8])>) -> Result<String> {
        if self.file.metadata()?.len() != self.len() {
            return Err(recovery("Image length changed"));
        }
        let mut hash = Sha256::new();
        let mut offset = 0;
        let mut buffer = vec![0; 1024 * 1024];
        self.file.seek(SeekFrom::Start(0))?;
        while offset < self.len() {
            let count = buffer.len().min((self.len() - offset) as usize);
            self.file.read_exact(&mut buffer[..count])?;
            if let Some((start, data)) = replacement {
                let end = start + data.len() as u64;
                let left = start.max(offset);
                let right = end.min(offset + count as u64);
                if left < right {
                    buffer[(left - offset) as usize..(right - offset) as usize]
                        .copy_from_slice(&data[(left - start) as usize..(right - start) as usize]);
                }
            }
            hash.update(&buffer[..count]);
            offset += count as u64;
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}

fn check_range(offset: u64, count: u64, length: u64) -> Result<()> {
    if offset
        .checked_add(count)
        .filter(|end| *end <= length)
        .is_none()
    {
        return Err(invalid("Read or write exceeds image bounds"));
    }
    Ok(())
}
pub fn checked_path(path: &Path, may_create: bool) -> Result<PathBuf> {
    let rendered = path.to_string_lossy();
    if rendered.starts_with("\\\\") || rendered.starts_with("//") || rendered.contains('\0') {
        return Err(invalid("Only local regular-file paths are supported"));
    }
    #[cfg(windows)]
    if rendered
        .chars()
        .enumerate()
        .any(|(i, c)| c == ':' && i != 1)
    {
        return Err(invalid(
            "Device paths and alternate data streams are unsupported",
        ));
    }
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = PathBuf::new();
    for component in absolute.components() {
        if component == Component::ParentDir {
            return Err(invalid("Parent traversal is unsupported"));
        }
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(invalid("Symbolic links are unsupported"));
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if metadata.file_attributes() & 0x400 != 0 {
                        return Err(invalid("Reparse points are unsupported"));
                    }
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::NotFound
                    && may_create
                    && current == absolute => {}
            Err(e) => return Err(e.into()),
        }
    }
    if absolute.exists() {
        Ok(fs::canonicalize(absolute)?)
    } else {
        let parent = absolute
            .parent()
            .ok_or_else(|| invalid("A parent directory is required"))?;
        Ok(fs::canonicalize(parent)?.join(
            absolute
                .file_name()
                .ok_or_else(|| invalid("A file name is required"))?,
        ))
    }
}
pub(crate) fn open_exclusive(path: &Path, create: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    if create {
        options.create_new(true);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0).custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    file.try_lock()
        .map_err(|e| invalid(format!("Cannot exclusively lock image or sidecar: {e}")))?;
    identity(&file, path)?;
    Ok(file)
}
fn identity(file: &File, path: &Path) -> Result<ImageIdentity> {
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(invalid("Only regular disk-image files are accepted"));
    }
    #[cfg(unix)]
    let (volume, id, links) = {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev(), metadata.ino(), metadata.nlink())
    };
    #[cfg(windows)]
    let (volume, id, links) = {
        use std::os::windows::io::AsRawHandle;
        #[repr(C)]
        #[derive(Default)]
        struct Info {
            attributes: u32,
            creation: [u32; 2],
            access: [u32; 2],
            write: [u32; 2],
            volume: u32,
            size_high: u32,
            size_low: u32,
            links: u32,
            index_high: u32,
            index_low: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetFileInformationByHandle(handle: *mut std::ffi::c_void, info: *mut Info) -> i32;
        }
        let mut info = Info::default();
        // SAFETY: `file` owns a valid live handle and `info` has the documented ABI.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if info.attributes & 0x400 != 0 {
            return Err(invalid("Reparse points are unsupported"));
        }
        (
            u64::from(info.volume),
            (u64::from(info.index_high) << 32) | u64::from(info.index_low),
            u64::from(info.links),
        )
    };
    #[cfg(not(any(unix, windows)))]
    compile_error!("No verified regular-file identity implementation for this platform");
    if links != 1 {
        return Err(invalid("Hard-linked images and sidecars are unsupported"));
    }
    Ok(ImageIdentity {
        canonical_path: path.to_string_lossy().into_owned(),
        volume,
        file: id,
        length: metadata.len(),
    })
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Staged {
    source: u64,
    target: u64,
    length: usize,
    scratch_sha256: String,
    source_sha256: String,
    scratch_offset: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    sequence: u64,
    image: ImageIdentity,
    spec: MoveSpec,
    scratch_path: String,
    completed_bytes: u64,
    manifest_sha256: String,
    original_image_sha256: String,
    staged: Option<Staged>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    image: ImageIdentity,
    spec: MoveSpec,
    original_image_sha256: String,
    source: Vec<String>,
    target: Vec<String>,
    outside: Vec<(u64, u64, String)>,
}
fn region_hash(image: &mut impl BlockDevice, start: u64, length: u64) -> Result<String> {
    let mut hash = Sha256::new();
    let mut done = 0;
    while done < length {
        let count = (length - done).min(1024 * 1024) as usize;
        hash.update(image.read_at(start + done, count)?);
        done += count as u64;
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn build_manifest(image: &mut impl BlockDevice, spec: &MoveSpec) -> Result<Manifest> {
    if spec.length.div_ceil(u64::from(spec.chunk_size)) > 1_000_000 {
        return Err(invalid("Too many chunks; increase the approved chunk size"));
    }
    let mut manifest = Manifest {
        version: 2,
        image: image.identity().clone(),
        spec: spec.clone(),
        original_image_sha256: image.sha256()?,
        source: vec![],
        target: vec![],
        outside: vec![],
    };
    let mut done = 0;
    while done < spec.length {
        let (source, target, count) = spec.chunk(done)?;
        manifest.source.push(sha(&image.read_at(source, count)?));
        manifest.target.push(sha(&image.read_at(target, count)?));
        done += count as u64;
    }
    for (start, length) in image.integrity_ranges() {
        let end = start
            .checked_add(length)
            .filter(|end| *end <= image.len())
            .ok_or_else(|| invalid("Invalid integrity range"))?;
        let left_end = end.min(spec.target_offset);
        let right_start = start.max(spec.target_offset + spec.length);
        for (first, last) in [(start, left_end), (right_start, end)] {
            if first < last {
                manifest.outside.push((
                    first,
                    last - first,
                    region_hash(image, first, last - first)?,
                ));
            }
        }
    }
    Ok(manifest)
}
fn verify_checkpoint(
    image: &mut impl BlockDevice,
    spec: &MoveSpec,
    manifest: &Manifest,
    record: &Record,
) -> Result<()> {
    for (start, length, expected) in &manifest.outside {
        if region_hash(image, *start, *length)? != *expected {
            return Err(recovery("Image changed outside the approved destination"));
        }
    }
    let mut done = 0;
    let mut index = 0;
    while done < spec.length {
        let (source, target, length) = spec.chunk(done)?;
        let active = record.staged.is_some() && done == record.completed_bytes;
        if !active {
            let expected = if done < record.completed_bytes {
                &manifest.source[index]
            } else {
                &manifest.target[index]
            };
            if sha(&image.read_at(target, length)?) != *expected {
                return Err(recovery("Destination differs from the approved checkpoint"));
            }
        }
        if done >= record.completed_bytes
            && !active
            && sha(&image.read_at(source, length)?) != manifest.source[index]
        {
            return Err(recovery(
                "Uncopied source differs from the approved manifest",
            ));
        }
        done += length as u64;
        index += 1;
    }
    Ok(())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checkpoint {
    InitialJournalSynced,
    ScratchSynced,
    StageJournalSynced,
    DestinationWritten,
    DestinationSynced,
    DestinationVerified,
    CommitJournalSynced,
    VerifiedProgress(u64),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyReport {
    pub completed_bytes: u64,
    pub resumed: bool,
    pub verified: bool,
    pub original_image_sha256: String,
    pub final_image_sha256: String,
}

fn write_record(journal: &mut File, record: &Record) -> Result<()> {
    let payload = serde_json::to_vec(record).map_err(|e| invalid(e.to_string()))?;
    if payload.len() > SLOT_SIZE - 44 {
        return Err(invalid("Journal record exceeds slot capacity"));
    }
    let mut slot = vec![0; SLOT_SIZE];
    slot[..8].copy_from_slice(MAGIC);
    slot[8..12].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    slot[12..44].copy_from_slice(&Sha256::digest(&payload));
    slot[44..44 + payload.len()].copy_from_slice(&payload);
    journal.seek(SeekFrom::Start((record.sequence % 2) * SLOT_SIZE as u64))?;
    journal.write_all(&slot)?;
    journal.sync_all()?;
    Ok(())
}
fn read_record(journal: &mut File) -> Result<Record> {
    if journal.metadata()?.len() != (SLOT_SIZE * 2) as u64 {
        return Err(recovery("Journal has an invalid size"));
    }
    let mut records = Vec::new();
    journal.seek(SeekFrom::Start(0))?;
    for slot_index in 0..2 {
        let mut slot = vec![0; SLOT_SIZE];
        journal.read_exact(&mut slot)?;
        if &slot[..8] != MAGIC {
            continue;
        }
        let length = u32::from_le_bytes(slot[8..12].try_into().unwrap()) as usize;
        if length > SLOT_SIZE - 44 {
            continue;
        }
        let payload = &slot[44..44 + length];
        if Sha256::digest(payload)[..] != slot[12..44] {
            continue;
        }
        if let Ok(record) = serde_json::from_slice::<Record>(payload) {
            if record.version == 2 && record.sequence % 2 == slot_index {
                records.push(record);
            }
        }
    }
    records.sort_by_key(|r| r.sequence);
    if records.len() == 2 && records[0].sequence.checked_add(1) != Some(records[1].sequence) {
        return Err(recovery("Journal generations are inconsistent"));
    }
    records
        .pop()
        .ok_or_else(|| recovery("Both journal slots are invalid; no writes performed"))
}

/// Starts or resumes the same move. Sidecars are retained as recovery evidence;
/// callers must choose new, unique sidecar paths for a different operation.
pub fn run_move(paths: &CopyPaths, spec: &MoveSpec) -> Result<CopyReport> {
    run_move_with_checkpoint(paths, spec, |_| Ok(()))
}
pub fn run_move_with_checkpoint(
    paths: &CopyPaths,
    spec: &MoveSpec,
    checkpoint: impl FnMut(Checkpoint) -> Result<()>,
) -> Result<CopyReport> {
    run_bound_move(paths, spec, None, checkpoint)
}
pub fn run_bound_move(
    paths: &CopyPaths,
    spec: &MoveSpec,
    expected_original: Option<&str>,
    checkpoint: impl FnMut(Checkpoint) -> Result<()>,
) -> Result<CopyReport> {
    let image_path = checked_path(&paths.image, false)?;
    let journal_path = checked_path(&paths.journal, true)?;
    let scratch_path = checked_path(&paths.scratch, true)?;
    let manifest_path = checked_path(&paths.journal.with_extension("manifest"), true)?;
    if image_path == journal_path
        || image_path == scratch_path
        || journal_path == scratch_path
        || [
            image_path.clone(),
            journal_path.clone(),
            scratch_path.clone(),
        ]
        .contains(&manifest_path)
    {
        return Err(invalid(
            "Image, journal and scratch must be different regular files",
        ));
    }
    // Path checks above reject user-supplied device syntax; open the already
    // canonicalized image directly (Windows canonical paths use a safe \\?\ prefix).
    let file = open_exclusive(&image_path, false)?;
    let image_identity = identity(&file, &image_path)?;
    let mut image = SafeImage {
        file,
        identity: image_identity,
    };
    run_provider_move(
        &mut image,
        &journal_path,
        &scratch_path,
        &manifest_path,
        spec,
        expected_original,
        checkpoint,
    )
}
/// Provider entrypoint. The caller must hold exclusive access to all affected
/// volumes and verify signed write permissions before passing a physical provider.
pub fn run_provider_move(
    image: &mut impl BlockDevice,
    journal_path: &Path,
    scratch_path: &Path,
    manifest_path: &Path,
    spec: &MoveSpec,
    expected_original: Option<&str>,
    mut checkpoint: impl FnMut(Checkpoint) -> Result<()>,
) -> Result<CopyReport> {
    spec.validate(image.len())?;
    let resumed = journal_path.exists();
    let reserved = !resumed && scratch_path.exists();
    let mut journal = open_exclusive(journal_path, !resumed)?;
    let mut scratch = open_exclusive(scratch_path, !resumed && !reserved)?;
    if reserved {
        let mut header = [0u8; 40];
        scratch.read_exact(&mut header)?;
        if scratch.metadata()?.len() != u64::from(spec.chunk_size) * 4
            || &header[..8] != RESERVED
            || header[8..]
                != Sha256::digest(serde_json::to_vec(spec).map_err(|e| invalid(e.to_string()))?)[..]
        {
            return Err(invalid(
                "Existing scratch has no matching preallocation proof",
            ));
        }
        scratch.seek(SeekFrom::Start(0))?;
    }
    let manifest_bytes = if resumed {
        let mut file = open_exclusive(manifest_path, false)?;
        if file.metadata()?.len() > 256 * 1024 * 1024 {
            return Err(recovery("Manifest is too large"));
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        bytes
    } else {
        let manifest = build_manifest(image, spec)?;
        if expected_original.is_some_and(|expected| expected != manifest.original_image_sha256) {
            return Err(recovery("Image baseline differs from GPT approval"));
        }
        let bytes = serde_json::to_vec(&manifest).map_err(|e| invalid(e.to_string()))?;
        let mut file = open_exclusive(manifest_path, true)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        sync_parent(manifest_path)?;
        scratch.set_len(u64::from(spec.chunk_size) * 4)?;
        scratch.sync_all()?;
        bytes
    };
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| recovery(format!("Manifest is damaged: {e}")))?;
    let manifest_sha256 = sha(&manifest_bytes);
    if manifest.version != 2
        || manifest.spec != *spec
        || manifest.image != *image.identity()
        || manifest.source.len() != spec.length.div_ceil(u64::from(spec.chunk_size)) as usize
        || manifest.target.len() != manifest.source.len()
    {
        return Err(recovery("Manifest does not match the approved move"));
    }
    let mut record = if resumed {
        read_record(&mut journal)?
    } else {
        journal.set_len((SLOT_SIZE * 2) as u64)?;
        let digest = manifest.original_image_sha256.clone();
        let initial = Record {
            version: 2,
            sequence: 0,
            image: image.identity().clone(),
            spec: spec.clone(),
            scratch_path: scratch_path.to_string_lossy().into_owned(),
            completed_bytes: 0,
            original_image_sha256: digest.clone(),
            manifest_sha256: manifest_sha256.clone(),
            staged: None,
        };
        write_record(&mut journal, &initial)?;
        sync_parent(journal_path)?;
        sync_parent(scratch_path)?;
        checkpoint(Checkpoint::InitialJournalSynced)?;
        initial
    };
    if record.image != *image.identity()
        || record.spec != *spec
        || record.scratch_path != scratch_path.to_string_lossy()
        || record.manifest_sha256 != manifest_sha256
    {
        return Err(recovery(
            "Image identity, move request or scratch location differs from the approved journal",
        ));
    }
    if expected_original.is_some_and(|expected| expected != record.original_image_sha256) {
        return Err(recovery(
            "Image baseline differs from the GPT relocation approval",
        ));
    }
    if record.completed_bytes > spec.length
        || (record.completed_bytes != spec.length
            && record.completed_bytes % u64::from(spec.chunk_size) != 0)
    {
        return Err(recovery("Journal progress is invalid"));
    }
    verify_checkpoint(image, spec, &manifest, &record)?;
    loop {
        if let Some(staged) = record.staged.clone() {
            let (source, target, length) = spec.chunk(record.completed_bytes)?;
            if staged.source != source || staged.target != target || staged.length != length {
                return Err(recovery("Staged chunk does not match the move plan"));
            }
            if scratch.metadata()?.len() != u64::from(spec.chunk_size) * 4
                || staged.scratch_offset
                    != (record.completed_bytes / u64::from(spec.chunk_size) % 2)
                        * u64::from(spec.chunk_size)
                        * 2
            {
                return Err(recovery("Scratch length changed; recovery required"));
            }
            scratch.seek(SeekFrom::Start(staged.scratch_offset))?;
            let mut stored = vec![0; length * 2];
            scratch.read_exact(&mut stored)?;
            if sha(&stored) != staged.scratch_sha256
                || sha(&stored[..length]) != staged.source_sha256
            {
                return Err(recovery(
                    "Scratch checksum mismatch; no further writes performed",
                ));
            }
            let index = (record.completed_bytes / u64::from(spec.chunk_size)) as usize;
            if staged.source_sha256 != manifest.source[index] {
                return Err(recovery("Scratch source is not approved by the manifest"));
            }
            image.write_at(target, &stored[..length])?;
            checkpoint(Checkpoint::DestinationWritten)?;
            image.sync()?;
            checkpoint(Checkpoint::DestinationSynced)?;
            if sha(&image.read_at(target, length)?) != staged.source_sha256 {
                return Err(recovery(
                    "Destination checksum mismatch; staged source retained for recovery",
                ));
            }
            checkpoint(Checkpoint::DestinationVerified)?;
            record.completed_bytes += length as u64;
            record.staged = None;
            record.sequence = record
                .sequence
                .checked_add(1)
                .ok_or_else(|| recovery("Journal generation exhausted"))?;
            write_record(&mut journal, &record)?;
            checkpoint(Checkpoint::CommitJournalSynced)?;
            checkpoint(Checkpoint::VerifiedProgress(record.completed_bytes))?;
        } else {
            if record.completed_bytes == spec.length {
                break;
            }
            let (source, target, length) = spec.chunk(record.completed_bytes)?;
            let mut stored = image.read_at(source, length)?;
            let source_sha256 = sha(&stored);
            if source_sha256
                != manifest.source[(record.completed_bytes / u64::from(spec.chunk_size)) as usize]
            {
                return Err(recovery("Source chunk changed since approval"));
            }
            stored.extend_from_slice(&image.read_at(target, length)?);
            let scratch_offset = (record.completed_bytes / u64::from(spec.chunk_size) % 2)
                * u64::from(spec.chunk_size)
                * 2;
            scratch.seek(SeekFrom::Start(scratch_offset))?;
            scratch.write_all(&stored)?;
            scratch.sync_all()?;
            checkpoint(Checkpoint::ScratchSynced)?;
            record.staged = Some(Staged {
                source,
                target,
                length,
                scratch_sha256: sha(&stored),
                source_sha256,
                scratch_offset,
            });
            record.sequence = record
                .sequence
                .checked_add(1)
                .ok_or_else(|| recovery("Journal generation exhausted"))?;
            write_record(&mut journal, &record)?;
            checkpoint(Checkpoint::StageJournalSynced)?;
        }
    }
    verify_checkpoint(image, spec, &manifest, &record)?;
    Ok(CopyReport {
        completed_bytes: record.completed_bytes,
        resumed,
        verified: true,
        original_image_sha256: record.original_image_sha256,
        final_image_sha256: image.sha256()?,
    })
}
/// Reserve real regular-file scratch space before reboot, bound to one approved
/// move. No target bytes are read or written by this preparation function.
pub fn reserve_scratch(path: &Path, spec: &MoveSpec) -> Result<()> {
    if spec.chunk_size < 512 || spec.chunk_size > MAX_CHUNK {
        return Err(invalid("Invalid recovery scratch chunk size"));
    }
    let path = checked_path(path, true)?;
    let mut file = open_exclusive(&path, true)?;
    let zeros = vec![0u8; spec.chunk_size as usize];
    for _ in 0..4 {
        file.write_all(&zeros)?;
    }
    file.seek(SeekFrom::Start(0))?;
    file.write_all(RESERVED)?;
    file.write_all(&Sha256::digest(
        serde_json::to_vec(spec).map_err(|e| invalid(e.to_string()))?,
    ))?;
    file.sync_all()?;
    sync_parent(&path)?;
    Ok(())
}
pub(crate) fn sync_parent(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(
        path.parent()
            .ok_or_else(|| invalid("Missing sidecar parent"))?,
    )?
    .sync_all()?;
    #[cfg(windows)]
    let _ = path; // File data is flushed; directory crash durability is not claimed on Windows.
    Ok(())
}
