#[cfg(windows)]
mod native {
    use crate::{
        boot,
        durable::Journal,
        gpt,
        job::{Operation, VerifiedJob},
        provider::BlockDevice,
        recovery::{Backend, OperationResult, Status},
        transaction,
        windows_device::{ReadOnlyDisk, WindowsDisk},
        windows_storage::{self, Request, Snapshot},
        EngineError,
    };
    use serde::Deserialize;
    use std::{
        fs,
        path::{Path, PathBuf},
    };
    fn bad(s: impl Into<String>) -> EngineError {
        EngineError::RecoveryRequired(s.into())
    }
    #[derive(Deserialize)]
    struct Readback {
        verified: bool,
        message: String,
    }
    pub struct WindowsBackend {
        root: PathBuf,
        #[cfg(feature = "recovery-lab")]
        lab_checkpoint: Option<Box<dyn FnMut(usize, transaction::CommitCheckpoint)>>,
    }
    impl WindowsBackend {
        pub fn new(root: PathBuf) -> Self {
            Self {
                root,
                #[cfg(feature = "recovery-lab")]
                lab_checkpoint: None,
            }
        }
        /// Development-only observer; omitted from normal worker/app builds.
        #[cfg(feature = "recovery-lab")]
        pub fn set_lab_checkpoint(
            &mut self,
            observer: impl FnMut(usize, transaction::CommitCheckpoint) + 'static,
        ) {
            self.lab_checkpoint = Some(Box::new(observer));
        }
        fn snapshot(&self, approval: &VerifiedJob) -> Result<Snapshot, EngineError> {
            let snapshot = windows_storage::inspect(&approval.job().disk.guid, None)?;
            if snapshot.disk != approval.job().disk || !snapshot.recovery || !snapshot.qemu {
                return Err(bad("Approved recovery VM or disk identity changed"));
            }
            Ok(snapshot)
        }
        fn writable_recovery_policy(&self, approval: &VerifiedJob) -> Result<(), EngineError> {
            let snapshot = self.snapshot(approval)?;
            if snapshot.read_only {
                let result: Readback =
                    windows_storage::invoke(&Request::ClearRecoveryPolicyReadonly {
                        disk_guid: approval.job().disk.guid.clone(),
                        expected_disk: approval.job().disk.clone(),
                    })?;
                if !result.verified {
                    return Err(bad(result.message));
                }
            }
            Ok(())
        }
        fn step_directory(&self, index: usize) -> Result<PathBuf, EngineError> {
            let path = self.root.join(format!("operation-{index:04}"));
            if !path.exists() {
                fs::create_dir(&path)?;
            }
            crate::copy::checked_path(&path, false)?;
            Ok(path)
        }
        fn refresh(&self, approval: &VerifiedJob) -> Result<(), EngineError> {
            // Raw GPT commits do not establish that Windows' cached partition
            // offsets changed. Refresh and compare while still offline, before
            // any NTFS filesystem can be mounted at an obsolete address.
            let disk = WindowsDisk::open(approval)?;
            disk.refresh_partition_cache()?;
            drop(disk);
            let response: Readback = windows_storage::invoke(&Request::Refresh {
                disk_guid: approval.job().disk.guid.clone(),
            })?;
            if !response.verified {
                return Err(bad(response.message));
            }
            let snapshot = self.snapshot(approval)?;
            let mut raw = ReadOnlyDisk::open(snapshot.number)?;
            let layout = gpt::inspect(&mut raw, snapshot.disk.logical_sector)?;
            if layout.partitions.len() != snapshot.volumes.len()
                || layout.partitions.iter().any(|p| {
                    !snapshot.volumes.iter().any(|v| {
                        v.partition.guid == p.id
                            && v.partition.type_guid == p.type_id
                            && v.partition.offset == p.first_lba * u64::from(layout.sector_size)
                            && v.partition.size
                                == (p.last_lba - p.first_lba + 1) * u64::from(layout.sector_size)
                    })
                })
            {
                return Err(bad("Windows cached partition geometry does not match verified GPT after refresh. The target remains offline; do not mount it."));
            }
            drop(raw);
            self.online(approval)?;
            Ok(())
        }
        fn online(&self, approval: &VerifiedJob) -> Result<(), EngineError> {
            self.writable_recovery_policy(approval)?;
            let result: Readback = windows_storage::invoke(&Request::Online {
                disk_guid: approval.job().disk.guid.clone(),
                mount_partition_guids: approval
                    .projected()
                    .iter()
                    .filter(|p| {
                        matches!(
                            p.type_guid.as_str(),
                            "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"
                                | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                        )
                    })
                    .map(|p| p.guid.clone())
                    .collect(),
            })?;
            if !result.verified {
                return Err(bad(result.message));
            }
            Ok(())
        }
        fn offline(&self, approval: &VerifiedJob) -> Result<(), EngineError> {
            self.writable_recovery_policy(approval)?;
            let result: Readback = windows_storage::invoke(&Request::Offline {
                disk_guid: approval.job().disk.guid.clone(),
            })?;
            if !result.verified {
                return Err(bad(result.message));
            }
            Ok(())
        }
        fn check_volume(&self, approval: &VerifiedJob, id: &str) -> Result<(), EngineError> {
            let snapshot = self.snapshot(approval)?;
            let v = snapshot
                .volumes
                .iter()
                .find(|v| v.partition.guid == id)
                .ok_or_else(|| bad("Affected NTFS volume missing"))?;
            if v.filesystem.as_deref() != Some("NTFS")
                || v.health != "Healthy"
                || v.encryption != "unencrypted"
                || v.hibernated
                || !crate::windows_device::volume_is_clean(
                    v.path
                        .as_deref()
                        .ok_or_else(|| bad("Affected volume path missing"))?,
                )?
            {
                return Err(bad(
                    "Affected NTFS volume is dirty, unhealthy, encrypted or hibernated",
                ));
            }
            Ok(())
        }
    }
    impl WindowsBackend {
        pub fn preflight_storage(
            &mut self,
            approval: &VerifiedJob,
            status: &Status,
        ) -> Result<(), EngineError> {
            if approval.job().storage.disk_guid == approval.job().disk.guid {
                return Err(bad("Same-disk raw checkpoint storage is not implemented. This VM milestone requires an untouched separate internal disk or optional USB."));
            }
            let mut snapshot = self.snapshot(approval)?;
            let mut expected = approval.job().baseline.clone();
            for operation in &approval.job().operations[..status.operation_index] {
                match operation {
                    Operation::Resize {
                        partition_guid,
                        size,
                        ..
                    } => {
                        expected
                            .iter_mut()
                            .find(|p| p.guid == *partition_guid)
                            .ok_or_else(|| bad("Verified resize identity missing"))?
                            .size = *size
                    }
                    Operation::Move {
                        partition_guid, to, ..
                    } => {
                        expected
                            .iter_mut()
                            .find(|p| p.guid == *partition_guid)
                            .ok_or_else(|| bad("Verified move identity missing"))?
                            .offset = *to
                    }
                    Operation::Create {
                        partition_guid,
                        offset,
                        size,
                        ..
                    } => expected.push(crate::job::Partition {
                        guid: partition_guid.clone(),
                        type_guid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into(),
                        offset: *offset,
                        size: *size,
                        attributes: 0,
                    }),
                }
            }
            if status.active_move.is_some()
                || (status.active_create.is_some() && !status.creation_metadata_verified)
            {
                if !snapshot.offline {
                    return Err(bad("An unfinished raw operation must remain offline; the prepared image's OfflineAll policy was not applied."));
                }
                return Ok(());
            }
            // Before remounting, validate reciprocal GPT and all unaffected
            // geometry. Only an in-progress resize may already have its new size.
            let mut raw = ReadOnlyDisk::open(snapshot.number)?;
            let layout = gpt::inspect(&mut raw, snapshot.disk.logical_sector)?;
            if status.creation_metadata_verified {
                if let Some(Operation::Create {
                    partition_guid,
                    offset,
                    size,
                    ..
                }) = approval.job().operations.get(status.operation_index)
                {
                    expected.push(crate::job::Partition {
                        guid: partition_guid.clone(),
                        type_guid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into(),
                        offset: *offset,
                        size: *size,
                        attributes: 0,
                    });
                }
            }
            if layout.partitions.len() != expected.len()
                || expected.iter().any(|p| {
                    !layout.partitions.iter().any(|q| {
                        let approved_size = if status.writes_started {
                            if let Some(Operation::Resize {
                                partition_guid,
                                size,
                                ..
                            }) = approval.job().operations.get(status.operation_index)
                            {
                                if *partition_guid == p.guid {
                                    Some(*size)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        q.id == p.guid
                            && q.type_id == p.type_guid
                            && q.attributes == p.attributes
                            && q.first_lba * u64::from(layout.sector_size) == p.offset
                            && ((q.last_lba - q.first_lba + 1) * u64::from(layout.sector_size)
                                == p.size
                                || approved_size
                                    == Some(
                                        (q.last_lba - q.first_lba + 1)
                                            * u64::from(layout.sector_size),
                                    ))
                    })
                })
            {
                return Err(bad(
                    "Recovery layout differs from the approved before/after geometry",
                ));
            }
            for p in &layout.partitions {
                if !matches!(
                    p.type_id.as_str(),
                    "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                ) {
                    continue;
                }
                // An owned creation can still be RAW. Its durable GPT intent
                // is checked above and the formatter refuses foreign data.
                if status.creation_metadata_verified
                    && matches!(
                        approval.job().operations.get(status.operation_index),
                        Some(Operation::Create { partition_guid, .. }) if partition_guid == &p.id
                    )
                {
                    continue;
                }
                let sector = u64::from(layout.sector_size);
                let offset = p.first_lba * sector;
                let partition_size = (p.last_lba - p.first_lba + 1) * sector;
                let mut candidates = vec![];
                if status.writes_started {
                    if let Some(Operation::Resize {
                        partition_guid,
                        before_size,
                        size,
                        ..
                    }) = approval.job().operations.get(status.operation_index)
                    {
                        if partition_guid == &p.id {
                            // An interrupted shrink can have a valid smaller
                            // filesystem inside the old partition, or a grow
                            // can have its old filesystem inside the new one.
                            // Never mount a filesystem larger than its region.
                            candidates.extend([*before_size, *size]);
                        }
                    }
                }
                gpt::verify_ntfs_mount_boundary(
                    &mut raw,
                    offset,
                    partition_size,
                    layout.sector_size,
                    &candidates,
                )?;
            }
            drop(raw);
            if snapshot.offline {
                self.online(approval)?;
                snapshot = self.snapshot(approval)?;
            }
            if !snapshot.recovery || !snapshot.qemu {
                return Err(bad("Recovery context changed"));
            }
            Ok(())
        }
    }
    impl Backend for WindowsBackend {
        fn preflight(
            &mut self,
            approval: &VerifiedJob,
            status: &Status,
        ) -> Result<(), EngineError> {
            self.preflight_storage(approval, status)?;
            // Read Windows boot files before the first write. Final verification
            // also checks registered recovery and boot references after all steps.
            if !status.writes_started {
                let response: Readback = windows_storage::invoke(&Request::VerifyBoot {
                    disk_guid: approval.job().disk.guid.clone(),
                    windows_partition_guid: approval.job().boot.windows_partition_guid.clone(),
                })?;
                if !response.verified {
                    return Err(bad(response.message));
                }
            }
            Ok(())
        }
        fn execute(
            &mut self,
            approval: &VerifiedJob,
            operation: &Operation,
            status: &mut Status,
            journal: &mut Journal,
        ) -> Result<OperationResult, EngineError> {
            let index = status.operation_index;
            let directory = self.step_directory(index)?;
            let action = match operation {
                Operation::Resize {
                    before_size, size, ..
                } if size < before_size => "Shrink a partition",
                Operation::Resize { .. } => "Expand a partition",
                Operation::Move { .. } => "Move a partition",
                Operation::Create { .. } => "Create an NTFS partition",
            };
            println!(
                "Step {} of {}: {action}",
                index + 1,
                approval.job().operations.len()
            );
            let message = match operation {
                Operation::Resize {
                    partition_guid,
                    offset,
                    before_size,
                    size,
                } => {
                    self.check_volume(approval, partition_guid)?;
                    let result: Readback = windows_storage::invoke(&Request::Resize {
                        disk_guid: approval.job().disk.guid.clone(),
                        partition_guid: partition_guid.clone(),
                        offset: *offset,
                        before_size: *before_size,
                        size: *size,
                    })?;
                    if !result.verified {
                        return Err(bad(result.message));
                    }
                    result.message
                }
                Operation::Move {
                    partition_guid,
                    from,
                    to,
                    size,
                } => {
                    if status.active_move.is_none() {
                        self.check_volume(approval, partition_guid)?;
                    }
                    self.offline(approval)?;
                    let mut disk = WindowsDisk::open(approval)?;
                    let plan = if let Some(plan) = &status.active_move {
                        plan.clone()
                    } else {
                        let plan = gpt::plan_move(
                            &mut disk,
                            approval.job().disk.logical_sector,
                            partition_guid,
                            to / u64::from(approval.job().disk.logical_sector),
                        )?;
                        if plan.spec.source_offset != *from || plan.spec.length != *size {
                            return Err(bad("Move source no longer matches approved geometry"));
                        }
                        status.active_move = Some(plan.clone());
                        journal.write(status)?;
                        journal.write(status)?;
                        plan
                    };
                    if plan.partition_id != *partition_guid
                        || plan.spec.source_offset != *from
                        || plan.spec.target_offset != *to
                        || plan.spec.length != *size
                    {
                        return Err(bad("Persisted move intent differs from approved operation"));
                    }
                    let result = transaction::execute_provider(
                        &mut disk,
                        &directory,
                        &plan,
                        |checkpoint| {
                            #[cfg(feature = "recovery-lab")]
                            if let Some(observer) = &mut self.lab_checkpoint {
                                observer(index, checkpoint);
                            }
                            match checkpoint {
                                transaction::CommitCheckpoint::CopyProgress {
                                    completed,
                                    total,
                                } => {
                                    let percent =
                                        u128::from(completed) * 100 / u128::from(total.max(1));
                                    print!(
                                        "\rMoving data: {percent}% verified ({} of {} MiB)   ",
                                        completed / 1_048_576,
                                        total.div_ceil(1_048_576)
                                    );
                                    use std::io::Write;
                                    std::io::stdout().flush()?;
                                }
                                transaction::CommitCheckpoint::DataVerified => {
                                    println!("\nCopied data verified. Checking partition records…")
                                }
                                _ => {}
                            }
                            Ok(())
                        },
                    )?;
                    if !result.data_verified
                        || !result.gpt_verified
                        || !result.ntfs_boot_records_verified
                    {
                        return Err(bad("Move verification incomplete"));
                    }
                    drop(disk);
                    self.refresh(approval)?;
                    "Partition data, boot records and GPT verified.".into()
                }
                Operation::Create {
                    partition_guid,
                    offset,
                    size,
                    label,
                    drive_letter,
                } => {
                    let snapshot = self.snapshot(approval)?;
                    let existing = snapshot
                        .volumes
                        .iter()
                        .find(|v| v.partition.guid == *partition_guid);
                    if existing.is_some() && status.active_create.is_none() {
                        return Err(bad(
                            "Creation target already exists without durable creation intent",
                        ));
                    }
                    if !status.creation_metadata_verified {
                        self.offline(approval)?;
                        let mut disk = WindowsDisk::open(approval)?;
                        let plan = if let Some(plan) = &status.active_create {
                            plan.clone()
                        } else {
                            let plan = gpt::plan_create(
                                &mut disk,
                                approval.job().disk.logical_sector,
                                partition_guid,
                                *offset,
                                *size,
                                label,
                            )?;
                            status.active_create = Some(plan.clone());
                            journal.write(status)?;
                            journal.write(status)?;
                            plan
                        };
                        if plan.partition_id != *partition_guid
                            || plan.offset != *offset
                            || plan.size != *size
                            || plan.image != *disk.identity()
                        {
                            return Err(bad(
                                "Persisted creation intent differs from approved operation",
                            ));
                        }
                        transaction::apply_metadata(
                            &mut disk,
                            &plan.patches,
                            &plan.original_sha256,
                            |_| Ok(()),
                        )?;
                        let layout = gpt::inspect(&mut disk, approval.job().disk.logical_sector)?;
                        if !layout.partitions.iter().any(|p| {
                            p.id == *partition_guid
                                && p.first_lba * u64::from(approval.job().disk.logical_sector)
                                    == *offset
                                && (p.last_lba - p.first_lba + 1)
                                    * u64::from(approval.job().disk.logical_sector)
                                    == *size
                        }) {
                            return Err(bad("New GPT entry readback mismatch"));
                        }
                        drop(disk);
                        status.creation_metadata_verified = true;
                        journal.write(status)?;
                        journal.write(status)?;
                        self.refresh(approval)?;
                    } else if !status.writes_started || status.active_create.is_none() {
                        return Err(bad(
                            "An unrelated existing partition cannot be formatted as a retry",
                        ));
                    }
                    self.online(approval)?;
                    let result: Readback = windows_storage::invoke(&Request::FormatCreated {
                        disk_guid: approval.job().disk.guid.clone(),
                        partition_guid: partition_guid.clone(),
                        offset: *offset,
                        size: *size,
                        label: label.clone(),
                        drive_letter: drive_letter.clone(),
                    })?;
                    if !result.verified {
                        return Err(bad(result.message));
                    }
                    result.message
                }
            };
            println!("Step {}: {message}", index + 1);
            Ok(OperationResult {
                index,
                verified: true,
                message,
            })
        }
        fn verify_final(&mut self, approval: &VerifiedJob) -> Result<(), EngineError> {
            self.verify_storage_final(approval)?;
            boot::verify(approval)
        }
        fn restore_normal_boot(&mut self, approval: &VerifiedJob) -> Result<(), EngineError> {
            boot::restore(approval)
        }
    }
    impl WindowsBackend {
        pub fn verify_storage_final(&mut self, approval: &VerifiedJob) -> Result<(), EngineError> {
            let snapshot = self.snapshot(approval)?;
            let mut disk = ReadOnlyDisk::open(snapshot.number)?;
            let layout = gpt::inspect(&mut disk, snapshot.disk.logical_sector)?;
            if layout.partitions.len() != approval.projected().len()
                || approval.projected().iter().any(|p| {
                    !layout.partitions.iter().any(|q| {
                        q.id == p.guid
                            && q.type_id == p.type_guid
                            && q.first_lba * u64::from(layout.sector_size) == p.offset
                            && (q.last_lba - q.first_lba + 1) * u64::from(layout.sector_size)
                                == p.size
                            && q.attributes == p.attributes
                    })
                })
            {
                return Err(bad(
                    "Final GPT identities, attributes or geometry differ from approved layout",
                ));
            }
            for p in approval.projected() {
                if matches!(
                    p.type_guid.as_str(),
                    "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "de94bba4-06d1-4d40-a16a-bfd50179d6ac"
                ) {
                    gpt::verify_ntfs_geometry(
                        &mut disk,
                        p.offset,
                        p.size,
                        approval.job().disk.logical_sector,
                    )?;
                    let v = snapshot
                        .volumes
                        .iter()
                        .find(|v| v.partition.guid == p.guid)
                        .ok_or_else(|| bad("Final volume is absent"))?;
                    if v.filesystem.as_deref() != Some("NTFS")
                        || v.health != "Healthy"
                        || v.encryption != "unencrypted"
                        || v.hibernated
                        || !crate::windows_device::volume_is_clean(
                            v.path
                                .as_deref()
                                .ok_or_else(|| bad("Final volume path missing"))?,
                        )?
                    {
                        return Err(bad("Final NTFS health or encryption verification failed"));
                    }
                }
            }
            Ok(())
        }
    }
    pub fn run_from_prepared_image(retry: bool) -> Result<Status, EngineError> {
        let _lease = crate::system_lease::SystemLease::try_acquire()?;
        crate::windows_device::require_recovery_storage_policy()?;
        let trust_path = windows_storage::system_directory()?.join("SysCtrl/trust.json");
        let trust: crate::job::Trust = serde_json::from_slice(&fs::read(&trust_path)?)
            .map_err(|_| bad("Prepared image trust record is invalid"))?;
        // Locate storage from the WIM's trusted coordinates, before reading any
        // untrusted job data. A skeleton cannot grant device write permission.
        let root = trusted_storage_root(&trust)?;
        let signed: crate::job::SignedJob =
            serde_json::from_slice(&fs::read(root.join("approved-job.json"))?)
                .map_err(|_| bad("Approved recovery job is unreadable"))?;
        let approval = VerifiedJob::verify(&signed, &trust)?;
        let located = PathBuf::from(boot::locate_storage(&approval)?);
        if root != located {
            return Err(bad("Recovered storage path differs from prepared trust"));
        }
        let mut journal = Journal::open(&root.join("job.journal"))?;
        let persisted: Status = journal.read()?.ok_or_else(|| {
            bad("Scheduling evidence is missing; a prepared image alone cannot authorize execution")
        })?;
        if !matches!(
            persisted.state,
            crate::recovery::State::Scheduled
                | crate::recovery::State::Running
                | crate::recovery::State::Interrupted
                | crate::recovery::State::Failed
                | crate::recovery::State::AwaitingWindowsVerification
        ) {
            return Err(bad("This job was not confirmed and scheduled, or has already finished. No disk operation can start."));
        }
        let mut backend = WindowsBackend::new(root);
        let status = crate::recovery::run(&approval, &mut journal, &mut backend, retry)?;
        println!(
            "{}",
            serde_json::to_string(&status).map_err(|e| bad(e.to_string()))?
        );
        if status.state == crate::recovery::State::AwaitingWindowsVerification {
            let result = std::process::Command::new(
                windows_storage::system_directory()?.join("wpeutil.exe"),
            )
            .arg("reboot")
            .status()?;
            if !result.success() {
                return Err(bad(
                    "Verified batch finished, but Windows reboot could not start",
                ));
            }
        }
        Ok(status)
    }
    fn trusted_storage_root(trust: &crate::job::Trust) -> Result<PathBuf, EngineError> {
        crate::windows_device::require_qemu_recovery_context()?;
        // OfflineAll also keeps the untouched journal disk offline. Resolve and
        // mount only its approved extents before asking for a volume path.
        #[derive(serde::Serialize)]
        struct Locate<'a> {
            mode: &'static str,
            trust: &'a crate::job::Trust,
        }
        let result: String = windows_storage::invoke_fixed(
            include_str!("locate_storage.ps1"),
            &Locate {
                mode: "locate",
                trust,
            },
        )?;
        let root = PathBuf::from(result);
        crate::copy::checked_path(&root, false)?;
        Ok(root)
    }
    pub fn inspect_approval(path: &Path, trust: &Path) -> Result<VerifiedJob, EngineError> {
        let signed =
            serde_json::from_slice(&fs::read(path)?).map_err(|_| bad("Invalid signed approval"))?;
        let trust =
            serde_json::from_slice(&fs::read(trust)?).map_err(|_| bad("Invalid trusted record"))?;
        VerifiedJob::verify(&signed, &trust)
    }
}
/// Explicit development-only storage harness. The normal worker always also
/// verifies and restores Windows boot; fixture execution does not claim that.
#[cfg(all(windows, feature = "recovery-lab"))]
pub use native::WindowsBackend as LabStorageBackend;
#[cfg(windows)]
pub use native::*;
