mod common;
use std::fs;
use sysctrl_disk_engine::{
    gpt::{self, crc32},
    transaction::{self, CommitCheckpoint},
    EngineError, SafeImage,
};
const SECTOR: usize = 512;
const START: usize = 2048;
const LENGTH: usize = 6144;
const TARGET: usize = 4096;
fn fixture() -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>, String) {
    fixture_sector(SECTOR)
}
fn fixture_sector(sector: usize) -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>, String) {
    let dir = common::tempdir().unwrap();
    let path = dir.path().join("gpt.img");
    let total = 16384usize;
    let table_sectors = 16384usize.div_ceil(sector);
    let mut disk = vec![0u8; total * sector];
    disk[510..512].copy_from_slice(&[0x55, 0xaa]);
    disk[450] = 0xee;
    disk[454..458].copy_from_slice(&1u32.to_le_bytes());
    disk[458..462].copy_from_slice(&((total - 1) as u32).to_le_bytes());
    let mut entries = vec![0u8; 128 * 128];
    entries[..16].copy_from_slice(&[
        0xa2, 0xa0, 0xd0, 0xeb, 0xe5, 0xb9, 0x33, 0x44, 0x87, 0xc0, 0x68, 0xb6, 0xb7, 0x26, 0x99,
        0xc7,
    ]);
    entries[16..32].copy_from_slice(&[1; 16]);
    entries[32..40].copy_from_slice(&(START as u64).to_le_bytes());
    entries[40..48].copy_from_slice(&((START + LENGTH - 1) as u64).to_le_bytes());
    entries[128..144].copy_from_slice(&[
        0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11, 0xba, 0x4b, 0, 0xa0, 0xc9, 0x3e, 0xc9, 0x3b,
    ]);
    entries[144..160].copy_from_slice(&[2; 16]);
    entries[160..168].copy_from_slice(&12288u64.to_le_bytes());
    entries[168..176].copy_from_slice(&14335u64.to_le_bytes());
    for (at, other, table) in [(1, total - 1, 2), (total - 1, 1, total - 1 - table_sectors)] {
        let mut h = vec![0u8; sector];
        h[..8].copy_from_slice(b"EFI PART");
        h[8..12].copy_from_slice(&0x10000u32.to_le_bytes());
        h[12..16].copy_from_slice(&92u32.to_le_bytes());
        h[24..32].copy_from_slice(&(at as u64).to_le_bytes());
        h[32..40].copy_from_slice(&(other as u64).to_le_bytes());
        h[40..48].copy_from_slice(&((2 + table_sectors) as u64).to_le_bytes());
        h[48..56].copy_from_slice(&((total - 2 - table_sectors) as u64).to_le_bytes());
        h[56..72].fill(3);
        h[72..80].copy_from_slice(&(table as u64).to_le_bytes());
        h[80..84].copy_from_slice(&128u32.to_le_bytes());
        h[84..88].copy_from_slice(&128u32.to_le_bytes());
        h[88..92].copy_from_slice(&crc32(&entries).to_le_bytes());
        let crc = crc32(&h[..92]);
        h[16..20].copy_from_slice(&crc.to_le_bytes());
        disk[at * sector..(at + 1) * sector].copy_from_slice(&h);
        disk[table * sector..table * sector + entries.len()].copy_from_slice(&entries);
    }
    let start = START * sector;
    let end = (START + LENGTH) * sector;
    for (i, b) in disk[start..end].iter_mut().enumerate() {
        *b = ((i * 37 + i / 113) % 256) as u8;
    }
    // Synthetic NTFS boot records, not a mountable NTFS filesystem.
    let mut boot = vec![0u8; sector];
    boot[3..11].copy_from_slice(b"NTFS    ");
    boot[11..13].copy_from_slice(&(sector as u16).to_le_bytes());
    boot[13] = 8;
    boot[28..32].copy_from_slice(&(START as u32).to_le_bytes());
    boot[40..48].copy_from_slice(&((LENGTH - 1) as u64).to_le_bytes());
    boot[510..512].copy_from_slice(&[0x55, 0xaa]);
    disk[start..start + sector].copy_from_slice(&boot);
    disk[end - sector..end].copy_from_slice(&boot);
    fs::write(&path, &disk).unwrap();
    let id = gpt::guid(&[1; 16]);
    (dir, path, disk, id)
}

