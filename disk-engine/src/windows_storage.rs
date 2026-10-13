//! Fixed Storage-provider protocol. No shell command is assembled from job text.
use crate::{
    job::{DiskIdentity, Partition},
    EngineError,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub partition: Partition,
    pub path: Option<String>,
    pub drive_letter: Option<String>,
    pub filesystem: Option<String>,
    pub health: String,
    pub encryption: String,
    pub hibernated: bool,
    pub volume_size: Option<u64>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub disk: DiskIdentity,
    pub number: u32,
    pub volumes: Vec<Volume>,
    pub recovery: bool,
    pub qemu: bool,
    pub offline: bool,
    pub read_only: bool,
    pub health: String,
}
#[derive(Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Request {
    FinalizeCreated {
        disk_guid: String,
        partition_guid: String,
        offset: u64,
        size: u64,
        label: String,
        drive_letter: Option<String>,
    },
    ClearRecoveryPolicyReadonly {
        disk_guid: String,
        expected_disk: DiskIdentity,
    },
    Offline {
        disk_guid: String,
    },
    Online {
        disk_guid: String,
        mount_partition_guids: Vec<String>,
    },
    Inspect {
        disk_guid: String,
        assess_partition: Option<String>,
    },
    Resize {
        disk_guid: String,
        partition_guid: String,
        offset: u64,
        before_size: u64,
        size: u64,
    },
    FormatCreated {
        disk_guid: String,
        partition_guid: String,
        offset: u64,
        size: u64,
        label: String,
        drive_letter: Option<String>,
    },
    Refresh {
        disk_guid: String,
    },
    VerifyBoot {
        disk_guid: String,
        windows_partition_guid: String,
    },
    RestoreBoot {
        disk_guid: String,
        windows_partition_guid: String,
        recovery_entry: String,
        original_default: String,
        original_timeout: u32,
    },
}
pub fn system_directory() -> Result<PathBuf, EngineError> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        }
        let mut buffer = vec![0u16; 32768];
        let count = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
        if count == 0 || count >= buffer.len() as u32 {
            return Err(EngineError::Invalid(
                "Trusted Windows system directory unavailable".into(),
            ));
        }
        Ok(PathBuf::from(String::from_utf16_lossy(
            &buffer[..count as usize],
        )))
    }
    #[cfg(not(windows))]
    {
        Err(EngineError::Invalid(
            "Windows recovery requires Windows".into(),
        ))
    }
}
pub fn invoke<T: serde::de::DeserializeOwned>(request: &Request) -> Result<T, EngineError> {
    invoke_fixed(include_str!("windows_storage.ps1"), request)
}
pub(crate) fn invoke_fixed<T: serde::de::DeserializeOwned>(
    script: &str,
    request: &impl Serialize,
) -> Result<T, EngineError> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let system = system_directory()?;
    let executable = system.join("WindowsPowerShell/v1.0/powershell.exe");
    let loader="[Console]::InputEncoding=[Text.UTF8Encoding]::new($false); [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $line=[Console]::ReadLine(); & ([ScriptBlock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($line))))";
    let mut command = Command::new(executable);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", loader])
        .env_clear()
        .env(
            "SystemRoot",
            system
                .parent()
                .ok_or_else(|| EngineError::Invalid("Invalid system path".into()))?,
        )
        .env(
            "WINDIR",
            system
                .parent()
                .ok_or_else(|| EngineError::Invalid("Invalid Windows directory".into()))?,
        )
        .env(
            "TEMP",
            system
                .parent()
                .ok_or_else(|| EngineError::Invalid("Invalid Windows directory".into()))?
                .join("Temp"),
        )
        .env(
            "TMP",
            system
                .parent()
                .ok_or_else(|| EngineError::Invalid("Invalid Windows directory".into()))?
                .join("Temp"),
        )
        .env("PATH", &system)
        .env(
            "PSModulePath",
            system.join("WindowsPowerShell/v1.0/Modules"),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn()?;
    #[cfg(windows)]
    let _lifetime = match crate::windows_helper::HelperLifetime::attach(&mut child) {
        Ok(lifetime) => lifetime,
        Err(error) => {
            // No script/request was sent; no storage operation could begin.
            let _ = child.kill();
            let _ = child.wait();
            return Err(EngineError::RecoveryRequired(format!(
                "Cannot contain the Windows helper lifetime: {error}"
            )));
        }
    };
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| EngineError::Invalid("Missing storage input".into()))?;
    input.write_all(base64(script.as_bytes()).as_bytes())?;
    input.write_all(b"\n")?;
    serde_json::to_writer(&mut input, request).map_err(|e| EngineError::Invalid(e.to_string()))?;
    drop(input);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(EngineError::RecoveryRequired(if detail.is_empty() {
            format!("The Windows helper exited with {} without an error report. Preserve the recovery journal and retry only after checking the observed disk state.", output.status)
        } else {
            detail
        }));
    }
    if output.stdout.len() > 4 * 1024 * 1024 {
        return Err(EngineError::Invalid("Storage response too large".into()));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| EngineError::Invalid(format!("Invalid storage response: {e}")))
}
fn base64(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
pub fn inspect(disk_guid: &str, assess_partition: Option<&str>) -> Result<Snapshot, EngineError> {
    invoke(&Request::Inspect {
        disk_guid: disk_guid.into(),
        assess_partition: assess_partition.map(str::to_owned),
    })
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn fixed_helper_preserves_unicode_json_without_touching_storage() {
        let text = "Été_日本_हिन्दी";
        let script = "$r=([Console]::ReadLine()|ConvertFrom-Json); @{text=[string]$r.text}|ConvertTo-Json -Compress";
        let result: serde_json::Value =
            super::invoke_fixed(script, &serde_json::json!({"text":text})).unwrap();
        assert_eq!(result["text"], text);
    }
    #[test]
    fn silent_helper_failure_has_an_actionable_reason() {
        let error = super::invoke_fixed::<serde_json::Value>("exit 23", &serde_json::json!({}))
            .unwrap_err()
            .to_string();
        assert!(error.contains("23") && error.contains("recovery journal"));
    }
}
