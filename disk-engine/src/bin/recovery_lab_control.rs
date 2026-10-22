//! Development-only normal-Windows controller for the isolated recovery fixture.
//! The actual recovery writes still use the WIM-bound production worker.
#[cfg(windows)]
mod native {
    use serde::{Deserialize, Serialize};
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };
    use sysctrl_disk_engine::{
        boot, copy, durable::Journal, gpt, job::*, recovery, windows_device::ReadOnlyDisk,
        windows_storage, MoveSpec,
    };
    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    const GIB: u64 = 1_073_741_824;
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Record {
        root: PathBuf,
        prepared: boot::Prepared,
        trust: Trust,
        expires_at_ms: u64,
    }
    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX)
    }
    fn save(path: &Path, value: &impl Serialize) -> Result<()> {
        copy::checked_path(path, true)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    }
    fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
        copy::checked_path(path, false)?;
        if fs::metadata(path)?.len() > 1_048_576 {
            return Err("Fixture JSON exceeds its input limit".into());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }
    fn context(allow_scheduled_default: bool) -> Result<boot::BootInfo> {
        let info = boot::describe()?;
        if !info.qemu
            || info.recovery
            || info.current_entry.is_none()
            || (!allow_scheduled_default
                && info.current_entry.as_deref() != Some(&info.default_entry))
        {
            return Err("Fixture control requires the running, default Windows installation in the disposable QEMU VM".into());
        }
        Ok(info)
    }
    fn approved(signed: &SignedJob, trust: &Trust) -> Result<VerifiedJob> {
        let approval = VerifiedJob::verify(signed, trust)?;
        let job = approval.job();
        if job.disk.serial.as_deref() != Some("SYSCTRL_LAB_WINDOWS")
            || job.disk.size != 64 * GIB
            || job.disk.logical_sector != 512
            || job.operations.len() > 8
        {
            return Err("Only the owned 64 GiB evaluation Windows fixture is allowed".into());
        }
        let store = windows_storage::inspect(&job.storage.disk_guid, None)?;
        if !store.qemu
            || store.recovery
            || store.disk.serial.as_deref() != Some("SYSCTRL_LAB_JOURNAL")
            || store.disk.size != 8 * GIB
            || !store.volumes.iter().any(|v| {
                v.partition.guid == job.storage.partition_guid
                    && v.partition.offset == job.storage.range.offset
                    && v.partition.size == job.storage.range.length
                    && v.filesystem.as_deref() == Some("NTFS")
                    && v.encryption == "unencrypted"
                    && v.health == "Healthy"
            })
        {
            return Err("Untouched evaluation journal storage changed or is unavailable".into());
        }
        Ok(approval)
    }
    fn before(approval: &VerifiedJob, info: &boot::BootInfo) -> Result<()> {
        let job = approval.job();
        if info.default_entry != job.boot.original_default
            || info.timeout != job.boot.original_timeout
        {
            return Err("Reviewed Windows boot preferences changed".into());
        }
        let snapshot = windows_storage::inspect(&job.disk.guid, None)?;
        if snapshot.disk != job.disk
            || !snapshot.qemu
            || snapshot.recovery
            || snapshot.offline
            || snapshot.read_only
        {
            return Err("Reviewed Windows disk state changed".into());
        }
        let mut disk = ReadOnlyDisk::open(snapshot.number)?;
        let layout = gpt::inspect(&mut disk, job.disk.logical_sector)?;
        if layout.partitions.len() != job.baseline.len()
            || job.baseline.iter().any(|p| {
                !layout.partitions.iter().any(|q| {
                    q.id == p.guid
                        && q.type_id == p.type_guid
                        && q.attributes == p.attributes
                        && q.first_lba * 512 == p.offset
                        && (q.last_lba - q.first_lba + 1) * 512 == p.size
                })
            })
        {
            return Err("Reviewed GPT identities or geometry changed".into());
        }
        // Check the first requested resize against actual allocation limits.
        // Subsequent grow limits depend on moves and are checked by the worker.
        if let Some(Operation::Resize {
            partition_guid,
            before_size,
            size,
            ..
        }) = job.operations.first()
        {
            let assessed = windows_storage::inspect(&job.disk.guid, Some(partition_guid))?;
            let v = assessed
                .volumes
                .iter()
                .find(|v| v.partition.guid == *partition_guid)
                .ok_or("Initial resize volume missing")?;
            if v.partition.size != *before_size
                || v.min_size.is_none_or(|min| *size < min)
                || v.max_size.is_none_or(|max| *size > max)
            {
                return Err("The initial resize is outside current NTFS allocation limits".into());
            }
        }
        Ok(())
    }
    fn read_record(directory: &Path) -> Result<(Record, VerifiedJob, Journal, recovery::Status)> {
        let completed = directory.join("lab-control.json");
        let record: Record = load(&if completed.exists() {
            completed
        } else {
            directory.join("lab-control-preparing.json")
        })?;
        let signed: SignedJob = load(&record.root.join("approved-job.json"))?;
        let stored_trust: Trust = load(&record.root.join("trust.json"))?;
        if serde_json::to_value(&stored_trust)? != serde_json::to_value(&record.trust)? {
            return Err("Protected trust and fixture index disagree".into());
        }
        let approval = approved(&signed, &record.trust)?;
        if record.root.to_string_lossy() != record.prepared.root
            || record.prepared.recovery_entry != approval.job().boot.recovery_entry
        {
            return Err("Prepared recovery identity changed".into());
        }
        let path = record.root.join("job.journal");
        if !path.is_file() {
            return Err("Existing confirmed recovery journal is mandatory".into());
        }
        let mut journal = Journal::open(&path)?;
        let state = recovery::load_existing(&approval, &mut journal)?;
        Ok((record, approval, journal, state))
    }
    pub fn run() -> Result<()> {
        let args = std::env::args().skip(1).collect::<Vec<_>>();
        let valid = match args.first().map(String::as_str) {
            Some("template") => args.len() == 4,
            Some("prepare") => args.len() == 5 && args[4] == "CONFIRM-QEMU-RECOVERY",
            Some("schedule" | "schedule-deferred" | "cancel") => args.len() == 3,
            Some("verify") => args.len() == 2,
            _ => false,
        };
        if !valid {
            return Err("Usage: template TARGET_GUID JOURNAL_GUID EMPTY_DIR | prepare JOB_DIR BASE_DIR WORKER CONFIRM-QEMU-RECOVERY | schedule|schedule-deferred|cancel JOB_DIR DIGEST | verify JOB_DIR".into());
        }
        let info = context(args[0] == "cancel")?;
        let _lease = sysctrl_disk_engine::system_lease::SystemLease::try_acquire()?;
        if args[0] == "template" && args.len() == 4 {
            let target = windows_storage::inspect(&args[1], None)?;
            let storage = windows_storage::inspect(&args[2], None)?;
            if target.disk.serial.as_deref() != Some("SYSCTRL_LAB_WINDOWS")
                || target.disk.size != 64 * GIB
                || target.disk.logical_sector != 512
                || storage.disk.serial.as_deref() != Some("SYSCTRL_LAB_JOURNAL")
                || storage.disk.size != 8 * GIB
                || target.disk.guid == storage.disk.guid
            {
                return Err(
                    "Only the original evaluation Windows/journal disks are valid template targets"
                        .into(),
                );
            }
            let output = Path::new(&args[3]);
            copy::checked_path(output, false)?;
            if fs::read_dir(output)?.next().is_some() {
                return Err("Template output must be a new empty directory".into());
            }
            let mut disk = ReadOnlyDisk::open(target.number)?;
            let layout = gpt::inspect(&mut disk, 512)?;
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
            drop(disk);
            let windows = baseline
                .iter()
                .find(|p| {
                    p.offset == GIB
                        && p.size == 40 * GIB
                        && p.type_guid == "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"
                })
                .ok_or("The original 40 GiB Windows partition at 1 GiB is absent")?;
            let winre = baseline
                .iter()
                .find(|p| {
                    p.offset == 41 * GIB
                        && p.size == GIB + GIB / 2
                        && p.type_guid == "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                })
                .ok_or("The original WinRE partition is absent")?;
            let store = storage
                .volumes
                .iter()
                .find(|v| {
                    v.filesystem.as_deref() == Some("NTFS")
                        && v.health == "Healthy"
                        && v.encryption == "unencrypted"
                })
                .ok_or("Healthy untouched journal volume unavailable")?;
            let id = sysctrl_disk_engine::review::random_id()?;
            let guid = |value: &str| {
                format!(
                    "{}-{}-{}-{}-{}",
                    &value[..8],
                    &value[8..12],
                    &value[12..16],
                    &value[16..20],
                    &value[20..]
                )
            };
            let entry = guid(&sysctrl_disk_engine::review::random_id()?);
            let created = guid(&sysctrl_disk_engine::review::random_id()?);
            let windows_guid = windows.guid.clone();
            let winre_guid = winre.guid.clone();
            let job = RecoveryJob {
                version: 1,
                job_id: id,
                execution_scope: "qemu_validation".into(),
                disk: target.disk,
                baseline,
                operations: vec![
                    Operation::Resize {
                        partition_guid: windows_guid.clone(),
                        offset: GIB,
                        before_size: 40 * GIB,
                        size: 39 * GIB,
                    },
                    Operation::Move {
                        partition_guid: winre_guid,
                        from: 41 * GIB,
                        to: 41 * GIB + GIB / 4,
                        size: GIB + GIB / 2,
                    },
                    Operation::Move {
                        partition_guid: windows_guid.clone(),
                        from: GIB,
                        to: 3 * GIB / 4,
                        size: 39 * GIB,
                    },
                    Operation::Resize {
                        partition_guid: windows_guid.clone(),
                        offset: 3 * GIB / 4,
                        before_size: 39 * GIB,
                        size: 40 * GIB + GIB / 2,
                    },
                    Operation::Create {
                        partition_guid: created,
                        offset: 43 * GIB,
                        size: GIB / 8,
                        label: "SYSCTRL_LAB_CREATED".into(),
                        drive_letter: None,
                    },
                ],
                storage: StorageLocation {
                    disk_guid: storage.disk.guid,
                    partition_guid: store.partition.guid.clone(),
                    range: Range {
                        offset: store.partition.offset,
                        length: store.partition.size,
                    },
                },
                boot: BootApproval {
                    recovery_entry: entry,
                    original_default: info.default_entry.clone(),
                    original_timeout: info.timeout,
                    windows_partition_guid: windows_guid,
                },
                acknowledged_backup_warning: true,
            };
            let (signed, trust) = sign(&job)?;
            let approval = approved(&signed, &trust)?;
            before(&approval, &info)?;
            save(&output.join("approved-job.json"), &signed)?;
            save(&output.join("trust.json"), &trust)?;
            println!(
                "{}",
                serde_json::json!({"template_created":true,"digest":approval.digest(),"operations":approval.job().operations,"scheduled":false})
            );
            return Ok(());
        }
        let directory = Path::new(&args[1]);
        copy::checked_path(directory, false)?;
        match args[0].as_str() {
            "prepare" if args.len() == 5 && args[4] == "CONFIRM-QEMU-RECOVERY" => {
                if directory.join("lab-control.json").exists() {
                    return Err("Use a fresh fixture job directory".into());
                }
                let signed: SignedJob = load(&directory.join("approved-job.json"))?;
                let trust: Trust = load(&directory.join("trust.json"))?;
                let approval = approved(&signed, &trust)?;
                before(&approval, &info)?;
                let prepared = boot::prepare(&approval, &trust, &args[2], &args[3])?;
                let root = PathBuf::from(&prepared.root);
                save(&root.join("approved-job.json"), &signed)?;
                save(&root.join("trust.json"), &trust)?;
                let mut journal = Journal::open(&root.join("job.journal"))?;
                let mut status = recovery::load_or_initialize(&approval, &mut journal)?;
                status.state = recovery::State::Preparing;
                journal.write(&status)?;
                journal.write(&status)?;
                // Persist an index before scratch allocation, so partial
                // preparation is discoverable and never silently rescheduled.
                let mut record = Record {
                    root: root.clone(),
                    prepared,
                    trust,
                    expires_at_ms: 0,
                };
                save(&directory.join("lab-control-preparing.json"), &record)?;
                for (index, op) in approval.job().operations.iter().enumerate() {
                    if let Operation::Move { from, to, size, .. } = op {
                        let step = root.join(format!("operation-{index:04}"));
                        fs::create_dir(&step)?;
                        copy::reserve_scratch(
                            &step.join("copy.scratch"),
                            &MoveSpec {
                                source_offset: *from,
                                target_offset: *to,
                                length: *size,
                                chunk_size: 1_048_576,
                            },
                        )?;
                    }
                }
                // Recovery preparation can exceed review expiry. Re-assess the
                // actual disk, then issue a fresh immutable fixture approval.
                before(&approval, &context(false)?)?;
                status.state = recovery::State::Prepared;
                journal.write(&status)?;
                journal.write(&status)?;
                record.expires_at_ms = now().saturating_add(600_000);
                save(&directory.join("lab-control.json"), &record)?;
                println!(
                    "{}",
                    serde_json::json!({"prepared":true,"digest":approval.digest(),"expires_at_ms":record.expires_at_ms,"physical_writes_enabled":false})
                );
            }
            "schedule" | "schedule-deferred" if args.len() == 3 => {
                let (record, approval, mut journal, mut status) = read_record(directory)?;
                if args[2] != approval.digest()
                    || record.expires_at_ms <= now()
                    || status.state != recovery::State::Prepared
                    || status.writes_started
                {
                    return Err("Exact unexpired prepared fixture digest is required".into());
                }
                before(&approval, &info)?;
                status.state = recovery::State::Scheduled;
                journal.write(&status)?;
                journal.write(&status)?;
                if let Err(error) = boot::schedule(&approval, &record.prepared) {
                    status.state = recovery::State::Failed;
                    status.error = Some(error.to_string());
                    journal.write(&status)?;
                    journal.write(&status)?;
                    return Err(error.into());
                }
                // Audit RunSynchronous must request reboot with its documented
                // return code, after the command has finished writing evidence.
                let deferred = args[0] == "schedule-deferred";
                if !deferred {
                    let exit = std::process::Command::new(
                        windows_storage::system_directory()?.join("shutdown.exe"),
                    )
                    .args(["/r", "/t", "5"])
                    .status()?;
                    if !exit.success() {
                        return Err("Recovery is scheduled, but Windows did not accept restart; preserve the job and boot state".into());
                    }
                }
                println!(
                    "{}",
                    serde_json::json!({"scheduled":true,"digest":approval.digest(),"restart_deferred":deferred})
                );
            }
            "cancel" if args.len() == 3 => {
                let (record, approval, mut journal, status) = read_record(directory)?;
                if args[2] != approval.digest()
                    || status.writes_started
                    || status.operation_index != 0
                    || info.current_entry.as_deref() != Some(&approval.job().boot.original_default)
                {
                    return Err("Exact fixture digest and an unstarted job in its original Windows installation are required to cancel".into());
                }
                boot::cancel(&approval, &record.prepared)?;
                recovery::cancel_before_execution(&mut journal, &approval)?;
                println!(
                    "{}",
                    serde_json::json!({"cancelled":true,"writes_started":false})
                );
            }
            "verify" if args.len() == 2 => {
                let (record, approval, mut journal, status) = read_record(directory)?;
                if status.state != recovery::State::AwaitingWindowsVerification {
                    return Err("Recovery has not reached verified Windows-startup handoff".into());
                }
                let snapshot = windows_storage::inspect(&approval.job().disk.guid, None)?;
                if snapshot.disk != approval.job().disk || !snapshot.qemu || snapshot.recovery {
                    return Err("Final Windows disk identity changed".into());
                }
                let mut disk = ReadOnlyDisk::open(snapshot.number)?;
                let layout = gpt::inspect(&mut disk, 512)?;
                if layout.partitions.len() != approval.projected().len()
                    || approval.projected().iter().any(|p| {
                        !layout.partitions.iter().any(|q| {
                            q.id == p.guid
                                && q.type_id == p.type_guid
                                && q.attributes == p.attributes
                                && q.first_lba * 512 == p.offset
                                && (q.last_lba - q.first_lba + 1) * 512 == p.size
                        })
                    })
                {
                    return Err("Final GPT differs from the approved projection".into());
                }
                for p in approval.projected() {
                    if matches!(
                        p.type_guid.as_str(),
                        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"
                            | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                    ) {
                        gpt::verify_ntfs_geometry(&mut disk, p.offset, p.size, 512)?;
                        let v = snapshot
                            .volumes
                            .iter()
                            .find(|v| v.partition.guid == p.guid)
                            .ok_or("Final NTFS volume missing")?;
                        if v.filesystem.as_deref() != Some("NTFS")
                            || v.health != "Healthy"
                            || v.encryption != "unencrypted"
                            || v.hibernated
                            || v.volume_size
                                .is_none_or(|size| size > p.size || p.size - size > 1_048_576)
                        {
                            return Err(
                                "Final NTFS state or size readback differs from approval".into()
                            );
                        }
                    }
                }
                drop(disk);
                boot::verify_online(&approval)?;
                for op in &approval.job().operations {
                    if let Operation::Create {
                        partition_guid,
                        label,
                        drive_letter,
                        ..
                    } = op
                    {
                        let p = approval
                            .projected()
                            .iter()
                            .find(|p| p.guid == *partition_guid)
                            .ok_or("Created partition missing")?;
                        let value: serde_json::Value =
                            windows_storage::invoke(&windows_storage::Request::FinalizeCreated {
                                disk_guid: approval.job().disk.guid.clone(),
                                partition_guid: partition_guid.clone(),
                                offset: p.offset,
                                size: p.size,
                                label: label.clone(),
                                drive_letter: drive_letter.clone(),
                            })?;
                        if value["verified"] != true {
                            return Err("Created-volume finalization did not verify".into());
                        }
                    }
                }
                boot::complete(&approval, &record.prepared)?;
                let state =
                    recovery::complete_after_windows_verification(&mut journal, &approval, true)?;
                save(
                    &directory.join("windows-verification.json"),
                    &serde_json::json!({"state":state,"boot_and_layout_verified":true,"file_content_verified_by_this_command":false,"physical_hardware_verified":false}),
                )?;
                println!(
                    "{}",
                    serde_json::json!({"boot_and_layout_verified":true,"physical_hardware_verified":false})
                );
            }
            _ => return Err("Unsupported fixture command or missing exact confirmation".into()),
        }
        Ok(())
    }
}
fn main() {
    #[cfg(windows)]
    if let Err(error) = native::run() {
        eprintln!("Windows recovery fixture stopped: {error}");
        std::process::exit(1)
    }
    #[cfg(not(windows))]
    {
        eprintln!("This development fixture requires the disposable Windows VM");
        std::process::exit(1)
    }
}