#[test]
fn interrupted_resize_must_prove_a_known_filesystem_contained_by_the_partition() {
    let (_dir, path, mut bytes, _) = fixture();
    let offset = (START * SECTOR) as u64;
    let original = (LENGTH * SECTOR) as u64;
    let smaller = original / 2;
    // Filesystem shrink completed, but GPT still describes the larger region.
    let mut boot = bytes[offset as usize..offset as usize + SECTOR].to_vec();
    boot[40..48].copy_from_slice(&(smaller / 512 - 1).to_le_bytes());
    bytes[offset as usize..offset as usize + SECTOR].copy_from_slice(&boot);
    let backup = (offset + smaller - 512) as usize;
    bytes[backup..backup + SECTOR].copy_from_slice(&boot);
    fs::write(&path, &bytes).unwrap();
    {
        let mut image = SafeImage::open(&path).unwrap();
        assert_eq!(
            gpt::verify_ntfs_mount_boundary(
                &mut image,
                offset,
                original,
                512,
                &[original, smaller]
            )
            .unwrap(),
            smaller
        );
        assert!(gpt::verify_ntfs_mount_boundary(&mut image, offset, original, 512, &[]).is_err());
        assert!(gpt::verify_ntfs_mount_boundary(
            &mut image,
            offset,
            smaller / 2,
            512,
            &[original, smaller]
        )
        .is_err());
    }
    // A matching requested size does not excuse a corrupt backup boot record.
    bytes[backup + 100] ^= 1;
    fs::write(&path, &bytes).unwrap();
    let mut image = SafeImage::open(&path).unwrap();
    assert!(gpt::verify_ntfs_mount_boundary(
        &mut image,
        offset,
        original,
        512,
        &[original, smaller]
    )
    .is_err());
}

#[test]
fn windows_saturated_protective_mbr_is_preserved_during_relocation() {
    let (dir, path, mut before, id) = fixture();
    before[458..462].copy_from_slice(&u32::MAX.to_le_bytes());
    fs::write(&path, &before).unwrap();
    let job = dir.path().join("windows-pmbr");
    fs::create_dir(&job).unwrap();
    transaction::prepare(&path, &job, 512, &id, TARGET as u64).unwrap();
    assert!(transaction::execute(&path, &job).unwrap().gpt_verified);
    assert_eq!(&fs::read(&path).unwrap()[..512], &before[..512]);
}

#[test]
fn saturated_protective_length_does_not_accept_hybrid_or_malformed_mbrs() {
    for sector in [512, 4096] {
        let (_dir, path, mut bytes, _) = fixture_sector(sector);
        bytes[458..462].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, &bytes).unwrap();
        {
            let mut image = SafeImage::open(&path).unwrap();
            assert!(gpt::inspect(&mut image, sector as u32).is_ok());
        }
        for (index, value) in [(466, 7), (446, 0x80), (454, 0)] {
            let mut malformed = bytes.clone();
            malformed[index] = value;
            fs::write(&path, &malformed).unwrap();
            let mut image = SafeImage::open(&path).unwrap();
            assert!(gpt::inspect(&mut image, sector as u32).is_err());
        }
    }
}

