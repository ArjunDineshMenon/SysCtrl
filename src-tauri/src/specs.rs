// Static hardware specifications — fetched ONCE on app boot, not polled.
//
// Exposed via the `get_system_specs` Tauri command.
//
// Design rules:
//   • Every individual field degrades to None on read failure.
//   • One missing sysfs/procfs file must NOT fail the whole command.
//   • Do NOT touch get_snapshot, the polling loop, or any struct used
//     by the live snapshot path.
//
// Unit conventions (important — a prior bug mixed these up):
//   • CPU cpufreq sysfs files (cpuinfo_min_freq / cpuinfo_max_freq) are in kHz
//     → divide by 1_000 to get MHz.
//   • AMD pp_dpm_sclk already lists values in MHz — parse the integer directly,
//     do NOT multiply or divide.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use sysinfo::Disks;

// ---------------------------------------------------------------------------
// Public structs (serialised to JSON for the frontend)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostSpec {
    pub hostname: String,
    pub distro: String,
    pub distro_version: String,
    pub kernel: String,
    pub arch: String,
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
pub struct GpuSpec {
    pub name: String,
    pub is_integrated: bool,
    pub vram_total_mb: Option<u32>,
    pub vram_type: Option<String>,
    pub driver_version: Option<String>,
    pub max_clock_mhz: Option<u32>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSpecs {
    pub host: HostSpec,
    pub board: BoardSpec,
    pub cpu: CpuSpec,
    pub gpus: Vec<GpuSpec>,
    pub ram: RamSpec,
    pub disks: Vec<DiskSpec>,
}

// ---------------------------------------------------------------------------
// Top-level entry point
// ---------------------------------------------------------------------------

/// Collect all static hardware specs. Every field degrades gracefully.
pub fn read_system_specs() -> SystemSpecs {
    SystemSpecs {
        host: read_host_spec(),
        board: read_board_spec(),
        cpu: read_cpu_spec(),
        gpus: read_gpu_specs(),
        ram: read_ram_spec(),
        disks: read_disk_specs(),
    }
}

// ---------------------------------------------------------------------------
// Host
// ---------------------------------------------------------------------------

fn read_host_spec() -> HostSpec {
    // Reuse existing host module logic by calling its functions directly.
    let info = crate::host::read_host_info();
    HostSpec {
        hostname: info.hostname,
        distro: info.distro,
        distro_version: info.distro_version.unwrap_or_else(|| "Linux".to_string()),
        kernel: info.kernel,
        arch: info.arch,
    }
}

// ---------------------------------------------------------------------------
// Board (DMI — world-readable on Linux, no root needed)
// ---------------------------------------------------------------------------

fn read_board_spec() -> BoardSpec {
    BoardSpec {
        vendor: dmi_read("board_vendor"),
        model: dmi_read("board_name"),
        bios_version: dmi_read("bios_version"),
        bios_date: dmi_read("bios_date"),
    }
}

/// Read a single DMI sysfs file, returning None on any error.
fn dmi_read(name: &str) -> Option<String> {
    let path = format!("/sys/class/dmi/id/{}", name);
    fs::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

fn read_cpu_spec() -> CpuSpec {
    CpuSpec {
        model_name: cpu_model_name(),
        physical_cores: cpu_physical_cores(),
        logical_threads: cpu_logical_threads(),
        base_clock_mhz: cpu_base_clock_mhz(),
        max_clock_mhz: cpu_max_clock_mhz(),
        cache_l3_mb: cpu_l3_cache_mb(),
    }
}

/// First "model name" entry from /proc/cpuinfo.
fn cpu_model_name() -> Option<String> {
    let contents = fs::read_to_string("/proc/cpuinfo").ok()?;
    for line in contents.lines() {
        if let Some(rest) = line.strip_prefix("model name") {
            if let Some(val) = rest.split(':').nth(1) {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
    }
    None
}

/// Count unique (physical id, core id) pairs in /proc/cpuinfo.
fn cpu_physical_cores() -> Option<u32> {
    let contents = fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut pairs: HashSet<(String, String)> = HashSet::new();
    let mut cur_phys: Option<String> = None;
    let mut cur_core: Option<String> = None;

    for line in contents.lines() {
        if line.is_empty() {
            // End of a processor block — record the pair if complete.
            if let (Some(p), Some(c)) = (cur_phys.take(), cur_core.take()) {
                pairs.insert((p, c));
            }
        } else if let Some(rest) = line.strip_prefix("physical id") {
            if let Some(v) = rest.split(':').nth(1) {
                cur_phys = Some(v.trim().to_string());
            }
        } else if let Some(rest) = line.strip_prefix("core id") {
            if let Some(v) = rest.split(':').nth(1) {
                cur_core = Some(v.trim().to_string());
            }
        }
    }
    // Flush last block (file may not end with blank line).
    if let (Some(p), Some(c)) = (cur_phys, cur_core) {
        pairs.insert((p, c));
    }

    if pairs.is_empty() {
        // Single-socket CPUs may omit physical id / core id; fall back to
        // logical thread count as best effort.
        cpu_logical_threads()
    } else {
        Some(pairs.len() as u32)
    }
}

/// Logical thread count via std::thread::available_parallelism.
fn cpu_logical_threads() -> Option<u32> {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get() as u32)
}

/// Base (minimum) clock in MHz.
/// File: /sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq — value is in kHz.
fn cpu_base_clock_mhz() -> Option<u32> {
    let content = fs::read_to_string(
        "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq",
    )
    .ok()?;
    let khz: u64 = content.trim().parse().ok()?;
    Some((khz / 1_000) as u32) // kHz → MHz
}

/// Maximum clock in MHz.
/// File: /sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq — value is in kHz.
fn cpu_max_clock_mhz() -> Option<u32> {
    let content = fs::read_to_string(
        "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq",
    )
    .ok()?;
    let khz: u64 = content.trim().parse().ok()?;
    Some((khz / 1_000) as u32) // kHz → MHz
}

/// L3 cache size in MB.
/// File: /sys/devices/system/cpu/cpu0/cache/index3/size — format "8192K".
fn cpu_l3_cache_mb() -> Option<f32> {
    let content =
        fs::read_to_string("/sys/devices/system/cpu/cpu0/cache/index3/size").ok()?;
    let s = content.trim();
    if let Some(kb_str) = s.strip_suffix('K').or_else(|| s.strip_suffix('k')) {
        let kb: f32 = kb_str.parse().ok()?;
        return Some(kb / 1024.0);
    }
    if let Some(mb_str) = s.strip_suffix('M').or_else(|| s.strip_suffix('m')) {
        return mb_str.parse().ok();
    }
    // Plain number — assume KB.
    let kb: f32 = s.parse().ok()?;
    Some(kb / 1024.0)
}

// ---------------------------------------------------------------------------
// GPUs
// ---------------------------------------------------------------------------

/// Known AMD APU (integrated) PCI device IDs — kept in sync with gpu_amd.rs.
const AMD_APU_DEVICE_IDS: &[&str] = &[
    // Rembrandt (Ryzen 6000, 680M)
    "0x1681", "0x1682",
    // Phoenix / Phoenix2 (Ryzen 7000/8000 mobile, 780M)
    "0x15bf", "0x15c8", "0x15d8",
    // Cezanne / Renoir / Lucienne (Ryzen 5000/4000)
    "0x1638", "0x164c", "0x164e", "0x1636",
    // Van Gogh (Steam Deck)
    "0x163f",
    // Strix Point (Ryzen AI 300, 890M)
    "0x150e",
];

fn read_gpu_specs() -> Vec<GpuSpec> {
    let drm_path = Path::new("/sys/class/drm");
    let entries = match fs::read_dir(drm_path) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut gpus = Vec::new();

    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();

        // Only bare "cardN", skip "cardN-<connector>" entries.
        if !name_str.starts_with("card") || name_str.contains('-') {
            continue;
        }

        let card_path = entry.path();
        let device_path = card_path.join("device");

        let vendor = match fs::read_to_string(device_path.join("vendor")) {
            Ok(s) => s.trim().to_string(),
            Err(_) => continue,
        };

        match vendor.as_str() {
            "0x1002" => {
                // AMD
                if let Some(spec) = gpu_spec_amd(&card_path, &device_path, &name_str) {
                    gpus.push(spec);
                }
            }
            "0x8086" => {
                // Intel
                gpus.push(gpu_spec_intel(&device_path, &name_str));
            }
            "0x10de" => {
                // NVIDIA
                gpus.push(gpu_spec_nvidia(&device_path, &name_str));
            }
            _ => {} // Unknown vendor — skip
        }
    }

    gpus
}

// --- AMD ---

fn gpu_spec_amd(
    _card_path: &Path,
    device_path: &Path,
    card_name: &str,
) -> Option<GpuSpec> {
    let name = gpu_name_amd(device_path, card_name);

    // Integrated detection via known APU device IDs.
    let device_id = fs::read_to_string(device_path.join("device"))
        .ok()
        .map(|s| s.trim().to_string());
    let is_integrated = device_id
        .as_deref()
        .map(|id| AMD_APU_DEVICE_IDS.iter().any(|d| d.eq_ignore_ascii_case(id)))
        .unwrap_or(false);

    // VRAM total (bytes → MB).
    let vram_total_mb =
        fs::read_to_string(device_path.join("mem_info_vram_total"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map(|b| (b / 1024 / 1024) as u32);

    // VRAM type — best effort (None for now; would require PCI lookup table).
    let vram_type: Option<String> = None;

    // Driver version.
    let driver_version =
        fs::read_to_string("/sys/module/amdgpu/version")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

    // Max clock: parse pp_dpm_sclk and take the highest MHz value.
    // IMPORTANT: values in pp_dpm_sclk are ALREADY in MHz — do not convert.
    let max_clock_mhz = amd_max_sclk_mhz(device_path);

    Some(GpuSpec {
        name,
        is_integrated,
        vram_total_mb,
        vram_type,
        driver_version,
        max_clock_mhz,
    })
}

/// Parse pp_dpm_sclk and return the highest MHz value listed.
/// Lines look like "0: 200Mhz" … "7: 2200Mhz *".
/// Values are already in MHz — parse the integer directly.
fn amd_max_sclk_mhz(device_path: &Path) -> Option<u32> {
    let content = fs::read_to_string(device_path.join("pp_dpm_sclk")).ok()?;
    let mut max_mhz: u32 = 0;
    let mut found = false;
    for line in content.lines() {
        // Strip active marker and trailing whitespace.
        let line = line.trim().trim_end_matches('*').trim();
        if let Some(colon_pos) = line.find(':') {
            let rest = line[colon_pos + 1..].trim();
            // rest is like "200Mhz" or "2200MHz"
            let digits: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(mhz) = digits.parse::<u32>() {
                if mhz > max_mhz {
                    max_mhz = mhz;
                    found = true;
                }
            }
        }
    }
    if found { Some(max_mhz) } else { None }
}

fn gpu_name_amd(device_path: &Path, card_name: &str) -> String {
    // Try uevent PCI_ID.
    if let Ok(uevent) = fs::read_to_string(device_path.join("uevent")) {
        for line in uevent.lines() {
            if let Some(pci_id) = line.strip_prefix("PCI_ID=") {
                return format!("AMD GPU ({})", pci_id);
            }
        }
    }
    format!("AMD GPU ({})", card_name)
}

// --- Intel ---

fn gpu_spec_intel(device_path: &Path, card_name: &str) -> GpuSpec {
    let name = gpu_name_intel(device_path, card_name);

    // All Intel client GPUs in this app are integrated.
    let is_integrated = true;

    // Intel iGPU shares system RAM — no discrete VRAM.
    let vram_total_mb: Option<u32> = None;
    let vram_type: Option<String> = None;

    // Driver version: try i915 module version.
    let driver_version = fs::read_to_string("/sys/module/i915/version")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            fs::read_to_string("/sys/module/xe/version")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });

    // Max clock: try gt_RP0_freq_mhz (boost freq) from sysfs.
    let max_clock_mhz = read_intel_max_clock(device_path);

    GpuSpec {
        name,
        is_integrated,
        vram_total_mb,
        vram_type,
        driver_version,
        max_clock_mhz,
    }
}

fn read_intel_max_clock(device_path: &Path) -> Option<u32> {
    // gt_RP0_freq_mhz is the maximum (ramp-up) frequency in MHz.
    let path = device_path.join("gt_RP0_freq_mhz");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
}

fn gpu_name_intel(device_path: &Path, card_name: &str) -> String {
    if let Ok(uevent) = fs::read_to_string(device_path.join("uevent")) {
        for line in uevent.lines() {
            if let Some(pci_id) = line.strip_prefix("PCI_ID=") {
                return format!("Intel GPU ({})", pci_id);
            }
        }
    }
    format!("Intel Graphics ({})", card_name)
}

// --- NVIDIA ---

fn gpu_spec_nvidia(device_path: &Path, card_name: &str) -> GpuSpec {
    let name = gpu_name_nvidia(device_path, card_name);

    // NVIDIA dGPUs are discrete.
    let is_integrated = false;
    let vram_total_mb: Option<u32> = None; // Would need nvml; skip for static specs.
    let vram_type: Option<String> = None;

    let driver_version = fs::read_to_string("/sys/module/nvidia/version")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let max_clock_mhz: Option<u32> = None; // Would need nvml/nvidia-smi; skip.

    GpuSpec {
        name,
        is_integrated,
        vram_total_mb,
        vram_type,
        driver_version,
        max_clock_mhz,
    }
}

fn gpu_name_nvidia(device_path: &Path, card_name: &str) -> String {
    if let Ok(uevent) = fs::read_to_string(device_path.join("uevent")) {
        for line in uevent.lines() {
            if let Some(pci_id) = line.strip_prefix("PCI_ID=") {
                return format!("NVIDIA GPU ({})", pci_id);
            }
        }
    }
    format!("NVIDIA GPU ({})", card_name)
}

// ---------------------------------------------------------------------------
// RAM
// ---------------------------------------------------------------------------

fn read_ram_spec() -> RamSpec {
    // Total from /proc/meminfo.
    let total_mb = ram_total_mb_from_meminfo();

    // Type, speed, slot counts from dmidecode (requires root; degrades gracefully).
    // TODO: A future enhancement could add a one-time "Grant hardware detail
    // access" button that invokes pkexec + a sysctl-helper subcommand
    // (e.g. `sysctl-helper read-ram-info`), but this is not implemented now.
    let (ram_type, speed_mhz, slots_used, slots_total) = ram_from_dmidecode();

    RamSpec {
        total_mb,
        ram_type,
        speed_mhz,
        slots_used,
        slots_total,
    }
}

fn ram_total_mb_from_meminfo() -> Option<u32> {
    let contents = fs::read_to_string("/proc/meminfo").ok()?;
    for line in contents.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest
                .trim()
                .trim_end_matches("kB")
                .trim_end_matches("KB")
                .trim()
                .parse()
                .ok()?;
            return Some((kb / 1024) as u32);
        }
    }
    None
}

