//! Regular-file GPT relocation transactions. The immutable plan and completion
//! record are checksummed and retained. A torn completion record stops safely;
//! unlike an OS boot journal this does not claim physical power-loss durability.
use crate::{
    copy::{self, ImageIdentity},
    durable::Journal,
    gpt::{self, GptMovePlan},
    provider::BlockDevice,
    EngineError, SafeImage,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
};
type Result<T> = std::result::Result<T, EngineError>;
fn bad(s: impl Into<String>) -> EngineError {
    EngineError::RecoveryRequired(s.into())
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    sha256: String,
    payload: String,
}
fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let payload = serde_json::to_string(value).map_err(|e| bad(e.to_string()))?;
    let bytes = serde_json::to_vec(&Envelope {
        sha256: sha(payload.as_bytes()),
        payload,
    })
    .map_err(|e| bad(e.to_string()))?;
    let path = copy::checked_path(path, true)?;
    let mut f = copy::open_exclusive(&path, true)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    copy::sync_parent(&path)
}
fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let path = copy::checked_path(path, false)?;
    let mut f = copy::open_exclusive(&path, false)?;
    if f.metadata()?.len() > 32 * 1024 * 1024 {
        return Err(bad("Job record is too large"));
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    let record: Envelope =
        serde_json::from_slice(&bytes).map_err(|e| bad(format!("Job record is damaged: {e}")))?;
    if sha(record.payload.as_bytes()) != record.sha256 {
        return Err(bad("Job record checksum mismatch"));
    }
    serde_json::from_str(&record.payload).map_err(|e| bad(e.to_string()))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Copied {
    plan_sha256: String,
    image: ImageIdentity,
    image_sha256: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitCheckpoint {
    DataVerified,
    MetadataWritten(usize),
    MetadataSynced(usize),
    MetadataVerified(usize),
    CopyProgress { completed: u64, total: u64 },
}
#[derive(Debug, Serialize)]
pub struct JobResult {
    pub image_only: bool,
    pub data_verified: bool,
    pub gpt_verified: bool,
    pub ntfs_boot_records_verified: bool,
    pub physical_disk_validated: bool,
    pub partition_id: String,
    pub target_offset: u64,
}

/// The caller supplies an existing empty directory on a local filesystem.
/// Creating a job reads the image and writes sidecars only.
pub fn prepare(
    image: &Path,
    directory: &Path,
    sector_size: u32,
    partition_id: &str,
    target_lba: u64,
) -> Result<GptMovePlan> {
    copy::checked_path(directory, false)?;
    if std::fs::read_dir(directory)?.next().is_some() {
        return Err(bad("A new empty job directory is required"));
    }
    let mut image = SafeImage::open(image)?;
    let plan = gpt::plan_move(&mut image, sector_size, partition_id, target_lba)?;
    save(&directory.join("plan.json"), &plan)?;
    Ok(plan)
}
pub fn execute(image: &Path, directory: &Path) -> Result<JobResult> {
    execute_with_checkpoint(image, directory, |_| Ok(()))
}
pub fn execute_with_checkpoint(
    image_path: &Path,
    directory: &Path,
    checkpoint: impl FnMut(CommitCheckpoint) -> Result<()>,
) -> Result<JobResult> {
    let plan: GptMovePlan = load(&directory.join("plan.json"))?;
    let mut image = SafeImage::open(image_path)?;
    execute_provider(&mut image, directory, &plan, checkpoint)
}
/// Recovery-device entrypoint; the provider enforces independently approved ranges.
pub fn execute_provider(
    image: &mut impl BlockDevice,
    directory: &Path,
    plan: &GptMovePlan,
    mut checkpoint: impl FnMut(CommitCheckpoint) -> Result<()>,
) -> Result<JobResult> {
    if plan.version != 1 {
        return Err(bad("Unsupported job version"));
    }
    let plan_sha256 = sha(&serde_json::to_vec(plan).map_err(|e| bad(e.to_string()))?);
    let identity = image.identity().clone();
    if identity != plan.image {
        return Err(bad("Job targets a different provider"));
    }
    let copied_path = directory.join("data-verified.journal");
    let mut completed = Journal::open(&copied_path)?;
    let copied: Copied = if let Some(record) = completed.read()? {
        record
    } else {
        let report = copy::run_provider_move(
            image,
            &directory.join("copy.journal"),
            &directory.join("copy.scratch"),
            &directory.join("copy.manifest"),
            &plan.spec,
            Some(&plan.original_sha256),
            |at| {
                if let copy::Checkpoint::VerifiedProgress(completed) = at {
                    checkpoint(CommitCheckpoint::CopyProgress {
                        completed,
                        total: plan.spec.length,
                    })?;
                }
                Ok(())
            },
        )?;
        let record = Copied {
            plan_sha256: plan_sha256.clone(),
            image: identity.clone(),
            image_sha256: report.final_image_sha256,
        };
        completed.initialize(&record)?;
        record
    };
    if copied.image != identity || copied.plan_sha256 != plan_sha256 {
        return Err(bad("Completion evidence does not match the approved plan"));
    }
    checkpoint(CommitCheckpoint::DataVerified)?;
    apply_metadata(image, &plan.patches, &copied.image_sha256, &mut checkpoint)?;
    let final_layout = gpt::inspect(image, plan.layout.sector_size)?;
    let moved = final_layout
        .partitions
        .iter()
        .find(|p| p.id == plan.partition_id)
        .ok_or_else(|| bad("Moved partition identity was lost"))?;
    if moved.first_lba * u64::from(final_layout.sector_size) != plan.spec.target_offset
        || (moved.last_lba - moved.first_lba + 1) * u64::from(final_layout.sector_size)
            != plan.spec.length
    {
        return Err(bad(
            "Final partition location differs from approved location",
        ));
    }
    Ok(JobResult {
        image_only: !plan.image.canonical_path.starts_with("gpt:"),
        data_verified: true,
        gpt_verified: true,
        ntfs_boot_records_verified: true,
        physical_disk_validated: false,
        partition_id: plan.partition_id.clone(),
        target_offset: plan.spec.target_offset,
    })
}

/// Commits approved metadata using byte-normalized pre-write proof. Every patch
/// is flushed and reread; a persisted caller intent must precede this function.
pub fn apply_metadata(
    image: &mut impl BlockDevice,
    patches: &[gpt::Patch],
    expected_digest: &str,
    mut checkpoint: impl FnMut(CommitCheckpoint) -> Result<()>,
) -> Result<()> {
    // Normalizing only metadata ranges back to their pre-commit bytes must
    // reproduce the exact post-copy digest. This permits resuming torn metadata
    // writes without accepting changes elsewhere in the image.
    for (i, p) in patches.iter().enumerate() {
        if p.before.len() != p.after.len()
            || p.before.is_empty()
            || p.offset
                .checked_add(p.before.len() as u64)
                .is_none_or(|end| end > image.len())
            || patches[..i].iter().any(|q| {
                p.offset < q.offset + q.before.len() as u64
                    && q.offset < p.offset + p.before.len() as u64
            })
        {
            return Err(bad("Invalid metadata patch geometry"));
        }
    }
    let mut digest = Sha256::new();
    for (start, length) in image.integrity_ranges() {
        let mut offset = start;
        while offset < start + length {
            let mut bytes =
                image.read_at(offset, (start + length - offset).min(1024 * 1024) as usize)?;
            for patch in patches {
                let first = offset.max(patch.offset);
                let end =
                    (offset + bytes.len() as u64).min(patch.offset + patch.before.len() as u64);
                if first < end {
                    bytes[(first - offset) as usize..(end - offset) as usize].copy_from_slice(
                        &patch.before
                            [(first - patch.offset) as usize..(end - patch.offset) as usize],
                    );
                }
            }
            digest.update(&bytes);
            offset += bytes.len() as u64;
        }
    }
    if format!("{:x}", digest.finalize()) != expected_digest {
        return Err(bad("Image changed outside the approved metadata patches"));
    }
    for (i, patch) in patches.iter().enumerate() {
        image.write_at(patch.offset, &patch.after)?;
        checkpoint(CommitCheckpoint::MetadataWritten(i))?;
        image.sync()?;
        checkpoint(CommitCheckpoint::MetadataSynced(i))?;
        if image.read_at(patch.offset, patch.after.len())? != patch.after {
            return Err(bad("Metadata verification failed"));
        }
        checkpoint(CommitCheckpoint::MetadataVerified(i))?;
    }
    Ok(())
}
