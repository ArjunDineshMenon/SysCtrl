//! ADLX manual graphics tuning v2, on supported AMD Windows drivers.
//! Only documented SDK interfaces are used; no kernel driver is bundled.
use crate::tuning::*;
use std::ffi::{c_char, CStr, CString};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Range {
    current: i32,
    minimum: i32,
    maximum: i32,
    step: i32,
    present: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Device {
    identity: [c_char; 512],
    name: [c_char; 256],
    voltage: Range,
    graphics: Range,
    factory: i32,
}
extern "C" {
    fn sysctrl_amd_query(output: *mut Device, capacity: u32) -> i32;
    fn sysctrl_amd_apply(identity: *const c_char, kind: i32, value: i32) -> i32;
}
fn records() -> Vec<Device> {
    // Plain C records contain only integer fields and fixed-size character arrays.
    let mut out: [Device; 32] = unsafe { std::mem::zeroed() };
    let count = unsafe { sysctrl_amd_query(out.as_mut_ptr(), out.len() as u32) };
    if !(0..=32).contains(&count) {
        return vec![];
    }
    out[..count as usize].to_vec()
}
fn text(buffer: &[c_char]) -> String {
    // Reject a malformed foreign buffer instead of reading past its end.
    let bytes: Vec<u8> = buffer.iter().map(|b| *b as u8).collect();
    CStr::from_bytes_until_nul(&bytes)
        .ok()
        .and_then(|s| s.to_str().ok())
        .unwrap_or("")
        .to_owned()
}
fn id(record: &Device) -> String {
    format!(
        "AMD-{}",
        text(&record.identity)
            .bytes()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}
fn scalar(range: Range) -> Option<ScalarControl> {
    (range.present == 1
        && range.minimum <= range.maximum
        && range.step > 0
        && (range.minimum..=range.maximum).contains(&range.current))
    .then_some(ScalarControl {
        current: range.current,
        min: range.minimum,
        max: range.maximum,
        step: range.step,
    })
}
fn describe(record: &Device) -> GpuTuningDevice {
    let voltage = scalar(record.voltage);
    let graphics_target = scalar(record.graphics);
    let mut reasons =
        vec!["AMD memory, power, and fan controls are not yet available in SysCtrl.".into()];
    if voltage.is_none() {
        reasons.push(
            "This AMD driver does not expose manual graphics tuning v2 voltage control.".into(),
        );
    }
    GpuTuningDevice {
        device_id: id(record),
        name: text(&record.name),
        power: None,
        graphics_offset: None,
        memory_offset: None,
        graphics_clock_mhz: None,
        memory_clock_mhz: None,
        graphics_lock_mhz: vec![],
        memory_lock_mhz: vec![],
        voltage_control: voltage.is_some(),
        fan_control: false,
        voltage,
        graphics_target,
        unavailable_reasons: reasons,
        clock_voltage_write_reason: Some(HARDWARE_VALIDATION_REQUIRED.into()),
    }
}
pub fn devices() -> Vec<GpuTuningDevice> {
    records().iter().map(describe).collect()
}
pub fn apply(request: GpuTuningRequest) -> Result<GpuTuningResult, TuningError> {
    if !request.acknowledge_amd_terms {
        return Err(TuningError::new(
            "terms_required",
            "Accept the AMD tuning component terms before changing this GPU",
        ));
    }
    let record = records()
        .into_iter()
        .find(|r| id(r) == request.device_id)
        .ok_or_else(|| {
            TuningError::new(
                "device_unavailable",
                "The selected AMD GPU is no longer available",
            )
        })?;
    let before = describe(&record);
    validate_action(&before, &request.action)?;
    let (kind, value) = match request.action {
        GpuTuningAction::VoltageTarget { millivolts } => (1, millivolts),
        GpuTuningAction::GraphicsTarget { mhz } => (2, mhz),
        GpuTuningAction::ResetAll => (3, 0),
        _ => {
            return Err(TuningError::new(
                "unsupported",
                "This control is not supported by the AMD adapter",
            ))
        }
    };
    let identity = CString::new(text(&record.identity))
        .map_err(|_| TuningError::new("invalid_device", "Invalid AMD GPU identity"))?;
    let code = unsafe { sysctrl_amd_apply(identity.as_ptr(), kind, value) };
    if code != 0 {
        return Err(TuningError::new("driver_error", format!("The AMD driver refused the change ({code}). Refresh hardware. Automatic tuning may need to be disabled in AMD Software before trying again.")));
    }
    let after = records().into_iter().find(|r| id(r) == request.device_id);
    let device = after.as_ref().map(describe);
    let verified = device.as_ref().is_some_and(|d| {
        if kind == 3 {
            after.as_ref().is_some_and(|r| r.factory == 1)
        } else {
            readback_matches(&request.action, d) == Some(true)
        }
    });
    Ok(GpuTuningResult { requested: request.action.clone(), verified, device, changed: true, steps: vec![TuningStep { action: request.action.name().into(), success: verified,
        message: if verified { "Setting accepted and verified by AMD driver readback" } else { "AMD accepted the change, but readback could not confirm it. Inspect current settings before continuing." }.into() }],
        message: if verified { "AMD tuning change verified. No automatic startup changes are enabled." } else { "AMD accepted the change, but verification is incomplete." }.into() })
}
