//! Authoritative, non-writing batch planner. Physical recovery scheduling is
//! deliberately unavailable until the separate image engine has an OS adapter.
use crate::disk_manager::{DiskDevice, DiskError, DiskPartition, UnallocatedRange};
use serde::{Deserialize, Serialize};
const MIB: u64 = 1_048_576;
fn error(message: impl Into<String>) -> DiskError {
    DiskError {
        code: "invalid_disk_batch".into(),
        message: message.into(),
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskDraft {
    pub schema_version: u32,
    pub baseline: DiskDevice,
    pub edits: Vec<DiskBatchEdit>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DiskBatchEdit {
    Resize {
        partition_id: String,
        offset_bytes: u64,
        size_bytes: u64,
    },
    Create {
        draft_id: String,
        offset_bytes: u64,
        size_bytes: u64,
        label: String,
        drive_letter: Option<String>,
        filesystem: String,
    },
    ExtendInto {
        partition_id: String,
        gap_offset_bytes: u64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskBatchStep {
    pub kind: String,
    pub partition_id: String,
    pub from_offset_bytes: u64,
    pub to_offset_bytes: u64,
    pub from_size_bytes: u64,
    pub to_size_bytes: u64,
    pub description: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskBatchPlan {
    pub plan_id: Option<String>,
    pub geometry_digest: Option<String>,
    pub expires_at_ms: Option<u64>,
    pub filesystem_limits: Vec<sysctrl_disk_engine::review::FilesystemLimit>,
    pub recovery_readiness: sysctrl_disk_engine::review::Readiness,
    pub projected: DiskDevice,
    pub steps: Vec<DiskBatchStep>,
    pub requires_recovery: bool,
    pub can_schedule: bool,
    pub blockers: Vec<String>,
    pub confirmation_text: String,
}
#[derive(Debug, Serialize)]
pub struct DiskRecoveryJob {
    pub state: &'static str,
    pub can_schedule: bool,
    pub blockers: Vec<String>,
}
pub fn recovery_status() -> DiskRecoveryJob {
    DiskRecoveryJob {state:"unavailable",can_schedule:false,blockers:vec!["The native Windows recovery executor is under disposable-VM validation. Physical disk operations remain unavailable until boot, interruption and dedicated hardware tests pass. Same-disk checkpoint storage is unfinished.".into()]}
}
fn geometry(d: &DiskDevice) -> Result<(), DiskError> {
    if d.size_bytes > 9_007_199_254_740_991 || d.size_bytes < 64 * MIB || d.partitions.len() > 128 {
        return Err(error("Unsupported disk dimensions"));
    }
    let mut spans = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for p in &d.partitions {
        let end = p
            .offset_bytes
            .checked_add(p.size_bytes)
            .ok_or_else(|| error("Partition geometry overflow"))?;
        if p.id.is_empty()
            || !ids.insert(&p.id)
            || p.size_bytes == 0
            || p.offset_bytes < MIB
            || end > d.size_bytes - MIB
            || spans.iter().any(|(a, b)| p.offset_bytes < *b && *a < end)
        {
            return Err(error(
                "Partition geometry is overlapping, ambiguous or outside the disk",
            ));
        }
        spans.push((p.offset_bytes, end));
    }
    Ok(())
}
fn gaps(d: &mut DiskDevice) -> Result<(), DiskError> {
    geometry(d)?;
    d.partitions.sort_by_key(|p| p.offset_bytes);
    d.unallocated_ranges.clear();
    let mut start = MIB;
    for p in &d.partitions {
        let end = p.offset_bytes / MIB * MIB;
        if end > start {
            d.unallocated_ranges.push(UnallocatedRange {
                offset_bytes: start,
                size_bytes: end - start,
            });
        }
        start = (p.offset_bytes + p.size_bytes).div_ceil(MIB) * MIB;
    }
    let end = (d.size_bytes - MIB) / MIB * MIB;
    if end > start {
        d.unallocated_ranges.push(UnallocatedRange {
            offset_bytes: start,
            size_bytes: end - start,
        });
    }
    d.largest_free_extent = d
        .unallocated_ranges
        .iter()
        .map(|g| g.size_bytes)
        .max()
        .unwrap_or(0);
    Ok(())
}
fn eligible(p: &DiskPartition) -> Result<(), DiskError> {
    let recovery = p.gpt_type.as_deref().is_some_and(|g| {
        g.trim_matches(['{', '}'])
            .eq_ignore_ascii_case("de94bba4-06d1-4d40-a16a-bfd50179d6ac")
    });
    if (!p.is_data && !recovery)
        || p.is_system
        || p.is_read_only
        || p.is_offline
        || p.filesystem.as_deref() != Some("NTFS")
        || p.encryption_status != "unencrypted"
        || p.health_status != "Healthy"
    {
        return Err(error("Only healthy, unencrypted NTFS data/Windows/recovery partitions can be planned. EFI/MSR and unsupported partitions remain protected."));
    }
    Ok(())
}
fn step(steps: &mut Vec<DiskBatchStep>, kind: &str, p: &DiskPartition, offset: u64, size: u64) {
    steps.push(DiskBatchStep {
        kind: kind.into(),
        partition_id: p.id.clone(),
        from_offset_bytes: p.offset_bytes,
        to_offset_bytes: offset,
        from_size_bytes: p.size_bytes,
        to_size_bytes: size,
        description: format!(
            "{kind} {}: {} MiB at {} MiB -> {} MiB at {} MiB",
            p.drive_letter.as_deref().unwrap_or(&p.id),
            p.size_bytes / MIB,
            p.offset_bytes / MIB,
            size / MIB,
            offset / MIB
        ),
    });
}
fn resize(
    d: &mut DiskDevice,
    steps: &mut Vec<DiskBatchStep>,
    id: &str,
    offset: u64,
    size: u64,
) -> Result<(), DiskError> {
    let index = d
        .partitions
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| error("Partition no longer exists in this draft"))?;
    let mut p = d.partitions[index].clone();
    eligible(&p)?;
    let end = offset
        .checked_add(size)
        .ok_or_else(|| error("Requested geometry overflows"))?;
    if size < 32 * MIB
        || !size.is_multiple_of(MIB)
        || !offset.is_multiple_of(MIB)
        || offset < MIB
        || end > d.size_bytes - MIB
        || d.partitions
            .iter()
            .any(|q| q.id != p.id && offset < q.offset_bytes + q.size_bytes && q.offset_bytes < end)
    {
        return Err(error(
            "Requested partition overlaps another partition or exceeds the available space",
        ));
    }
    if size < p.size_bytes {
        let minimum = p
            .min_size_bytes
            .unwrap_or(p.size_bytes.saturating_sub(p.free_bytes.unwrap_or(0)))
            .max(32 * MIB);
        if size < minimum {
            return Err(error("Requested shrink is below the currently known minimum. Windows allocation limits need a fresh assessment."));
        }
        step(steps, "shrink", &p, p.offset_bytes, size);
        p.size_bytes = size;
    }
    if offset != p.offset_bytes {
        step(steps, "move", &p, offset, p.size_bytes);
        p.offset_bytes = offset;
    }
    if size > p.size_bytes {
        step(steps, "grow", &p, p.offset_bytes, size);
        p.size_bytes = size;
    }
    p.free_bytes = None;
    p.min_size_bytes = Some(size.min(p.min_size_bytes.unwrap_or(size)));
    p.max_size_bytes = None;
    d.partitions[index] = p;
    gaps(d)
}
pub(crate) fn signature(d: &DiskDevice) -> serde_json::Value {
    serde_json::json!([
        d.id,
        d.size_bytes,
        d.partition_style,
        d.is_read_only,
        d.is_offline,
        d.is_clustered,
        d.status,
        d.partitions
            .iter()
            .map(|p| serde_json::json!([
                p.id,
                p.offset_bytes,
                p.size_bytes,
                p.filesystem,
                p.gpt_type,
                p.is_data,
                p.is_system,
                p.is_read_only,
                p.is_offline,
                p.encryption_status,
                p.health_status
            ]))
            .collect::<Vec<_>>()
    ])
}
pub fn preview(draft: &DiskDraft, current: &DiskDevice) -> Result<DiskBatchPlan, DiskError> {
    if draft.schema_version != 1
        || draft.edits.len() > 64
        || current.partition_style != "GPT"
        || current.readonly_reason.is_some()
        || current.is_read_only
        || current.is_offline
        || current.is_clustered
        || current.status != "Healthy"
    {
        return Err(error("This disk or draft is unsupported"));
    }
    if signature(&draft.baseline) != signature(current) {
        return Err(error(
            "The actual disk changed. Discard this draft and read the disk again before planning.",
        ));
    }
    let mut disk = current.clone();
    gaps(&mut disk)?;
    let mut steps = Vec::new();
    for edit in &draft.edits {
        match edit {
            DiskBatchEdit::Resize {
                partition_id,
                offset_bytes,
                size_bytes,
            } => resize(
                &mut disk,
                &mut steps,
                partition_id,
                *offset_bytes,
                *size_bytes,
            )?,
            DiskBatchEdit::Create {
                draft_id,
                offset_bytes,
                size_bytes,
                label,
                drive_letter,
                filesystem,
            } => {
                if !draft_id.starts_with("draft:")
                    || draft_id.len() > 80
                    || disk.partitions.iter().any(|p| p.id == *draft_id)
                    || filesystem != "NTFS"
                    || label.chars().count() > 32
                    || label
                        .chars()
                        .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
                    || drive_letter.as_ref().is_some_and(|l| {
                        l.len() != 1
                            || !l.as_bytes()[0].is_ascii_uppercase()
                            || l.as_bytes()[0] < b'D'
                            || disk
                                .partitions
                                .iter()
                                .any(|p| p.drive_letter.as_ref() == Some(l))
                    })
                {
                    return Err(error(
                        "Invalid draft partition identity, label, filesystem or drive letter",
                    ));
                }
                if *size_bytes < 32 * MIB
                    || size_bytes % MIB != 0
                    || offset_bytes % MIB != 0
                    || !disk.unallocated_ranges.iter().any(|g| {
                        *offset_bytes >= g.offset_bytes
                            && offset_bytes
                                .checked_add(*size_bytes)
                                .is_some_and(|end| end <= g.offset_bytes + g.size_bytes)
                    })
                {
                    return Err(error("New partition does not fit in unallocated space"));
                }
                let p = DiskPartition {
                    id: draft_id.clone(),
                    number: 0,
                    offset_bytes: *offset_bytes,
                    size_bytes: *size_bytes,
                    drive_letter: drive_letter.clone(),
                    label: Some(label.clone()),
                    filesystem: Some("NTFS".into()),
                    free_bytes: Some(*size_bytes),
                    volume_id: None,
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
                    min_size_bytes: Some(32 * MIB),
                    max_size_bytes: None,
                    readonly_reason: None,
                };
                step(&mut steps, "create", &p, *offset_bytes, *size_bytes);
                disk.partitions.push(p);
                gaps(&mut disk)?;
            }
            DiskBatchEdit::ExtendInto {
                partition_id,
                gap_offset_bytes,
            } => {
                let target = disk
                    .partitions
                    .iter()
                    .find(|p| p.id == *partition_id)
                    .cloned()
                    .ok_or_else(|| error("Target partition is missing"))?;
                eligible(&target)?;
                let gap = disk
                    .unallocated_ranges
                    .iter()
                    .find(|g| g.offset_bytes == *gap_offset_bytes)
                    .cloned()
                    .ok_or_else(|| error("Unallocated space changed"))?;
                let right = gap.offset_bytes >= target.offset_bytes + target.size_bytes;
                let mut between: Vec<_> = disk
                    .partitions
                    .iter()
                    .filter(|p| {
                        if right {
                            p.offset_bytes >= target.offset_bytes + target.size_bytes
                                && p.offset_bytes < gap.offset_bytes
                        } else {
                            p.offset_bytes >= gap.offset_bytes + gap.size_bytes
                                && p.offset_bytes < target.offset_bytes
                        }
                    })
                    .cloned()
                    .collect();
                if right {
                    between.reverse();
                }
                // Pack intervening partitions against the far edge of the chosen
                // gap, coalescing additional gaps without crossing other volumes.
                let mut boundary = if right {
                    gap.offset_bytes + gap.size_bytes
                } else {
                    gap.offset_bytes
                };
                for p in between {
                    let to = if right {
                        boundary
                            .checked_sub(p.size_bytes)
                            .ok_or_else(|| error("Move underflow"))?
                    } else {
                        boundary
                    };
                    resize(&mut disk, &mut steps, &p.id, to, p.size_bytes)?;
                    boundary = if right { to } else { to + p.size_bytes };
                }
                let (offset, size) = if right {
                    (target.offset_bytes, boundary - target.offset_bytes)
                } else {
                    (boundary, target.offset_bytes + target.size_bytes - boundary)
                };
                resize(&mut disk, &mut steps, &target.id, offset, size)?;
            }
        }
        if steps.len() > 256 {
            return Err(error("Too many dependent operations"));
        }
    }
    Ok(DiskBatchPlan {
        plan_id: None,
        geometry_digest: None,
        expires_at_ms: None,
        filesystem_limits: vec![],
        recovery_readiness: sysctrl_disk_engine::review::Readiness {
            execution_scope: "unavailable".into(),
            recovery_image_prepared: false,
            safe_storage_verified: false,
            blockers: recovery_status().blockers,
        },
        projected: disk,
        steps,
        requires_recovery: !draft.edits.is_empty(),
        can_schedule: false,
        blockers: recovery_status().blockers,
        confirmation_text: format!("APPLY DISK {}", current.number),
    })
}
#[tauri::command]
pub async fn preview_disk_batch(
    app: tauri::AppHandle,
    draft: DiskDraft,
) -> Result<DiskBatchPlan, DiskError> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let inventory = app
            .state::<crate::disk_manager::DiskManager>()
            .inventory()?;
        let current = inventory
            .disks
            .iter()
            .find(|d| d.id == draft.baseline.id)
            .ok_or_else(|| error("Disk is no longer present"))?;
        let plan = preview(&draft, current)?;
        app.state::<crate::disk_recovery::RecoveryManager>()
            .review(draft, current, plan)
    })
    .await
    .map_err(|_| error("Disk planner could not finish"))?
}
#[cfg(test)]
pub fn unsupported_schedule(
    draft: DiskDraft,
    confirmation: String,
) -> Result<DiskRecoveryJob, DiskError> {
    let _ = (draft, confirmation);
    Err(DiskError {
        code: "recovery_unavailable".into(),
        message: recovery_status().blockers.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> DiskDevice {
        let partition = DiskPartition {
            id: "partition-guid|1048576|1".into(),
            number: 1,
            offset_bytes: MIB,
            size_bytes: 512 * MIB,
            drive_letter: Some("D".into()),
            label: Some("Data".into()),
            filesystem: Some("NTFS".into()),
            free_bytes: Some(300 * MIB),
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
            min_size_bytes: Some(200 * MIB),
            max_size_bytes: Some(900 * MIB),
            readonly_reason: None,
        };
        crate::disk_manager::DiskInventory {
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
                size_bytes: 1024 * MIB,
                largest_free_extent: 510 * MIB,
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
        .disks
        .remove(0)
    }

    fn draft(d: &DiskDevice, edits: Vec<DiskBatchEdit>) -> DiskDraft {
        DiskDraft {
            schema_version: 1,
            baseline: d.clone(),
            edits,
        }
    }
    fn change(d: &DiskDevice, offset: u64, size: u64) -> DiskBatchEdit {
        DiskBatchEdit::Resize {
            partition_id: d.partitions[0].id.clone(),
            offset_bytes: offset * MIB,
            size_bytes: size * MIB,
        }
    }
    #[test]
    fn shrink_then_create_is_a_nonwriting_batch() {
        let d = fixture();
        let before = serde_json::to_value(&d).unwrap();
        let plan = preview(
            &draft(
                &d,
                vec![
                    change(&d, 1, 300),
                    DiskBatchEdit::Create {
                        draft_id: "draft:new".into(),
                        offset_bytes: 301 * MIB,
                        size_bytes: 212 * MIB,
                        label: "Photos".into(),
                        drive_letter: Some("E".into()),
                        filesystem: "NTFS".into(),
                    },
                ],
            ),
            &d,
        )
        .unwrap();
        assert_eq!(
            plan.steps
                .iter()
                .map(|s| s.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["shrink", "create"]
        );
        assert_eq!(plan.projected.partitions[1].offset_bytes, 301 * MIB);
        assert!(!plan.can_schedule);
        assert!(plan.requires_recovery);
        assert_eq!(serde_json::to_value(&d).unwrap(), before);
    }
    #[test]
    fn left_shrink_and_left_growth_have_ordered_steps() {
        let d = fixture();
        let p = preview(&draft(&d, vec![change(&d, 213, 300)]), &d).unwrap();
        assert_eq!(
            p.steps.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(),
            vec!["shrink", "move"]
        );
        let mut d = p.projected;
        d.partitions[0].min_size_bytes = Some(200 * MIB);
        let p = preview(&draft(&d, vec![change(&d, 1, 512)]), &d).unwrap();
        assert_eq!(
            p.steps.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(),
            vec!["move", "grow"]
        );
    }
    #[test]
    fn distant_right_and_left_space_moves_intervening_partition_first() {
        for left in [false, true] {
            let mut d = fixture();
            d.partitions[0].size_bytes = 300 * MIB;
            if left {
                d.partitions[0].offset_bytes = 601 * MIB;
            }
            let mut between = d.partitions[0].clone();
            between.id = "intervening".into();
            between.offset_bytes = 301 * MIB;
            between.size_bytes = 300 * MIB;
            between.drive_letter = Some("E".into());
            d.partitions.push(between);
            let gap = if left { 1 } else { 601 };
            let p = preview(
                &draft(
                    &d,
                    vec![DiskBatchEdit::ExtendInto {
                        partition_id: d.partitions[0].id.clone(),
                        gap_offset_bytes: gap * MIB,
                    }],
                ),
                &d,
            )
            .unwrap();
            assert_eq!(p.steps[0].kind, "move");
            assert_eq!(p.steps[0].partition_id, "intervening");
            let target = p
                .projected
                .partitions
                .iter()
                .find(|p| p.id == d.partitions[0].id)
                .unwrap();
            assert_eq!(target.size_bytes, if left { 600 * MIB } else { 722 * MIB });
        }
    }
    #[test]
    fn protected_intervening_and_encrypted_partition_are_rejected() {
        let mut d = fixture();
        d.partitions[0].size_bytes = 300 * MIB;
        let mut protected = d.partitions[0].clone();
        protected.id = "efi".into();
        protected.offset_bytes = 301 * MIB;
        protected.size_bytes = 100 * MIB;
        protected.is_system = true;
        d.partitions.push(protected);
        assert!(preview(
            &draft(
                &d,
                vec![DiskBatchEdit::ExtendInto {
                    partition_id: d.partitions[0].id.clone(),
                    gap_offset_bytes: 401 * MIB
                }]
            ),
            &d
        )
        .is_err());
        d = fixture();
        d.partitions[0].encryption_status = "unknown".into();
        assert!(preview(&draft(&d, vec![change(&d, 1, 300)]), &d).is_err());
    }
    #[test]
    fn stale_geometry_and_boundaries_and_malformed_drafts_are_rejected() {
        let d = fixture();
        let request = draft(&d, vec![change(&d, 1, 300)]);
        let mut current = d.clone();
        current.partitions[0].size_bytes += MIB;
        assert!(preview(&request, &current).is_err());
        for (offset, size) in [(1, 199), (0, 512), (2, 1024), (1020, 32)] {
            assert!(preview(&draft(&d, vec![change(&d, offset, size)]), &d).is_err());
        }
        assert!(serde_json::from_str::<DiskBatchEdit>(
            r#"{"kind":"resize","partition_id":"x","offset_bytes":-1,"size_bytes":100}"#
        )
        .is_err());
        let mut invalid = draft(&d, vec![]);
        invalid.schema_version = 2;
        assert!(preview(&invalid, &d).is_err());
    }
    #[test]
    fn renumbering_does_not_change_identity_and_scheduling_always_refuses() {
        let d = fixture();
        let request = draft(&d, vec![change(&d, 1, 300)]);
        let mut current = d.clone();
        current.number = 11;
        assert!(preview(&request, &current).is_ok());
        assert_eq!(
            unsupported_schedule(request, "APPLY DISK 11".into())
                .unwrap_err()
                .code,
            "recovery_unavailable"
        );
    }
}