#[test]
fn four_kib_sectors_preserve_data_and_both_gpt_copies() {
    let (dir, path, before, id) = fixture_sector(4096);
    let job = dir.path().join("4k-job");
    fs::create_dir(&job).unwrap();
    transaction::prepare(&path, &job, 4096, &id, TARGET as u64).unwrap();
    assert!(transaction::execute(&path, &job).unwrap().gpt_verified);
    let mut image = SafeImage::open(&path).unwrap();
    let layout = gpt::inspect(&mut image, 4096).unwrap();
    assert_eq!(
        layout
            .partitions
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .first_lba,
        TARGET as u64
    );
    let mut expected = before[START * 4096..(START + LENGTH) * 4096].to_vec();
    expected[28..32].copy_from_slice(&(TARGET as u32).to_le_bytes());
    expected[(LENGTH - 1) * 4096 + 28..(LENGTH - 1) * 4096 + 32]
        .copy_from_slice(&(TARGET as u32).to_le_bytes());
    assert_eq!(
        image
            .read_at((TARGET * 4096) as u64, expected.len())
            .unwrap(),
        expected
    );
    gpt::verify_ntfs_geometry(
        &mut image,
        (TARGET * 4096) as u64,
        (LENGTH * 4096) as u64,
        4096,
    )
    .unwrap();
}

#[test]
fn ntfs_driver_size_is_not_a_substitute_for_boot_record_readback() {
    let (_dir, path, _, _) = fixture();
    let mut image = SafeImage::open(&path).unwrap();
    gpt::verify_ntfs_geometry(
        &mut image,
        (START * SECTOR) as u64,
        (LENGTH * SECTOR) as u64,
        512,
    )
    .unwrap();
    assert!(gpt::verify_ntfs_geometry(
        &mut image,
        (START * SECTOR) as u64,
        ((LENGTH + 1) * SECTOR) as u64,
        512
    )
    .is_err());
    image
        .write_at(
            ((START + LENGTH - 1) * SECTOR + 28) as u64,
            &999u32.to_le_bytes(),
        )
        .unwrap();
    assert!(gpt::verify_ntfs_geometry(
        &mut image,
        (START * SECTOR) as u64,
        (LENGTH * SECTOR) as u64,
        512
    )
    .is_err());
}

