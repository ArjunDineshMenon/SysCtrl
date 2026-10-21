//! Explicit, bounded NVIDIA controls. Discovery never calls a setter.
//! Clock offsets target P0; clock locks use vendor-reported stock clock choices.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

static CONTROL_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize)]
pub struct TuningError {
    pub code: &'static str,
    pub message: String,
}
impl TuningError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PowerControl {
    pub current_mw: u32,
    pub default_mw: u32,
    pub min_mw: u32,
    pub max_mw: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OffsetControl {
    pub current_mhz: i32,
    pub min_mhz: i32,
    pub max_mhz: i32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalarControl {
    pub current: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuTuningDevice {
    pub device_id: String,
    pub name: String,
    pub power: Option<PowerControl>,
    pub graphics_offset: Option<OffsetControl>,
    pub memory_offset: Option<OffsetControl>,
    pub graphics_clock_mhz: Option<u32>,
    pub memory_clock_mhz: Option<u32>,
    pub graphics_lock_mhz: Vec<u32>,
    pub memory_lock_mhz: Vec<u32>,
    pub voltage_control: bool,
    pub fan_control: bool,
    pub voltage: Option<ScalarControl>,
    pub graphics_target: Option<ScalarControl>,
    pub unavailable_reasons: Vec<String>,
    pub clock_voltage_write_reason: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct TuningStatus {
    pub platform: &'static str,
    pub available: bool,
    pub message: Option<String>,
    pub driver_version: Option<String>,
    pub devices: Vec<GpuTuningDevice>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GpuTuningAction {
    PowerLimit {
        milliwatts: u32,
    },
    GraphicsOffset {
        mhz: i32,
    },
    // Only supported backends construct this legacy restoration action.
    // It remains unavailable to incoming requests on every platform.
    #[cfg(any(target_os = "windows", target_os = "linux", test))]
    #[serde(skip_deserializing)]
    MemoryOffset {
        mhz: i32,
    },
    GraphicsLock {
        min_mhz: u32,
        max_mhz: u32,
    },
    MemoryLock {
        min_mhz: u32,
        max_mhz: u32,
    },
    VoltageTarget {
        millivolts: i32,
    },
    GraphicsTarget {
        mhz: i32,
    },
    ResetAll,
}
#[cfg(any(target_os = "windows", target_os = "linux", test))]
impl GpuTuningAction {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::PowerLimit { .. } => "power_limit",
            Self::GraphicsOffset { .. } => "graphics_offset",
            Self::MemoryOffset { .. } => "memory_offset",
            Self::GraphicsLock { .. } => "graphics_lock",
            Self::MemoryLock { .. } => "memory_lock",
            Self::VoltageTarget { .. } => "voltage_target",
            Self::GraphicsTarget { .. } => "graphics_target",
            Self::ResetAll => "reset_all",
        }
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuTuningRequest {
    pub device_id: String,
    pub acknowledge_risk: bool,
    #[serde(default)]
    pub acknowledge_amd_terms: bool,
    pub action: GpuTuningAction,
}
#[derive(Debug, Serialize)]
pub struct TuningStep {
    pub action: String,
    pub success: bool,
    pub message: String,
}
#[derive(Debug, Serialize)]
pub struct GpuTuningResult {
    pub device: Option<GpuTuningDevice>,
    /// At least one driver setter succeeded. A later readback/reset step can still fail.
    pub changed: bool,
    pub steps: Vec<TuningStep>,
    pub message: String,
    pub requested: GpuTuningAction,
    pub verified: bool,
}

pub(crate) const HARDWARE_VALIDATION_REQUIRED: &str = "Clock and voltage writes are unavailable: this SysCtrl backend has not been validated on dedicated physical test hardware. Driver discovery and mock tests are not physical validation.";

fn validate_public_action(action: &GpuTuningAction) -> Result<(), TuningError> {
    match action {
        GpuTuningAction::ResetAll => Ok(()),
        #[cfg(any(target_os = "windows", target_os = "linux", test))]
        GpuTuningAction::MemoryOffset { .. } => Err(TuningError::new(
            "removed_control",
            "Memory clock offset has been removed. Restoring legacy offsets remains supported.",
        )),
        _ => Err(TuningError::new(
            "hardware_validation_required",
            HARDWARE_VALIDATION_REQUIRED,
        )),
    }
}

fn validate_request(request: &GpuTuningRequest, administrator: bool) -> Result<(), TuningError> {
    // Also deserialized on non-AMD platforms, where no SDK component is loaded.
    let _ = request.acknowledge_amd_terms;
    if !administrator {
        return Err(TuningError::new(
            "administrator_required",
            "Run SysCtrl as administrator to apply hardware settings",
        ));
    }
    if !request.acknowledge_risk {
        return Err(TuningError::new(
            "confirmation_required",
            "Confirm the hardware change before applying it",
        ));
    }
    let id = &request.device_id;
    let amd = id.strip_prefix("AMD-").is_some_and(|v| {
        !v.is_empty()
            && v.len() <= 1024
            && v.len() % 2 == 0
            && v.bytes().all(|b| b.is_ascii_hexdigit())
    });
    if !amd
        && (!id.starts_with("GPU-")
            || id.len() > 128
            || id.len() <= 4
            || !id[4..].bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'))
    {
        return Err(TuningError::new(
            "invalid_device",
            "Choose a currently detected NVIDIA GPU",
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
pub(crate) fn validate_action(
    device: &GpuTuningDevice,
    action: &GpuTuningAction,
) -> Result<(), TuningError> {
    let invalid = || {
        TuningError::new(
            "out_of_range",
            "The requested value is outside the range reported by this device's driver",
        )
    };
    let unsupported = || {
        TuningError::new(
            "unsupported",
            "The driver does not expose this control for this GPU",
        )
    };
    match *action {
        GpuTuningAction::PowerLimit { milliwatts } => {
            let power = device.power.as_ref().ok_or_else(unsupported)?;
            if power.min_mw == 0
                || power.min_mw > power.max_mw
                || !(power.min_mw..=power.max_mw).contains(&milliwatts)
            {
                return Err(invalid());
            }
        }
        GpuTuningAction::GraphicsOffset { mhz } | GpuTuningAction::MemoryOffset { mhz } => {
            let bounds = if matches!(action, GpuTuningAction::GraphicsOffset { .. }) {
                &device.graphics_offset
            } else {
                &device.memory_offset
            };
            let bounds = bounds.as_ref().ok_or_else(unsupported)?;
            if bounds.min_mhz > bounds.max_mhz || !(bounds.min_mhz..=bounds.max_mhz).contains(&mhz)
            {
                return Err(invalid());
            }
        }
        GpuTuningAction::GraphicsLock { min_mhz, max_mhz }
        | GpuTuningAction::MemoryLock { min_mhz, max_mhz } => {
            let clocks = if matches!(action, GpuTuningAction::GraphicsLock { .. }) {
                &device.graphics_lock_mhz
            } else {
                &device.memory_lock_mhz
            };
            if clocks.is_empty() {
                return Err(unsupported());
            }
            if min_mhz == 0
                || min_mhz > max_mhz
                || !clocks.contains(&min_mhz)
                || !clocks.contains(&max_mhz)
            {
                return Err(invalid());
            }
        }
        GpuTuningAction::VoltageTarget { millivolts: value }
        | GpuTuningAction::GraphicsTarget { mhz: value } => {
            let bounds = if matches!(action, GpuTuningAction::VoltageTarget { .. }) {
                &device.voltage
            } else {
                &device.graphics_target
            };
            let range = bounds.as_ref().ok_or_else(unsupported)?;
            if (matches!(action, GpuTuningAction::GraphicsTarget { .. }) && range.min <= 0)
                || range.min > range.max
                || range.step <= 0
                || !(range.min..=range.max).contains(&value)
                || (i64::from(value) - i64::from(range.min)) % i64::from(range.step) != 0
            {
                return Err(invalid());
            }
        }
        GpuTuningAction::ResetAll => {}
    }
    Ok(())
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
trait GpuControl {
    fn snapshot(&self) -> Result<GpuTuningDevice, TuningError>;
    fn apply(&mut self, action: &GpuTuningAction) -> Result<(), TuningError>;
    fn reset_graphics_lock(&mut self) -> Result<(), TuningError>;
    fn reset_memory_lock(&mut self) -> Result<(), TuningError>;
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
pub(crate) fn readback_matches(action: &GpuTuningAction, device: &GpuTuningDevice) -> Option<bool> {
    match *action {
        GpuTuningAction::VoltageTarget { millivolts } => {
            device.voltage.as_ref().map(|v| v.current == millivolts)
        }
        GpuTuningAction::GraphicsTarget { mhz } => {
            device.graphics_target.as_ref().map(|v| v.current == mhz)
        }
        GpuTuningAction::PowerLimit { milliwatts } => {
            device.power.as_ref().map(|p| p.current_mw == milliwatts)
        }
        GpuTuningAction::GraphicsOffset { mhz } => device
            .graphics_offset
            .as_ref()
            .map(|p| p.current_mhz == mhz),
        GpuTuningAction::MemoryOffset { mhz } => {
            device.memory_offset.as_ref().map(|p| p.current_mhz == mhz)
        }
        // NVML reports actual clock speed, not a getter for the requested clock-lock range.
        GpuTuningAction::GraphicsLock { .. }
        | GpuTuningAction::MemoryLock { .. }
        | GpuTuningAction::ResetAll => None,
    }
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
fn execute(
    control: &mut impl GpuControl,
    action: &GpuTuningAction,
) -> Result<GpuTuningResult, TuningError> {
    let before = control.snapshot()?;
    validate_action(&before, action)?;
    let mut steps = vec![];
    let mut changed = false;
    if matches!(action, GpuTuningAction::ResetAll) {
        let mut resets = vec![];
        if let Some(power) = &before.power {
            resets.push(GpuTuningAction::PowerLimit {
                milliwatts: power.default_mw,
            });
        }
        if before.graphics_offset.is_some() {
            resets.push(GpuTuningAction::GraphicsOffset { mhz: 0 });
        }
        if before.memory_offset.is_some() {
            resets.push(GpuTuningAction::MemoryOffset { mhz: 0 });
        }
        for reset in resets {
            let result = validate_action(&before, &reset).and_then(|_| control.apply(&reset));
            changed |= result.is_ok();
            steps.push(TuningStep {
                action: reset.name().into(),
                success: result.is_ok(),
                message: result
                    .err()
                    .map(|e| e.message)
                    .unwrap_or_else(|| "Driver accepted the default setting".into()),
            });
        }
        if !before.graphics_lock_mhz.is_empty() {
            let result = control.reset_graphics_lock();
            changed |= result.is_ok();
            steps.push(TuningStep {
                action: "reset_graphics_lock".into(),
                success: result.is_ok(),
                message: result
                    .err()
                    .map(|e| e.message)
                    .unwrap_or_else(|| "Driver accepted the clock reset".into()),
            });
        }
        if !before.memory_lock_mhz.is_empty() {
            let result = control.reset_memory_lock();
            changed |= result.is_ok();
            steps.push(TuningStep {
                action: "reset_memory_lock".into(),
                success: result.is_ok(),
                message: result
                    .err()
                    .map(|e| e.message)
                    .unwrap_or_else(|| "Driver accepted the memory clock reset".into()),
            });
        }
        if steps.is_empty() {
            return Err(TuningError::new(
                "unsupported",
                "No supported tuning controls are available to reset",
            ));
        }
    } else {
        control.apply(action)?;
        changed = true;
        steps.push(TuningStep {
            action: action.name().into(),
            success: true,
            message: "Driver accepted the requested setting".into(),
        });
    }
    let device = match control.snapshot() {
        Ok(device) => {
            if matches!(action, GpuTuningAction::ResetAll) {
                for step in steps.iter_mut().filter(|step| step.success) {
                    let expected = match step.action.as_str() {
                        "power_limit" => {
                            before
                                .power
                                .as_ref()
                                .map(|power| GpuTuningAction::PowerLimit {
                                    milliwatts: power.default_mw,
                                })
                        }
                        "graphics_offset" => Some(GpuTuningAction::GraphicsOffset { mhz: 0 }),
                        "memory_offset" => Some(GpuTuningAction::MemoryOffset { mhz: 0 }),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        if readback_matches(&expected, &device) == Some(true) {
                            step.message = "Default setting verified by driver readback".into();
                        } else {
                            step.success = false;
                            step.message = "Driver accepted the reset, but the default could not be verified by readback. Review current settings.".into();
                        }
                    }
                }
            } else {
                match readback_matches(action, &device) {
                    Some(true) => steps[0].message = "Setting applied and verified by driver readback".into(),
                    Some(false) => { steps[0].success = false; steps[0].message = "Driver accepted the request, but readback differs. Inspect current settings before continuing.".into(); }
                    None if matches!(action, GpuTuningAction::GraphicsLock { .. } | GpuTuningAction::MemoryLock { .. }) => steps[0].message = "Driver accepted the request. Actual clocks are shown; the requested lock range cannot be queried through NVML.".into(),
                    None => { steps[0].success = false; steps[0].message = "Driver accepted the request, but this setting's readback is unavailable. Review hardware status before continuing.".into(); },
                }
            }
            Some(device)
        }
        Err(error) => {
            steps.push(TuningStep {
                action: "readback".into(),
                success: false,
                message: format!(
                    "A setting was accepted, but readback failed: {}",
                    error.message
                ),
            });
            None
        }
    };
    let message = if steps.iter().all(|step| step.success) {
        "Requested changes were accepted. Settings are not saved or applied automatically at startup."
    } else {
        "Some operations could not be verified or reset. Review each result; earlier successful changes may still be active."
    }.into();
    let verified = device
        .as_ref()
        .is_some_and(|d| readback_matches(action, d) == Some(true))
        && steps.iter().all(|step| step.success);
    Ok(GpuTuningResult {
        device,
        changed,
        steps,
        message,
        requested: action.clone(),
        verified,
    })
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod nvidia {
    use super::*;
    use nvml_wrapper::{
        enum_wrappers::device::{Clock, PerformanceState},
        enums::device::GpuLockedClocksSetting,
        error::NvmlError,
        Device, Nvml,
    };

    fn error(error: NvmlError) -> TuningError {
        let (code, message) = match error {
            NvmlError::NoPermission => (
                "administrator_required",
                "The NVIDIA driver denied permission to change this setting",
            ),
            NvmlError::NotSupported
            | NvmlError::FunctionNotFound
            | NvmlError::FailedToLoadSymbol(_) => (
                "unsupported",
                "This NVIDIA driver or GPU does not support the requested control",
            ),
            NvmlError::InvalidArg => (
                "invalid_value",
                "The NVIDIA driver rejected this value or clock combination",
            ),
            NvmlError::NotFound | NvmlError::GpuLost => (
                "device_unavailable",
                "The GPU is unavailable. Refresh the device list.",
            ),
            _ => (
                "driver_error",
                "The NVIDIA driver could not complete this operation",
            ),
        };
        TuningError::new(code, message)
    }
    #[cfg(target_os = "linux")]
    fn initialize() -> Result<Nvml, TuningError> {
        // Explicit trusted system locations, never a user-supplied library path.
        for path in [
            "/usr/lib/x86_64-linux-gnu/libnvidia-ml.so.1",
            "/usr/lib64/libnvidia-ml.so.1",
            "/usr/lib/libnvidia-ml.so.1",
            "/usr/lib/aarch64-linux-gnu/libnvidia-ml.so.1",
        ] {
            if std::path::Path::new(path).is_file() {
                return Nvml::builder()
                    .lib_path(std::ffi::OsStr::new(path))
                    .init()
                    .map_err(error);
            }
        }
        Err(TuningError::new(
            "driver_unavailable",
            "A supported NVIDIA Linux driver is required. WSL does not expose desktop GPU tuning.",
        ))
    }
    #[cfg(target_os = "windows")]
    fn initialize() -> Result<Nvml, TuningError> {
        if let Some(system) = crate::privileges::system_directory() {
            let path = system.join("nvml.dll");
            if path.is_file() {
                return Nvml::builder()
                    .lib_path(path.as_os_str())
                    .init()
                    .map_err(error);
            }
        }
        Err(TuningError::new(
            "driver_unavailable",
            "NVIDIA control support requires a compatible NVIDIA GPU and installed driver",
        ))
    }
    struct NvidiaControl<'a> {
        device: Device<'a>,
    }
    impl GpuControl for NvidiaControl<'_> {
        fn snapshot(&self) -> Result<GpuTuningDevice, TuningError> {
            let device = &self.device;
            let mut reasons = vec![
                "Voltage changes and fan controls are not exposed by this SysCtrl backend.".into(),
            ];
            let power = match (
                device.power_management_limit_constraints(),
                device.power_management_limit(),
                device.power_management_limit_default(),
            ) {
                (Ok(bounds), Ok(current), Ok(default))
                    if bounds.min_limit > 0
                        && bounds.min_limit <= bounds.max_limit
                        && (bounds.min_limit..=bounds.max_limit).contains(&default) =>
                {
                    Some(PowerControl {
                        current_mw: current,
                        default_mw: default,
                        min_mw: bounds.min_limit,
                        max_mw: bounds.max_limit,
                    })
                }
                _ => {
                    reasons.push("Power limit control is not reported by this driver.".into());
                    None
                }
            };
            let offset = |clock| {
                device
                    .clock_offset(clock, PerformanceState::Zero)
                    .ok()
                    .filter(|v| v.min_clock_offset_mhz <= v.max_clock_offset_mhz)
                    .map(|v| OffsetControl {
                        current_mhz: v.clock_offset_mhz,
                        min_mhz: v.min_clock_offset_mhz,
                        max_mhz: v.max_clock_offset_mhz,
                    })
            };
            let graphics_offset = offset(Clock::Graphics);
            let memory_offset = offset(Clock::Memory);
            if graphics_offset.is_none() {
                reasons.push("Core clock offset is unavailable. A supported GPU and NVIDIA 555 or newer driver are required.".into());
            }
            if memory_offset.is_none() {
                reasons.push("Memory clock offset is unavailable on this GPU or driver.".into());
            }
            let architecture = device.cuda_compute_capability().ok().map(|c| c.major);
            let mut memory_clocks = device.supported_memory_clocks().unwrap_or_default();
            memory_clocks.retain(|c| *c > 0);
            memory_clocks.sort_unstable();
            memory_clocks.dedup();
            memory_clocks.truncate(256);
            let mut graphics_clocks = vec![];
            if architecture.is_some_and(|major| major >= 7) {
                for memory in memory_clocks.iter().take(32) {
                    if let Ok(mut clocks) = device.supported_graphics_clocks(*memory) {
                        graphics_clocks.append(&mut clocks);
                    }
                }
                graphics_clocks.retain(|c| *c > 0);
                graphics_clocks.sort_unstable();
                graphics_clocks.dedup();
                graphics_clocks.truncate(1024);
            }
            if architecture.is_none_or(|major| major < 8) {
                memory_clocks.clear();
            }
            if graphics_clocks.is_empty() {
                reasons.push("Stock core clock locking is not reported for this GPU.".into());
            }
            if memory_clocks.is_empty() {
                reasons.push("Stock memory clock locking is not reported for this GPU.".into());
            }
            Ok(GpuTuningDevice {
                device_id: device.uuid().map_err(error)?,
                name: device.name().map_err(error)?,
                power,
                graphics_offset,
                memory_offset,
                graphics_clock_mhz: device.clock_info(Clock::Graphics).ok(),
                memory_clock_mhz: device.clock_info(Clock::Memory).ok(),
                graphics_lock_mhz: graphics_clocks,
                memory_lock_mhz: memory_clocks,
                voltage_control: false,
                fan_control: false,
                voltage: None,
                graphics_target: None,
                unavailable_reasons: reasons,
                clock_voltage_write_reason: Some(HARDWARE_VALIDATION_REQUIRED.into()),
            })
        }
        fn apply(&mut self, action: &GpuTuningAction) -> Result<(), TuningError> {
            match *action {
                GpuTuningAction::PowerLimit { milliwatts } => {
                    self.device.set_power_management_limit(milliwatts)
                }
                GpuTuningAction::GraphicsOffset { mhz } => {
                    self.device
                        .set_clock_offset(Clock::Graphics, PerformanceState::Zero, mhz)
                }
                GpuTuningAction::MemoryOffset { mhz } => {
                    self.device
                        .set_clock_offset(Clock::Memory, PerformanceState::Zero, mhz)
                }
                GpuTuningAction::GraphicsLock { min_mhz, max_mhz } => self
                    .device
                    .set_gpu_locked_clocks(GpuLockedClocksSetting::Numeric {
                        min_clock_mhz: min_mhz,
                        max_clock_mhz: max_mhz,
                    }),
                GpuTuningAction::MemoryLock { min_mhz, max_mhz } => {
                    self.device.set_mem_locked_clocks(min_mhz, max_mhz)
                }
                GpuTuningAction::ResetAll
                | GpuTuningAction::VoltageTarget { .. }
                | GpuTuningAction::GraphicsTarget { .. } => {
                    return Err(TuningError::new(
                        "invalid_action",
                        "Reset must be dispatched as individual driver operations",
                    ))
                }
            }
            .map_err(error)
        }
        fn reset_graphics_lock(&mut self) -> Result<(), TuningError> {
            self.device.reset_gpu_locked_clocks().map_err(error)
        }
        fn reset_memory_lock(&mut self) -> Result<(), TuningError> {
            self.device.reset_mem_locked_clocks().map_err(error)
        }
    }
    pub fn status() -> TuningStatus {
        let nvml = match initialize() {
            Ok(nvml) => nvml,
            Err(error) => {
                return TuningStatus {
                    platform: std::env::consts::OS,
                    available: false,
                    message: Some(error.message),
                    driver_version: None,
                    devices: vec![],
                }
            }
        };
        let devices = (0..nvml.device_count().unwrap_or(0).min(32))
            .filter_map(|i| nvml.device_by_index(i).ok())
            .filter_map(|device| NvidiaControl { device }.snapshot().ok())
            .collect::<Vec<_>>();
        TuningStatus { platform: std::env::consts::OS, available: !devices.is_empty(), message: Some("Controls depend on the graphics card and installed driver. A queried range does not guarantee that the driver permits writes.".into()),
            driver_version: nvml.sys_driver_version().ok(), devices }
    }
    pub fn apply(request: GpuTuningRequest) -> Result<GpuTuningResult, TuningError> {
        let nvml = initialize()?;
        let device = nvml
            .device_by_uuid(request.device_id.as_str())
            .map_err(error)?;
        execute(&mut NvidiaControl { device }, &request.action)
    }
}

#[tauri::command]
pub async fn get_tuning_status() -> Result<TuningStatus, TuningError> {
    tauri::async_runtime::spawn_blocking(|| {
        let _guard = CONTROL_LOCK.try_lock().map_err(|_| TuningError::new("busy", "A hardware operation is already in progress"))?;
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        { let status = nvidia::status();
          #[cfg(target_os = "windows")]
          let status = { let mut status = status; status.devices.extend(crate::tuning_amd::devices()); status.available = !status.devices.is_empty();
            if status.available { status.message = Some("Only controls reported by the installed NVIDIA or AMD driver are shown.".into()); } status };
          Ok(status) }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        { Ok(TuningStatus { platform: std::env::consts::OS, available: false, message: Some("macOS tuning is unavailable: SysCtrl does not have a supported driver API for changing GPU voltage or clocks. Monitoring remains available.".into()), driver_version: None, devices: vec![] }) }
    }).await.map_err(|_| TuningError::new("worker_failed", "The hardware control worker could not complete"))?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuRestoreRequest {
    pub device_id: String,
    pub acknowledge_risk: bool,
    #[serde(default)]
    pub acknowledge_amd_terms: bool,
}
#[tauri::command]
pub async fn restore_gpu_defaults(
    request: GpuRestoreRequest,
) -> Result<GpuTuningResult, TuningError> {
    let request = GpuTuningRequest {
        device_id: request.device_id,
        acknowledge_risk: request.acknowledge_risk,
        acknowledge_amd_terms: request.acknowledge_amd_terms,
        action: GpuTuningAction::ResetAll,
    };
    if !cfg!(any(target_os = "windows", target_os = "linux")) {
        return Err(TuningError::new(
            "unsupported",
            "Hardware tuning currently requires Windows",
        ));
    }
    validate_request(&request, crate::privileges::is_administrator())?;
    validate_public_action(&request.action)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _system_guard = crate::privileges::SYSTEM_MUTATION_LOCK
            .try_lock()
            .map_err(|_| {
                TuningError::new(
                    "busy",
                    "Another disk or hardware change is already in progress",
                )
            })?;
        let _guard = CONTROL_LOCK
            .try_lock()
            .map_err(|_| TuningError::new("busy", "A hardware operation is already in progress"))?;
        #[cfg(target_os = "windows")]
        if request.device_id.starts_with("AMD-") {
            return crate::tuning_amd::apply(request);
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            nvidia::apply(request)
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (request.device_id, request.action);
            Err(TuningError::new(
                "unsupported",
                "Hardware tuning currently requires Windows",
            ))
        }
    })
    .await
    .map_err(|_| {
        TuningError::new(
            "worker_failed",
            "The hardware control worker could not complete",
        )
    })?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restoration_interface_rejects_injected_power_and_clock_writes() {
        let mut request = serde_json::json!({"device_id":"GPU-01234567", "acknowledge_risk":true});
        assert!(serde_json::from_value::<GpuRestoreRequest>(request.clone()).is_ok());
        for action in [
            serde_json::json!({"kind":"power_limit","milliwatts":90000}),
            serde_json::json!({"kind":"graphics_offset","mhz":100}),
        ] {
            request["action"] = action;
            assert!(serde_json::from_value::<GpuRestoreRequest>(request.clone()).is_err());
        }
    }
    #[test]
    fn public_memory_offsets_and_unvalidated_clock_voltage_writes_are_rejected() {
        assert!(
            serde_json::from_str::<GpuTuningAction>(r#"{"kind":"memory_offset","mhz":100}"#)
                .is_err()
        );
        for action in [
            GpuTuningAction::GraphicsOffset { mhz: 10 },
            GpuTuningAction::VoltageTarget { millivolts: 900 },
            GpuTuningAction::GraphicsLock {
                min_mhz: 1200,
                max_mhz: 1200,
            },
            GpuTuningAction::GraphicsTarget { mhz: 2000 },
        ] {
            assert_eq!(
                validate_public_action(&action).unwrap_err().code,
                "hardware_validation_required"
            );
        }
        assert!(validate_public_action(&GpuTuningAction::ResetAll).is_ok());
        assert!(
            validate_public_action(&GpuTuningAction::PowerLimit { milliwatts: 90000 }).is_err()
        );
    }
    fn device() -> GpuTuningDevice {
        GpuTuningDevice {
            device_id: "GPU-01234567-89ab-cdef".into(),
            name: "Test device".into(),
            power: Some(PowerControl {
                current_mw: 120_000,
                default_mw: 100_000,
                min_mw: 80_000,
                max_mw: 150_000,
            }),
            graphics_offset: Some(OffsetControl {
                current_mhz: 50,
                min_mhz: -200,
                max_mhz: 200,
            }),
            memory_offset: Some(OffsetControl {
                current_mhz: 100,
                min_mhz: -500,
                max_mhz: 500,
            }),
            graphics_clock_mhz: Some(1200),
            memory_clock_mhz: Some(6000),
            graphics_lock_mhz: vec![1000, 1200, 1400],
            memory_lock_mhz: vec![5000, 6000],
            voltage_control: false,
            fan_control: false,
            voltage: None,
            graphics_target: None,
            unavailable_reasons: vec![],
            clock_voltage_write_reason: Some(HARDWARE_VALIDATION_REQUIRED.into()),
        }
    }
    struct FakeControl {
        device: GpuTuningDevice,
        writes: Vec<String>,
        fail_memory: bool,
        fail_readback: bool,
        ignore_power: bool,
    }
    impl Default for FakeControl {
        fn default() -> Self {
            Self {
                device: device(),
                writes: vec![],
                fail_memory: false,
                fail_readback: false,
                ignore_power: false,
            }
        }
    }
    impl GpuControl for FakeControl {
        fn snapshot(&self) -> Result<GpuTuningDevice, TuningError> {
            if self.fail_readback && !self.writes.is_empty() {
                Err(TuningError::new("driver_error", "Test readback failure"))
            } else {
                Ok(self.device.clone())
            }
        }
        fn apply(&mut self, action: &GpuTuningAction) -> Result<(), TuningError> {
            if self.fail_memory && matches!(action, GpuTuningAction::MemoryOffset { .. }) {
                return Err(TuningError::new("unsupported", "Test memory failure"));
            }
            self.writes.push(action.name().into());
            match *action {
                GpuTuningAction::PowerLimit { milliwatts } if !self.ignore_power => {
                    self.device.power.as_mut().unwrap().current_mw = milliwatts
                }
                GpuTuningAction::GraphicsOffset { mhz } => {
                    self.device.graphics_offset.as_mut().unwrap().current_mhz = mhz
                }
                GpuTuningAction::MemoryOffset { mhz } => {
                    self.device.memory_offset.as_mut().unwrap().current_mhz = mhz
                }
                _ => {}
            }
            Ok(())
        }
        fn reset_graphics_lock(&mut self) -> Result<(), TuningError> {
            self.writes.push("reset_graphics_lock".into());
            Ok(())
        }
        fn reset_memory_lock(&mut self) -> Result<(), TuningError> {
            self.writes.push("reset_memory_lock".into());
            Ok(())
        }
    }
    #[test]
    fn invalid_ranges_and_unsupported_controls_never_call_a_setter() {
        let mut control = FakeControl::default();
        for action in [
            GpuTuningAction::PowerLimit {
                milliwatts: 150_001,
            },
            GpuTuningAction::GraphicsOffset { mhz: i32::MAX },
            GpuTuningAction::GraphicsLock {
                min_mhz: 1400,
                max_mhz: 1000,
            },
            GpuTuningAction::MemoryLock {
                min_mhz: 5500,
                max_mhz: 6000,
            },
        ] {
            assert_eq!(
                execute(&mut control, &action).unwrap_err().code,
                "out_of_range"
            );
        }
        control.device.memory_offset = None;
        assert_eq!(
            execute(&mut control, &GpuTuningAction::MemoryOffset { mhz: 0 })
                .unwrap_err()
                .code,
            "unsupported"
        );
        assert!(control.writes.is_empty());
    }
    #[test]
    fn supported_offsets_and_power_are_written_and_read_back() {
        let mut control = FakeControl::default();
        let result = execute(
            &mut control,
            &GpuTuningAction::PowerLimit {
                milliwatts: 130_000,
            },
        )
        .unwrap();
        assert!(result.changed && result.steps.iter().all(|s| s.success));
        assert_eq!(result.device.unwrap().power.unwrap().current_mw, 130_000);
        let result = execute(&mut control, &GpuTuningAction::GraphicsOffset { mhz: -100 }).unwrap();
        assert_eq!(
            result.device.unwrap().graphics_offset.unwrap().current_mhz,
            -100
        );
    }
    #[test]
    fn reset_reports_partial_failure_and_continues_other_supported_resets() {
        let mut control = FakeControl {
            fail_memory: true,
            ..Default::default()
        };
        let result = execute(&mut control, &GpuTuningAction::ResetAll).unwrap();
        assert!(result.changed);
        assert!(result
            .steps
            .iter()
            .any(|s| s.action == "memory_offset" && !s.success));
        assert!(control.writes.contains(&"reset_memory_lock".into()));
        assert_eq!(result.device.unwrap().power.unwrap().current_mw, 100_000);
    }
    #[test]
    fn accepted_changes_are_not_hidden_by_missing_or_mismatched_readback() {
        let mut control = FakeControl {
            fail_readback: true,
            ..Default::default()
        };
        let result = execute(&mut control, &GpuTuningAction::GraphicsOffset { mhz: 100 }).unwrap();
        assert!(result.changed && result.device.is_none());
        assert!(result
            .steps
            .iter()
            .any(|s| s.action == "readback" && !s.success));
        let mut control = FakeControl {
            ignore_power: true,
            ..Default::default()
        };
        let result = execute(
            &mut control,
            &GpuTuningAction::PowerLimit {
                milliwatts: 140_000,
            },
        )
        .unwrap();
        assert!(result.changed && !result.steps[0].success);
    }
    #[test]
    fn ignored_reset_is_reported_as_unverified_after_readback() {
        let mut control = FakeControl {
            ignore_power: true,
            ..Default::default()
        };
        let result = execute(&mut control, &GpuTuningAction::ResetAll).unwrap();
        let power = result
            .steps
            .iter()
            .find(|step| step.action == "power_limit")
            .unwrap();
        assert!(!power.success);
        assert_eq!(result.device.unwrap().power.unwrap().current_mw, 120_000);
        assert!(result.changed);
    }
    #[test]
    fn privilege_confirmation_and_device_ids_are_checked_before_driver_access() {
        let mut request = GpuTuningRequest {
            device_id: device().device_id,
            acknowledge_risk: false,
            acknowledge_amd_terms: false,
            action: GpuTuningAction::ResetAll,
        };
        assert_eq!(
            validate_request(&request, false).unwrap_err().code,
            "administrator_required"
        );
        assert_eq!(
            validate_request(&request, true).unwrap_err().code,
            "confirmation_required"
        );
        request.acknowledge_risk = true;
        request.device_id = "../../arbitrary".into();
        assert_eq!(
            validate_request(&request, true).unwrap_err().code,
            "invalid_device"
        );
    }
    #[test]
    fn voltage_targets_and_offsets_enforce_driver_bounds_and_step_before_writes() {
        let mut control = FakeControl::default();
        assert_eq!(
            execute(
                &mut control,
                &GpuTuningAction::VoltageTarget { millivolts: 900 }
            )
            .unwrap_err()
            .code,
            "unsupported"
        );
        control.device.voltage = Some(ScalarControl {
            current: 0,
            min: -100,
            max: 0,
            step: 5,
        });
        for value in [-101, -99, 1, i32::MIN, i32::MAX] {
            assert_eq!(
                execute(
                    &mut control,
                    &GpuTuningAction::VoltageTarget { millivolts: value }
                )
                .unwrap_err()
                .code,
                "out_of_range"
            );
        }
        assert!(control.writes.is_empty());
        assert!(validate_action(
            &control.device,
            &GpuTuningAction::VoltageTarget { millivolts: -50 }
        )
        .is_ok());
        control.device.voltage = Some(ScalarControl {
            current: 1000,
            min: 800,
            max: 1200,
            step: 10,
        });
        assert!(validate_action(
            &control.device,
            &GpuTuningAction::VoltageTarget { millivolts: 900 }
        )
        .is_ok());
        assert_eq!(
            readback_matches(
                &GpuTuningAction::VoltageTarget { millivolts: 1000 },
                &control.device
            ),
            Some(true)
        );
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn native_nvidia_discovery_only_queries_driver_capabilities() {
        // This calls getters only. Hardware setters are exercised exclusively through FakeControl.
        let status = nvidia::status();
        assert_eq!(status.available, !status.devices.is_empty());
        eprintln!("NVIDIA read-only discovery: {} devices, {} power controls, {} core offset controls, {} memory offset controls",
            status.devices.len(), status.devices.iter().filter(|d| d.power.is_some()).count(),
            status.devices.iter().filter(|d| d.graphics_offset.is_some()).count(), status.devices.iter().filter(|d| d.memory_offset.is_some()).count());
        for device in status.devices {
            assert!(!device.voltage_control && !device.fan_control);
            if let Some(power) = device.power {
                assert!(
                    power.min_mw > 0
                        && power.min_mw <= power.default_mw
                        && power.default_mw <= power.max_mw
                );
            }
            for offset in [device.graphics_offset, device.memory_offset]
                .into_iter()
                .flatten()
            {
                assert!(offset.min_mhz <= offset.max_mhz);
            }
            for clocks in [device.graphics_lock_mhz, device.memory_lock_mhz] {
                assert!(clocks.iter().all(|clock| *clock > 0));
                assert!(clocks.windows(2).all(|pair| pair[0] < pair[1]));
            }
        }
    }
}
