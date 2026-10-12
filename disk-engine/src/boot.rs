use crate::{
    job::{RecoveryJob, Trust, VerifiedJob},
    windows_storage, EngineError,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootInfo {
    pub qemu: bool,
    pub recovery: bool,
    pub default_entry: String,
    pub timeout: u32,
    pub current_entry: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prepared {
    pub root: String,
    pub boot_wim_sha256: String,
    pub worker_sha256: String,
    pub recovery_entry: String,
    pub ramdisk_options: String,
}
#[derive(Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum Request<'a> {
    Describe,
    DescribeFixture {
        store: &'a str,
    },
    Prepare {
        job: &'a RecoveryJob,
        trust: &'a Trust,
        base_directory: &'a str,
        worker_path: &'a str,
    },
    LocateStorage {
        job: &'a RecoveryJob,
    },
    Schedule {
        job: &'a RecoveryJob,
        prepared: &'a Prepared,
    },
    Restore {
        job: &'a RecoveryJob,
    },
    Cancel {
        job: &'a RecoveryJob,
        prepared: &'a Prepared,
    },
    Complete {
        job: &'a RecoveryJob,
        prepared: &'a Prepared,
    },
    Verify {
        job: &'a RecoveryJob,
    },
}
pub fn describe() -> Result<BootInfo, EngineError> {
    windows_storage::invoke_fixed(include_str!("boot.ps1"), &Request::Describe)
}
/// Read an explicit BCD test file inside the guarded QEMU recovery environment.
/// This neither opens nor changes the host system boot store.
pub fn describe_fixture(store: &str) -> Result<BootInfo, EngineError> {
    windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::DescribeFixture { store },
    )
}
pub fn prepare(
    approval: &VerifiedJob,
    trust: &Trust,
    base: &str,
    worker: &str,
) -> Result<Prepared, EngineError> {
    windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Prepare {
            job: approval.job(),
            trust,
            base_directory: base,
            worker_path: worker,
        },
    )
}
pub fn locate_storage(approval: &VerifiedJob) -> Result<String, EngineError> {
    windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::LocateStorage {
            job: approval.job(),
        },
    )
}
pub fn schedule(approval: &VerifiedJob, prepared: &Prepared) -> Result<(), EngineError> {
    let _: bool = windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Schedule {
            job: approval.job(),
            prepared,
        },
    )?;
    Ok(())
}
pub fn restore(approval: &VerifiedJob) -> Result<(), EngineError> {
    let _: bool = windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Restore {
            job: approval.job(),
        },
    )?;
    Ok(())
}
pub fn cancel(approval: &VerifiedJob, prepared: &Prepared) -> Result<(), EngineError> {
    let _: bool = windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Cancel {
            job: approval.job(),
            prepared,
        },
    )?;
    Ok(())
}
pub fn complete(approval: &VerifiedJob, prepared: &Prepared) -> Result<(), EngineError> {
    let _: bool = windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Complete {
            job: approval.job(),
            prepared,
        },
    )?;
    Ok(())
}
pub fn verify(approval: &VerifiedJob) -> Result<(), EngineError> {
    let _: bool = windows_storage::invoke_fixed(
        include_str!("boot.ps1"),
        &Request::Verify {
            job: approval.job(),
        },
    )?;
    Ok(())
}
