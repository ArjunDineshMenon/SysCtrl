pub mod common;
#[cfg(target_os = "linux")]
mod cpu;
#[cfg(target_os = "linux")]
mod fan;
#[cfg(target_os = "linux")]
mod gpu_amd;
#[cfg(target_os = "linux")]
mod gpu_apple;
#[cfg(target_os = "linux")]
mod gpu_intel;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod gpu_nvidia;
pub mod mock;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuCoreReading {
    pub index: u32,
    pub usage_percent: Option<f32>,
    pub freq_mhz: Option<u32>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuReading {
    pub usage_percent: Option<f32>,
    pub temp_celsius: Option<f32>,
    pub freq_mhz: Option<u32>,
    pub core_count: u32,
    pub cores: Vec<CpuCoreReading>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuReading {
    pub id: String,
    pub name: String,
    pub usage_percent: Option<f32>,
    pub temp_celsius: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub is_integrated: Option<bool>,
    pub vram_used_mb: Option<u32>,
    pub vram_total_mb: Option<u32>,
    pub vram_type: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanReading {
    pub id: String,
    pub label: String,
    pub rpm: Option<u32>,
    pub percent: Option<u8>,
    pub writable: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RamReading {
    pub used_mb: u32,
    pub total_mb: u32,
    pub percent: Option<f32>,
    pub model: Option<String>,
    pub speed_mhz: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskReading {
    pub id: String,
    pub device: String,
    pub model: Option<String>,
    pub mount: Option<String>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub read_rate_mbps: Option<f32>,
    pub write_rate_mbps: Option<f32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessReading {
    pub pid: u32,
    pub name: String,
    pub user: Option<String>,
    pub cpu_percent: f32,
    pub memory_mb: f32,
    pub state: String,
    pub start_time: u64,
    pub can_terminate: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkReading {
    pub id: String,
    pub name: String,
    pub received_bytes_per_sec: Option<f64>,
    pub transmitted_bytes_per_sec: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryReading {
    pub percent: f32,
    pub state: String,
    pub health_percent: Option<f32>,
    pub time_to_empty_secs: Option<f32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectorStatus {
    pub id: String,
    pub sampled_at_ms: Option<u64>,
    pub status: String,
    pub message: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub timestamp_ms: u64,
    pub demo: bool,
    pub cpu: CpuReading,
    pub gpus: Vec<GpuReading>,
    pub fans: Vec<FanReading>,
    pub ram: RamReading,
    pub disks: Vec<DiskReading>,
    pub networks: Vec<NetworkReading>,
    pub batteries: Vec<BatteryReading>,
    pub collectors: Vec<CollectorStatus>,
}
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub trait CpuSensor: Send + Sync {
    fn read(&self) -> Result<CpuReading>;
}
pub trait GpuSensor: Send + Sync {
    fn read(&self) -> Result<GpuReading>;
    fn name(&self) -> &str;
    fn id(&self) -> String;
}
pub trait FanController: Send + Sync {
    fn read_all(&self) -> Result<Vec<FanReading>>;
    #[allow(dead_code)]
    fn set_percent(&self, fan_id: &str, percent: u8) -> Result<()>;
}
pub trait DiskSensor: Send + Sync {
    fn read_all(&self) -> Result<Vec<DiskReading>>;
}
pub struct DetectedBackends {
    pub cpu: Box<dyn CpuSensor>,
    pub gpus: Vec<Box<dyn GpuSensor>>,
    pub fan: Box<dyn FanController>,
    pub disks: Box<dyn DiskSensor>,
}
pub struct ReadOnlyFans;
impl FanController for ReadOnlyFans {
    fn read_all(&self) -> Result<Vec<FanReading>> {
        Ok(vec![])
    }
    fn set_percent(&self, _: &str, _: u8) -> Result<()> {
        anyhow::bail!("Fan control has not passed hardware safety validation")
    }
}
pub fn detect_backends() -> DetectedBackends {
    #[cfg(target_os = "linux")]
    {
        DetectedBackends {
            cpu: Box::new(cpu::LinuxCpuSensor::new()),
            gpus: vec![],
            fan: Box::new(fan::SysfsFanController::probe()),
            disks: Box::new(common::CommonDisks::new()),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        DetectedBackends {
            cpu: Box::new(common::CommonCpu::new()),
            gpus: vec![],
            fan: Box::new(ReadOnlyFans),
            disks: Box::new(common::CommonDisks::new()),
        }
    }
}

pub fn probe_gpus() -> Vec<Box<dyn GpuSensor>> {
    #[cfg(target_os = "linux")]
    {
        let mut gpus: Vec<Box<dyn GpuSensor>> = Vec::new();
        for s in gpu_nvidia::NvidiaGpuSensor::probe() {
            gpus.push(Box::new(s));
        }
        for s in gpu_amd::AmdGpuSensor::probe() {
            gpus.push(Box::new(s));
        }
        for s in gpu_intel::IntelGpuSensor::probe() {
            gpus.push(Box::new(s));
        }
        for s in gpu_apple::AppleGpuSensor::probe() {
            gpus.push(Box::new(s));
        }
        gpus
    }
    #[cfg(target_os = "windows")]
    {
        gpu_nvidia::NvidiaGpuSensor::probe()
            .into_iter()
            .map(|gpu| Box::new(gpu) as Box<dyn GpuSensor>)
            .collect()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        vec![]
    }
}
