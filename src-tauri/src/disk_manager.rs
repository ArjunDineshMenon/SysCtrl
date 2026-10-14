//! Windows basic-disk operations. A preview is immutable, short-lived and single-use.
//! Every write rechecks identity, geometry, supported bounds and protected partitions.
//! Monitoring never writes disks. The OS Storage provider performs the actual operation.
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

const ALIGNMENT: u64 = 1_048_576;
const MIN_PARTITION: u64 = 32 * ALIGNMENT;
const PLAN_LIFETIME_MS: u64 = 120_000;
#[cfg(any(target_os = "windows", test))]
const SCRIPT: &str = include_str!("disk_manager.ps1");
#[cfg(any(target_os = "windows", test))]
const BOOTSTRAP: &str = "[Console]::InputEncoding=[Text.UTF8Encoding]::new($false); $s=[Console]::In.ReadLine(); & ([ScriptBlock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($s))))";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskError {
    pub code: String,
    pub message: String,
}
impl DiskError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskInventory {
    pub supported: bool,
    pub elevated: bool,
    pub disks: Vec<DiskDevice>,
    pub notice: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskDevice {
    pub id: String,
    pub number: u32,
    pub name: String,
    pub serial: Option<String>,
    pub partition_style: String,
    pub bus_type: String,
    pub size_bytes: u64,
    pub largest_free_extent: u64,
    pub is_boot: bool,
    pub is_system: bool,
    pub is_read_only: bool,
    pub is_offline: bool,
    pub is_clustered: bool,
    pub status: String,
    pub readonly_reason: Option<String>,
    pub partitions: Vec<DiskPartition>,
    pub unallocated_ranges: Vec<UnallocatedRange>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskPartition {
    pub id: String,
    pub number: u32,
    pub offset_bytes: u64,
    pub size_bytes: u64,
    pub drive_letter: Option<String>,
    pub label: Option<String>,
    pub filesystem: Option<String>,
    pub free_bytes: Option<u64>,
    pub volume_id: Option<String>,
    pub gpt_type: Option<String>,
    pub mbr_type: u16,
    pub is_boot: bool,
    pub is_system: bool,
    pub is_hidden: bool,
    pub is_read_only: bool,
    pub is_offline: bool,
    pub is_active: bool,
    pub health_status: String,
    pub encryption_status: String,
    pub is_data: bool,
    pub min_size_bytes: Option<u64>,
    pub max_size_bytes: Option<u64>,
    pub readonly_reason: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnallocatedRange {
    pub offset_bytes: u64,
    pub size_bytes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskResizeAssessment {
    pub disk_id: String,
    pub partition_id: String,
    pub current_size_bytes: u64,
    pub min_size_bytes: Option<u64>,
    pub max_size_bytes: Option<u64>,
    pub expandable_bytes: u64,
    pub non_adjacent_free_bytes: u64,
    pub explanation: String,
    pub blocked_reason: Option<String>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiskOperation {
    Resize,
    Create,
    DriveLetter,
    Format,
    Delete,
    Optimize,
    CheckFilesystem,
    Rename,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskRequest {
    pub disk_id: String,
    pub partition_id: Option<String>,
    pub operation: DiskOperation,
    pub size_bytes: Option<u64>,
    pub offset_bytes: Option<u64>,
    pub drive_letter: Option<String>,
    pub filesystem: Option<String>,
    pub label: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskPlan {
    pub plan_id: u64,
    pub expires_at_ms: u64,
    pub request: DiskRequest,
    pub summary: String,
    pub warnings: Vec<String>,
    pub confirmation_text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskApplyResult {
    pub message: String,
    pub warnings: Vec<String>,
    pub inventory: DiskInventory,
}
#[derive(Clone)]
struct PendingPlan {
    plan: DiskPlan,
    guard: serde_json::Value,
}
#[derive(Default)]
struct ManagerState {
    next_id: u64,
    pending: Option<PendingPlan>,
    busy: bool,
}
#[derive(Default)]
pub struct DiskManager {
    state: Arc<Mutex<ManagerState>>,
}
struct BusyGuard(Arc<Mutex<ManagerState>>);
impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).busy = false;
    }
}
impl DiskManager {
    pub fn is_busy(&self) -> bool {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).busy
    }
    pub fn inventory(&self) -> Result<DiskInventory, DiskError> {
        inventory(None)
    }
    /// Open the fixed Windows console only after an explicit app action.
    /// The console owns its own later user interactions; this launches no
    /// partition command and cannot grant SysCtrl relocation capabilities.
    pub fn open_windows_disk_management(&self) -> Result<(), DiskError> {
        #[cfg(not(target_os = "windows"))]
        {
            Err(DiskError::new(
                "unsupported",
                "Windows Disk Management is available in the Windows desktop app.",
            ))
        }
        #[cfg(target_os = "windows")]
        {
            let _mutation = crate::privileges::SYSTEM_MUTATION_LOCK
                .try_lock()
                .map_err(|_| {
                    DiskError::new(
                        "busy",
                        "Wait for the current hardware operation before opening another disk tool.",
                    )
                })?;
            if crate::disk_recovery::RECOVERY_RESERVED.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(DiskError::new(
                    "recovery_pending",
                    "Finish or cancel the reserved recovery job before opening another disk tool.",
                ));
            }
            let _lease = sysctrl_disk_engine::system_lease::SystemLease::try_acquire()
                .map_err(|e| DiskError::new("busy", e.to_string()))?;
            if !crate::privileges::is_administrator() {
                return Err(DiskError::new(
                    "administrator_required",
                    "Reopen SysCtrl as administrator to open Windows Disk Management.",
                ));
            }
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.busy {
                return Err(DiskError::new(
                    "busy",
                    "Wait for the current disk operation to finish.",
                ));
            }
            let system = crate::privileges::system_directory().ok_or_else(|| {
                DiskError::new(
                    "system_path",
                    "The trusted Windows system directory is unavailable.",
                )
            })?;
            let executable = system.join("mmc.exe");
            let snapin = system.join("diskmgmt.msc");
            if !executable.is_file() || !snapin.is_file() {
                return Err(DiskError::new(
                    "tool_unavailable",
                    "Windows Disk Management is not installed or cannot be accessed.",
                ));
            }
            std::process::Command::new(executable)
                .current_dir(&system)
                .arg(snapin)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| {
                    DiskError::new(
                        "tool_launch_failed",
                        format!("Windows Disk Management could not open: {e}"),
                    )
                })?;
            // A review made before using an external partition tool must not
            // remain available for a one-click retry in this manager.
            state.pending = None;
            Ok(())
        }
    }
    pub fn inspect_resize(
        &self,
        disk_id: String,
        partition_id: String,
    ) -> Result<DiskResizeAssessment, DiskError> {
        if self.is_busy() {
            return Err(DiskError::new("busy", "A disk operation is still running."));
        }
        let request = DiskRequest {
            disk_id,
            partition_id: Some(partition_id),
            operation: DiskOperation::Resize,
            size_bytes: None,
            offset_bytes: None,
            drive_letter: None,
            filesystem: None,
            label: None,
        };
        assess_resize(&inventory(Some(&request))?, &request)
    }
    pub fn preview(&self, request: DiskRequest) -> Result<DiskPlan, DiskError> {
        if self.is_busy() {
            return Err(DiskError::new("busy", "A disk operation is still running."));
        }
        let inventory = inventory(Some(&request))?;
        self.preview_inventory(request, &inventory, now_ms())
    }
    fn preview_inventory(
        &self,
        request: DiskRequest,
        inventory: &DiskInventory,
        now: u64,
    ) -> Result<DiskPlan, DiskError> {
        let (disk, partition) = validate_request(inventory, &request)?;
        let target = partition
            .map(|p| {
                p.drive_letter
                    .as_ref()
                    .map(|l| format!("{l}:"))
                    .unwrap_or_else(|| format!("disk {} partition {}", disk.number, p.number))
            })
            .unwrap_or_else(|| format!("disk {}", disk.number));
        let action = match request.operation {
            DiskOperation::Resize => "RESIZE",
            DiskOperation::Create => "CREATE",
            DiskOperation::DriveLetter => "CHANGE LETTER",
            DiskOperation::Format => "FORMAT",
            DiskOperation::Delete => "DELETE",
            DiskOperation::Optimize => "OPTIMIZE",
            DiskOperation::CheckFilesystem => "SCAN",
            DiskOperation::Rename => "RENAME",
        };
        let summary = match request.operation {
            DiskOperation::Resize => format!(
                "Resize {target} from {} MiB to {} MiB.",
                partition.unwrap().size_bytes / ALIGNMENT,
                request.size_bytes.unwrap() / ALIGNMENT
            ),
            DiskOperation::Create => format!(
                "Create a {} MiB data partition on {target} and format it as {}.",
                request.size_bytes.unwrap() / ALIGNMENT,
                request.filesystem.as_deref().unwrap()
            ),
            DiskOperation::DriveLetter => format!(
                "Change {target} to {}:.",
                request.drive_letter.as_deref().unwrap()
            ),
            DiskOperation::Format => format!(
                "Erase all files on {target} and format as {}.",
                request.filesystem.as_deref().unwrap()
            ),
            DiskOperation::Delete => format!(
                "Delete {target} and its filesystem. All files on it will become inaccessible."
            ),
            DiskOperation::Optimize => format!("Optimize {target} using Windows' media-aware storage maintenance."),
            DiskOperation::CheckFilesystem => format!("Scan the NTFS filesystem on {target} for errors, without repairing it or taking it offline."),
            DiskOperation::Rename => format!("Rename {target} to {} without formatting or deleting its files.", request.label.as_deref().filter(|label| !label.is_empty()).unwrap_or("an empty label")),
        };
        let mut warnings = vec![
            if matches!(request.operation, DiskOperation::Optimize | DiskOperation::CheckFilesystem) {
                "Keep a current backup. Drive maintenance can take time and creates additional disk activity.".into()
            } else {
                "Back up important files first. Partition operations cannot be undone reliably.".into()
            },
            "Keep SysCtrl open and connected to power until Windows finishes. Applying cannot be cancelled.".into(),
        ];
        if matches!(
            request.operation,
            DiskOperation::Delete | DiskOperation::Format
        ) {
            warnings.push("This operation destroys the selected partition's data.".into());
        }
        if request.operation == DiskOperation::Create {
            warnings.push("Creation and formatting are separate Windows steps. If formatting fails, the new partition may remain; refresh the layout before another action.".into());
        }
        if request.operation == DiskOperation::Optimize {
            warnings.push("Windows selects defragmentation, TRIM, or another supported maintenance action for this drive. Some media require no action; speed improvements are not guaranteed.".into());
        }
        if request.operation == DiskOperation::CheckFilesystem {
            warnings.push("The online scan can record detected errors in NTFS metadata. SysCtrl will not repair, schedule a reboot, or run an offline check automatically.".into());
        }
        if partition.is_some_and(|p| p.is_boot) {
            warnings.push("This is the running Windows volume. Keep Windows and SysCtrl running until the operation completes.".into());
        }
        if request.operation == DiskOperation::Resize {
            let p = partition.unwrap();
            warnings.push(format!(
                "Windows currently supports {}–{} MiB for this partition. Bounds are checked again before applying.",
                p.min_size_bytes.unwrap().div_ceil(ALIGNMENT),
                p.max_size_bytes.unwrap() / ALIGNMENT
            ));
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.busy {
            return Err(DiskError::new("busy", "A disk operation is still running."));
        }
        state.next_id = state.next_id.saturating_add(1);
        let plan = DiskPlan {
            plan_id: state.next_id,
            expires_at_ms: now.saturating_add(PLAN_LIFETIME_MS),
            request,
            summary,
            warnings,
            confirmation_text: format!("{action} {target}"),
        };
        state.pending = Some(PendingPlan {
            plan: plan.clone(),
            guard: disk_guard(disk),
        });
        Ok(plan)
    }
    pub fn apply(&self, plan_id: u64, confirmation: String) -> Result<DiskApplyResult, DiskError> {
        let _mutation = crate::privileges::SYSTEM_MUTATION_LOCK
            .try_lock()
            .map_err(|_| {
                DiskError::new(
                    "busy",
                    "Another hardware or disk change is in progress. Wait for it to finish.",
                )
            })?;
        if crate::disk_recovery::RECOVERY_RESERVED.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(DiskError::new("recovery_pending", "A recovery batch is scheduled. Finish or cancel it before making another disk change."));
        }
        let _process_lease = sysctrl_disk_engine::system_lease::SystemLease::try_acquire()
            .map_err(|e| DiskError::new("busy", e.to_string()))?;
        let pending = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.busy {
                return Err(DiskError::new("busy", "A disk operation is still running."));
            }
            let pending = state.pending.as_ref().ok_or_else(|| {
                DiskError::new("missing_plan", "Create a new operation preview first.")
            })?;
            if pending.plan.plan_id != plan_id {
                return Err(DiskError::new(
                    "changed_plan",
                    "The operation preview changed. Review it again.",
                ));
            }
            if pending.plan.expires_at_ms <= now_ms() {
                state.pending = None;
                return Err(DiskError::new(
                    "expired_plan",
                    "The preview expired. Refresh and review a new preview.",
                ));
            }
            if confirmation != pending.plan.confirmation_text {
                return Err(DiskError::new(
                    "confirmation_required",
                    "Type the complete confirmation text exactly as shown.",
                ));
            }
            state.busy = true;
            state.pending.take().unwrap()
        };
        let _busy = BusyGuard(self.state.clone());
        let current = inventory(Some(&pending.plan.request))?;
        if !current.elevated {
            return Err(DiskError::new(
                "administrator_required",
                "Restart SysCtrl as administrator to apply disk changes.",
            ));
        }
        let (disk, _) = validate_request(&current, &pending.plan.request)?;
        if disk_guard(disk) != pending.guard {
            return Err(DiskError::new(
                "disk_changed",
                "The disk or partition layout changed. Refresh and create a new preview.",
            ));
        }
        let response = run_script(
            &serde_json::json!({"mode":"apply", "request":pending.plan.request, "guard":pending.guard}),
            true,
        )?;
        let message = response
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Windows finished the disk operation.")
            .to_owned();
        let inventory = self.inventory().map_err(|error| DiskError::new("refresh_failed", format!("The operation finished, but refreshed inventory is unavailable: {}. Refresh before taking another action.", error.message)))?;
        let warnings = response
            .get("warnings")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .take(8)
            .map(|warning| warning.chars().take(512).collect())
            .collect();
        Ok(DiskApplyResult {
            message,
            warnings,
            inventory,
        })
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

fn disk_guard(d: &DiskDevice) -> serde_json::Value {
    let mut partitions: Vec<_> = d.partitions.iter().collect();
    partitions.sort_by_key(|p| (p.offset_bytes, &p.id));
    serde_json::json!({"id":d.id,"number":d.number,"size_bytes":d.size_bytes,"partition_style":d.partition_style,"bus_type":d.bus_type,"is_boot":d.is_boot,"is_system":d.is_system,"is_read_only":d.is_read_only,"is_offline":d.is_offline,"is_clustered":d.is_clustered,
        "partitions":partitions.into_iter().map(|p| serde_json::json!({"id":p.id,"number":p.number,"offset_bytes":p.offset_bytes,"size_bytes":p.size_bytes,"drive_letter":p.drive_letter,"filesystem":p.filesystem,"volume_id":p.volume_id,"gpt_type":p.gpt_type,"mbr_type":p.mbr_type,"is_boot":p.is_boot,"is_system":p.is_system,"is_hidden":p.is_hidden,"is_read_only":p.is_read_only,"is_offline":p.is_offline,"is_active":p.is_active})).collect::<Vec<_>>()})
}

fn disk_reason(d: &DiskDevice) -> Option<String> {
    if let Some(reason) = &d.readonly_reason {
        return Some(reason.clone());
    }
    if d.id.trim().is_empty() {
        return Some("A stable disk identity is unavailable.".into());
    }
    if d.is_offline || d.is_read_only || d.is_clustered {
        return Some("Offline, read-only, or clustered disks cannot be modified.".into());
    }
    if d.bus_type.eq_ignore_ascii_case("Spaces") {
        return Some("Storage Spaces are not supported.".into());
    }
    if !matches!(d.partition_style.as_str(), "GPT" | "MBR") {
        return Some("Only initialized basic GPT and MBR disks are supported.".into());
    }
    if d.status != "Healthy" {
        return Some("Windows reports this disk as unhealthy or unknown.".into());
    }
    if d.partitions.iter().any(|p| {
        matches!(p.mbr_type, 5 | 15 | 133 | 66)
            || p.gpt_type.as_deref().is_some_and(|kind| {
                kind.eq_ignore_ascii_case("af9b60a0-1431-4f62-bc68-3311714a69ad")
                    || kind.eq_ignore_ascii_case("5808c8aa-7e8f-42e0-85d2-e1e90434cfb3")
            })
    }) {
        return Some(
            "Dynamic disks and extended/logical partition layouts are not supported.".into(),
        );
    }
    let mut partitions: Vec<_> = d.partitions.iter().collect();
    partitions.sort_by_key(|p| p.offset_bytes);
    let mut end = 0;
    let mut ids = std::collections::HashSet::new();
    let mut numbers = std::collections::HashSet::new();
    for p in partitions {
        if p.id.is_empty()
            || !ids.insert(&p.id)
            || !numbers.insert(p.number)
            || p.size_bytes == 0
            || p.offset_bytes < end
        {
            return Some("The disk layout contains ambiguous or overlapping partitions.".into());
        }
        let Some(next) = p.offset_bytes.checked_add(p.size_bytes) else {
            return Some("The disk geometry is invalid.".into());
        };
        if next > d.size_bytes {
            return Some("A partition extends beyond the disk.".into());
        }
        end = next;
    }
    None
}
fn partition_reason(p: &DiskPartition) -> Option<String> {
    if !p.is_data || p.is_hidden || p.is_offline || p.is_read_only {
        return Some(
            "Only visible, online, writable basic data partitions can be modified.".into(),
        );
    }
    if p.encryption_status != "unencrypted" {
        return Some(
            "Encrypted partitions and partitions with unknown encryption status are protected."
                .into(),
        );
    }
    if p.health_status != "Healthy" {
        return Some("Windows reports this volume as unhealthy or unknown.".into());
    }
    None
}
fn unallocated_ranges(d: &DiskDevice) -> Vec<UnallocatedRange> {
    let mut partitions: Vec<_> = d.partitions.iter().collect();
    partitions.sort_by_key(|p| p.offset_bytes);
    let end = d.size_bytes.saturating_sub(ALIGNMENT) / ALIGNMENT * ALIGNMENT;
    let mut cursor = ALIGNMENT;
    let mut ranges = Vec::new();
    for p in partitions {
        let next = p.offset_bytes / ALIGNMENT * ALIGNMENT;
        if next > cursor {
            ranges.push(UnallocatedRange {
                offset_bytes: cursor,
                size_bytes: next - cursor,
            });
        }
        cursor = cursor.max(
            p.offset_bytes
                .saturating_add(p.size_bytes)
                .div_ceil(ALIGNMENT)
                .saturating_mul(ALIGNMENT),
        );
    }
    if end > cursor {
        ranges.push(UnallocatedRange {
            offset_bytes: cursor,
            size_bytes: end - cursor,
        });
    }
    ranges
}

fn validate_filesystem_label(r: &DiskRequest) -> Result<(), DiskError> {
    let invalid = |message: &str| DiskError::new("invalid_operation", message);
    let filesystem = r
        .filesystem
        .as_deref()
        .ok_or_else(|| invalid("Choose NTFS or exFAT."))?;
    validate_label(filesystem, r.label.as_deref())
}
fn validate_label(filesystem: &str, label: Option<&str>) -> Result<(), DiskError> {
    let invalid = |message: &str| DiskError::new("invalid_operation", message);
    let limit = match filesystem {
        "NTFS" => 32,
        "exFAT" => 15,
        _ => return Err(invalid("Only NTFS and exFAT labels are supported.")),
    };
    if label.is_some_and(|label| {
        label.encode_utf16().count() > limit
            || label
                .chars()
                .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
    }) {
        return Err(invalid(
            "The filesystem label is too long or contains reserved characters.",
        ));
    }
    Ok(())
}

fn validate_request<'a>(
    inventory: &'a DiskInventory,
    r: &DiskRequest,
) -> Result<(&'a DiskDevice, Option<&'a DiskPartition>), DiskError> {
    let invalid = |message: &str| DiskError::new("invalid_operation", message);
    if !inventory.supported {
        return Err(DiskError::new(
            "unsupported",
            "Partition management is available on Windows only.",
        ));
    }
    let matches: Vec<_> = inventory
        .disks
        .iter()
        .filter(|d| d.id == r.disk_id)
        .collect();
    if matches.len() != 1 {
        return Err(invalid(
            "The disk identity is missing or ambiguous. Refresh storage.",
        ));
    }
    let d = matches[0];
    if let Some(reason) = disk_reason(d) {
        return Err(DiskError::new("protected_disk", reason));
    }
    if let Some(letter) = &r.drive_letter {
        if letter.len() != 1 || !matches!(letter.as_bytes()[0], b'D'..=b'Z') {
            return Err(invalid("Choose one uppercase drive letter from D to Z."));
        }
        if inventory.disks.iter().flat_map(|d| &d.partitions).any(|p| {
            p.drive_letter
                .as_ref()
                .is_some_and(|existing| existing.eq_ignore_ascii_case(letter))
        }) {
            return Err(invalid("The requested drive letter is already in use."));
        }
    }
    if r.operation == DiskOperation::Create {
        if r.partition_id.is_some() {
            return Err(invalid(
                "Creation targets unallocated space, not an existing partition.",
            ));
        }
        validate_filesystem_label(r)?;
        if (d.is_boot || d.is_system) && d.partition_style != "GPT" {
            return Err(invalid(
                "Creating partitions on a Windows disk requires GPT.",
            ));
        }
        let size = r
            .size_bytes
            .ok_or_else(|| invalid("Choose a partition size."))?;
        let offset = r
            .offset_bytes
            .ok_or_else(|| invalid("Choose an unallocated extent."))?;
        if size < MIN_PARTITION
            || !size.is_multiple_of(ALIGNMENT)
            || !offset.is_multiple_of(ALIGNMENT)
        {
            return Err(invalid(
                "Use whole MiB sizes of at least 32 MiB, aligned to a whole MiB offset.",
            ));
        }
        let end = offset
            .checked_add(size)
            .ok_or_else(|| invalid("The requested extent is too large."))?;
        if d.partition_style == "MBR" && (d.partitions.len() >= 4 || end > 2_199_023_255_552) {
            return Err(invalid(
                "The MBR partition count or size limit would be exceeded.",
            ));
        }
        if !unallocated_ranges(d).iter().any(|gap| {
            offset >= gap.offset_bytes && end <= gap.offset_bytes.saturating_add(gap.size_bytes)
        }) {
            return Err(invalid(
                "The requested extent is outside fresh unallocated space.",
            ));
        }
        return Ok((d, None));
    }
    let matches: Vec<_> = d
        .partitions
        .iter()
        .filter(|p| Some(&p.id) == r.partition_id.as_ref())
        .collect();
    if matches.len() != 1 {
        return Err(invalid(
            "The partition identity is missing or ambiguous. Refresh storage.",
        ));
    }
    let p = matches[0];
    if let Some(reason) = partition_reason(p) {
        return Err(DiskError::new("protected_partition", reason));
    }
    if r.offset_bytes.is_some() {
        return Err(invalid("Moving partitions is not supported."));
    }
    if !matches!(
        r.operation,
        DiskOperation::Resize
            | DiskOperation::Optimize
            | DiskOperation::CheckFilesystem
            | DiskOperation::Rename
    ) && (p.is_boot || p.is_system || p.is_active)
    {
        return Err(DiskError::new("protected_partition", "Windows, boot, and active partitions are protected from formatting, deletion, and drive-letter changes."));
    }
    match r.operation {
        DiskOperation::Rename => {
            if r.size_bytes.is_some()
                || r.drive_letter.is_some()
                || r.filesystem.is_some()
                || r.label.is_none()
            {
                return Err(invalid(
                    "Rename accepts only the new volume label, which may be empty.",
                ));
            }
            if (p.is_system || p.is_active) && !p.is_boot {
                return Err(invalid("Boot-reserved partitions cannot be renamed."));
            }
            if p.volume_id.as_deref().is_none_or(str::is_empty) {
                return Err(invalid("A stable volume identity is required."));
            }
            validate_label(p.filesystem.as_deref().unwrap_or(""), r.label.as_deref())?;
        }
        DiskOperation::Optimize | DiskOperation::CheckFilesystem => {
            if r.size_bytes.is_some()
                || r.drive_letter.is_some()
                || r.filesystem.is_some()
                || r.label.is_some()
            {
                return Err(invalid(
                    "Drive maintenance accepts no layout or formatting options.",
                ));
            }
            if (p.is_system || p.is_active) && !p.is_boot {
                return Err(invalid(
                    "Boot-reserved and active non-Windows partitions cannot be maintained.",
                ));
            }
            if p.filesystem.as_deref() != Some("NTFS")
                || p.volume_id.as_deref().is_none_or(str::is_empty)
            {
                return Err(invalid("Drive maintenance requires a supported NTFS volume with a stable volume identity."));
            }
        }
        DiskOperation::Resize => {
            if r.drive_letter.is_some() || r.filesystem.is_some() || r.label.is_some() {
                return Err(invalid("Resize accepts only the final partition size."));
            }
            if p.is_system && !p.is_boot {
                return Err(invalid("System-reserved partitions cannot be resized."));
            }
            if p.filesystem.as_deref() != Some("NTFS") {
                return Err(invalid("Only supported NTFS partitions can be resized."));
            }
            let size = r
                .size_bytes
                .ok_or_else(|| invalid("Choose a final partition size."))?;
            let (min, max) = p.min_size_bytes.zip(p.max_size_bytes).ok_or_else(|| invalid("Windows did not report supported resize bounds. Administrator access may be required."))?;
            if size < MIN_PARTITION
                || size < min
                || size > max
                || size == p.size_bytes
                || !size.is_multiple_of(ALIGNMENT)
            {
                return Err(invalid("The requested size is unchanged or outside Windows' current supported resize bounds."));
            }
        }
        DiskOperation::DriveLetter => {
            if r.drive_letter.is_none()
                || r.size_bytes.is_some()
                || r.filesystem.is_some()
                || r.label.is_some()
            {
                return Err(invalid(
                    "A drive-letter change accepts one new drive letter only.",
                ));
            }
        }
        DiskOperation::Format => {
            if r.drive_letter.is_some() || r.size_bytes.is_some() {
                return Err(invalid(
                    "Formatting does not resize or change the drive letter.",
                ));
            }
            validate_filesystem_label(r)?;
        }
        DiskOperation::Delete => {
            if r.drive_letter.is_some()
                || r.size_bytes.is_some()
                || r.filesystem.is_some()
                || r.label.is_some()
            {
                return Err(invalid("Delete accepts no additional options."));
            }
        }
        DiskOperation::Create => unreachable!(),
    }
    Ok((d, Some(p)))
}

fn assess_resize(
    inventory: &DiskInventory,
    request: &DiskRequest,
) -> Result<DiskResizeAssessment, DiskError> {
    let disks: Vec<_> = inventory
        .disks
        .iter()
        .filter(|d| d.id == request.disk_id)
        .collect();
    if !inventory.supported || disks.len() != 1 {
        return Err(DiskError::new(
            "missing_disk",
            "Refresh storage; the selected disk is unavailable or ambiguous.",
        ));
    }
    let disk = disks[0];
    let partitions: Vec<_> = disk
        .partitions
        .iter()
        .filter(|p| Some(&p.id) == request.partition_id.as_ref())
        .collect();
    if partitions.len() != 1 {
        return Err(DiskError::new(
            "missing_partition",
            "Refresh storage; the selected partition is unavailable or ambiguous.",
        ));
    }
    let p = partitions[0];
    let bounds = p
        .min_size_bytes
        .zip(p.max_size_bytes)
        .filter(|(min, max)| *min <= p.size_bytes && p.size_bytes <= *max)
        .and_then(|(min, max)| {
            let min = min
                .div_ceil(ALIGNMENT)
                .max(MIN_PARTITION / ALIGNMENT)
                .checked_mul(ALIGNMENT)?;
            let next_offset = disk
                .partitions
                .iter()
                .filter(|part| part.offset_bytes > p.offset_bytes)
                .map(|part| part.offset_bytes)
                .min()
                .unwrap_or(disk.size_bytes.saturating_sub(ALIGNMENT));
            let max = max.min(next_offset.saturating_sub(p.offset_bytes)) / ALIGNMENT * ALIGNMENT;
            (min <= max).then_some((min, max))
        });
    let blocked_reason = disk_reason(disk).or_else(|| partition_reason(p))
        .or_else(|| (!inventory.elevated).then(|| "Administrator access is required to check resize limits.".into()))
        .or_else(|| (p.is_system && !p.is_boot).then(|| "System-reserved partitions cannot be resized.".into()))
        .or_else(|| (p.filesystem.as_deref() != Some("NTFS")).then(|| "Only supported NTFS partitions can be resized.".into()))
        .or_else(|| bounds.is_none().then(|| "Windows did not report a usable resize range. No expansion or shrink size can be recommended.".into()));
    // Never recommend a size that bypasses the same checks used when applying.
    let bounds = bounds.filter(|_| blocked_reason.is_none());
    let expandable_bytes = bounds.map_or(0, |(_, max)| max.saturating_sub(p.size_bytes));
    let end = p.offset_bytes.saturating_add(p.size_bytes);
    let aligned_end = end.div_ceil(ALIGNMENT).saturating_mul(ALIGNMENT);
    let gaps = unallocated_ranges(disk);
    let non_adjacent_free_bytes = gaps
        .iter()
        .filter(|gap| gap.offset_bytes != aligned_end)
        .fold(0u64, |total, gap| total.saturating_add(gap.size_bytes));
    let next = disk
        .partitions
        .iter()
        .filter(|part| part.offset_bytes >= end && part.id != p.id)
        .min_by_key(|part| part.offset_bytes);
    let explanation = if expandable_bytes > 0 {
        "Windows reports room to expand into adjacent space on the right. Use the maximum size below, then review the change. The disk is rechecked before applying.".into()
    } else if non_adjacent_free_bytes > 0 {
        let blocker = next
            .map(|part| format!(" Partition {} lies to the right.", part.number))
            .unwrap_or_default();
        format!("Free space exists elsewhere on this disk, but Windows cannot add it directly to this partition.{blocker} Moving partitions requires a separate offline engine, which is not available yet. Do not delete a recovery or boot partition to make room.")
    } else {
        "No usable adjacent expansion space is reported. Free space inside another volume is not unallocated space. Shrinking it does not automatically make that space usable here. Unmovable files can also limit shrinking.".into()
    };
    Ok(DiskResizeAssessment {
        disk_id: disk.id.clone(),
        partition_id: p.id.clone(),
        current_size_bytes: p.size_bytes,
        min_size_bytes: bounds.map(|(min, _)| min),
        max_size_bytes: bounds.map(|(_, max)| max),
        expandable_bytes,
        non_adjacent_free_bytes,
        explanation,
        blocked_reason,
    })
}

fn inventory(request: Option<&DiskRequest>) -> Result<DiskInventory, DiskError> {
    if !cfg!(target_os = "windows") {
        return Ok(DiskInventory {
            supported: false,
            elevated: false,
            disks: vec![],
            notice: Some(
                "Windows partition operations are unavailable on this operating system.".into(),
            ),
        });
    }
    // Shrink-limit analysis can be slow on large NTFS volumes. Only query the
    // selected resize target, never every volume while browsing the disk map.
    let resize = request.filter(|r| r.operation == DiskOperation::Resize);
    let value = run_script(
        &serde_json::json!({"mode":"inventory",
        "resize_disk_id":resize.map(|r| &r.disk_id),
        "resize_partition_id":resize.and_then(|r| r.partition_id.as_ref())}),
        false,
    )?;
    let mut result: DiskInventory = serde_json::from_value(value).map_err(|e| {
        DiskError::new(
            "invalid_inventory",
            format!("Windows returned an unexpected disk inventory: {e}"),
        )
    })?;
    for d in &mut result.disks {
        d.readonly_reason = disk_reason(d);
        d.unallocated_ranges = unallocated_ranges(d);
        for p in &mut d.partitions {
            p.readonly_reason = partition_reason(p);
        }
    }
    Ok(result)
}

#[cfg(any(target_os = "windows", test))]
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        output.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        output.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    output
}
#[cfg(not(target_os = "windows"))]
fn run_script(
    _payload: &serde_json::Value,
    _mutating: bool,
) -> Result<serde_json::Value, DiskError> {
    Err(DiskError::new(
        "unsupported",
        "Partition management is available on Windows only.",
    ))
}
#[cfg(target_os = "windows")]
fn run_script(payload: &serde_json::Value, mutating: bool) -> Result<serde_json::Value, DiskError> {
    use std::{
        io::{Read, Write},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    let system = crate::privileges::system_directory().ok_or_else(|| {
        DiskError::new(
            "system_path",
            "The trusted Windows system directory is unavailable.",
        )
    })?;
    let executable = system.join("WindowsPowerShell/v1.0/powershell.exe");
    // Only this short fixed loader is a command-line argument. The embedded,
    // trusted script is the first stdin line; typed JSON remains data after it.
    // This avoids Windows' command-line size limit without a writable script file.
    let script = base64(
        &BOOTSTRAP
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    if script.len() > 31_000 {
        return Err(DiskError::new(
            "script_size",
            "The embedded storage script exceeds Windows' command limit.",
        ));
    }
    let mut child = Command::new(executable)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &script,
        ])
        .env(
            "PSModulePath",
            system.join("WindowsPowerShell/v1.0/Modules"),
        )
        .env("PATH", &system)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| {
            DiskError::new(
                "storage_unavailable",
                format!("Windows storage tools could not start: {e}"),
            )
        })?;
    let mut stdin = child.stdin.take().unwrap();
    let mut input = base64(SCRIPT.as_bytes()).into_bytes();
    input.push(b'\n');
    input.extend(
        serde_json::to_vec(payload)
            .map_err(|e| DiskError::new("invalid_request", e.to_string()))?,
    );
    let writer = thread::spawn(move || stdin.write_all(&input));
    fn drain(mut reader: impl Read, cap: usize) -> Vec<u8> {
        let mut result = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let keep = count.min(cap.saturating_sub(result.len()));
                    result.extend_from_slice(&chunk[..keep]);
                }
            }
        }
        result
    }
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let output = thread::spawn(move || drain(stdout, 2 * 1024 * 1024));
    let errors = thread::spawn(move || drain(stderr, 256 * 1024));
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| DiskError::new("storage_failed", e.to_string()))?
        {
            break status;
        }
        if !mutating && start.elapsed() > Duration::from_secs(45) {
            timed_out = true;
            let _ = child.kill();
            break child
                .wait()
                .map_err(|e| DiskError::new("storage_failed", e.to_string()))?;
        }
        thread::sleep(Duration::from_millis(100));
    };
    let _ = writer.join();
    let output = output.join().unwrap_or_default();
    let errors = errors.join().unwrap_or_default();
    if timed_out {
        return Err(DiskError::new(
            "inventory_timeout",
            format!(
                "Windows disk discovery took too long. No disk changes were requested. {}",
                String::from_utf8_lossy(&errors)
                    .chars()
                    .take(350)
                    .collect::<String>()
            ),
        ));
    }
    let parsed = serde_json::from_slice::<serde_json::Value>(&output);
    if !status.success()
        || parsed
            .as_ref()
            .is_ok_and(|v| v.get("ok").and_then(|x| x.as_bool()) == Some(false))
    {
        let detail = parsed
            .as_ref()
            .ok()
            .and_then(|v| v.get("message"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| String::from_utf8_lossy(&errors).chars().take(600).collect());
        let suffix = if mutating {
            " Refresh inventory before another action. Windows may have applied a change before reporting this error; no rollback is claimed."
        } else {
            " No disk changes were requested."
        };
        return Err(DiskError::new(
            "storage_failed",
            format!("{detail}{suffix}"),
        ));
    }
    parsed.map_err(|_| DiskError::new("invalid_response", if mutating { "Windows returned an unreadable result. Refresh inventory before another action; the operation may have applied." } else { "Windows returned an unreadable inventory." }))
}