/// Try `dmidecode -t memory` (works only if running as root or with sudo).
/// Returns (type, speed_mhz, slots_used, slots_total) — all Option.
/// Never errors — returns (None, None, None, None) on any failure.
fn ram_from_dmidecode() -> (Option<String>, Option<u32>, Option<u32>, Option<u32>) {
    // Step 1: run dmidecode directly (works if app runs as root).
    let output = Command::new("dmidecode")
        .args(["-t", "memory"])
        .output()
        .ok();

    let output = match output {
        Some(o) if o.status.success() && !o.stdout.is_empty() => o,
        _ => return (None, None, None, None),
    };

    let text = String::from_utf8_lossy(&output.stdout);
    parse_dmidecode_memory(&text)
}

fn parse_dmidecode_memory(
    text: &str,
) -> (Option<String>, Option<u32>, Option<u32>, Option<u32>) {
    let mut ram_type: Option<String> = None;
    let mut speed_mhz: Option<u32> = None;
    let mut slots_used: u32 = 0;
    let mut slots_total: u32 = 0;

    // dmidecode output groups entries by blank-line-separated blocks.
    // We iterate line-by-line and track whether we're inside a Memory Device block.
    let mut in_memory_device = false;
    let mut block_size_seen = false;
    let mut block_is_empty = false; // "Size: No Module Installed" or "Size: 0"

    for line in text.lines() {
        let trimmed = line.trim();

        if trimmed == "Memory Device" {
            // Start of a new Memory Device block.
            in_memory_device = true;
            block_size_seen = false;
            block_is_empty = false;
            continue;
        }

        if trimmed.is_empty() && in_memory_device && block_size_seen {
            // End of a block — tally it.
            slots_total += 1;
            if !block_is_empty {
                slots_used += 1;
            }
            in_memory_device = false;
            block_size_seen = false;
            block_is_empty = false;
            continue;
        }

        if !in_memory_device {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("Size:") {
            block_size_seen = true;
            let v = rest.trim();
            // "No Module Installed" or "Not Installed" or "0" → empty slot.
            if v.contains("No Module") || v.contains("Not Installed") || v == "0" {
                block_is_empty = true;
            }
        } else if let Some(rest) = trimmed.strip_prefix("Type:") {
            let v = rest.trim();
            if ram_type.is_none()
                && !v.is_empty()
                && v != "Unknown"
                && v != "Other"
                && v.starts_with("DDR")
            {
                ram_type = Some(v.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("Speed:") {
            if speed_mhz.is_none() {
                let v = rest
                    .trim()
                    .trim_end_matches("MT/s")
                    .trim_end_matches("MHz")
                    .trim();
                if let Ok(n) = v.parse::<u32>() {
                    if n > 0 {
                        speed_mhz = Some(n);
                    }
                }
            }
        }
    }

    // Flush the last block if file doesn't end with a blank line.
    if in_memory_device && block_size_seen {
        slots_total += 1;
        if !block_is_empty {
            slots_used += 1;
        }
    }

    let slots_used_opt = if slots_total > 0 { Some(slots_used) } else { None };
    let slots_total_opt = if slots_total > 0 { Some(slots_total) } else { None };

    (ram_type, speed_mhz, slots_used_opt, slots_total_opt)
}

// ---------------------------------------------------------------------------
// Disks
// ---------------------------------------------------------------------------

fn read_disk_specs() -> Vec<DiskSpec> {
    let disks = Disks::new_with_refreshed_list();
    let mut specs = Vec::with_capacity(disks.len());

    for disk in &disks {
        let dev_path = disk.name().to_string_lossy().to_string();
        let device = dev_path.trim_start_matches("/dev/").to_string();

        let base_device = strip_partition_suffix(&device);
        let model = read_disk_model(&base_device);
        let mount = Some(disk.mount_point().to_string_lossy().to_string());
        let total_bytes = disk.total_space();
        let disk_type = read_disk_type(&base_device);

        specs.push(DiskSpec {
            device,
            model,
            mount,
            total_bytes,
            disk_type,
        });
    }

    specs
}

/// Disk type from /sys/block/<dev>/queue/rotational.
/// "0" = SSD/NVMe, "1" = HDD.  NVMe devices get the label "NVMe SSD".
fn read_disk_type(base_device: &str) -> Option<String> {
    let rotational_path = format!("/sys/block/{}/queue/rotational", base_device);
    let val = fs::read_to_string(&rotational_path)
        .ok()
        .map(|s| s.trim().to_string())?;

    if val == "0" {
        // NVMe devices get a more specific label.
        if base_device.starts_with("nvme") {
            Some("NVMe SSD".to_string())
        } else {
            Some("SSD".to_string())
        }
    } else {
        Some("HDD".to_string())
    }
}

/// Best-effort disk model from /sys/block/<dev>/device/model.
fn read_disk_model(base_device: &str) -> Option<String> {
    let path = format!("/sys/block/{}/device/model", base_device);
    fs::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Strip trailing partition suffix: "nvme0n1p2" → "nvme0n1", "sda1" → "sda".
fn strip_partition_suffix(device: &str) -> String {
    // NVMe: partition marker is 'p' followed by digits at the end.
    if let Some(idx) = device.rfind('p') {
        let (head, tail) = device.split_at(idx);
        let after_p = &tail[1..];
        if !after_p.is_empty() && after_p.chars().all(|c| c.is_ascii_digit()) {
            return head.to_string();
        }
    }
    // SCSI/SATA: strip trailing digits.
    device
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string()
}
