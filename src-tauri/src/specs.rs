//! Hardware profile, queried on demand without privileged commands.
use crate::host;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSpecs {
    pub host: host::HostInfo,
    pub board: BoardSpec,
    pub cpu: CpuSpec,
    pub ram: RamSpec,
    pub disks: Vec<DiskSpec>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardSpec {
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuSpec {
    pub model_name: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical_threads: Option<u32>,
    pub base_clock_mhz: Option<u32>,
    pub max_clock_mhz: Option<u32>,
    pub cache_l3_mb: Option<f32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RamSpec {
    pub total_mb: Option<u32>,
    #[serde(rename = "type")]
    pub ram_type: Option<String>,
    pub speed_mhz: Option<u32>,
    pub slots_used: Option<u32>,
    pub slots_total: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskSpec {
    pub device: String,
    pub model: Option<String>,
    pub mount: Option<String>,
    pub total_bytes: u64,
    pub disk_type: Option<String>,
}
fn text(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}
pub fn read_system_specs() -> SystemSpecs {
    let mut system = sysinfo::System::new();
    system.refresh_cpu_all();
    system.refresh_memory();
    let disks = sysinfo::Disks::new_with_refreshed_list()
        .iter()
        .map(|d| DiskSpec {
            device: d.name().to_string_lossy().into_owned(),
            model: crate::sensors::common::disk_model(&d.name().to_string_lossy()),
            mount: Some(d.mount_point().to_string_lossy().into_owned()),
            total_bytes: d.total_space(),
            disk_type: match d.kind() {
                sysinfo::DiskKind::SSD => Some("SSD".into()),
                sysinfo::DiskKind::HDD => Some("HDD".into()),
                _ => None,
            },
        })
        .collect();
    SystemSpecs {
        host: host::read_host_info(),
        board: BoardSpec {
            vendor: text("/sys/class/dmi/id/board_vendor"),
            model: text("/sys/class/dmi/id/board_name"),
            bios_version: text("/sys/class/dmi/id/bios_version"),
            bios_date: text("/sys/class/dmi/id/bios_date"),
        },
        cpu: CpuSpec {
            model_name: system
                .cpus()
                .first()
                .map(|c| c.brand().to_owned())
                .filter(|s| !s.is_empty()),
            physical_cores: sysinfo::System::physical_core_count().map(|n| n as u32),
            logical_threads: Some(system.cpus().len() as u32),
            base_clock_mhz: text("/sys/devices/system/cpu/cpu0/cpufreq/base_frequency")
                .and_then(|s| s.parse::<u32>().ok())
                .map(|n| n / 1000),
            max_clock_mhz: text("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
                .and_then(|s| s.parse::<u32>().ok())
                .map(|n| n / 1000),
            cache_l3_mb: text("/sys/devices/system/cpu/cpu0/cache/index3/size").and_then(|s| {
                if let Some(kb) = s.strip_suffix('K') {
                    kb.parse::<f32>().ok().map(|n| n / 1024.)
                } else {
                    s.strip_suffix('M').and_then(|mb| mb.parse::<f32>().ok())
                }
            }),
        },
        ram: RamSpec {
            total_mb: (system.total_memory() > 0)
                .then_some((system.total_memory() / 1_048_576) as u32),
            ram_type: None,
            speed_mhz: None,
            slots_used: None,
            slots_total: None,
        },
        disks,
    }
}
