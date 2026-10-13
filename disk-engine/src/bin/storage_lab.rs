//! Development-only real-NTFS fixture runner. Never shipped with the app.
//! Accepts only labelled disposable QEMU disks; no Windows boot claims.
#[cfg(windows)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;
    use sysctrl_disk_engine::{
        copy,
        durable::Journal,
        gpt,
        job::*,
        recovery::{self, Backend, Status},
        windows_device::{self, ReadOnlyDisk},
        windows_storage,
        windows_worker::LabStorageBackend,
        EngineError, MoveSpec,
    };
    windows_device::require_recovery_storage_policy()?;
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["probe-blank"] {
        windows_device::require_blank_storage_lab_disk()?;
        println!("Disposable 8 GiB data disk is blank.");
        return Ok(());
    }
    if args.len() != 4 || args[0] != "run" || args[3] != "CONFIRM-DISPOSABLE-FIXTURE" {
        return Err("Usage: probe-blank | run TARGET_DISK_GUID JOURNAL_DISK_GUID CONFIRM-DISPOSABLE-FIXTURE".into());
    }
    let _lease = sysctrl_disk_engine::system_lease::SystemLease::try_acquire()?;
    let target = windows_storage::inspect(&args[1], None)?;
    let storage = windows_storage::inspect(&args[2], None)?;
    if !target.qemu
        || !target.recovery
        || target.number != 0
        || target.disk.size != 8 * 1024_u64.pow(3)
        || target.disk.serial.as_deref() != Some("SYSCTRL_LAB_DATA")
        || target.disk.logical_sector != 512
        || target.offline
        || target.read_only
        || storage.disk.serial.as_deref() != Some("SYSCTRL_LAB_SCRATCH")
        || storage.disk.size != 4 * 1024_u64.pow(3)
        || storage.offline
        || storage.read_only
        || storage.disk.guid == target.disk.guid
    {
        return Err(
            "Storage fixture requires the owned online 8 GiB data and separate 4 GiB journal disks"
                .into(),
        );
    }
    let mib = 1_048_576u64;
    let data = target
        .volumes
        .iter()
        .find(|v| {
            v.partition.offset == 512 * mib
                && v.partition.size == 512 * mib
                && v.filesystem.as_deref() == Some("NTFS")
        })
        .ok_or("The exact initial NTFS fixture geometry is absent")?;
    let assessed = windows_storage::inspect(&target.disk.guid, Some(&data.partition.guid))?;
    if assessed.disk != target.disk {
        return Err("Fixture disk changed during allocation-limit assessment".into());
    }
    let minimum = assessed
        .volumes
        .iter()
        .find(|v| v.partition.guid == data.partition.guid)
        .and_then(|v| v.min_size)
        .ok_or("The actual NTFS shrink minimum is unavailable")?;
    let smaller = minimum
        .checked_add(8 * mib)
        .ok_or("Shrink boundary overflow")?
        .div_ceil(mib)
        .checked_mul(mib)
        .ok_or("Shrink alignment overflow")?
        .max(256 * mib);
    if smaller >= 512 * mib {
        return Err(format!("The NTFS fixture cannot shrink under its measured minimum {minimum}; no allocation limit is bypassed").into());
    }
    println!("Measured NTFS minimum: {minimum} bytes; fixture shrink target: {smaller} bytes.");
    let journal_volume = storage
        .volumes
        .iter()
        .find(|v| v.filesystem.as_deref() == Some("NTFS"))
        .ok_or("Untouched journal NTFS volume absent")?;
    let letter = journal_volume
        .drive_letter
        .as_deref()
        .ok_or("Journal access letter absent")?;
    if letter.len() != 1 || !letter.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("Invalid journal drive letter".into());
    }
    let mount = format!("{letter}:/");
    let root = Path::new(&mount).join("SysCtrlStorageLab");
    if root.exists() {
        return Err("Use a fresh virtual-disk overlay; fixture evidence already exists".into());
    }
    std::fs::create_dir(&root)?;
    let mut raw = ReadOnlyDisk::open(target.number)?;
    let layout = gpt::inspect(&mut raw, 512)?;
    let baseline = layout
        .partitions
        .iter()
        .map(|p| Partition {
            guid: p.id.clone(),
            type_guid: p.type_id.clone(),
            offset: p.first_lba * 512,
            size: (p.last_lba - p.first_lba + 1) * 512,
            attributes: p.attributes,
        })
        .collect::<Vec<_>>();
    drop(raw);
    let id = data.partition.guid.clone();
    let new_id = "12345678-1234-4567-8123-123456789abc".to_owned();
    let fixture = RecoveryJob {
        version: 1,
        job_id: "e".repeat(32),
        execution_scope: "qemu_validation".into(),
        disk: target.disk,
        baseline,
        operations: vec![
            Operation::Resize {
                partition_guid: id.clone(),
                offset: 512 * mib,
                before_size: 512 * mib,
                size: smaller,
            },
            Operation::Move {
                partition_guid: id.clone(),
                from: 512 * mib,
                to: 513 * mib,
                size: smaller,
            },
            Operation::Move {
                partition_guid: id.clone(),
                from: 513 * mib,
                to: 512 * mib,
                size: smaller,
            },
            Operation::Move {
                partition_guid: id.clone(),
                from: 512 * mib,
                to: 256 * mib,
                size: smaller,
            },
            Operation::Resize {
                partition_guid: id.clone(),
                offset: 256 * mib,
                before_size: smaller,
                size: 512 * mib,
            },
            Operation::Create {
                partition_guid: new_id,
                offset: 1024 * mib,
                size: 128 * mib,
                label: "SYSCTRL_LAB_CREATED".into(),
                drive_letter: None,
            },
        ],
        storage: StorageLocation {
            disk_guid: storage.disk.guid,
            partition_guid: journal_volume.partition.guid.clone(),
            range: Range {
                offset: journal_volume.partition.offset,
                length: journal_volume.partition.size,
            },
        },
        boot: BootApproval {
            recovery_entry: "11111111-2222-3333-4444-555555555555".into(),
            original_default: "11111111-2222-3333-4444-666666666666".into(),
            original_timeout: 0,
            windows_partition_guid: id,
        },
        acknowledged_backup_warning: true,
    };
    let (signed, trust) = sign(&fixture)?;
    fn persist_json(
        path: &Path,
        value: &impl serde::Serialize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;
        copy::checked_path(path, true)?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    }
    persist_json(&root.join("approved-job.json"), &signed)?;
    persist_json(&root.join("trust.json"), &trust)?;
    persist_json(
        &root.join("filesystem-limit-probe.json"),
        &serde_json::json!({"minimum":minimum,"approved_shrink_target":smaller}),
    )?;
    let initial_bindings = serde_json::json!({
        "data": windows_device::volume_nt_device_path(data.path.as_deref().ok_or("Data volume path absent")?)?,
        "journal": windows_device::volume_nt_device_path(journal_volume.path.as_deref().ok_or("Journal volume path absent")?)?,
    });
    persist_json(
        &root.join("initial-volume-bindings.json"),
        &initial_bindings,
    )?;
    let approval = VerifiedJob::verify(&signed, &trust)?;
    for (index, operation) in fixture.operations.iter().enumerate() {
        if let Operation::Move { from, to, size, .. } = operation {
            let directory = root.join(format!("operation-{index:04}"));
            std::fs::create_dir(&directory)?;
            copy::reserve_scratch(
                &directory.join("copy.scratch"),
                &MoveSpec {
                    source_offset: *from,
                    target_offset: *to,
                    length: *size,
                    chunk_size: 1_048_576,
                },
            )?;
        }
    }
    // This deliberately excludes Windows boot verification. The report is
    // storage-only evidence; the production worker still requires real boot.
    struct FixtureBackend(LabStorageBackend);
    impl Backend for FixtureBackend {
        fn preflight(&mut self, a: &VerifiedJob, s: &Status) -> Result<(), EngineError> {
            self.0.preflight_storage(a, s)
        }
        fn execute(
            &mut self,
            a: &VerifiedJob,
            op: &Operation,
            s: &mut Status,
            j: &mut Journal,
        ) -> Result<recovery::OperationResult, EngineError> {
            self.0.execute(a, op, s, j)
        }
        fn verify_final(&mut self, a: &VerifiedJob) -> Result<(), EngineError> {
            self.0.verify_storage_final(a)
        }
        fn restore_normal_boot(&mut self, _: &VerifiedJob) -> Result<(), EngineError> {
            Ok(())
        }
    }
    let mut journal = Journal::open(&root.join("job.journal"))?;
    let mut state = recovery::load_or_initialize(&approval, &mut journal)?;
    state.state = recovery::State::Scheduled;
    journal.write(&state)?;
    journal.write(&state)?;
    println!("STORAGE_FIXTURE_START: six real NTFS/GPT operations; no installed Windows or boot modification.");
    let state = recovery::run(
        &approval,
        &mut journal,
        &mut FixtureBackend(LabStorageBackend::new(root.clone())),
        false,
    )?;
    let report = serde_json::json!({ "storage_verified": true, "windows_boot_verified": false,
        "operations": state.results, "disk": fixture.disk, "projected": approval.projected() });
    persist_json(&root.join("storage-report.json"), &report)?;
    println!("{}", report);
    Ok(())
}
fn main() {
    #[cfg(windows)]
    if let Err(error) = run() {
        eprintln!("Storage fixture stopped: {error}");
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    {
        eprintln!("The storage fixture requires the disposable Windows PE VM.");
        std::process::exit(1);
    }
}
