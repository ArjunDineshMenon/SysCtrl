//! Signed, immutable recovery approvals. Trust is supplied by the prepared WIM,
//! never by a public key included in the submitted job itself.
use crate::EngineError;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex<const N: usize>(text: &str) -> Result<[u8; N], EngineError> {
    if text.len() != N * 2 || !text.is_ascii() {
        return Err(bad("Invalid key or signature length"));
    }
    let mut value = [0; N];
    for (i, b) in value.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)
            .map_err(|_| bad("Invalid hexadecimal key"))?;
    }
    Ok(value)
}
fn bad(s: &str) -> EngineError {
    EngineError::Invalid(s.into())
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DiskIdentity {
    pub guid: String,
    pub size: u64,
    pub logical_sector: u32,
    pub serial: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub offset: u64,
    pub length: u64,
}
impl Range {
    pub fn end(&self) -> Result<u64, EngineError> {
        self.offset
            .checked_add(self.length)
            .ok_or_else(|| bad("Range overflow"))
    }
    pub fn overlaps(&self, other: &Self) -> Result<bool, EngineError> {
        Ok(self.offset < other.end()? && other.offset < self.end()?)
    }
    pub fn contains(&self, offset: u64, length: u64) -> bool {
        offset >= self.offset
            && offset.checked_add(length).is_some_and(|end| {
                self.offset
                    .checked_add(self.length)
                    .is_some_and(|limit| end <= limit)
            })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Partition {
    pub guid: String,
    pub type_guid: String,
    pub offset: u64,
    pub size: u64,
    pub attributes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Resize {
        partition_guid: String,
        offset: u64,
        before_size: u64,
        size: u64,
    },
    Move {
        partition_guid: String,
        from: u64,
        to: u64,
        size: u64,
    },
    Create {
        partition_guid: String,
        offset: u64,
        size: u64,
        label: String,
        drive_letter: Option<String>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageLocation {
    pub disk_guid: String,
    pub partition_guid: String,
    pub range: Range,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootApproval {
    pub recovery_entry: String,
    pub original_default: String,
    pub original_timeout: u32,
    pub windows_partition_guid: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryJob {
    pub version: u32,
    pub job_id: String,
    pub execution_scope: String,
    pub disk: DiskIdentity,
    pub baseline: Vec<Partition>,
    pub operations: Vec<Operation>,
    pub storage: StorageLocation,
    pub boot: BootApproval,
    pub acknowledged_backup_warning: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedJob {
    pub payload: String,
    pub signature: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trust {
    pub public_key: String,
    pub job_digest: String,
    pub job_id: String,
    pub storage: StorageLocation,
    pub target_disk_guid: String,
}
pub struct VerifiedJob {
    job: RecoveryJob,
    digest: String,
    ranges: Vec<Range>,
    projected: Vec<Partition>,
}
fn guid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
        && s.bytes().any(|b| b != b'0' && b != b'-')
}
fn usable(p: &Partition) -> bool {
    matches!(
        p.type_guid.as_str(),
        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
    ) && p.attributes & (1 << 60) == 0
}
fn geometry(parts: &[Partition], size: u64) -> Result<(), EngineError> {
    if parts.len() > 128 {
        return Err(bad("Too many partitions"));
    }
    for (i, p) in parts.iter().enumerate() {
        let span = Range {
            offset: p.offset,
            length: p.size,
        };
        if !guid(&p.guid)
            || !guid(&p.type_guid)
            || p.size == 0
            || p.offset < 1_048_576
            || span.end()? > size - 1_048_576
        {
            return Err(bad("Invalid approved partition geometry"));
        }
        for q in &parts[..i] {
            if q.guid == p.guid
                || span.overlaps(&Range {
                    offset: q.offset,
                    length: q.size,
                })?
            {
                return Err(bad("Overlapping or duplicate partition identities"));
            }
        }
    }
    Ok(())
}
impl RecoveryJob {
    pub fn validate(&self) -> Result<(Vec<Range>, Vec<Partition>), EngineError> {
        if self.version != 1
            || self.execution_scope != "qemu_validation"
            || self.job_id.len() != 32
            || !self.job_id.bytes().all(|b| b.is_ascii_hexdigit())
            || !guid(&self.disk.guid)
            || !matches!(self.disk.logical_sector, 512 | 4096)
            || self.disk.size < 64 * 1_048_576
            || !self
                .disk
                .size
                .is_multiple_of(u64::from(self.disk.logical_sector))
            || self.operations.is_empty()
            || self.operations.len() > 256
            || !self.acknowledged_backup_warning
            || !guid(&self.storage.disk_guid)
            || !guid(&self.storage.partition_guid)
            || self.storage.range.length == 0
            || !guid(&self.boot.recovery_entry)
            || !guid(&self.boot.original_default)
            || self
                .boot
                .original_default
                .eq_ignore_ascii_case(&self.boot.recovery_entry)
            || !guid(&self.boot.windows_partition_guid)
        {
            return Err(bad("Unsupported or unconfirmed recovery approval"));
        }
        geometry(&self.baseline, self.disk.size)?;
        if self.baseline.iter().any(|p| {
            !matches!(
                p.type_guid.as_str(),
                "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"
                    | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                    | "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
                    | "e3c9e316-0b5c-4db8-817d-f92df00215ae"
            )
        }) {
            return Err(bad(
                "Initial recovery release refuses unsupported partition types in the layout",
            ));
        }
        let mut parts = self.baseline.clone();
        let mut ranges = vec![
            Range {
                offset: 0,
                length: 1_048_576,
            },
            Range {
                offset: self.disk.size - 1_048_576,
                length: 1_048_576,
            },
        ];
        for operation in &self.operations {
            match operation {
                Operation::Resize {
                    partition_guid,
                    offset,
                    before_size,
                    size,
                } => {
                    let p = parts
                        .iter_mut()
                        .find(|p| p.guid == *partition_guid)
                        .ok_or_else(|| bad("Resize identity missing"))?;
                    if !usable(p)
                        || p.offset != *offset
                        || p.size != *before_size
                        || *size < 32 * 1_048_576
                        || !size.is_multiple_of(1_048_576)
                    {
                        return Err(bad("Invalid approved resize"));
                    }
                    ranges.push(Range {
                        offset: *offset,
                        length: (*before_size).max(*size),
                    });
                    p.size = *size;
                }
                Operation::Move {
                    partition_guid,
                    from,
                    to,
                    size,
                } => {
                    let p = parts
                        .iter_mut()
                        .find(|p| p.guid == *partition_guid)
                        .ok_or_else(|| bad("Move identity missing"))?;
                    if !usable(p)
                        || p.offset != *from
                        || p.size != *size
                        || from == to
                        || !to.is_multiple_of(1_048_576)
                    {
                        return Err(bad("Invalid approved move"));
                    }
                    ranges.push(Range {
                        offset: *from,
                        length: *size,
                    });
                    ranges.push(Range {
                        offset: *to,
                        length: *size,
                    });
                    p.offset = *to;
                }
                Operation::Create {
                    partition_guid,
                    offset,
                    size,
                    label,
                    drive_letter,
                } => {
                    if !guid(partition_guid)
                        || *size < 32 * 1_048_576
                        || !size.is_multiple_of(1_048_576)
                        || !offset.is_multiple_of(1_048_576)
                        || label.chars().count() > 32
                        || label
                            .chars()
                            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
                        || drive_letter.as_ref().is_some_and(|l| {
                            l.len() != 1
                                || !l.as_bytes()[0].is_ascii_uppercase()
                                || l.as_bytes()[0] < b'D'
                        })
                    {
                        return Err(bad("Invalid approved partition creation"));
                    }
                    parts.push(Partition {
                        guid: partition_guid.clone(),
                        type_guid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into(),
                        offset: *offset,
                        size: *size,
                        attributes: 0,
                    });
                    ranges.push(Range {
                        offset: *offset,
                        length: *size,
                    });
                }
            }
            geometry(&parts, self.disk.size)?;
        }
        if self.storage.disk_guid.eq_ignore_ascii_case(&self.disk.guid) {
            let p = self
                .baseline
                .iter()
                .find(|p| p.guid == self.storage.partition_guid)
                .ok_or_else(|| bad("Journal partition is not in baseline"))?;
            if p.offset != self.storage.range.offset
                || p.size != self.storage.range.length
                || !parts.iter().any(|q| q == p)
                || ranges
                    .iter()
                    .any(|r| r.overlaps(&self.storage.range).unwrap_or(true))
            {
                return Err(bad("Recovery storage intersects a changed region"));
            }
        }
        ranges.sort_by_key(|r| r.offset);
        let mut merged: Vec<Range> = vec![];
        for r in ranges {
            if let Some(last) = merged.last_mut() {
                if r.offset <= last.end()? {
                    last.length = last.end()?.max(r.end()?) - last.offset;
                    continue;
                }
            }
            merged.push(r);
        }
        Ok((merged, parts))
    }
}
impl VerifiedJob {
    pub fn verify(signed: &SignedJob, trust: &Trust) -> Result<Self, EngineError> {
        if signed.payload.len() > 1_048_576 || digest(signed.payload.as_bytes()) != trust.job_digest
        {
            return Err(bad("Job does not match the prepared recovery image"));
        }
        let key = VerifyingKey::from_bytes(&unhex::<32>(&trust.public_key)?)
            .map_err(|_| bad("Invalid recovery trust key"))?;
        let signature = Signature::from_bytes(&unhex::<64>(&signed.signature)?);
        key.verify_strict(signed.payload.as_bytes(), &signature)
            .map_err(|_| bad("Job signature verification failed"))?;
        let job: RecoveryJob =
            serde_json::from_str(&signed.payload).map_err(|_| bad("Malformed recovery job"))?;
        if job.disk.guid != trust.target_disk_guid
            || job.job_id != trust.job_id
            || serde_json::to_value(&job.storage).ok() != serde_json::to_value(&trust.storage).ok()
        {
            return Err(bad(
                "Job storage or identity does not match trusted recovery image",
            ));
        }
        let (ranges, projected) = job.validate()?;
        Ok(Self {
            job,
            digest: trust.job_digest.clone(),
            ranges,
            projected,
        })
    }
    pub fn job(&self) -> &RecoveryJob {
        &self.job
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn ranges(&self) -> &[Range] {
        &self.ranges
    }
    pub fn projected(&self) -> &[Partition] {
        &self.projected
    }
}
pub fn sign(job: &RecoveryJob) -> Result<(SignedJob, Trust), EngineError> {
    job.validate()?;
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|_| bad("Secure random key generation failed"))?;
    let key = SigningKey::from_bytes(&seed);
    seed.fill(0);
    let payload = serde_json::to_string(job).map_err(|_| bad("Cannot encode approval"))?;
    let trust = Trust {
        public_key: hex(key.verifying_key().as_bytes()),
        job_digest: digest(payload.as_bytes()),
        job_id: job.job_id.clone(),
        storage: job.storage.clone(),
        target_disk_guid: job.disk.guid.clone(),
    };
    let signature = hex(&key.sign(payload.as_bytes()).to_bytes());
    Ok((SignedJob { payload, signature }, trust))
}
