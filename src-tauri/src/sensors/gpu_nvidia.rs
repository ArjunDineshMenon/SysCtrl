// NVIDIA GPU sensor implementation using nvml-wrapper
// Provides multi-GPU support with cached device names and graceful NVML init failure handling.

use crate::sensors::{GpuReading, GpuSensor};
use anyhow::{Context, Result};
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::Nvml;

#[cfg(target_os = "linux")]
fn initialize_nvml() -> Result<Nvml, nvml_wrapper::error::NvmlError> {
    Nvml::init()
}
#[cfg(target_os = "windows")]
fn initialize_nvml() -> Result<Nvml, nvml_wrapper::error::NvmlError> {
    // Use documented driver locations, never the application's working directory.
    let candidates = [
        std::env::var_os("SystemRoot")
            .map(|root| std::path::PathBuf::from(root).join("System32/nvml.dll")),
        std::env::var_os("ProgramW6432")
            .map(|root| std::path::PathBuf::from(root).join("NVIDIA Corporation/NVSMI/nvml.dll")),
    ];
    for path in candidates
        .into_iter()
        .flatten()
        .filter(|path| path.is_file())
    {
        if let Ok(nvml) = Nvml::builder().lib_path(path.as_os_str()).init() {
            return Ok(nvml);
        }
    }
    Err(nvml_wrapper::error::NvmlError::NotFound)
}

/// NVIDIA GPU sensor using NVML (NVIDIA Management Library).
/// Each instance wraps a single GPU device and caches its name at probe time.
pub struct NvidiaGpuSensor {
    nvml: std::sync::Arc<Nvml>,
    device_uuid: String,
    cached_name: String,
}

impl NvidiaGpuSensor {
    /// Probe all available NVIDIA GPUs and return a sensor for each.
    /// Returns empty Vec if NVML initialization fails (e.g., no NVIDIA driver).
    pub fn probe() -> Vec<Self> {
        let nvml = match initialize_nvml() {
            Ok(n) => std::sync::Arc::new(n),
            Err(_) => return vec![],
        };

        let device_count = match nvml.device_count() {
            Ok(c) => c,
            Err(_) => return vec![],
        };

        let mut sensors = Vec::with_capacity(device_count as usize);

        for i in 0..device_count {
            let device = match nvml.device_by_index(i) {
                Ok(d) => d,
                Err(_) => continue,
            };

            let name = device
                .name()
                .unwrap_or_else(|_| format!("NVIDIA GPU {}", i));

            sensors.push(Self {
                nvml: nvml.clone(),
                device_uuid: match device.uuid() {
                    Ok(uuid) => uuid,
                    Err(_) => continue,
                },
                cached_name: name,
            });
        }

        sensors
    }
}

impl GpuSensor for NvidiaGpuSensor {
    fn read(&self) -> Result<GpuReading> {
        // Only the device handle lookup itself is treated as a hard failure —
        // if the device vanished entirely (unplugged, driver unload), the
        // whole read legitimately fails. Everything after this degrades
        // field-by-field instead of failing the whole struct.
        let device = self
            .nvml
            .device_by_uuid(self.device_uuid.as_str())
            .context("failed to find GPU by stable identity")?;

        // GPU utilization (percentage) — degrade to None on failure.
        let usage_percent = device.utilization_rates().ok().map(|u| u.gpu as f32);

        // GPU temperature (Celsius) — degrade to None on failure.
        let temp_celsius = device
            .temperature(TemperatureSensor::Gpu)
            .ok()
            .map(|t| t as f32);

        // VRAM info (bytes -> MB) — degrade to None on failure.
        let (vram_used_mb, vram_total_mb) = match device.memory_info() {
            Ok(mem_info) => (
                Some((mem_info.used / 1024 / 1024) as u32),
                Some((mem_info.total / 1024 / 1024) as u32),
            ),
            Err(_) => (None, None),
        };

        // Graphics clock (MHz) — degrade to None on failure.
        let clock_mhz = device
            .clock_info(nvml_wrapper::enum_wrappers::device::Clock::Graphics)
            .ok();

        // NVIDIA appearances in this app are always discrete GPUs.
        let is_integrated = false;

        // VRAM type (e.g. "GDDR6") isn't trivially exposed via NVML; leave None.
        let vram_type: Option<String> = None;

        Ok(GpuReading {
            id: self.id(),
            name: self.cached_name.clone(),
            usage_percent,
            temp_celsius,
            clock_mhz,
            is_integrated: Some(is_integrated),
            vram_used_mb,
            vram_total_mb,
            vram_type,
        })
    }

    fn id(&self) -> String {
        self.device_uuid.clone()
    }
    fn name(&self) -> &str {
        &self.cached_name
    }
}