#[cfg(all(test, target_os = "windows"))]
#[path = "disk_manager_vhd_test.rs"]
mod vhd_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn inventory_fixture() -> DiskInventory {
        let partition = DiskPartition {
            id: "partition-guid|1048576|1".into(),
            number: 1,
            offset_bytes: ALIGNMENT,
            size_bytes: 512 * ALIGNMENT,
            drive_letter: Some("D".into()),
            label: Some("Data".into()),
            filesystem: Some("NTFS".into()),
            free_bytes: Some(300 * ALIGNMENT),
            volume_id: Some("\\\\?\\Volume{test-guid}\\".into()),
            gpt_type: Some("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".into()),
            mbr_type: 0,
            is_boot: false,
            is_system: false,
            is_hidden: false,
            is_read_only: false,
            is_offline: false,
            is_active: false,
            health_status: "Healthy".into(),
            encryption_status: "unencrypted".into(),
            is_data: true,
            min_size_bytes: Some(200 * ALIGNMENT),
            max_size_bytes: Some(900 * ALIGNMENT),
            readonly_reason: None,
        };
        DiskInventory {
            supported: true,
            elevated: true,
            notice: None,
            disks: vec![DiskDevice {
                id: "stable-disk-guid|signature|1073741824".into(),
                number: 3,
                name: "Disposable test disk".into(),
                serial: Some("test-only".into()),
                partition_style: "GPT".into(),
                bus_type: "File Backed Virtual".into(),
                size_bytes: 1024 * ALIGNMENT,
                largest_free_extent: 510 * ALIGNMENT,
                is_boot: false,
                is_system: false,
                is_read_only: false,
                is_offline: false,
                is_clustered: false,
                status: "Healthy".into(),
                readonly_reason: None,
                partitions: vec![partition],
                unallocated_ranges: vec![],
            }],
        }
    }
    fn request(inventory: &DiskInventory, operation: DiskOperation) -> DiskRequest {
        DiskRequest {
            disk_id: inventory.disks[0].id.clone(),
            partition_id: Some(inventory.disks[0].partitions[0].id.clone()),
            operation,
            size_bytes: None,
            offset_bytes: None,
            drive_letter: None,
            filesystem: None,
            label: None,
        }
    }
    #[test]
    fn resize_uses_current_ntfs_bounds_and_alignment() {
        let mut inv = inventory_fixture();
        let mut r = request(&inv, DiskOperation::Resize);
        r.size_bytes = Some(400 * ALIGNMENT);
        assert!(validate_request(&inv, &r).is_ok());
        for size in [
            100 * ALIGNMENT,
            950 * ALIGNMENT,
            400 * ALIGNMENT + 1,
            512 * ALIGNMENT,
        ] {
            r.size_bytes = Some(size);
            assert!(validate_request(&inv, &r).is_err());
        }
        r.size_bytes = Some(400 * ALIGNMENT);
        inv.disks[0].partitions[0].filesystem = Some("exFAT".into());
        assert!(validate_request(&inv, &r).is_err());
        inv.disks[0].partitions[0].filesystem = Some("NTFS".into());
        inv.disks[0].partitions[0].min_size_bytes = None;
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn resize_assessment_uses_current_aligned_bounds_and_never_plans_a_write() {
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Resize);
        let assessment = assess_resize(&inv, &r).unwrap();
        assert_eq!(assessment.expandable_bytes, 388 * ALIGNMENT);
        assert_eq!(assessment.min_size_bytes, Some(200 * ALIGNMENT));
        assert_eq!(assessment.non_adjacent_free_bytes, 0);
        assert!(assessment.blocked_reason.is_none());
        inv.disks[0].partitions[0].max_size_bytes = Some(u64::MAX);
        let assessment = assess_resize(&inv, &r).unwrap();
        assert_eq!(assessment.max_size_bytes, Some(1022 * ALIGNMENT));
        inv.disks[0].partitions[0].min_size_bytes = None;
        let assessment = assess_resize(&inv, &r).unwrap();
        assert!(assessment.blocked_reason.is_some());
        assert_eq!(assessment.expandable_bytes, 0);
        assert_eq!(assessment.max_size_bytes, None);
    }
    #[test]
    fn recovery_blocker_and_left_side_space_do_not_offer_unsafe_expansion() {
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Resize);
        let mut recovery = inv.disks[0].partitions[0].clone();
        recovery.id = "recovery".into();
        recovery.number = 2;
        recovery.offset_bytes = 513 * ALIGNMENT;
        recovery.size_bytes = 100 * ALIGNMENT;
        recovery.is_data = false;
        recovery.is_hidden = true;
        inv.disks[0].partitions.push(recovery);
        // Even an inconsistent provider upper bound must not cross a partition.
        let assessment = assess_resize(&inv, &r).unwrap();
        assert_eq!(assessment.expandable_bytes, 0);
        assert_eq!(assessment.non_adjacent_free_bytes, 410 * ALIGNMENT);
        assert!(assessment.explanation.contains("Partition 2"));
        assert!(assessment.explanation.contains("Do not delete"));
        inv.disks[0].partitions.pop();
        inv.disks[0].partitions[0].offset_bytes = 100 * ALIGNMENT;
        inv.disks[0].partitions[0].max_size_bytes = Some(512 * ALIGNMENT);
        assert!(assess_resize(&inv, &r).unwrap().non_adjacent_free_bytes >= 99 * ALIGNMENT);
    }
    #[test]
    fn inspection_respects_encryption_permissions_identity_and_unhealthy_layouts() {
        for case in 0..5 {
            let mut inv = inventory_fixture();
            let r = request(&inv, DiskOperation::Resize);
            match case {
                0 => inv.elevated = false,
                1 => inv.disks[0].partitions[0].encryption_status = "unknown".into(),
                2 => inv.disks[0].partitions[0].is_data = false,
                3 => inv.disks[0].is_offline = true,
                _ => inv.disks[0].partitions[0].offset_bytes = u64::MAX,
            }
            let assessment = assess_resize(&inv, &r).unwrap();
            assert!(assessment.blocked_reason.is_some());
            assert_eq!(assessment.expandable_bytes, 0);
        }
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Resize);
        inv.disks.push(inv.disks[0].clone());
        assert!(assess_resize(&inv, &r).is_err());
    }
    #[test]
    fn maintenance_allows_running_windows_but_never_reserved_or_additional_options() {
        for operation in [DiskOperation::Optimize, DiskOperation::CheckFilesystem] {
            let mut inv = inventory_fixture();
            let p = &mut inv.disks[0].partitions[0];
            p.is_boot = true;
            p.is_system = true;
            p.is_active = true;
            let mut r = request(&inv, operation);
            assert!(validate_request(&inv, &r).is_ok());
            r.size_bytes = Some(400 * ALIGNMENT);
            assert!(validate_request(&inv, &r).is_err());
            r.size_bytes = None;
            inv.disks[0].partitions[0].is_boot = false;
            assert!(validate_request(&inv, &r).is_err());
            let p = &mut inv.disks[0].partitions[0];
            p.is_boot = true;
            p.filesystem = Some("exFAT".into());
            assert!(validate_request(&inv, &r).is_err());
            let p = &mut inv.disks[0].partitions[0];
            p.filesystem = Some("NTFS".into());
            p.volume_id = None;
            assert!(validate_request(&inv, &r).is_err());
        }
    }
    #[test]
    fn rename_preserves_layout_and_rejects_reserved_volumes_and_invalid_labels() {
        let mut inv = inventory_fixture();
        let mut r = request(&inv, DiskOperation::Rename);
        r.label = Some("Work files".into());
        assert!(validate_request(&inv, &r).is_ok());
        r.label = Some(String::new());
        assert!(validate_request(&inv, &r).is_ok());
        for label in [
            "x".repeat(33),
            "😀".repeat(17),
            "bad\nlabel".into(),
            "bad/label".into(),
        ] {
            r.label = Some(label);
            assert!(validate_request(&inv, &r).is_err());
        }
        r.label = Some("Work".into());
        r.filesystem = Some("NTFS".into());
        assert!(validate_request(&inv, &r).is_err());
        r.filesystem = None;
        inv.disks[0].partitions[0].is_system = true;
        assert!(validate_request(&inv, &r).is_err());
        inv.disks[0].partitions[0].is_boot = true;
        assert!(validate_request(&inv, &r).is_ok());
        inv.disks[0].partitions[0].filesystem = Some("exFAT".into());
        r.label = Some("x".repeat(16));
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn windows_volume_only_accepts_supported_resize() {
        let mut inv = inventory_fixture();
        inv.disks[0].is_boot = true;
        inv.disks[0].is_system = true;
        let p = &mut inv.disks[0].partitions[0];
        p.is_boot = true;
        p.is_system = true;
        p.is_active = true;
        p.drive_letter = Some("C".into());
        let mut r = request(&inv, DiskOperation::Resize);
        r.size_bytes = Some(400 * ALIGNMENT);
        assert!(validate_request(&inv, &r).is_ok());
        r = request(&inv, DiskOperation::Delete);
        assert_eq!(
            validate_request(&inv, &r).unwrap_err().code,
            "protected_partition"
        );
        r = request(&inv, DiskOperation::Format);
        r.filesystem = Some("NTFS".into());
        assert!(validate_request(&inv, &r).is_err());
        r = request(&inv, DiskOperation::DriveLetter);
        r.drive_letter = Some("F".into());
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn encrypted_unknown_and_reserved_partitions_are_rejected() {
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Delete);
        for status in ["encrypted", "unknown", "decrypting"] {
            inv.disks[0].partitions[0].encryption_status = status.into();
            assert!(validate_request(&inv, &r).is_err());
        }
        inv.disks[0].partitions[0].encryption_status = "unencrypted".into();
        inv.disks[0].partitions[0].is_data = false;
        assert!(validate_request(&inv, &r).is_err());
        inv.disks[0].partitions[0].is_data = true;
        inv.disks[0].partitions[0].is_hidden = true;
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn blocked_disk_types_and_ambiguous_identities_never_plan() {
        for change in 0..8 {
            let mut inv = inventory_fixture();
            let r = request(&inv, DiskOperation::Delete);
            match change {
                0 => inv.disks[0].is_offline = true,
                1 => inv.disks[0].is_read_only = true,
                2 => inv.disks[0].is_clustered = true,
                3 => inv.disks[0].bus_type = "Spaces".into(),
                4 => inv.disks[0].partition_style = "RAW".into(),
                5 => inv.disks[0].partitions[0].mbr_type = 66,
                6 => {
                    inv.disks[0].partitions[0].gpt_type =
                        Some("af9b60a0-1431-4f62-bc68-3311714a69ad".into())
                }
                _ => {
                    inv.disks[0].partitions[0].gpt_type =
                        Some("5808c8aa-7e8f-42e0-85d2-e1e90434cfb3".into())
                }
            }
            assert!(validate_request(&inv, &r).is_err());
        }
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Delete);
        inv.disks.push(inv.disks[0].clone());
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn creation_stays_inside_real_aligned_free_extents() {
        let inv = inventory_fixture();
        let mut r = request(&inv, DiskOperation::Create);
        r.partition_id = None;
        r.offset_bytes = Some(513 * ALIGNMENT);
        r.size_bytes = Some(100 * ALIGNMENT);
        r.drive_letter = Some("F".into());
        r.filesystem = Some("NTFS".into());
        assert!(validate_request(&inv, &r).is_ok());
        for offset in [0, 500 * ALIGNMENT, 513 * ALIGNMENT + 1, 1000 * ALIGNMENT] {
            r.offset_bytes = Some(offset);
            assert!(validate_request(&inv, &r).is_err());
        }
        r.offset_bytes = Some(513 * ALIGNMENT);
        r.size_bytes = Some(u64::MAX);
        assert!(validate_request(&inv, &r).is_err());
        r.size_bytes = Some(100 * ALIGNMENT);
        r.filesystem = None;
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn free_extents_reserve_disk_headers_and_do_not_overlap_partitions() {
        let mut inv = inventory_fixture();
        inv.disks[0].partitions[0].offset_bytes = 32 * ALIGNMENT;
        let gaps = unallocated_ranges(&inv.disks[0]);
        assert_eq!(gaps[0].offset_bytes, ALIGNMENT);
        assert_eq!(gaps[0].size_bytes, 31 * ALIGNMENT);
        assert_eq!(gaps[1].offset_bytes, 544 * ALIGNMENT);
        assert_eq!(
            gaps[1].offset_bytes + gaps[1].size_bytes,
            inv.disks[0].size_bytes - ALIGNMENT
        );
    }
    #[test]
    fn layout_identity_changes_are_detected_but_live_free_space_is_not_structural() {
        let inv = inventory_fixture();
        let original = disk_guard(&inv.disks[0]);
        let mut changed = inv.disks[0].clone();
        changed.partitions[0].free_bytes = Some(1);
        assert_eq!(disk_guard(&changed), original);
        changed.partitions[0].size_bytes -= ALIGNMENT;
        assert_ne!(disk_guard(&changed), original);
        changed = inv.disks[0].clone();
        changed.id = "replacement-disk-at-the-same-number".into();
        assert_ne!(disk_guard(&changed), original);
        changed = inv.disks[0].clone();
        changed.partitions[0].volume_id = Some("replacement-filesystem".into());
        assert_ne!(disk_guard(&changed), original);
    }
    #[test]
    fn drive_letters_and_filesystem_labels_cannot_be_commands() {
        let inv = inventory_fixture();
        let mut r = request(&inv, DiskOperation::DriveLetter);
        for letter in ["C", "D", "z", "Z; Remove-Partition", "ZZ"] {
            r.drive_letter = Some(letter.into());
            assert!(validate_request(&inv, &r).is_err());
        }
        r.drive_letter = Some("Z".into());
        assert!(validate_request(&inv, &r).is_ok());
        r = request(&inv, DiskOperation::Format);
        r.filesystem = Some("NTFS".into());
        r.label = Some("My files".into());
        assert!(validate_request(&inv, &r).is_ok());
        r.label = Some("bad\nlabel".into());
        assert!(validate_request(&inv, &r).is_err());
        r.label = Some("a".repeat(33));
        assert!(validate_request(&inv, &r).is_err());
    }
    #[test]
    fn wrong_confirmation_expired_and_replaced_plans_never_reach_the_os() {
        let inv = inventory_fixture();
        let manager = DiskManager::default();
        let r = request(&inv, DiskOperation::Delete);
        let plan = manager
            .preview_inventory(r.clone(), &inv, now_ms())
            .unwrap();
        assert_eq!(
            manager.apply(plan.plan_id, "yes".into()).unwrap_err().code,
            "confirmation_required"
        );
        assert!(!manager.is_busy());
        let replacement = manager
            .preview_inventory(r.clone(), &inv, now_ms())
            .unwrap();
        assert_eq!(
            manager
                .apply(plan.plan_id, plan.confirmation_text)
                .unwrap_err()
                .code,
            "changed_plan"
        );
        assert!(replacement.plan_id > plan.plan_id);
        let expired = manager.preview_inventory(r, &inv, 0).unwrap();
        assert_eq!(
            manager
                .apply(expired.plan_id, expired.confirmation_text)
                .unwrap_err()
                .code,
            "expired_plan"
        );
        assert!(!manager.is_busy());
    }
    #[test]
    fn busy_state_blocks_concurrent_previews_and_releases_on_errors() {
        let inv = inventory_fixture();
        let manager = DiskManager::default();
        manager.state.lock().unwrap().busy = true;
        assert_eq!(
            manager
                .preview_inventory(request(&inv, DiskOperation::Delete), &inv, now_ms())
                .unwrap_err()
                .code,
            "busy"
        );
        let guard = BusyGuard(manager.state.clone());
        assert!(manager.is_busy());
        drop(guard);
        assert!(!manager.is_busy());
    }
    #[test]
    fn fixed_script_is_encoded_within_windows_command_limit() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert!(SCRIPT.len() < 128 * 1024);
        assert!(
            base64(
                &BOOTSTRAP
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>()
            )
            .len()
                < 31_000
        );
        assert!(!SCRIPT.contains("Invoke-Expression"));
        assert!(!SCRIPT.contains("-Force"));
    }
    #[test]
    fn malformed_geometry_is_not_treated_as_available_space() {
        let mut inv = inventory_fixture();
        let r = request(&inv, DiskOperation::Delete);
        let mut overlap = inv.disks[0].partitions[0].clone();
        overlap.id = "different-id".into();
        overlap.number = 2;
        overlap.offset_bytes += ALIGNMENT;
        inv.disks[0].partitions.push(overlap);
        assert!(validate_request(&inv, &r).is_err());
        inv.disks[0].partitions.pop();
        inv.disks[0].partitions[0].offset_bytes = u64::MAX;
        assert!(validate_request(&inv, &r).is_err());
    }
}
