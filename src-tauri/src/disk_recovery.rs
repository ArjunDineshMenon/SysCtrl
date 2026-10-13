//! App-side immutable reviews and VM-only recovery scheduling. The worker
//! independently verifies the WIM-bound approval before any storage write.
use crate::{
    disk_batch::{self, DiskBatchPlan, DiskDraft},
    disk_manager::{DiskDevice, DiskError},
};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
#[cfg(windows)]
use sysctrl_disk_engine::review::{self, FilesystemLimit};
use sysctrl_disk_engine::{
    job,
    review::{Readiness, Registry},
};
use tauri::Manager;
pub static RECOVERY_RESERVED: AtomicBool = AtomicBool::new(false);
fn error(message: impl ToString) -> DiskError {
    DiskError {
        code: "disk_recovery".into(),
        message: message.to_string(),
    }
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
#[derive(Clone)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Payload {
    draft: DiskDraft,
    plan: DiskBatchPlan,
    identity: Option<job::DiskIdentity>,
    baseline: Vec<job::Partition>,
}
#[derive(Default)]
pub struct RecoveryManager {
    reviews: Mutex<Registry<Payload>>,
    #[cfg(windows)]
    prepared: Mutex<std::collections::HashMap<String, Record>>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    root: String,
    trust: job::Trust,
    prepared: sysctrl_disk_engine::boot::Prepared,
    plan_id: String,
}
#[derive(Serialize)]
pub struct JobReport {
    pub state: String,
    pub can_schedule: bool,
    pub blockers: Vec<String>,
    pub job_id: Option<String>,
    pub operation_index: usize,
    pub operation_count: usize,
    pub writes_started: bool,
    pub results: Vec<sysctrl_disk_engine::recovery::OperationResult>,
    pub error: Option<String>,
    pub reviewed_plan: Option<DiskBatchPlan>,
}
fn unavailable() -> JobReport {
    JobReport {
        state: "unavailable".into(),
        can_schedule: false,
        blockers: disk_batch::recovery_status().blockers,
        job_id: None,
        operation_index: 0,
        operation_count: 0,
        writes_started: false,
        results: vec![],
        error: None,
        reviewed_plan: None,
    }
}
impl RecoveryManager {
    #[cfg_attr(not(windows), allow(unused_mut))]
    pub fn review(
        &self,
        draft: DiskDraft,
        current: &DiskDevice,
        mut plan: DiskBatchPlan,
    ) -> Result<DiskBatchPlan, DiskError> {
        let mut limits = vec![];
        let mut identity = None;
        let mut baseline = vec![];
        let mut readiness = Readiness {
            execution_scope: "unavailable".into(),
            recovery_image_prepared: false,
            safe_storage_verified: false,
            blockers: disk_batch::recovery_status().blockers,
        };
        #[cfg(windows)]
        match native::inspect_plan(current, &plan) {
            Ok((disk, parts, bounds, qemu)) => {
                identity = Some(disk);
                baseline = parts;
                limits = bounds;
                if qemu {
                    readiness.execution_scope = "qemu_validation".into();
                    readiness.blockers=vec!["Prepare a per-job recovery image on an untouched separate VM disk before scheduling.".into()];
                }
            }
            Err(e) => readiness.blockers.push(e.message),
        }
        let payload = Payload {
            draft,
            plan: plan.clone(),
            identity,
            baseline,
        };
        let approval = self
            .reviews
            .lock()
            .map_err(error)?
            .insert(
                &disk_batch::signature(current),
                payload,
                limits.clone(),
                readiness.clone(),
                now(),
            )
            .map_err(error)?;
        plan.plan_id = Some(approval.plan_id);
        plan.geometry_digest = Some(approval.geometry_digest);
        plan.expires_at_ms = Some(approval.expires_at_ms);
        plan.filesystem_limits = limits;
        plan.blockers = readiness.blockers.clone();
        plan.recovery_readiness = readiness;
        plan.confirmation_text = approval.confirmation_text;
        Ok(plan)
    }
}
fn index(app: &tauri::AppHandle) -> Result<std::path::PathBuf, DiskError> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(error)?
        .join("disk-recovery-index.json"))
}
pub fn initialize_guard(app: &tauri::AppHandle) {
    // Until the stored job is verified, fail closed even if its index is corrupt.
    RECOVERY_RESERVED.store(
        index(app).map(|p| p.exists()).unwrap_or(true),
        Ordering::SeqCst,
    );
}
#[cfg(windows)]
fn save_json(path: &std::path::Path, value: &impl Serialize) -> Result<(), DiskError> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| error("Record parent missing"))?;
    std::fs::create_dir_all(parent).map_err(error)?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
    serde_json::to_writer(&mut file, value).map_err(error)?;
    file.flush().map_err(error)?;
    file.as_file().sync_all().map_err(error)?;
    file.persist(path).map_err(error)?;
    Ok(())
}
fn read_record(app: &tauri::AppHandle) -> Result<Option<Record>, DiskError> {
    let path = index(app)?;
    if !path.exists() {
        return Ok(None);
    };
    sysctrl_disk_engine::copy::checked_path(&path, false).map_err(error)?;
    let bytes = std::fs::read(path).map_err(error)?;
    if bytes.len() > 64_000 {
        return Err(error("Recovery index is too large"));
    };
    Ok(Some(serde_json::from_slice(&bytes).map_err(error)?))
}
fn signed_record(record: &Record) -> Result<job::VerifiedJob, DiskError> {
    let root = sysctrl_disk_engine::copy::checked_path(std::path::Path::new(&record.root), false)
        .map_err(error)?;
    let trust_path = root.join("trust.json");
    let signed_path = root.join("approved-job.json");
    let prepared_path = root.join("prepared.json");
    sysctrl_disk_engine::copy::checked_path(&prepared_path, false).map_err(error)?;
    if std::fs::metadata(&prepared_path).map_err(error)?.len() > 64_000 {
        return Err(error("Protected recovery record is too large"));
    }
    let protected: Record =
        serde_json::from_slice(&std::fs::read(prepared_path).map_err(error)?).map_err(error)?;
    if serde_json::to_value(&protected).map_err(error)?
        != serde_json::to_value(record).map_err(error)?
    {
        return Err(error(
            "Recovery index differs from its administrator-protected record",
        ));
    }
    for p in [&trust_path, &signed_path] {
        sysctrl_disk_engine::copy::checked_path(p, false).map_err(error)?;
        if std::fs::metadata(p).map_err(error)?.len() > 1_048_576 {
            return Err(error("Recovery approval is too large"));
        }
    }
    let trust: job::Trust =
        serde_json::from_slice(&std::fs::read(trust_path).map_err(error)?).map_err(error)?;
    if serde_json::to_value(&trust).map_err(error)?
        != serde_json::to_value(&record.trust).map_err(error)?
    {
        return Err(error("Protected approval differs from recovery index"));
    }
    let signed =
        serde_json::from_slice(&std::fs::read(signed_path).map_err(error)?).map_err(error)?;
    job::VerifiedJob::verify(&signed, &trust).map_err(error)
}
fn status(
    record: &Record,
) -> Result<(job::VerifiedJob, sysctrl_disk_engine::recovery::Status), DiskError> {
    let approval = signed_record(record)?;
    if !std::path::Path::new(&record.root)
        .join("job.journal")
        .is_file()
    {
        return Err(error(
            "Persisted job journal is missing; scheduling state cannot be inferred",
        ));
    }
    let mut journal = sysctrl_disk_engine::durable::Journal::open(
        &std::path::Path::new(&record.root).join("job.journal"),
    )
    .map_err(error)?;
    let state = sysctrl_disk_engine::recovery::load_or_initialize(&approval, &mut journal)
        .map_err(error)?;
    Ok((approval, state))
}
#[tauri::command]
pub async fn get_disk_recovery_status(app: tauri::AppHandle) -> Result<JobReport, DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(record) = read_record(&app)? else {
            return Ok(unavailable());
        };
        // A corrupt or unverifiable saved job blocks unrelated disk writes.
        RECOVERY_RESERVED.store(true, Ordering::SeqCst);
        #[allow(unused_mut)]
        let (approval, mut state) = status(&record)?;
        #[cfg(windows)]
        if state.state == sysctrl_disk_engine::recovery::State::AwaitingWindowsVerification {
            let _guard = crate::privileges::SYSTEM_MUTATION_LOCK
                .try_lock()
                .map_err(|_| error("Another hardware operation is in progress"))?;
            let _process_lease =
                sysctrl_disk_engine::system_lease::SystemLease::try_acquire().map_err(error)?;
            native::verify_after_windows(&approval)?;
            sysctrl_disk_engine::boot::complete(&approval, &record.prepared).map_err(error)?;
            let mut journal = sysctrl_disk_engine::durable::Journal::open(
                &std::path::Path::new(&record.root).join("job.journal"),
            )
            .map_err(error)?;
            state = sysctrl_disk_engine::recovery::complete_after_windows_verification(
                &mut journal,
                &approval,
                true,
            )
            .map_err(error)?;
        }
        let pending = !matches!(
            state.state,
            sysctrl_disk_engine::recovery::State::Completed
                | sysctrl_disk_engine::recovery::State::Cancelled
                | sysctrl_disk_engine::recovery::State::Prepared
        );
        RECOVERY_RESERVED.store(pending, Ordering::SeqCst);
        Ok(JobReport {
            state: serde_json::to_value(&state.state)
                .map_err(error)?
                .as_str()
                .unwrap_or("failed")
                .into(),
            can_schedule: false,
            blockers: vec![],
            job_id: Some(state.job_id),
            operation_index: state.operation_index,
            operation_count: approval.job().operations.len(),
            writes_started: state.writes_started,
            results: state.results,
            error: state.error,
            reviewed_plan: None,
        })
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn prepare_disk_recovery(
    app: tauri::AppHandle,
    plan_id: String,
    storage_disk_id: String,
    storage_partition_id: String,
    base_directory: String,
    worker_path: String,
    acknowledge_backup_warning: bool,
) -> Result<JobReport, DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            native::prepare(
                &app,
                &plan_id,
                &storage_disk_id,
                &storage_partition_id,
                &base_directory,
                &worker_path,
                acknowledge_backup_warning,
            )
        }
        #[cfg(not(windows))]
        {
            let _ = (
                app,
                plan_id,
                storage_disk_id,
                storage_partition_id,
                base_directory,
                worker_path,
                acknowledge_backup_warning,
            );
            Err(error("Recovery preparation is Windows-only"))
        }
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn schedule_disk_batch(
    app: tauri::AppHandle,
    plan_id: String,
    confirmation: String,
    acknowledge_backup_warning: bool,
) -> Result<JobReport, DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            native::schedule(&app, &plan_id, &confirmation, acknowledge_backup_warning)
        }
        #[cfg(not(windows))]
        {
            let _ = (app, plan_id, confirmation, acknowledge_backup_warning);
            Err(error("Recovery execution is Windows-only"))
        }
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn cancel_disk_recovery(app: tauri::AppHandle) -> Result<JobReport, DiskError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            let _guard = crate::privileges::SYSTEM_MUTATION_LOCK
                .try_lock()
                .map_err(|_| error("Another hardware operation is in progress"))?;
            let _process_lease =
                sysctrl_disk_engine::system_lease::SystemLease::try_acquire().map_err(error)?;
            let record = read_record(&app)?.ok_or_else(|| error("No recovery job is prepared"))?;
            let (approval, state) = status(&record)?;
            if state.writes_started {
                return Err(error("Writes have begun; cancellation is not safe here"));
            }
            sysctrl_disk_engine::boot::cancel(&approval, &record.prepared).map_err(error)?;
            let mut journal = sysctrl_disk_engine::durable::Journal::open(
                &std::path::Path::new(&record.root).join("job.journal"),
            )
            .map_err(error)?;
            sysctrl_disk_engine::recovery::cancel_before_execution(&mut journal, &approval)
                .map_err(error)?;
            RECOVERY_RESERVED.store(false, Ordering::SeqCst);
            Ok(JobReport {
                state: "cancelled".into(),
                ..unavailable()
            })
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            Err(error("Cancellation of boot configuration requires Windows"))
        }
    })
    .await
    .map_err(error)?
}
#[cfg(windows)]
mod native {
    use super::*;
    use sysctrl_disk_engine::{boot, gpt, windows_device::ReadOnlyDisk, windows_storage};
    fn guid(id: &str) -> Result<String, DiskError> {
        let text = id.trim_matches(['{', '}']).to_ascii_lowercase();
        let bytes = text.as_bytes();
        if bytes.len() != 36
            || !bytes.iter().enumerate().all(|(i, c)| {
                if [8, 13, 18, 23].contains(&i) {
                    *c == b'-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
        {
            return Err(error("Persistent GUID is missing"));
        };
        Ok(text)
    }
    fn disk_guid(d: &DiskDevice) -> Result<String, DiskError> {
        guid(
            d.id.split('|')
                .nth(1)
                .ok_or_else(|| error("Disk GUID is missing"))?,
        )
    }
    fn part_guid(id: &str) -> Result<String, DiskError> {
        guid(id.split('|').next().unwrap_or(""))
    }
    fn geometry(snapshot: &windows_storage::Snapshot) -> Result<Vec<job::Partition>, DiskError> {
        let mut raw = ReadOnlyDisk::open(snapshot.number).map_err(error)?;
        let layout = gpt::inspect(&mut raw, snapshot.disk.logical_sector).map_err(error)?;
        if layout.disk_id != snapshot.disk.guid {
            return Err(error("Raw GPT disk identity differs from Windows"));
        }
        let parts = layout
            .partitions
            .iter()
            .map(|p| job::Partition {
                guid: p.id.clone(),
                type_guid: p.type_id.clone(),
                offset: p.first_lba * u64::from(layout.sector_size),
                size: (p.last_lba - p.first_lba + 1) * u64::from(layout.sector_size),
                attributes: p.attributes,
            })
            .collect::<Vec<_>>();
        if parts.len() != snapshot.volumes.len()
            || parts.iter().any(|p| {
                !snapshot.volumes.iter().any(|v| {
                    v.partition.guid == p.guid
                        && v.partition.offset == p.offset
                        && v.partition.size == p.size
                        && v.partition.type_guid == p.type_guid
                })
            })
        {
            return Err(error("Raw GPT and Storage provider geometry disagree"));
        };
        Ok(parts)
    }
    pub fn inspect_plan(
        current: &DiskDevice,
        plan: &DiskBatchPlan,
    ) -> Result<
        (
            job::DiskIdentity,
            Vec<job::Partition>,
            Vec<FilesystemLimit>,
            bool,
        ),
        DiskError,
    > {
        let snapshot = windows_storage::inspect(&disk_guid(current)?, None).map_err(error)?;
        if snapshot.offline
            || snapshot.recovery
            || snapshot.read_only
            || snapshot.health != "Healthy"
        {
            return Err(error("Review from running Windows with the disk online"));
        }
        let parts = geometry(&snapshot)?;
        let mut limits = vec![];
        for p in &current.partitions {
            let affected = plan.steps.iter().any(|s| s.partition_id == p.id);
            let ntfs_type =
                p.is_data || p.gpt_type.as_deref() == Some("de94bba4-06d1-4d40-a16a-bfd50179d6ac");
            if !affected && !ntfs_type {
                continue;
            }
            let partition_id = part_guid(&p.id)?;
            let fresh = windows_storage::inspect(
                &snapshot.disk.guid,
                if affected { Some(&partition_id) } else { None },
            )
            .map_err(error)?;
            if fresh.disk != snapshot.disk {
                return Err(error("Device identity changed during assessment"));
            }
            let v = fresh
                .volumes
                .iter()
                .find(|v| v.partition.guid == part_guid(&p.id).unwrap_or_default())
                .ok_or_else(|| error("Affected volume missing"))?;
            if v.filesystem.as_deref() != Some("NTFS")
                || v.health != "Healthy"
                || v.encryption != "unencrypted"
                || v.hibernated
                || !sysctrl_disk_engine::windows_device::volume_is_clean(
                    v.path
                        .as_deref()
                        .ok_or_else(|| error("Affected volume path missing"))?,
                )
                .map_err(error)?
            {
                return Err(error("Affected NTFS volume is unhealthy, encrypted, hibernated or cannot be verified"));
            }
            if !affected {
                continue;
            }
            let minimum = v
                .min_size
                .ok_or_else(|| error("Current NTFS supported-size minimum is unavailable"))?;
            let maximum = v
                .max_size
                .ok_or_else(|| error("Current NTFS supported-size maximum is unavailable"))?;
            if plan
                .steps
                .iter()
                .any(|s| s.partition_id == p.id && s.kind == "shrink" && s.to_size_bytes < minimum)
            {
                return Err(error(format!(
                    "{} cannot shrink below {} MiB under the current NTFS allocation limits",
                    p.drive_letter.as_deref().unwrap_or("This volume"),
                    minimum.div_ceil(1_048_576)
                )));
            }
            limits.push(FilesystemLimit {
                partition_guid: v.partition.guid.clone(),
                minimum,
                maximum,
                current_size: v.partition.size,
            });
        }
        Ok((snapshot.disk, parts, limits, snapshot.qemu))
    }
    fn current<'a>(
        inventory: &'a crate::disk_manager::DiskInventory,
        id: &str,
    ) -> Result<&'a DiskDevice, DiskError> {
        inventory
            .disks
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(|| error("Reviewed disk is no longer present"))
    }
    fn operations(payload: &Payload) -> Result<Vec<job::Operation>, DiskError> {
        let mut ids = std::collections::HashMap::new();
        let mut result = vec![];
        for step in &payload.plan.steps {
            let id = if step.partition_id.starts_with("draft:") {
                ids.entry(step.partition_id.clone())
                    .or_insert_with(|| new_guid().unwrap_or_default())
                    .clone()
            } else {
                part_guid(&step.partition_id)?
            };
            result.push(match step.kind.as_str() {
                "shrink" | "grow" => job::Operation::Resize {
                    partition_guid: id,
                    offset: step.from_offset_bytes,
                    before_size: step.from_size_bytes,
                    size: step.to_size_bytes,
                },
                "move" => job::Operation::Move {
                    partition_guid: id,
                    from: step.from_offset_bytes,
                    to: step.to_offset_bytes,
                    size: step.from_size_bytes,
                },
                "create" => {
                    let p = payload
                        .plan
                        .projected
                        .partitions
                        .iter()
                        .find(|p| p.id == step.partition_id)
                        .ok_or_else(|| {
                            error("New partition disappeared from the reviewed layout")
                        })?;
                    job::Operation::Create {
                        partition_guid: id,
                        offset: step.to_offset_bytes,
                        size: step.to_size_bytes,
                        label: p.label.clone().unwrap_or_default(),
                        drive_letter: p.drive_letter.clone(),
                    }
                }
                _ => return Err(error("Unsupported recovery step")),
            });
        }
        Ok(result)
    }
    fn new_guid() -> Result<String, DiskError> {
        let id = review::random_id().map_err(error)?;
        Ok(format!(
            "{}-{}-{}-{}-{}",
            &id[..8],
            &id[8..12],
            &id[12..16],
            &id[16..20],
            &id[20..]
        ))
    }
    pub fn prepare(
        app: &tauri::AppHandle,
        id: &str,
        storage_disk: &str,
        storage_partition: &str,
        base: &str,
        worker: &str,
        backup_ack: bool,
    ) -> Result<JobReport, DiskError> {
        let _guard = crate::privileges::SYSTEM_MUTATION_LOCK
            .try_lock()
            .map_err(|_| error("Another hardware operation is in progress"))?;
        if RECOVERY_RESERVED.load(Ordering::SeqCst) {
            return Err(error("Finish or cancel the existing recovery job first"));
        }
        let _process_lease =
            sysctrl_disk_engine::system_lease::SystemLease::try_acquire().map_err(error)?;
        if let Some(record) = read_record(app)? {
            let (_, state) = status(&record)?;
            if !matches!(
                state.state,
                sysctrl_disk_engine::recovery::State::Completed
                    | sysctrl_disk_engine::recovery::State::Cancelled
            ) {
                return Err(error(
                    "Cancel or finish the previously prepared recovery job first",
                ));
            }
        }
        if !backup_ack {
            return Err(error(
                "Acknowledge the backup warning; a backup is recommended but not mandatory",
            ));
        }
        let manager = app.state::<RecoveryManager>();
        let inventory = app
            .state::<crate::disk_manager::DiskManager>()
            .inventory()?;
        let payload = {
            let reviews = manager.reviews.lock().map_err(error)?;
            let p = reviews
                .get(
                    id,
                    &disk_batch::signature(current(
                        &inventory,
                        &reviews_payload_disk(&reviews, id)?,
                    )?),
                    now(),
                )
                .map_err(error)?;
            p.payload
        };
        let target = current(&inventory, &payload.draft.baseline.id)?;
        let (identity, baseline, limits, qemu) = inspect_plan(target, &payload.plan)?;
        let boot_info = boot::describe().map_err(error)?;
        if !qemu || !boot_info.qemu || boot_info.recovery {
            return Err(error("Scheduling is restricted to the disposable QEMU Windows VM; physical validation is pending"));
        }
        if boot_info.current_entry.as_deref() != Some(&boot_info.default_entry) {
            return Err(error("The default boot entry differs from the running Windows installation; this layout is not supported yet"));
        }
        if payload.identity.as_ref() != Some(&identity) || payload.baseline != baseline {
            return Err(error(
                "GPT identity, attributes or geometry changed after review",
            ));
        }
        let storage = current(&inventory, storage_disk)?;
        let storage_p = storage
            .partitions
            .iter()
            .find(|p| p.id == storage_partition)
            .ok_or_else(|| error("Recovery storage partition missing"))?;
        if disk_guid(storage)? == identity.guid {
            return Err(error("Same-disk raw checkpoint storage is unfinished. Select an untouched separate internal VM disk or optional USB"));
        }
        if storage_p.filesystem.as_deref() != Some("NTFS")
            || storage_p.health_status != "Healthy"
            || storage_p.encryption_status != "unencrypted"
            || storage_p.free_bytes.unwrap_or(0) < 3 * 1024 * 1024 * 1024
        {
            return Err(error(
                "Recovery storage needs healthy, unencrypted NTFS and at least 3 GiB free",
            ));
        }
        let windows = inventory
            .disks
            .iter()
            .flat_map(|d| &d.partitions)
            .find(|p| p.is_boot)
            .ok_or_else(|| error("Running Windows partition identity missing"))?;
        let job = job::RecoveryJob {
            version: 1,
            job_id: review::random_id().map_err(error)?,
            execution_scope: "qemu_validation".into(),
            disk: identity,
            baseline,
            operations: operations(&payload)?,
            storage: job::StorageLocation {
                disk_guid: disk_guid(storage)?,
                partition_guid: part_guid(&storage_p.id)?,
                range: job::Range {
                    offset: storage_p.offset_bytes,
                    length: storage_p.size_bytes,
                },
            },
            boot: job::BootApproval {
                recovery_entry: new_guid()?,
                original_default: boot_info.default_entry,
                original_timeout: boot_info.timeout,
                windows_partition_guid: part_guid(&windows.id)?,
            },
            acknowledged_backup_warning: true,
        };
        let (signed, trust) = job::sign(&job).map_err(error)?;
        let approval = job::VerifiedJob::verify(&signed, &trust).map_err(error)?;
        let prepared = boot::prepare(&approval, &trust, base, worker).map_err(error)?;
        let mut record = Record {
            root: prepared.root.clone(),
            trust,
            prepared,
            plan_id: id.into(),
        };
        let root = std::path::Path::new(&record.root);
        save_json(&root.join("approved-job.json"), &signed)?;
        save_json(&root.join("trust.json"), &record.trust)?;
        save_json(&root.join("prepared.json"), &record)?;
        save_json(&index(app)?, &record)?;
        let mut journal = sysctrl_disk_engine::durable::Journal::open(&root.join("job.journal"))
            .map_err(error)?;
        let mut state = sysctrl_disk_engine::recovery::load_or_initialize(&approval, &mut journal)
            .map_err(error)?;
        state.state = sysctrl_disk_engine::recovery::State::Preparing;
        journal.write(&state).map_err(error)?;
        journal.write(&state).map_err(error)?;
        for (i, operation) in job.operations.iter().enumerate() {
            if let job::Operation::Move { from, to, size, .. } = operation {
                let directory = root.join(format!("operation-{i:04}"));
                std::fs::create_dir(&directory).map_err(error)?;
                sysctrl_disk_engine::copy::reserve_scratch(
                    &directory.join("copy.scratch"),
                    &sysctrl_disk_engine::MoveSpec {
                        source_offset: *from,
                        target_offset: *to,
                        length: *size,
                        chunk_size: 1_048_576,
                    },
                )
                .map_err(error)?;
            }
        }
        state.state = sysctrl_disk_engine::recovery::State::Prepared;
        journal.write(&state).map_err(error)?;
        journal.write(&state).map_err(error)?;
        save_json(&index(app)?, &record)?;
        // Preparation can take longer than the initial review lifetime. Issue
        // a new immutable review after rechecking the actual disk, not by
        // extending the expiry or changing the payload of the old approval.
        let inventory = app
            .state::<crate::disk_manager::DiskManager>()
            .inventory()?;
        let target = current(&inventory, &payload.draft.baseline.id)?;
        let (identity, baseline, limits_after, qemu) = inspect_plan(target, &payload.plan)?;
        if !qemu || identity != job.disk || baseline != job.baseline {
            return Err(error(
                "Disk changed while recovery was being prepared; cancel this job and review again",
            ));
        }
        let readiness = Readiness {
            execution_scope: "qemu_validation".into(),
            recovery_image_prepared: true,
            safe_storage_verified: true,
            blockers: vec![],
        };
        let reviewed = manager
            .reviews
            .lock()
            .map_err(error)?
            .insert(
                &disk_batch::signature(target),
                payload.clone(),
                limits_after.clone(),
                readiness.clone(),
                now(),
            )
            .map_err(error)?;
        let mut plan = payload.plan;
        plan.plan_id = Some(reviewed.plan_id.clone());
        plan.geometry_digest = Some(reviewed.geometry_digest);
        plan.expires_at_ms = Some(reviewed.expires_at_ms);
        plan.filesystem_limits = limits_after;
        plan.recovery_readiness = readiness;
        plan.blockers.clear();
        plan.can_schedule = true;
        plan.confirmation_text = reviewed.confirmation_text;
        record.plan_id = reviewed.plan_id.clone();
        save_json(
            &std::path::Path::new(&record.root).join("prepared.json"),
            &record,
        )?;
        save_json(&index(app)?, &record)?;
        manager
            .prepared
            .lock()
            .map_err(error)?
            .insert(reviewed.plan_id, record);
        let _ = limits;
        Ok(JobReport {
            state: "prepared".into(),
            can_schedule: true,
            blockers: vec![],
            job_id: Some(job.job_id),
            operation_index: 0,
            operation_count: job.operations.len(),
            writes_started: false,
            results: vec![],
            error: None,
            reviewed_plan: Some(plan),
        })
    }
    fn reviews_payload_disk(reviews: &Registry<Payload>, id: &str) -> Result<String, DiskError> {
        reviews
            .payload(id, now())
            .map(|p| p.draft.baseline.id.clone())
            .map_err(error)
    }
    pub fn schedule(
        app: &tauri::AppHandle,
        id: &str,
        confirmation: &str,
        backup_ack: bool,
    ) -> Result<JobReport, DiskError> {
        let _guard = crate::privileges::SYSTEM_MUTATION_LOCK
            .try_lock()
            .map_err(|_| error("Another hardware operation is in progress"))?;
        if RECOVERY_RESERVED.load(Ordering::SeqCst) {
            return Err(error("A recovery job is already scheduled"));
        }
        let _process_lease =
            sysctrl_disk_engine::system_lease::SystemLease::try_acquire().map_err(error)?;
        let manager = app.state::<RecoveryManager>();
        let record = manager
            .prepared
            .lock()
            .map_err(error)?
            .get(id)
            .cloned()
            .ok_or_else(|| error("Prepare this reviewed plan before scheduling"))?;
        let (approval, state) = status(&record)?;
        if state.state != sysctrl_disk_engine::recovery::State::Prepared || state.writes_started {
            return Err(error("Job is no longer in the prepared state"));
        }
        let inventory = app
            .state::<crate::disk_manager::DiskManager>()
            .inventory()?;
        let mut reviews = manager.reviews.lock().map_err(error)?;
        let disk_id = reviews_payload_disk(&reviews, id)?;
        let target = current(&inventory, &disk_id)?;
        let reviewed = reviews
            .get(id, &disk_batch::signature(target), now())
            .map_err(error)?;
        let (identity, baseline, _, qemu) = inspect_plan(target, &reviewed.payload.plan)?;
        if !qemu || identity != approval.job().disk || baseline != approval.job().baseline {
            return Err(error("Approved hardware changed before scheduling"));
        }
        reviews
            .consume(
                id,
                &disk_batch::signature(target),
                now(),
                confirmation,
                backup_ack,
            )
            .map_err(error)?;
        let mut journal = sysctrl_disk_engine::durable::Journal::open(
            &std::path::Path::new(&record.root).join("job.journal"),
        )
        .map_err(error)?;
        let mut state = state;
        state.state = sysctrl_disk_engine::recovery::State::Scheduled;
        journal.write(&state).map_err(error)?;
        journal.write(&state).map_err(error)?;
        RECOVERY_RESERVED.store(true, Ordering::SeqCst);
        if let Err(failure) = boot::schedule(&approval, &record.prepared) {
            state.state = sysctrl_disk_engine::recovery::State::Failed;
            state.error=Some(format!("Persistent recovery boot scheduling failed: {failure}. Cancel this job before making other disk changes."));
            journal.write(&state).map_err(error)?;
            journal.write(&state).map_err(error)?;
            return Err(error(
                state
                    .error
                    .as_deref()
                    .unwrap_or("Recovery scheduling failed"),
            ));
        }
        let mut command = std::process::Command::new(
            windows_storage::system_directory()
                .map_err(error)?
                .join("shutdown.exe"),
        );
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
        if !command
            .args(["/r", "/t", "5", "/d", "p:0:0"])
            .status()
            .map_err(error)?
            .success()
        {
            return Err(error("Recovery is scheduled, but restart failed. Cancel the job before making other disk changes"));
        }
        Ok(JobReport {
            state: "scheduled".into(),
            can_schedule: false,
            blockers: vec![],
            job_id: Some(state.job_id),
            operation_index: 0,
            operation_count: approval.job().operations.len(),
            writes_started: false,
            results: vec![],
            error: None,
            reviewed_plan: None,
        })
    }
    pub fn verify_after_windows(approval: &job::VerifiedJob) -> Result<(), DiskError> {
        let boot_info = boot::describe().map_err(error)?;
        if !boot_info.qemu
            || boot_info.recovery
            || boot_info.default_entry != approval.job().boot.original_default
            || boot_info.current_entry.as_deref() != Some(&approval.job().boot.original_default)
        {
            return Err(error("Normal Windows boot has not been verified"));
        }
        let snapshot = windows_storage::inspect(&approval.job().disk.guid, None).map_err(error)?;
        if snapshot.disk != approval.job().disk || snapshot.offline {
            return Err(error("Final disk identity differs from the approved job"));
        }
        let actual = geometry(&snapshot)?;
        let mut expected = approval.projected().to_vec();
        let mut actual = actual;
        expected.sort_by(|a, b| a.guid.cmp(&b.guid));
        actual.sort_by(|a, b| a.guid.cmp(&b.guid));
        if actual != expected {
            return Err(error(
                "Final GPT geometry or attributes differ from the reviewed layout",
            ));
        }
        let mut raw = ReadOnlyDisk::open(snapshot.number).map_err(error)?;
        for operation in &approval.job().operations {
            let id = match operation {
                job::Operation::Resize { partition_guid, .. }
                | job::Operation::Move { partition_guid, .. }
                | job::Operation::Create { partition_guid, .. } => partition_guid,
            };
            let v = snapshot
                .volumes
                .iter()
                .find(|v| &v.partition.guid == id)
                .ok_or_else(|| error("Final volume missing"))?;
            gpt::verify_ntfs_geometry(
                &mut raw,
                v.partition.offset,
                v.partition.size,
                snapshot.disk.logical_sector,
            )
            .map_err(error)?;
            if v.filesystem.as_deref() != Some("NTFS")
                || v.health != "Healthy"
                || v.encryption != "unencrypted"
                || v.volume_size.is_none_or(|size| {
                    size > v.partition.size || v.partition.size - size > 1_048_576
                })
            {
                return Err(error("Final NTFS readback failed"));
            }
        }
        boot::verify_online(approval).map_err(error)?;
        for operation in &approval.job().operations {
            if let job::Operation::Create {
                partition_guid,
                label,
                drive_letter,
                ..
            } = operation
            {
                // A later approved resize or move can change the newly
                // created partition before Windows assigns its final letter.
                let final_partition = approval
                    .projected()
                    .iter()
                    .find(|p| &p.guid == partition_guid)
                    .ok_or_else(|| error("Created partition absent from final approved layout"))?;
                #[derive(Deserialize)]
                struct Readback {
                    verified: bool,
                    message: String,
                }
                let result: Readback =
                    windows_storage::invoke(&windows_storage::Request::FinalizeCreated {
                        disk_guid: approval.job().disk.guid.clone(),
                        partition_guid: partition_guid.clone(),
                        offset: final_partition.offset,
                        size: final_partition.size,
                        label: label.clone(),
                        drive_letter: drive_letter.clone(),
                    })
                    .map_err(error)?;
                if !result.verified {
                    return Err(error(result.message));
                }
            }
        }
        Ok(())
    }
}
