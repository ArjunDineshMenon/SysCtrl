//! Strict GPT inspection and relocation plans for REGULAR image files only.
//! Only canonical GPT v1 / 128-byte entry layouts are accepted. No repair is
//! guessed when the primary and backup disagree.
use crate::provider::BlockDevice;
use crate::{copy::ImageIdentity, EngineError, MoveSpec};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, EngineError>;
fn bad(s: &str) -> EngineError {
    EngineError::Invalid(s.into())
}
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
pub fn guid(bytes: &[u8]) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        u32le(bytes, 0),
        u16::from_le_bytes(bytes[4..6].try_into().unwrap()),
        u16::from_le_bytes(bytes[6..8].try_into().unwrap()),
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Partition {
    pub id: String,
    pub type_id: String,
    pub first_lba: u64,
    pub last_lba: u64,
    pub attributes: u64,
    pub name: String,
    pub index: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GptLayout {
    pub disk_id: String,
    pub sector_size: u32,
    pub first_usable: u64,
    pub last_usable: u64,
    pub partitions: Vec<Partition>,
}
struct Table {
    layout: GptLayout,
    primary: Vec<u8>,
    backup: Vec<u8>,
    entries: Vec<u8>,
    backup_entries_lba: u64,
}
/// Check actual primary/backup NTFS boot geometry in addition to the Storage
/// provider's reported volume size. This is not a complete filesystem checker.
pub fn verify_ntfs_geometry(
    image: &mut impl BlockDevice,
    offset: u64,
    size: u64,
    sector_size: u32,
) -> Result<()> {
    if !matches!(sector_size, 512 | 4096)
        || !offset.is_multiple_of(u64::from(sector_size))
        || !size.is_multiple_of(u64::from(sector_size))
        || size < 2 * u64::from(sector_size)
        || offset.checked_add(size).is_none_or(|end| end > image.len())
    {
        return Err(bad("Invalid NTFS verification geometry"));
    }
    let boot = image.read_at(offset, sector_size as usize)?;
    let count = size / u64::from(sector_size);
    let sectors = u64le(&boot, 40);
    if &boot[3..11] != b"NTFS    "
        || u16::from_le_bytes(boot[11..13].try_into().unwrap()) != sector_size as u16
        || boot[510..512] != [0x55, 0xaa]
        || u64::from(u32le(&boot, 28)) != offset / u64::from(sector_size)
        || u32le(&boot, 80) != 0
        || !(sectors == count || sectors.checked_add(1) == Some(count))
    {
        return Err(bad(
            "Actual NTFS boot geometry differs from the approved partition",
        ));
    }
    if image.read_at(offset + size - u64::from(sector_size), sector_size as usize)? != boot {
        return Err(bad("Actual NTFS primary and backup boot records disagree"));
    }
    Ok(())
}

/// Prove boot-record geometry before mounting after an interrupted resize.
/// Only explicitly approved filesystem sizes contained in the current partition
/// can be considered; caller must first verify GPT against the signed job.
pub fn verify_ntfs_mount_boundary(
    image: &mut impl BlockDevice,
    offset: u64,
    partition_size: u64,
    sector_size: u32,
    approved_resize_sizes: &[u64],
) -> Result<u64> {
    if approved_resize_sizes.len() > 2 {
        return Err(bad("Unexpected filesystem recovery candidates"));
    }
    let mut candidates = vec![partition_size];
    for size in approved_resize_sizes {
        if *size <= partition_size && !candidates.contains(size) {
            candidates.push(*size);
        }
    }
    let mut cause = String::new();
    for size in candidates {
        match verify_ntfs_geometry(image, offset, size, sector_size) {
            Ok(()) => return Ok(size),
            Err(error) => cause = error.to_string(),
        }
    }
    Err(bad(&format!("NTFS boot records do not prove a filesystem inside the approved partition. Refusing any recovery mount or write. {cause}")))
}

fn header(bytes: &[u8], at: u64, opposite: u64, total: u64) -> Result<()> {
    if &bytes[..8] != b"EFI PART"
        || u32le(bytes, 8) != 0x10000
        || u32le(bytes, 12) != 92
        || u32le(bytes, 20) != 0
    {
        return Err(bad("Unsupported GPT header"));
    }
    let mut h = bytes[..92].to_vec();
    h[16..20].fill(0);
    if crc32(&h) != u32le(bytes, 16) {
        return Err(bad("GPT header checksum mismatch"));
    }
    if u64le(bytes, 24) != at
        || u64le(bytes, 32) != opposite
        || u64le(bytes, 40) > u64le(bytes, 48)
        || u64le(bytes, 48) >= total - 1
        || bytes[56..72].iter().all(|v| *v == 0)
    {
        return Err(bad("Invalid GPT disk geometry or identity"));
    }
    if u32le(bytes, 80) == 0 || u32le(bytes, 80) > 4096 || u32le(bytes, 84) != 128 {
        return Err(bad("Unsupported GPT entry dimensions"));
    }
    Ok(())
}
fn table(image: &mut impl BlockDevice, sector_size: u32) -> Result<Table> {
    if !matches!(sector_size, 512 | 4096)
        || !image.len().is_multiple_of(u64::from(sector_size))
        || image.len() / u64::from(sector_size) < 100
    {
        return Err(bad("Unsupported image sector geometry"));
    }
    let sector = u64::from(sector_size);
    let total = image.len() / sector;
    let mbr = image.read_at(0, 512)?;
    let protective_length = u32le(&mbr, 458);
    // Windows Initialize-Disk uses the saturated protective length even on
    // smaller GPT disks. It grants no usable-space authority: reciprocal GPT,
    // CRCs and physical bounds below remain mandatory. Other entries are not
    // allowed, so this never accepts a hybrid MBR layout.
    if mbr[510..512] != [0x55, 0xaa]
        || mbr[446] != 0
        || mbr[450] != 0xee
        || u32le(&mbr, 454) != 1
        || (protective_length != (total - 1).min(u64::from(u32::MAX)) as u32
            && protective_length != u32::MAX)
        || mbr[462..510].iter().any(|v| *v != 0)
    {
        return Err(bad(
            "A single protective MBR entry is required; hybrid or malformed layouts are unsupported",
        ));
    }
    let primary = image.read_at(sector, sector_size as usize)?;
    let backup = image.read_at((total - 1) * sector, sector_size as usize)?;
    header(&primary, 1, total - 1, total)?;
    header(&backup, total - 1, 1, total)?;
    if primary[40..72] != backup[40..72] || primary[80..92] != backup[80..92] {
        return Err(bad("Primary and backup GPT disagree"));
    }
    let entries_len = u32le(&primary, 80) as usize * 128;
    let sectors = (entries_len as u64).div_ceil(sector);
    let backup_entries_lba = u64le(&backup, 72);
    if u64le(&primary, 72) != 2
        || u64le(&primary, 40) < 2 + sectors
        || backup_entries_lba != total - 1 - sectors
        || u64le(&primary, 48) >= backup_entries_lba
    {
        return Err(bad("GPT metadata overlaps usable space"));
    }
    let entries = image.read_at(2 * sector, entries_len)?;
    if crc32(&entries) != u32le(&primary, 88)
        || entries != image.read_at(backup_entries_lba * sector, entries_len)?
    {
        return Err(bad("GPT entry checksum or backup mismatch"));
    }
    let mut partitions = Vec::new();
    for (index, e) in entries.chunks_exact(128).enumerate() {
        if e[..16].iter().all(|v| *v == 0) {
            continue;
        }
        let first_lba = u64le(e, 32);
        let last_lba = u64le(e, 40);
        let id = guid(&e[16..32]);
        if e[16..32].iter().all(|v| *v == 0)
            || first_lba > last_lba
            || first_lba < u64le(&primary, 40)
            || last_lba > u64le(&primary, 48)
            || partitions.iter().any(|p: &Partition| {
                p.id == id || (first_lba <= p.last_lba && p.first_lba <= last_lba)
            })
        {
            return Err(bad("Overlapping, out-of-bounds or duplicate GPT partition"));
        }
        let chars: Vec<u16> = e[56..128]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes(c.try_into().unwrap()))
            .take_while(|c| *c != 0)
            .collect();
        partitions.push(Partition {
            id,
            type_id: guid(&e[..16]),
            first_lba,
            last_lba,
            attributes: u64le(e, 48),
            name: String::from_utf16_lossy(&chars),
            index,
        });
    }
    Ok(Table {
        layout: GptLayout {
            disk_id: guid(&primary[56..72]),
            sector_size,
            first_usable: u64le(&primary, 40),
            last_usable: u64le(&primary, 48),
            partitions,
        },
        primary,
        backup,
        entries,
        backup_entries_lba,
    })
}
pub fn inspect(image: &mut impl BlockDevice, sector_size: u32) -> Result<GptLayout> {
    Ok(table(image, sector_size)?.layout)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub offset: u64,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GptMovePlan {
    pub version: u32,
    pub image: ImageIdentity,
    pub original_sha256: String,
    pub layout: GptLayout,
    pub partition_id: String,
    pub spec: MoveSpec,
    pub patches: Vec<Patch>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GptCreatePlan {
    pub image: ImageIdentity,
    pub original_sha256: String,
    pub sector_size: u32,
    pub partition_id: String,
    pub offset: u64,
    pub size: u64,
    pub patches: Vec<Patch>,
}
fn guid_bytes(text: &str) -> Result<[u8; 16]> {
    if text.len() != 36 || !text.is_ascii() {
        return Err(bad("Invalid new partition GUID"));
    }
    let mut bytes = crate::job::unhex::<16>(&text.replace('-', ""))?;
    bytes[..4].reverse();
    bytes[4..6].reverse();
    bytes[6..8].reverse();
    Ok(bytes)
}
pub fn plan_create(
    image: &mut impl BlockDevice,
    sector_size: u32,
    partition_id: &str,
    offset: u64,
    size: u64,
    label: &str,
) -> Result<GptCreatePlan> {
    let t = table(image, sector_size)?;
    let sector = u64::from(sector_size);
    let end = offset
        .checked_add(size)
        .ok_or_else(|| bad("Creation range overflow"))?;
    if size < 32 * 1_048_576
        || !size.is_multiple_of(1_048_576)
        || !offset.is_multiple_of(1_048_576)
        || offset / sector < t.layout.first_usable
        || end / sector > t.layout.last_usable + 1
        || t.layout.partitions.iter().any(|p| {
            p.id.eq_ignore_ascii_case(partition_id)
                || (offset < (p.last_lba + 1) * sector && p.first_lba * sector < end)
        })
    {
        return Err(bad("Creation is not inside approved unallocated space"));
    }
    let mut entries = t.entries.clone();
    let entry = entries
        .chunks_exact_mut(128)
        .find(|e| e[..16].iter().all(|b| *b == 0))
        .ok_or_else(|| bad("GPT entry table is full"))?;
    entry.fill(0);
    entry[..16].copy_from_slice(&guid_bytes("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")?);
    entry[16..32].copy_from_slice(&guid_bytes(partition_id)?);
    entry[32..40].copy_from_slice(&(offset / sector).to_le_bytes());
    entry[40..48].copy_from_slice(&(end / sector - 1).to_le_bytes());
    let name: String = label.chars().take(18).collect();
    for (i, c) in name.encode_utf16().enumerate() {
        entry[56 + i * 2..58 + i * 2].copy_from_slice(&c.to_le_bytes());
    }
    let mut primary = t.primary.clone();
    let mut backup = t.backup.clone();
    for h in [&mut primary, &mut backup] {
        h[88..92].copy_from_slice(&crc32(&entries).to_le_bytes());
        h[16..20].fill(0);
        let crc = crc32(&h[..92]);
        h[16..20].copy_from_slice(&crc.to_le_bytes());
    }
    Ok(GptCreatePlan {
        image: image.identity().clone(),
        original_sha256: image.sha256()?,
        sector_size,
        partition_id: partition_id.into(),
        offset,
        size,
        patches: vec![
            Patch {
                offset: t.backup_entries_lba * sector,
                before: t.entries.clone(),
                after: entries.clone(),
            },
            Patch {
                offset: image.len() - sector,
                before: t.backup,
                after: backup,
            },
            Patch {
                offset: 2 * sector,
                before: t.entries,
                after: entries,
            },
            Patch {
                offset: sector,
                before: t.primary,
                after: primary,
            },
        ],
    })
}

/// Creates an image relocation plan. NTFS detection here checks boot records,
/// not all NTFS metadata; this API does not establish filesystem health.
pub fn plan_move(
    image: &mut impl BlockDevice,
    sector_size: u32,
    partition_id: &str,
    target_lba: u64,
) -> Result<GptMovePlan> {
    let t = table(image, sector_size)?;
    let sector = u64::from(sector_size);
    let p = t
        .layout
        .partitions
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(partition_id))
        .ok_or_else(|| bad("Partition not found"))?;
    if !matches!(
        p.type_id.as_str(),
        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
    ) || p.attributes & (1 << 60) != 0
    {
        return Err(bad("Only writable Microsoft data/recovery image partitions can move; EFI/MSR stay protected"));
    }
    let count = p.last_lba - p.first_lba + 1;
    let last = target_lba
        .checked_add(count - 1)
        .ok_or_else(|| bad("Target overflow"))?;
    if target_lba < t.layout.first_usable
        || last > t.layout.last_usable
        || target_lba > u64::from(u32::MAX)
        || !(target_lba * sector).is_multiple_of(1_048_576)
        || t.layout.partitions.iter().any(|other| {
            other.id != p.id && target_lba <= other.last_lba && other.first_lba <= last
        })
    {
        return Err(bad(
            "Destination overlaps another partition, is unaligned or unsupported",
        ));
    }
    let spec = MoveSpec {
        source_offset: p.first_lba * sector,
        target_offset: target_lba * sector,
        length: count * sector,
        chunk_size: 1024 * 1024,
    };
    spec.validate(image.len())?;
    let boot = image.read_at(spec.source_offset, sector_size as usize)?;
    let ntfs_sectors = u64le(&boot, 40);
    if &boot[3..11] != b"NTFS    "
        || u16::from_le_bytes(boot[11..13].try_into().unwrap()) != sector_size as u16
        || boot[510..512] != [0x55, 0xaa]
        || u32le(&boot, 28) as u64 != p.first_lba
        || u32le(&boot, 80) != 0
        || !(ntfs_sectors == count || ntfs_sectors.checked_add(1) == Some(count))
    {
        return Err(bad(
            "Unsupported NTFS boot record or partition start; no data moved",
        ));
    }
    let backup_boot = image.read_at(
        spec.source_offset + spec.length - sector,
        sector_size as usize,
    )?;
    if backup_boot != boot {
        return Err(bad("NTFS primary and backup boot sectors disagree"));
    }
    let mut relocated_boot = boot.clone();
    relocated_boot[28..32].copy_from_slice(&(target_lba as u32).to_le_bytes());
    let mut entries = t.entries.clone();
    let e = p.index * 128;
    entries[e + 32..e + 40].copy_from_slice(&target_lba.to_le_bytes());
    entries[e + 40..e + 48].copy_from_slice(&last.to_le_bytes());
    let mut primary = t.primary.clone();
    let mut backup = t.backup.clone();
    for h in [&mut primary, &mut backup] {
        h[88..92].copy_from_slice(&crc32(&entries).to_le_bytes());
        h[16..20].fill(0);
        let crc = crc32(&h[..92]);
        h[16..20].copy_from_slice(&crc.to_le_bytes());
    }
    let patches = vec![
        Patch {
            offset: spec.target_offset,
            before: boot.clone(),
            after: relocated_boot.clone(),
        },
        Patch {
            offset: spec.target_offset + spec.length - sector,
            before: boot,
            after: relocated_boot,
        },
        Patch {
            offset: t.backup_entries_lba * sector,
            before: t.entries.clone(),
            after: entries.clone(),
        },
        Patch {
            offset: image.len() - sector,
            before: t.backup,
            after: backup,
        },
        Patch {
            offset: 2 * sector,
            before: t.entries,
            after: entries,
        },
        Patch {
            offset: sector,
            before: t.primary,
            after: primary,
        },
    ];
    Ok(GptMovePlan {
        version: 1,
        image: image.identity().clone(),
        original_sha256: image.sha256()?,
        partition_id: p.id.clone(),
        layout: t.layout,
        spec,
        patches,
    })
}