#[test]
fn new_gpt_partition_creation_preserves_existing_entries_and_resumes_metadata() {
    let (dir, path, mut before, _) = fixture();
    // Expand only a generated fixture, then rebuild reciprocal GPT headers.
    let old_total = before.len() / SECTOR;
    let entries = before[2 * SECTOR..2 * SECTOR + 16384].to_vec();
    let mut primary = before[SECTOR..2 * SECTOR].to_vec();
    let total = 128 * 1024 * 1024 / SECTOR;
    before.resize(total * SECTOR, 0);
    before[old_total * SECTOR - SECTOR..old_total * SECTOR].fill(0);
    before[458..462].copy_from_slice(&((total - 1) as u32).to_le_bytes());
    primary[32..40].copy_from_slice(&((total - 1) as u64).to_le_bytes());
    primary[48..56].copy_from_slice(&((total - 34) as u64).to_le_bytes());
    primary[16..20].fill(0);
    let crc = crc32(&primary[..92]);
    primary[16..20].copy_from_slice(&crc.to_le_bytes());
    let mut backup = primary.clone();
    backup[24..32].copy_from_slice(&((total - 1) as u64).to_le_bytes());
    backup[32..40].copy_from_slice(&1u64.to_le_bytes());
    backup[72..80].copy_from_slice(&((total - 33) as u64).to_le_bytes());
    backup[16..20].fill(0);
    let crc = crc32(&backup[..92]);
    backup[16..20].copy_from_slice(&crc.to_le_bytes());
    before[SECTOR..2 * SECTOR].copy_from_slice(&primary);
    before[(total - 1) * SECTOR..total * SECTOR].copy_from_slice(&backup);
    before[(total - 33) * SECTOR..(total - 33) * SECTOR + entries.len()].copy_from_slice(&entries);
    fs::write(&path, &before).unwrap();
    let guid = "77777777-7777-7777-7777-777777777777";
    let mut image = SafeImage::open(&path).unwrap();
    let plan = gpt::plan_create(
        &mut image,
        512,
        guid,
        16 * 1024 * 1024,
        32 * 1024 * 1024,
        "Archive",
    )
    .unwrap();
    let error =
        transaction::apply_metadata(&mut image, &plan.patches, &plan.original_sha256, |at| {
            if at == CommitCheckpoint::MetadataWritten(1) {
                Err(EngineError::Interrupted("partial GPT creation".into()))
            } else {
                Ok(())
            }
        });
    assert!(error.is_err());
    transaction::apply_metadata(&mut image, &plan.patches, &plan.original_sha256, |_| Ok(()))
        .unwrap();
    let layout = gpt::inspect(&mut image, 512).unwrap();
    assert_eq!(layout.partitions.len(), 3);
    let created = layout.partitions.iter().find(|p| p.id == guid).unwrap();
    assert_eq!(created.first_lba, 32768);
    assert_eq!(created.last_lba, 98303);
    assert_eq!(
        image
            .read_at((START * SECTOR) as u64, LENGTH * SECTOR)
            .unwrap(),
        before[START * SECTOR..(START + LENGTH) * SECTOR]
    );
    drop(image);
    drop(dir);
}
fn assert_moved(path: &std::path::Path, before: &[u8], id: &str) {
    let mut image = SafeImage::open(path).unwrap();
    let layout = gpt::inspect(&mut image, 512).unwrap();
    let p = layout.partitions.iter().find(|p| p.id == id).unwrap();
    assert_eq!(p.first_lba, TARGET as u64);
    assert_eq!(p.last_lba, (TARGET + LENGTH - 1) as u64);
    let mut expected = before[START * SECTOR..(START + LENGTH) * SECTOR].to_vec();
    expected[28..32].copy_from_slice(&(TARGET as u32).to_le_bytes());
    expected[(LENGTH - 1) * SECTOR + 28..(LENGTH - 1) * SECTOR + 32]
        .copy_from_slice(&(TARGET as u32).to_le_bytes());
    assert_eq!(
        image
            .read_at((TARGET * SECTOR) as u64, expected.len())
            .unwrap(),
        expected
    );
    assert_eq!(
        image
            .read_at((12288 * SECTOR) as u64, 2048 * SECTOR)
            .unwrap(),
        before[12288 * SECTOR..14336 * SECTOR]
    );
}
#[test]
fn gpt_move_preserves_partition_guid_and_contents_and_is_repeatable() {
    let (dir, path, before, id) = fixture();
    let jobs = dir.path().join("job");
    fs::create_dir(&jobs).unwrap();
    transaction::prepare(&path, &jobs, 512, &id, TARGET as u64).unwrap();
    let result = transaction::execute(&path, &jobs).unwrap();
    assert!(result.gpt_verified);
    assert!(!result.physical_disk_validated);
    assert_moved(&path, &before, &id);
    transaction::execute(&path, &jobs).unwrap();
    assert_moved(&path, &before, &id);
}

