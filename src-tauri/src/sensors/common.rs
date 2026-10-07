//! Read-only OS telemetry. No privileged tools or vendor SDKs required.
use super::*;
use std::time::Instant;
use std::{collections::HashMap, sync::Mutex};
use sysinfo::{Disks, Networks, System};

pub fn disk_model(device: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let device = std::fs::canonicalize(device).ok()?;
        let name = device.file_name()?;
        let mut sysfs = std::path::PathBuf::from("/sys/class/block")
            .join(name)
            .canonicalize()
            .ok()?;
        if sysfs.join("partition").exists() {
            sysfs = sysfs.parent()?.to_owned();
        }
        std::fs::read_to_string(sysfs.join("device/model"))
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device;
        None
    }
}

pub struct CommonCpu {
    system: Mutex<(System, bool)>,
}
impl CommonCpu {
    pub fn new() -> Self {
        Self {
            system: Mutex::new((System::new(), false)),
        }
    }
}
impl CpuSensor for CommonCpu {
    fn read(&self) -> Result<CpuReading> {
        let mut guard = self
            .system
            .lock()
            .map_err(|_| anyhow::anyhow!("CPU state unavailable"))?;
        guard.0.refresh_cpu_all();
        let usage = guard.1.then(|| guard.0.global_cpu_usage());
        let cores = guard
            .0
            .cpus()
            .iter()
            .enumerate()
            .map(|(index, cpu)| CpuCoreReading {
                index: index as u32,
                usage_percent: guard.1.then(|| cpu.cpu_usage()),
                freq_mhz: (cpu.frequency() > 0).then_some(cpu.frequency() as u32),
            })
            .collect();
        guard.1 = true;
        Ok(CpuReading {
            usage_percent: usage,
            core_count: guard.0.cpus().len() as u32,
            freq_mhz: guard
                .0
                .cpus()
                .first()
                .map(|c| c.frequency() as u32)
                .filter(|n| *n > 0),
            temp_celsius: None,
            cores,
        })
    }
}
type Counters = (u64, u64);
fn rates(
    previous: Option<Counters>,
    current: Counters,
    elapsed: f64,
) -> (Option<f64>, Option<f64>) {
    let Some(previous) = previous else {
        return (None, None);
    };
    if elapsed <= 0.0 || !elapsed.is_finite() {
        return (None, None);
    }
    (
        current
            .0
            .checked_sub(previous.0)
            .map(|n| n as f64 / elapsed),
        current
            .1
            .checked_sub(previous.1)
            .map(|n| n as f64 / elapsed),
    )
}
#[cfg(target_os = "linux")]
fn parse_disk_counters(contents: &str) -> Option<Counters> {
    // Kernel block statistics use 512-byte sectors, regardless of physical sector size.
    let fields: Vec<_> = contents.split_whitespace().collect();
    Some((
        fields.get(2)?.parse::<u64>().ok()?.checked_mul(512)?,
        fields.get(6)?.parse::<u64>().ok()?.checked_mul(512)?,
    ))
}
fn disk_counters(disk: &sysinfo::Disk) -> Option<Counters> {
    #[cfg(target_os = "linux")]
    {
        let device = std::fs::canonicalize(disk.name()).ok()?;
        let stat = std::path::Path::new("/sys/class/block")
            .join(device.file_name()?)
            .join("stat");
        parse_disk_counters(&std::fs::read_to_string(stat).ok()?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let io = disk.usage();
        // sysinfo does not expose IO query success. Zero totals cannot prove support.
        (io.total_read_bytes != 0 || io.total_written_bytes != 0)
            .then_some((io.total_read_bytes, io.total_written_bytes))
    }
}
struct DiskState {
    disks: Disks,
    previous: Instant,
    counters: HashMap<String, Counters>,
    models: HashMap<String, Option<String>>,
}
pub struct CommonDisks {
    state: Mutex<DiskState>,
}
impl CommonDisks {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(DiskState {
                disks: Disks::new(),
                previous: Instant::now(),
                counters: HashMap::new(),
                models: HashMap::new(),
            }),
        }
    }
}
impl DiskSensor for CommonDisks {
    fn read_all(&self) -> Result<Vec<DiskReading>> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("Disk state unavailable"))?;
        let elapsed = guard.previous.elapsed().as_secs_f64();
        guard.disks.refresh(true);
        let mut current = HashMap::new();
        let mut models = HashMap::new();
        let result = guard
            .disks
            .iter()
            .map(|disk| {
                let device = disk.name().to_string_lossy().into_owned();
                let mount = disk.mount_point().to_string_lossy().into_owned();
                let id = format!("disk:{device}:{mount}");
                let (read, write) = if let Some(counters) = disk_counters(disk) {
                    current.insert(id.clone(), counters);
                    rates(guard.counters.get(&id).copied(), counters, elapsed)
                } else {
                    (None, None)
                };
                let model = guard
                    .models
                    .get(&device)
                    .cloned()
                    .unwrap_or_else(|| disk_model(&device));
                models.insert(device.clone(), model.clone());
                DiskReading {
                    id,
                    device,
                    model,
                    mount: Some(mount),
                    total_bytes: disk.total_space(),
                    used_bytes: disk.total_space().saturating_sub(disk.available_space()),
                    read_rate_mbps: read.map(|n| (n / 1_000_000.0) as f32),
                    write_rate_mbps: write.map(|n| (n / 1_000_000.0) as f32),
                }
            })
            .collect();
        guard.previous = Instant::now();
        guard.counters = current;
        guard.models = models;
        Ok(result)
    }
}
fn network_counters(name: &str, data: &sysinfo::NetworkData) -> Option<Counters> {
    #[cfg(target_os = "linux")]
    {
        let _ = data;
        let path = std::path::Path::new("/sys/class/net")
            .join(name)
            .join("statistics");
        let read = |name| {
            std::fs::read_to_string(path.join(name))
                .ok()?
                .trim()
                .parse()
                .ok()
        };
        Some((read("rx_bytes")?, read("tx_bytes")?))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = name;
        Some((data.total_received(), data.total_transmitted()))
    }
}
pub struct CommonTelemetry {
    system: System,
    networks: Networks,
    previous: Instant,
    counters: HashMap<String, Counters>,
}
impl CommonTelemetry {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            networks: Networks::new(),
            previous: Instant::now(),
            counters: HashMap::new(),
        }
    }
    pub fn read(&mut self) -> Result<(RamReading, Vec<NetworkReading>)> {
        self.system.refresh_memory();
        let total = self.system.total_memory();
        if total == 0 {
            anyhow::bail!("Memory counters unavailable");
        }
        let used = self.system.used_memory();
        self.networks.refresh(true);
        let elapsed = self.previous.elapsed().as_secs_f64().max(0.001);
        let mut current = HashMap::new();
        let networks = self
            .networks
            .iter()
            .filter(|(name, data)| {
                name.as_str() != "lo"
                    && name.as_str() != "lo0"
                    && !data.ip_networks().iter().any(|n| n.addr.is_loopback())
            })
            .map(|(name, data)| {
                let counters = network_counters(name, data);
                let (received, transmitted) = if let Some(counters) = counters {
                    current.insert(name.clone(), counters);
                    rates(self.counters.get(name).copied(), counters, elapsed)
                } else {
                    (None, None)
                };
                NetworkReading {
                    id: format!("network:{name}"),
                    name: name.clone(),
                    received_bytes_per_sec: received,
                    transmitted_bytes_per_sec: transmitted,
                }
            })
            .collect();
        self.previous = Instant::now();
        self.counters = current;
        Ok((
            RamReading {
                used_mb: (used / 1_048_576) as u32,
                total_mb: (total / 1_048_576) as u32,
                percent: Some((used as f64 / total as f64 * 100.0) as f32),
                model: None,
                speed_mhz: None,
            },
            networks,
        ))
    }
}
pub fn read_batteries() -> Vec<BatteryReading> {
    battery::Manager::new()
        .ok()
        .and_then(|m| m.batteries().ok())
        .map(|items| {
            items
                .filter_map(|b| b.ok())
                .map(|b| BatteryReading {
                    percent: b.state_of_charge().value * 100.0,
                    state: format!("{:?}", b.state()),
                    health_percent: Some(b.state_of_health().value * 100.0),
                    time_to_empty_secs: b.time_to_empty().map(|t| t.value),
                })
                .collect()
        })
        .unwrap_or_default()
}
pub fn read_processes(system: &mut System) -> Vec<ProcessReading> {
    crate::processes::read_list(system)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counter_warmup_and_resets_never_create_throughput_spikes() {
        assert_eq!(rates(None, (100_000, 200_000), 1.), (None, None));
        assert_eq!(
            rates(Some((100, 200)), (100, 200), 1.),
            (Some(0.), Some(0.))
        );
        assert_eq!(
            rates(Some((100, 200)), (150, 400), 2.),
            (Some(25.), Some(100.))
        );
        assert_eq!(rates(Some((100, 200)), (1, 2), 1.), (None, None));
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn disk_statistics_are_validated_and_scaled() {
        assert_eq!(
            parse_disk_counters("1 2 3 4 5 6 7 8 9 10 11"),
            Some((1536, 3584))
        );
        assert_eq!(parse_disk_counters("1 2"), None);
        assert_eq!(parse_disk_counters("1 2 bad 4 5 6 7"), None);
        assert_eq!(
            parse_disk_counters("1 2 18446744073709551615 4 5 6 7"),
            None
        );
    }
    #[test]
    fn native_read_only_telemetry_smoke() {
        let cpu = CommonCpu::new().read().unwrap();
        assert!(cpu.core_count > 0);
        assert!(cpu.usage_percent.is_none());
        assert_eq!(cpu.cores.len(), cpu.core_count as usize);
        assert!(cpu.cores.iter().all(|core| core.usage_percent.is_none()));
        let (memory, _) = CommonTelemetry::new().read().unwrap();
        assert!(memory.total_mb > 0);
        assert!(memory.percent.is_some_and(|p| (0.0..=100.0).contains(&p)));
        assert!(!read_processes(&mut System::new()).is_empty());
    }
}
