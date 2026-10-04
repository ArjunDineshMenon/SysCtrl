use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostInfo {
    pub hostname: String,
    pub distro: String,
    pub distro_version: Option<String>,
    pub kernel: String,
    pub arch: String,
}

pub fn read_host_info() -> HostInfo {
    HostInfo {
        hostname: sysinfo::System::host_name().unwrap_or_else(|| "This computer".into()),
        distro: sysinfo::System::name().unwrap_or_else(|| std::env::consts::OS.into()),
        distro_version: sysinfo::System::os_version(),
        kernel: sysinfo::System::kernel_version().unwrap_or_default(),
        arch: std::env::consts::ARCH.into(),
    }
}
