//! Windows power-policy frequency limits. No CPU voltage/ratio driver is bundled.
//! Discovery is read-only; original AC/DC policy is persisted before any setter.
use crate::tuning::TuningError;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::Manager;

const NO_VENDOR: &str = "SysCtrl has no supported vendor integration for this control. CPU voltage and overclocking SDK access, redistribution rights and physical validation have not been established.";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FrequencyGroup {
    pub setting_id: String,
    pub ac_mhz: u32,
    pub dc_mhz: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CpuPolicy {
    pub cpu_id: String,
    pub scheme_id: String,
    pub groups: Vec<FrequencyGroup>,
}
#[derive(Serialize)]
pub struct CpuFeature {
    pub available: bool,
    pub reason: Option<String>,
    pub evidence: String,
}
#[derive(Serialize)]
pub struct CpuTuningStatus {
    pub platform: &'static str,
    pub cpu_name: String,
    pub vendor: String,
    pub policy: Option<CpuPolicy>,
    pub frequency_cap: CpuFeature,
    pub overclocking: CpuFeature,
    pub undervolting: CpuFeature,
    pub can_restore: bool,
    pub restore_reason: Option<String>,
    pub physical_validation: &'static str,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CpuAction {
    FrequencyCap { ac_mhz: u32, dc_mhz: u32 },
    Restore {},
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CpuRequest {
    pub expected: CpuPolicy,
    pub acknowledge_risk: bool,
    pub action: CpuAction,
}
#[derive(Serialize)]
pub struct CpuResult {
    pub requested: CpuPolicy,
    pub readback: Option<CpuPolicy>,
    pub accepted: bool,
    pub verified: bool,
    pub restored_after_failure: bool,
    pub message: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    original: CpuPolicy,
    expected: CpuPolicy,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backups {
    entries: Vec<Backup>,
}
fn err(code: &'static str, message: impl Into<String>) -> TuningError {
    TuningError::new(code, message)
}
fn valid_mhz(value: u32) -> bool {
    value == 0 || (100..=64_000).contains(&value)
}
fn load(path: &Path) -> Result<Backups, TuningError> {
    if !path.exists() {
        return Ok(Backups::default());
    }
    let raw = std::fs::read(path).map_err(|e| err("backup_unavailable", e.to_string()))?;
    if raw.len() > 32_768 {
        return Err(err(
            "backup_invalid",
            "CPU restore history is too large. No setting was changed.",
        ));
    }
    let records: Backups = serde_json::from_slice(&raw).map_err(|_| err("backup_invalid", "CPU restore history is unreadable. Preserve the file before repairing it; no setting was changed."))?;
    if records.entries.len() > 16
        || records.entries.iter().any(|b| {
            b.original.cpu_id != b.expected.cpu_id
                || b.original.scheme_id != b.expected.scheme_id
                || b.original.groups.iter().map(|g| &g.setting_id).ne(b
                    .expected
                    .groups
                    .iter()
                    .map(|g| &g.setting_id))
                || !valid_policy(&b.original)
                || !valid_policy(&b.expected)
        })
    {
        return Err(err(
            "backup_invalid",
            "CPU restore history has invalid identities or ranges.",
        ));
    }
    Ok(records)
}
fn valid_policy(p: &CpuPolicy) -> bool {
    !p.cpu_id.is_empty()
        && p.cpu_id.len() <= 512
        && p.scheme_id.len() == 36
        && (1..=2).contains(&p.groups.len())
        && p.groups.iter().all(|g| {
            (g.setting_id == "75b0ae3f-bce0-45a7-8c89-c9611c25e100"
                || g.setting_id == "75b0ae3f-bce0-45a7-8c89-c9611c25e101")
                && valid_mhz(g.ac_mhz)
                && valid_mhz(g.dc_mhz)
        })
        && (p.groups.len() == 1 || p.groups[0].setting_id != p.groups[1].setting_id)
}
#[cfg(any(target_os = "windows", test))]
fn values_are_ours(actual: &CpuPolicy, before: &CpuPolicy, target: &CpuPolicy) -> bool {
    actual.cpu_id == before.cpu_id
        && actual.scheme_id == before.scheme_id
        && actual.groups.len() == before.groups.len()
        && actual
            .groups
            .iter()
            .zip(&before.groups)
            .zip(&target.groups)
            .all(|((a, b), t)| {
                a.setting_id == b.setting_id
                    && (a.ac_mhz == b.ac_mhz || a.ac_mhz == t.ac_mhz)
                    && (a.dc_mhz == b.dc_mhz || a.dc_mhz == t.dc_mhz)
            })
}
#[cfg(any(target_os = "windows", test))]
fn save(path: &Path, records: &Backups) -> Result<(), TuningError> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| err("backup_unavailable", "No CPU settings directory"))?;
    std::fs::create_dir_all(parent).map_err(|e| err("backup_unavailable", e.to_string()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)
        .map_err(|e| err("backup_unavailable", e.to_string()))?;
    file.write_all(
        &serde_json::to_vec(records).map_err(|e| err("backup_unavailable", e.to_string()))?,
    )
    .and_then(|_| file.as_file().sync_all())
    .map_err(|e| err("backup_unavailable", e.to_string()))?;
    file.persist(path)
        .map_err(|e| err("backup_unavailable", e.to_string()))?;
    Ok(())
}
#[cfg(any(target_os = "windows", test))]
trait CpuControl {
    fn snapshot(&self) -> Result<CpuPolicy, TuningError>;
    fn write(&mut self, policy: &CpuPolicy) -> Result<(), TuningError>;
}
#[cfg(any(target_os = "windows", test))]
fn execute(
    control: &mut impl CpuControl,
    request: &CpuRequest,
    path: &Path,
    administrator: bool,
) -> Result<CpuResult, TuningError> {
    if !administrator {
        return Err(err(
            "administrator_required",
            "Reopen SysCtrl as administrator to change the CPU frequency policy.",
        ));
    }
    if !request.acknowledge_risk {
        return Err(err(
            "confirmation_required",
            "Review and confirm the CPU policy change.",
        ));
    }
    let before = control.snapshot()?;
    if !valid_policy(&before) || before != request.expected {
        return Err(err(
            "policy_changed",
            "The CPU or power plan settings changed. Refresh and review again.",
        ));
    }
    let mut records = load(path)?;
    let index = records.entries.iter().position(|b| {
        b.original.cpu_id == before.cpu_id && b.original.scheme_id == before.scheme_id
    });
    if index.is_some_and(|i| records.entries[i].expected != before) {
        return Err(err("policy_changed", "Power settings differ from the last recorded change. They may have changed externally or during an interrupted operation. SysCtrl will not overwrite them."));
    }
    let mut target = before.clone();
    match request.action {
        CpuAction::FrequencyCap { ac_mhz, dc_mhz } => {
            if !valid_mhz(ac_mhz) || !valid_mhz(dc_mhz) {
                return Err(err(
                    "out_of_range",
                    "Use 0 for no cap, or an integer from 100 to 64000 MHz.",
                ));
            }
            for group in &mut target.groups {
                group.ac_mhz = ac_mhz;
                group.dc_mhz = dc_mhz;
            }
        }
        CpuAction::Restore {} => {
            target = records
                .entries
                .get(index.ok_or_else(|| {
                    err(
                        "no_backup",
                        "No original CPU policy was saved for this power plan.",
                    )
                })?)
                .unwrap()
                .original
                .clone();
        }
    }
    if target == before {
        return Err(err("unchanged", "The selected CPU settings are unchanged."));
    }
    let i = match index {
        Some(i) => i,
        None => {
            if records.entries.len() == 16 {
                return Err(err(
                    "backup_limit",
                    "Restore history is full. Restore a saved plan before changing another.",
                ));
            }
            records.entries.push(Backup {
                original: before.clone(),
                expected: before.clone(),
            });
            records.entries.len() - 1
        }
    };
    // Persist the intended policy before mutation: a crash cannot be mistaken for an untouched plan.
    records.entries[i].expected = target.clone();
    save(path, &records)?;
    // Persistence can take time. Recheck again immediately before the first write.
    match control.snapshot() {
        Ok(current) if current == before => {}
        _ => {
            records.entries[i].expected = before;
            save(path, &records)?;
            return Err(err(
                "policy_changed",
                "The power plan changed or became unreadable before Apply. No setting was written.",
            ));
        }
    }
    let write = control.write(&target);
    let mut readback = control.snapshot().ok();
    let verified = write.is_ok() && readback.as_ref() == Some(&target);
    let mut restored_after_failure = false;
    if !verified
        && readback
            .as_ref()
            .is_some_and(|p| p.cpu_id == before.cpu_id && p.scheme_id == before.scheme_id)
    {
        // Restore only if no third-party values appeared. Never activate a different power plan.
        let ours = readback
            .as_ref()
            .is_some_and(|p| values_are_ours(p, &before, &target));
        if ours {
            let rollback = control.write(&before);
            readback = control.snapshot().ok();
            restored_after_failure = rollback.is_ok() && readback.as_ref() == Some(&before);
        }
    }
    if let Some(after) = &readback {
        if values_are_ours(after, &before, &target) {
            records.entries[i].expected = after.clone();
        }
    }
    if verified && matches!(request.action, CpuAction::Restore {}) {
        records.entries.remove(i);
    }
    let persistence = save(path, &records);
    let message = if let Err(e) = persistence {
        format!("The operation finished, but restore history could not be updated: {}. Refresh and inspect the policy before another change.", e.message)
    } else if verified {
        "Windows policy readback matches. This does not verify measured CPU clocks or stability. No automatic startup application is enabled.".into()
    } else {
        format!(
            "CPU policy change could not be verified. {} {}",
            write
                .as_ref()
                .err()
                .map(|e| e.message.as_str())
                .unwrap_or("Readback differed or was unavailable."),
            if restored_after_failure {
                "The previous policy was restored and read back."
            } else {
                "Automatic restoration could not be confirmed. Inspect Windows power settings before continuing."
            }
        )
    };
    Ok(CpuResult {
        requested: target,
        readback,
        accepted: write.is_ok(),
        verified,
        restored_after_failure,
        message,
    })
}
fn identity() -> (String, String) {
    let mut system = sysinfo::System::new();
    system.refresh_cpu_all();
    system
        .cpus()
        .first()
        .map(|c| (c.brand().to_owned(), c.vendor_id().to_owned()))
        .unwrap_or(("Unknown processor".into(), "Unknown".into()))
}
fn describe(
    name: String,
    vendor: String,
    policy: Result<CpuPolicy, TuningError>,
    backups: Result<Backups, TuningError>,
) -> CpuTuningStatus {
    let cap_reason = policy
        .as_ref()
        .err()
        .map(|e| e.message.clone())
        .or_else(|| backups.as_ref().err().map(|e| e.message.clone()));
    let (can_restore, restore_reason) = match (&policy, backups) {
        (Ok(p), Ok(records)) => match records
            .entries
            .iter()
            .find(|b| b.original.cpu_id == p.cpu_id && b.original.scheme_id == p.scheme_id)
        {
            Some(b) if b.expected == *p && b.original != *p => (true, None),
            Some(b) if b.expected != *p => (
                false,
                Some(
                    "Power settings differ from the last recorded change. They may have changed externally or during an interrupted operation; SysCtrl will not overwrite them.".into(),
                ),
            ),
            _ => (
                false,
                Some("No changed original policy is saved for this power plan.".into()),
            ),
        },
        (_, Err(e)) => (false, Some(e.message)),
        _ => (false, cap_reason.clone()),
    };
    let unavailable = || {
        CpuFeature { available: false, reason: Some(NO_VENDOR.into()), evidence: "No licensed CPU write SDK is bundled. Firmware voltage support is unverified; this is not a hardware incompatibility verdict.".into() }
    };
    CpuTuningStatus { platform: std::env::consts::OS, cpu_name: name, vendor, frequency_cap: CpuFeature { available: policy.is_ok() && cap_reason.is_none(), reason: cap_reason, evidence: "Windows PowrProf maximum-frequency policy. 0 means no cap. Policy readback is separate from measured clocks.".into() }, policy: policy.ok(), overclocking: unavailable(), undervolting: unavailable(), can_restore, restore_reason, physical_validation: "not_tested" }
}

#[cfg(target_os = "windows")]
mod windows_policy {
    use super::*;
    use windows::{
        core::GUID,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            System::Power::*,
        },
    };
    const SUBGROUP: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
    const LIMIT: GUID = GUID::from_u128(0x75b0ae3f_bce0_45a7_8c89_c9611c25e100);
    const LIMIT1: GUID = GUID::from_u128(0x75b0ae3f_bce0_45a7_8c89_c9611c25e101);
    pub(super) struct WindowsPolicy {
        cpu_id: String,
    }
    impl WindowsPolicy {
        pub(super) fn new(name: &str, vendor: &str) -> Self {
            Self {
                cpu_id: format!("{vendor}:{name}"),
            }
        }
    }
    fn api(code: u32) -> Result<(), TuningError> {
        if code == 0 {
            Ok(())
        } else {
            Err(err("power_policy_error", format!("Windows power-policy API returned {code}. The policy may be restricted or unavailable.")))
        }
    }
    fn active() -> Result<GUID, TuningError> {
        unsafe {
            let mut pointer = std::ptr::null_mut();
            api(PowerGetActiveScheme(None, &mut pointer).0)?;
            if pointer.is_null() {
                return Err(err(
                    "power_policy_error",
                    "Windows returned no active power plan.",
                ));
            }
            let guid = *pointer;
            let _ = LocalFree(Some(HLOCAL(pointer.cast())));
            Ok(guid)
        }
    }
    fn read(scheme: &GUID, setting: &GUID) -> Result<FrequencyGroup, TuningError> {
        unsafe {
            let mut ac = 0;
            let mut dc = 0;
            api(PowerReadACValueIndex(
                None,
                Some(scheme),
                Some(&SUBGROUP),
                Some(setting),
                &mut ac,
            )
            .0)?;
            api(PowerReadDCValueIndex(
                None,
                Some(scheme),
                Some(&SUBGROUP),
                Some(setting),
                &mut dc,
            ))?;
            Ok(FrequencyGroup {
                setting_id: format!("{setting:?}").to_lowercase(),
                ac_mhz: ac,
                dc_mhz: dc,
            })
        }
    }
    impl CpuControl for WindowsPolicy {
        fn snapshot(&self) -> Result<CpuPolicy, TuningError> {
            let scheme = active()?;
            let mut groups = vec![read(&scheme, &LIMIT)?];
            if let Ok(group) = read(&scheme, &LIMIT1) {
                groups.push(group);
            }
            Ok(CpuPolicy {
                cpu_id: self.cpu_id.clone(),
                scheme_id: format!("{scheme:?}").to_lowercase(),
                groups,
            })
        }
        fn write(&mut self, policy: &CpuPolicy) -> Result<(), TuningError> {
            let scheme = active()?;
            if policy.cpu_id != self.cpu_id
                || format!("{scheme:?}").to_lowercase() != policy.scheme_id
            {
                return Err(err(
                    "policy_changed",
                    "The active power plan changed. SysCtrl will not reactivate the old plan.",
                ));
            }
            for group in &policy.groups {
                let setting = if group.setting_id == format!("{LIMIT:?}").to_lowercase() {
                    LIMIT
                } else if group.setting_id == format!("{LIMIT1:?}").to_lowercase() {
                    LIMIT1
                } else {
                    return Err(err("invalid_setting", "Unknown CPU power setting"));
                };
                if active()? != scheme {
                    return Err(err(
                        "policy_changed",
                        "The active plan changed during the operation.",
                    ));
                }
                unsafe {
                    api(PowerWriteACValueIndex(
                        None,
                        &scheme,
                        Some(&SUBGROUP),
                        Some(&setting),
                        group.ac_mhz,
                    )
                    .0)?;
                    api(PowerWriteDCValueIndex(
                        None,
                        &scheme,
                        Some(&SUBGROUP),
                        Some(&setting),
                        group.dc_mhz,
                    ))?;
                }
            }
            if active()? != scheme {
                return Err(err(
                    "policy_changed",
                    "The active plan changed during the operation.",
                ));
            }
            unsafe { api(PowerSetActiveScheme(None, Some(&scheme)).0) }
        }
    }
}
#[tauri::command]
pub async fn get_cpu_tuning_status(app: tauri::AppHandle) -> Result<CpuTuningStatus, TuningError> {
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| err("backup_unavailable", e.to_string()))?
        .join("cpu-policy-backups.json");
    tauri::async_runtime::spawn_blocking(move || {
        let (name, vendor) = identity();
        #[cfg(target_os = "windows")]
        let policy = windows_policy::WindowsPolicy::new(&name, &vendor).snapshot();
        #[cfg(not(target_os = "windows"))]
        let policy = Err(err("unsupported_platform", "SysCtrl has no CPU frequency-cap backend for this platform. Monitoring remains available."));
        describe(name, vendor, policy, load(&path))
    }).await.map_err(|_| err("worker_failed", "CPU discovery could not finish"))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CpuRestoreRequest {
    pub expected: CpuPolicy,
    pub acknowledge_risk: bool,
}
#[tauri::command]
pub async fn restore_cpu_policy(
    app: tauri::AppHandle,
    request: CpuRestoreRequest,
) -> Result<CpuResult, TuningError> {
    let request = CpuRequest {
        expected: request.expected,
        acknowledge_risk: request.acknowledge_risk,
        action: CpuAction::Restore {},
    };
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| err("backup_unavailable", e.to_string()))?
        .join("cpu-policy-backups.json");
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::privileges::SYSTEM_MUTATION_LOCK
            .try_lock()
            .map_err(|_| err("busy", "Another hardware or disk operation is in progress."))?;
        #[cfg(target_os = "windows")]
        {
            let (name, vendor) = identity();
            execute(
                &mut windows_policy::WindowsPolicy::new(&name, &vendor),
                &request,
                &path,
                crate::privileges::is_administrator(),
            )
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (
                path,
                request.expected,
                request.acknowledge_risk,
                request.action,
            );
            Err(err(
                "unsupported_platform",
                "CPU policy changes currently require Windows.",
            ))
        }
    })
    .await
    .map_err(|_| err("worker_failed", "The CPU policy worker could not finish"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn restoration_interface_rejects_injected_write_actions() {
        let mut request = serde_json::json!({"expected": policy(), "acknowledge_risk": true});
        assert!(serde_json::from_value::<CpuRestoreRequest>(request.clone()).is_ok());
        request["action"] = serde_json::json!({"kind":"frequency_cap","ac_mhz":2000,"dc_mhz":2000});
        assert!(serde_json::from_value::<CpuRestoreRequest>(request).is_err());
    }
    fn policy() -> CpuPolicy {
        CpuPolicy {
            cpu_id: "TestVendor:TestCPU".into(),
            scheme_id: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
            groups: vec![
                FrequencyGroup {
                    setting_id: "75b0ae3f-bce0-45a7-8c89-c9611c25e100".into(),
                    ac_mhz: 0,
                    dc_mhz: 1800,
                },
                FrequencyGroup {
                    setting_id: "75b0ae3f-bce0-45a7-8c89-c9611c25e101".into(),
                    ac_mhz: 0,
                    dc_mhz: 1200,
                },
            ],
        }
    }
    struct Fake {
        policy: CpuPolicy,
        writes: usize,
        reads: Cell<usize>,
        fail_once: bool,
        ignore: bool,
        unreadable_after_write: bool,
        switch_on_prewrite: bool,
        external_ac_after_write: Option<u32>,
    }
    impl Default for Fake {
        fn default() -> Self {
            Self {
                policy: policy(),
                writes: 0,
                reads: Cell::new(0),
                fail_once: false,
                ignore: false,
                unreadable_after_write: false,
                switch_on_prewrite: false,
                external_ac_after_write: None,
            }
        }
    }
    impl CpuControl for Fake {
        fn snapshot(&self) -> Result<CpuPolicy, TuningError> {
            self.reads.set(self.reads.get() + 1);
            if self.unreadable_after_write && self.writes > 0 {
                return Err(err("driver_error", "Fake readback failed"));
            }
            let mut p = self.policy.clone();
            if self.switch_on_prewrite && self.reads.get() >= 2 {
                p.scheme_id = "11111111-1111-1111-1111-111111111111".into();
            }
            Ok(p)
        }
        fn write(&mut self, p: &CpuPolicy) -> Result<(), TuningError> {
            self.writes += 1;
            if self.fail_once {
                self.fail_once = false;
                self.policy.groups[0].ac_mhz = p.groups[0].ac_mhz;
                return Err(err("driver_error", "Fake partial write"));
            }
            if !self.ignore {
                self.policy = p.clone();
            }
            if let Some(value) = self.external_ac_after_write {
                self.policy.groups[0].ac_mhz = value;
            }
            Ok(())
        }
    }
    fn request(p: &CpuPolicy, ac: u32, dc: u32) -> CpuRequest {
        CpuRequest {
            expected: p.clone(),
            acknowledge_risk: true,
            action: CpuAction::FrequencyCap {
                ac_mhz: ac,
                dc_mhz: dc,
            },
        }
    }
    #[test]
    fn separate_ac_dc_and_hybrid_classes_restore_original_across_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut control = Fake::default();
        let original = control.policy.clone();
        let result = execute(&mut control, &request(&original, 2400, 1600), &path, true).unwrap();
        assert!(result.verified);
        assert!(result.accepted);
        assert_eq!(result.readback, Some(result.requested));
        assert!(control
            .policy
            .groups
            .iter()
            .all(|g| g.ac_mhz == 2400 && g.dc_mhz == 1600));
        let current = control.policy.clone();
        execute(&mut control, &request(&current, 3000, 0), &path, true).unwrap();
        assert_eq!(load(&path).unwrap().entries[0].original, original);
        let restore = CpuRequest {
            expected: control.policy.clone(),
            acknowledge_risk: true,
            action: CpuAction::Restore {},
        };
        let result = execute(&mut control, &restore, &path, true).unwrap();
        assert!(result.verified);
        assert_eq!(control.policy, original);
        assert!(load(&path).unwrap().entries.is_empty());
    }
    #[test]
    fn permissions_confirmation_and_stale_identity_never_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut control = Fake::default();
        let mut req = request(&control.policy, 2400, 0);
        assert_eq!(
            execute(&mut control, &req, &path, false)
                .err()
                .unwrap()
                .code,
            "administrator_required"
        );
        req.acknowledge_risk = false;
        assert_eq!(
            execute(&mut control, &req, &path, true).err().unwrap().code,
            "confirmation_required"
        );
        req.acknowledge_risk = true;
        req.expected.cpu_id = "different".into();
        assert_eq!(
            execute(&mut control, &req, &path, true).err().unwrap().code,
            "policy_changed"
        );
        assert_eq!(control.writes, 0);
        assert!(!path.exists());
    }
    #[test]
    fn documented_bounds_and_unchanged_requests() {
        for ac in [0, 100, 64_000] {
            let dir = tempfile::tempdir().unwrap();
            let mut control = Fake::default();
            let req = request(&control.policy, ac, 2000);
            assert!(
                execute(&mut control, &req, &dir.path().join("cpu.json"), true)
                    .unwrap()
                    .verified
            );
        }
        for ac in [1, 99, 64_001, u32::MAX] {
            let dir = tempfile::tempdir().unwrap();
            let mut control = Fake::default();
            let req = request(&control.policy, ac, 2000);
            assert_eq!(
                execute(&mut control, &req, &dir.path().join("cpu.json"), true)
                    .err()
                    .unwrap()
                    .code,
                "out_of_range"
            );
            assert_eq!(control.writes, 0);
        }
        let dir = tempfile::tempdir().unwrap();
        let mut control = Fake::default();
        control.policy.groups.truncate(1);
        let req = request(&control.policy, 0, 1800);
        assert_eq!(
            execute(&mut control, &req, &dir.path().join("cpu.json"), true)
                .err()
                .unwrap()
                .code,
            "unchanged"
        );
        assert_eq!(control.writes, 0);
    }
    #[test]
    fn partial_write_rolls_back_and_does_not_claim_success() {
        let dir = tempfile::tempdir().unwrap();
        let mut control = Fake {
            fail_once: true,
            ..Default::default()
        };
        let original = control.policy.clone();
        let result = execute(
            &mut control,
            &request(&original, 2400, 1600),
            &dir.path().join("cpu.json"),
            true,
        )
        .unwrap();
        assert!(!result.accepted);
        assert!(!result.verified);
        assert!(result.restored_after_failure);
        assert_eq!(control.policy, original);
    }
    #[test]
    fn accepted_but_mismatched_readback_is_not_verified() {
        let dir = tempfile::tempdir().unwrap();
        let mut control = Fake {
            ignore: true,
            ..Default::default()
        };
        let req = request(&control.policy, 2400, 1600);
        let result = execute(&mut control, &req, &dir.path().join("cpu.json"), true).unwrap();
        assert!(result.accepted);
        assert!(!result.verified);
        assert!(result.restored_after_failure);
    }
    #[test]
    fn readback_failure_preserves_original_without_blind_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut control = Fake {
            unreadable_after_write: true,
            ..Default::default()
        };
        let original = control.policy.clone();
        let result = execute(&mut control, &request(&original, 2400, 1600), &path, true).unwrap();
        assert!(result.readback.is_none());
        assert!(!result.verified);
        assert!(!result.restored_after_failure);
        assert_eq!(control.writes, 1);
        assert_eq!(load(&path).unwrap().entries[0].original, original);
    }
    #[test]
    fn external_changes_and_switch_during_review_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut control = Fake::default();
        let req = request(&control.policy, 2400, 1600);
        execute(&mut control, &req, &path, true).unwrap();
        control.policy.groups[0].ac_mhz = 2200;
        let req = request(&control.policy, 2500, 1800);
        assert_eq!(
            execute(&mut control, &req, &path, true).err().unwrap().code,
            "policy_changed"
        );
        assert_eq!(control.writes, 1);
        let path2 = dir.path().join("other.json");
        let mut control = Fake {
            switch_on_prewrite: true,
            ..Default::default()
        };
        let req = request(&control.policy, 2400, 1600);
        assert_eq!(
            execute(&mut control, &req, &path2, true)
                .err()
                .unwrap()
                .code,
            "policy_changed"
        );
        assert_eq!(control.writes, 0);
    }
    #[test]
    fn corrupt_history_and_persistence_failure_prevent_mutation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        std::fs::write(&path, "bad json").unwrap();
        let mut control = Fake::default();
        let req = request(&control.policy, 2400, 1600);
        assert_eq!(
            execute(&mut control, &req, &path, true).err().unwrap().code,
            "backup_invalid"
        );
        let parent = dir.path().join("not-directory");
        std::fs::write(&parent, "file").unwrap();
        assert_eq!(
            execute(&mut control, &req, &parent.join("cpu.json"), true)
                .err()
                .unwrap()
                .code,
            "backup_unavailable"
        );
        assert_eq!(control.writes, 0);
    }
    #[test]
    fn third_party_values_after_write_are_not_rolled_back_or_adopted_as_ours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut control = Fake {
            external_ac_after_write: Some(2200),
            ..Default::default()
        };
        let req = request(&control.policy, 2400, 1600);
        let result = execute(&mut control, &req, &path, true).unwrap();
        assert!(!result.verified);
        assert!(!result.restored_after_failure);
        assert_eq!(control.writes, 1);
        let status = describe(
            "TestCPU".into(),
            "TestVendor".into(),
            Ok(control.policy.clone()),
            load(&path),
        );
        assert!(!status.can_restore);
        let restore = CpuRequest {
            expected: control.policy.clone(),
            acknowledge_risk: true,
            action: CpuAction::Restore {},
        };
        assert_eq!(
            execute(&mut control, &restore, &path, true)
                .err()
                .unwrap()
                .code,
            "policy_changed"
        );
        assert_eq!(control.writes, 1);
    }
    #[test]
    fn vendor_absence_is_not_reported_as_hardware_incompatibility() {
        let status = describe(
            "TestCPU".into(),
            "GenuineIntel".into(),
            Ok(policy()),
            Ok(Backups::default()),
        );
        assert!(status.frequency_cap.available);
        assert!(!status.overclocking.available);
        assert!(!status.undervolting.available);
        assert!(status
            .undervolting
            .reason
            .unwrap()
            .contains("no supported vendor integration"));
        assert_eq!(status.physical_validation, "not_tested");
        let status = describe(
            "TestCPU".into(),
            "AMD".into(),
            Err(err("unsupported_platform", "No backend for this platform")),
            Ok(Backups::default()),
        );
        assert!(!status.frequency_cap.available);
    }
    #[test]
    fn malformed_voltage_and_fractional_requests_are_rejected() {
        for action in [
            serde_json::json!({"kind":"undervolt","millivolts":-50}),
            serde_json::json!({"kind":"frequency_cap","ac_mhz":2500.5,"dc_mhz":0}),
            serde_json::json!({"kind":"frequency_cap","ac_mhz":-1,"dc_mhz":0}),
            serde_json::json!({"kind":"restore","unexpected":true}),
        ] {
            assert!(serde_json::from_value::<CpuAction>(action).is_err());
        }
    }
    #[test]
    fn inconsistent_restore_history_is_refused_before_any_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cpu.json");
        let mut original = policy();
        original.groups.reverse();
        save(
            &path,
            &Backups {
                entries: vec![Backup {
                    original,
                    expected: policy(),
                }],
            },
        )
        .unwrap();
        let mut control = Fake::default();
        let req = request(&control.policy, 2400, 1600);
        assert_eq!(
            execute(&mut control, &req, &path, true).err().unwrap().code,
            "backup_invalid"
        );
        assert_eq!(control.writes, 0);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn windows_discovery_is_read_only_and_returns_canonical_guids() {
        let (name, vendor) = identity();
        let control = windows_policy::WindowsPolicy::new(&name, &vendor);
        match control.snapshot() {
            Ok(p) => {
                println!("Read-only Windows CPU policy query succeeded: {} processor class(es); AC/DC indices available. No setters called.", p.groups.len());
                assert!(valid_policy(&p));
                assert!(
                    !describe(name, vendor, Ok(p), Ok(Backups::default()))
                        .undervolting
                        .available
                );
            }
            Err(e) => {
                println!("Read-only Windows CPU policy unavailable: {}", e.message);
                assert!(
                    !describe(name, vendor, Err(e), Ok(Backups::default()))
                        .frequency_cap
                        .available
                );
            }
        }
    }
}
