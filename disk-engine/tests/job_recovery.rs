mod common;
use sysctrl_disk_engine::{durable::Journal, job::*};
fn approval() -> RecoveryJob {
    let disk = DiskIdentity {
        guid: "11111111-1111-1111-1111-111111111111".into(),
        size: 1024 * 1_048_576,
        logical_sector: 512,
        serial: Some("virtual-test".into()),
    };
    let p = Partition {
        guid: "22222222-2222-2222-2222-222222222222".into(),
        type_guid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into(),
        offset: 1_048_576,
        size: 300 * 1_048_576,
        attributes: 0,
    };
    let storage = Partition {
        guid: "33333333-3333-3333-3333-333333333333".into(),
        offset: 700 * 1_048_576,
        size: 200 * 1_048_576,
        ..p.clone()
    };
    RecoveryJob {
        version: 1,
        job_id: "a".repeat(32),
        execution_scope: "qemu_validation".into(),
        disk: disk.clone(),
        baseline: vec![p.clone(), storage.clone()],
        operations: vec![Operation::Move {
            partition_guid: p.guid.clone(),
            from: p.offset,
            to: 200 * 1_048_576,
            size: p.size,
        }],
        storage: StorageLocation {
            disk_guid: disk.guid,
            partition_guid: storage.guid,
            range: Range {
                offset: storage.offset,
                length: storage.size,
            },
        },
        boot: BootApproval {
            recovery_entry: "44444444-4444-4444-4444-444444444444".into(),
            original_default: "55555555-5555-5555-5555-555555555555".into(),
            original_timeout: 30,
            windows_partition_guid: p.guid,
        },
        acknowledged_backup_warning: true,
    }
}
#[test]
fn signatures_bind_job_key_identity_storage_and_every_operation() {
    let job = approval();
    let (signed, trust) = sign(&job).unwrap();
    let verified = VerifiedJob::verify(&signed, &trust).unwrap();
    assert_eq!(verified.projected()[0].offset, 200 * 1_048_576);
    let mut tampered = SignedJob {
        payload: signed.payload.replace("qemu_validation", "physical"),
        signature: signed.signature.clone(),
    };
    assert!(VerifiedJob::verify(&tampered, &trust).is_err());
    tampered.payload = signed.payload;
    tampered.signature = "00".repeat(64);
    assert!(VerifiedJob::verify(&tampered, &trust).is_err());
    let (_, other) = sign(&job).unwrap();
    let original = sign(&job).unwrap();
    assert!(VerifiedJob::verify(&original.0, &other).is_err());
    let mut other = trust.clone();
    other.job_id = "b".repeat(32);
    assert!(VerifiedJob::verify(&tampered, &other).is_err());
}
#[test]
fn verification_cli_is_read_only_and_rejects_tampered_or_malformed_approvals() {
    let directory = common::tempdir().unwrap();
    let approved_path = directory.path().join("approved.json");
    let trust_path = directory.path().join("trust.json");
    let (signed, trust) = sign(&approval()).unwrap();
    let bytes = serde_json::to_vec(&signed).unwrap();
    std::fs::write(&approved_path, &bytes).unwrap();
    std::fs::write(&trust_path, serde_json::to_vec(&trust).unwrap()).unwrap();
    let verify = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_sysctrl-disk-engine"))
            .arg("verify-job")
            .arg(&approved_path)
            .arg(&trust_path)
            .output()
            .unwrap()
    };
    let output = verify();
    assert!(output.status.success());
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["approval_verified"], true);
    assert_eq!(result["scheduled"], false);
    assert_eq!(result["digest"], trust.job_digest);
    assert_eq!(std::fs::read(&approved_path).unwrap(), bytes);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 2);
    let tampered = SignedJob {
        payload: signed.payload.replace("qemu_validation", "physical"),
        signature: signed.signature,
    };
    std::fs::write(&approved_path, serde_json::to_vec(&tampered).unwrap()).unwrap();
    assert!(!verify().status.success());
    std::fs::write(&approved_path, b"{}").unwrap();
    assert!(!verify().status.success());
}
#[test]
fn protected_storage_and_partition_types_never_receive_write_permission() {
    let mut job = approval();
    job.storage.range.offset = 250 * 1_048_576;
    assert!(job.validate().is_err());
    let mut job = approval();
    job.baseline[0].type_guid = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b".into();
    assert!(job.validate().is_err());
    let mut job = approval();
    job.execution_scope = "physical".into();
    assert!(sign(&job).is_err());
    let mut job = approval();
    job.acknowledged_backup_warning = false;
    assert!(sign(&job).is_err());
}
#[test]
fn redundant_recovery_records_survive_one_torn_slot_and_refuse_both() {
    let dir = common::tempdir().unwrap();
    let path = dir.path().join("state.journal");
    let mut journal = Journal::open(&path).unwrap();
    journal.initialize(&vec![1u32]).unwrap();
    journal.write(&vec![2u32]).unwrap();
    drop(journal);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[..200].fill(0x17);
    std::fs::write(&path, &bytes).unwrap();
    let mut journal = Journal::open(&path).unwrap();
    assert_eq!(journal.read::<Vec<u32>>().unwrap(), Some(vec![1]));
    drop(journal);
    bytes[1024 * 1024..1024 * 1024 + 200].fill(0x19);
    std::fs::write(&path, bytes).unwrap();
    assert!(Journal::open(&path).unwrap().read::<Vec<u32>>().is_err());
}
#[test]
fn numeric_overflows_ambiguous_guids_and_overlap_are_rejected() {
    let mut job = approval();
    job.operations[0] = Operation::Move {
        partition_guid: job.baseline[0].guid.clone(),
        from: 1_048_576,
        to: u64::MAX,
        size: 300 * 1_048_576,
    };
    assert!(job.validate().is_err());
    let mut job = approval();
    job.baseline[1].guid = job.baseline[0].guid.clone();
    assert!(job.validate().is_err());
    assert!(unhex::<32>(&"é".repeat(32)).is_err());
    assert!(!Range {
        offset: u64::MAX,
        length: 1
    }
    .contains(u64::MAX, 1));
}