#[test]
fn executable_worker_moves_right_then_left_and_requires_confirmation() {
    use std::process::Command;
    let (dir, path, before, id) = fixture();
    let binary = env!("CARGO_BIN_EXE_sysctrl-disk-engine");
    let job = dir.path().join("cli-job");
    fs::create_dir(&job).unwrap();
    let inspect = Command::new(binary)
        .args(["inspect-image", path.to_str().unwrap(), "512"])
        .output()
        .unwrap();
    assert!(
        inspect.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect.stderr)
    );
    let plan = Command::new(binary)
        .args([
            "plan-image-move",
            path.to_str().unwrap(),
            "512",
            &id,
            &TARGET.to_string(),
            job.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let refused = Command::new(binary)
        .args([
            "apply-image-job",
            path.to_str().unwrap(),
            job.to_str().unwrap(),
            "no",
        ])
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert_eq!(fs::read(&path).unwrap(), before);
    let apply = Command::new(binary)
        .args([
            "apply-image-job",
            path.to_str().unwrap(),
            job.to_str().unwrap(),
            "CONFIRM-IMAGE-WRITE",
        ])
        .output()
        .unwrap();
    assert!(
        apply.status.success(),
        "{}",
        String::from_utf8_lossy(&apply.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&apply.stdout).unwrap();
    assert_eq!(report["physical_disk_validated"], false);
    assert_moved(&path, &before, &id);
    // A second approved transaction on the same image moves back left, with
    // overlapping ranges and restored primary/backup NTFS hidden-sector fields.
    let second = dir.path().join("second-job");
    fs::create_dir(&second).unwrap();
    transaction::prepare(&path, &second, 512, &id, START as u64).unwrap();
    transaction::execute(&path, &second).unwrap();
    let mut image = SafeImage::open(&path).unwrap();
    let layout = gpt::inspect(&mut image, 512).unwrap();
    assert_eq!(
        layout
            .partitions
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .first_lba,
        START as u64
    );
    assert_eq!(
        image
            .read_at((START * SECTOR) as u64, LENGTH * SECTOR)
            .unwrap(),
        before[START * SECTOR..(START + LENGTH) * SECTOR]
    );
}
#[test]
fn every_metadata_interruption_can_resume_forward() {
    for stop in 1..=22 {
        let (dir, path, before, id) = fixture();
        let jobs = dir.path().join("job");
        fs::create_dir(&jobs).unwrap();
        transaction::prepare(&path, &jobs, 512, &id, TARGET as u64).unwrap();
        let mut n = 0;
        assert!(transaction::execute_with_checkpoint(&path, &jobs, |_| {
            n += 1;
            if n == stop {
                Err(EngineError::Interrupted("test crash".into()))
            } else {
                Ok(())
            }
        })
        .is_err());
        transaction::execute(&path, &jobs).unwrap();
        assert_moved(&path, &before, &id);
    }
}
#[test]
fn torn_metadata_is_repaired_from_durable_intent() {
    let (dir, path, before, id) = fixture();
    let jobs = dir.path().join("job");
    fs::create_dir(&jobs).unwrap();
    transaction::prepare(&path, &jobs, 512, &id, TARGET as u64).unwrap();
    assert!(transaction::execute_with_checkpoint(&path, &jobs, |at| {
        if at == CommitCheckpoint::MetadataWritten(5) {
            Err(EngineError::Interrupted("test crash".into()))
        } else {
            Ok(())
        }
    })
    .is_err());
    let mut bytes = fs::read(&path).unwrap();
    bytes[SECTOR..SECTOR + 71].fill(0x99);
    fs::write(&path, &bytes).unwrap();
    transaction::execute(&path, &jobs).unwrap();
    assert_moved(&path, &before, &id);
}
#[test]
fn rejects_metadata_corruption_protected_partition_and_overlap_before_copy() {
    let (_dir, path, before, id) = fixture();
    {
        let mut image = SafeImage::open(&path).unwrap();
        assert!(gpt::plan_move(&mut image, 512, &id, 10240).is_err());
        assert!(gpt::plan_move(&mut image, 512, &gpt::guid(&[2; 16]), 10240).is_err());
    }
    let mut bad = before.clone();
    bad[SECTOR + 16] ^= 1;
    fs::write(&path, &bad).unwrap();
    {
        let mut image = SafeImage::open(&path).unwrap();
        assert!(gpt::inspect(&mut image, 512).is_err());
    }
    assert_eq!(fs::read(path).unwrap(), bad);
}
#[test]
fn changed_image_is_rejected_before_data_move() {
    let (dir, path, mut bytes, id) = fixture();
    let jobs = dir.path().join("job");
    fs::create_dir(&jobs).unwrap();
    transaction::prepare(&path, &jobs, 512, &id, TARGET as u64).unwrap();
    bytes[START * SECTOR + 2048] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert!(transaction::execute(&path, &jobs).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}
