//! Process actions use freshly fetched ownership and identity, never a cached UI row.
use crate::sensors::ProcessReading;
use std::collections::HashSet;
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Debug, PartialEq, Eq)]
pub struct ProcessActionError {
    pub code: &'static str,
    pub message: &'static str,
}
impl ProcessActionError {
    fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
    }
}

fn protected_name(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    if matches!(name.as_str(), "sysctrl" | "sysctrl.exe") {
        return true;
    }
    #[cfg(windows)]
    {
        matches!(
            name.as_str(),
            "system"
                | "system idle process"
                | "registry"
                | "memory compression"
                | "secure system"
                | "smss.exe"
                | "csrss.exe"
                | "wininit.exe"
                | "services.exe"
                | "lsass.exe"
                | "lsaiso.exe"
                | "winlogon.exe"
                | "svchost.exe"
                | "wudfhost.exe"
                | "fontdrvhost.exe"
                | "dwm.exe"
                | "audiodg.exe"
                | "spoolsv.exe"
                | "securityhealthservice.exe"
                | "msmpeng.exe"
                | "nissrv.exe"
                | "sgrmbroker.exe"
                | "explorer.exe"
                | "sihost.exe"
                | "taskhostw.exe"
                | "runtimebroker.exe"
                | "searchindexer.exe"
                | "shellexperiencehost.exe"
                | "startmenuexperiencehost.exe"
        )
    }
    #[cfg(not(windows))]
    {
        matches!(
            name.as_str(),
            "init"
                | "systemd"
                | "launchd"
                | "kernel_task"
                | "windowserver"
                | "loginwindow"
                | "systemd-logind"
                | "systemd-udevd"
                | "dbus-daemon"
                | "dbus-broker"
                | "networkmanager"
        )
    }
}

struct ProcessPolicy<'a> {
    current: Option<&'a Process>,
    protected: HashSet<Pid>,
}
impl<'a> ProcessPolicy<'a> {
    fn new(system: &'a System) -> Self {
        let current_pid = Pid::from_u32(std::process::id());
        let mut protected = HashSet::from([
            Pid::from_u32(0),
            Pid::from_u32(1),
            Pid::from_u32(4),
            current_pid,
        ]);
        let mut ancestor = system.process(current_pid).and_then(Process::parent);
        for _ in 0..128 {
            let Some(pid) = ancestor else {
                break;
            };
            if !protected.insert(pid) {
                break;
            }
            ancestor = system.process(pid).and_then(Process::parent);
        }
        Self {
            current: system.process(current_pid),
            protected,
        }
    }
    fn same_user(&self, process: &Process) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        let (Some(owner), Some(current_owner)) = (process.user_id(), current.user_id()) else {
            return false;
        };
        if owner != current_owner {
            return false;
        }
        #[cfg(unix)]
        {
            // A sudo/setuid process can have a matching real UID but different effective ownership.
            let (Some(effective), Some(current_effective)) =
                (process.effective_user_id(), current.effective_user_id())
            else {
                return false;
            };
            if effective != current_effective || effective != owner {
                return false;
            }
        }
        true
    }
    fn validate(&self, process: &Process, expected_start: u64) -> Result<(), ProcessActionError> {
        if self.protected.contains(&process.pid()) || protected_name(process.name()) {
            return Err(ProcessActionError::new(
                "protected_process",
                "SysCtrl cannot end this protected process",
            ));
        }
        if expected_start == 0 || process.start_time() != expected_start {
            return Err(ProcessActionError::new(
                "process_changed",
                "This process has changed. Refresh Activity before trying again.",
            ));
        }
        if !self.same_user(process) {
            return Err(ProcessActionError::new(
                "permission_denied",
                "Only processes owned by your current user can be ended",
            ));
        }
        Ok(())
    }
}

pub fn read_list(system: &mut System) -> Vec<ProcessReading> {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .without_tasks()
            .with_memory()
            .with_cpu()
            .with_user(UpdateKind::OnlyIfNotSet),
    );
    let policy = ProcessPolicy::new(system);
    let mut list: Vec<_> = system
        .processes()
        .iter()
        .map(|(pid, process)| ProcessReading {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().into_owned(),
            user: policy.same_user(process).then_some("You".into()),
            cpu_percent: process.cpu_usage(),
            memory_mb: process.memory() as f32 / 1_048_576.0,
            state: format!("{:?}", process.status()),
            start_time: process.start_time(),
            can_terminate: policy.validate(process, process.start_time()).is_ok(),
        })
        .collect();
    list.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent));
    list
}

pub fn end_process(pid: u32, expected_start: u64) -> Result<(), ProcessActionError> {
    // A new System prevents stale cached ownership/handles being reused for a PID.
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .without_tasks()
            .with_user(UpdateKind::Always),
    );
    let process = system.process(Pid::from_u32(pid)).ok_or_else(|| {
        ProcessActionError::new("process_gone", "This process has already exited")
    })?;
    ProcessPolicy::new(&system).validate(process, expected_start)?;
    #[cfg(unix)]
    let sent = process.kill_with(sysinfo::Signal::Term).unwrap_or(false);
    #[cfg(windows)]
    let sent = {
        windows_end::end_validated_handle(pid, expected_start)?;
        true
    };
    #[cfg(not(any(unix, windows)))]
    let sent = false;
    if sent {
        Ok(())
    } else {
        Err(ProcessActionError::new(
            "end_failed",
            "The operating system refused the request or the process has already exited",
        ))
    }
}

#[cfg(windows)]
mod windows_end {
    use super::{protected_name, ProcessActionError};
    use std::{ffi::OsString, mem::size_of, os::windows::ffi::OsStringExt};
    use windows::Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE},
        Security::{EqualSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
        System::Threading::{
            GetCurrentProcess, GetProcessTimes, IsProcessCritical, OpenProcess, OpenProcessToken,
            QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
        },
    };
    struct OwnedHandle(HANDLE);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: this wrapper owns a real OpenProcess/OpenProcessToken handle exactly once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    fn denied() -> ProcessActionError {
        ProcessActionError::new(
            "permission_denied",
            "The operating system could not verify permission to end this process",
        )
    }
    fn token_user(process: HANDLE) -> Result<Vec<usize>, ProcessActionError> {
        let mut token = HANDLE::default();
        // SAFETY: valid process handle; output points to initialized handle storage.
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(|_| denied())?;
        let token = OwnedHandle(token);
        let mut size = 0;
        // SAFETY: the first call only obtains the required size and writes to size.
        unsafe {
            let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut size);
        }
        if size < size_of::<TOKEN_USER>() as u32 || size > 65_536 {
            return Err(denied());
        }
        // usize storage provides TOKEN_USER alignment and keeps embedded SID pointers valid.
        let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        // SAFETY: buffer is aligned and allocated for at least size bytes; it remains alive for comparison.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                size,
                &mut size,
            )
        }
        .map_err(|_| denied())?;
        Ok(buffer)
    }
    pub fn end_validated_handle(pid: u32, expected_start: u64) -> Result<(), ProcessActionError> {
        // Hold one OS object from identity checks through termination. A recycled numeric PID cannot
        // redirect the final operation after this point, and no executable is searched on PATH.
        // SAFETY: requested rights are narrow; no privilege escalation is performed.
        let process = OwnedHandle(
            unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                    false,
                    pid,
                )
            }
            .map_err(|_| denied())?,
        );
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: live owned process handle and valid FILETIME output pointers.
        unsafe { GetProcessTimes(process.0, &mut creation, &mut exit, &mut kernel, &mut user) }
            .map_err(|_| denied())?;
        let ticks = ((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64;
        if ticks
            .checked_div(10_000_000)
            .and_then(|secs| secs.checked_sub(11_644_473_600))
            != Some(expected_start)
        {
            return Err(ProcessActionError::new(
                "process_changed",
                "This process has changed. Refresh Activity before trying again.",
            ));
        }
        let mut critical = Default::default();
        // SAFETY: live process handle and valid BOOL output.
        unsafe { IsProcessCritical(process.0, &mut critical) }.map_err(|_| denied())?;
        if critical.as_bool() {
            return Err(ProcessActionError::new(
                "protected_process",
                "SysCtrl cannot end this protected process",
            ));
        }
        let mut image = vec![0u16; 32_768];
        let mut length = image.len() as u32;
        // SAFETY: buffer is writable for length UTF-16 code units.
        unsafe {
            QueryFullProcessImageNameW(
                process.0,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(image.as_mut_ptr()),
                &mut length,
            )
        }
        .map_err(|_| denied())?;
        let image = OsString::from_wide(&image[..length as usize]);
        if std::path::Path::new(&image)
            .file_name()
            .is_none_or(protected_name)
        {
            return Err(ProcessActionError::new(
                "protected_process",
                "SysCtrl cannot end this protected process",
            ));
        }
        let target_user = token_user(process.0)?;
        // SAFETY: GetCurrentProcess provides a valid borrowed pseudo-handle; it is not closed.
        let current_user = token_user(unsafe { GetCurrentProcess() })?;
        // SAFETY: TOKEN_USER buffers were supplied by GetTokenInformation, are aligned and remain alive.
        let same_owner = unsafe {
            EqualSid(
                (*(target_user.as_ptr().cast::<TOKEN_USER>())).User.Sid,
                (*(current_user.as_ptr().cast::<TOKEN_USER>())).User.Sid,
            )
        }
        .is_ok();
        if !same_owner {
            return Err(denied());
        }
        // SAFETY: the same owned process passed all identity, ownership and protection checks above.
        unsafe { TerminateProcess(process.0, 1) }.map_err(|_| {
            ProcessActionError::new(
                "end_failed",
                "The process has already exited or the operating system refused the request",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };
    struct TestChild(Child);
    impl Drop for TestChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn child() -> TestChild {
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            let mut command = Command::new(
                std::path::Path::new(&std::env::var_os("SystemRoot").unwrap())
                    .join("System32/ping.exe"),
            );
            command
                .args(["-n", "60", "127.0.0.1"])
                .creation_flags(0x08000000);
            command
        };
        #[cfg(unix)]
        let mut command = {
            let mut command = Command::new("sleep");
            command.arg("60");
            command
        };
        TestChild(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
    #[test]
    fn owned_test_child_requires_exact_identity_and_can_be_ended() {
        let mut child = child();
        let list = read_list(&mut System::new());
        let process = list.iter().find(|p| p.pid == child.0.id()).unwrap();
        assert!(process.can_terminate);
        assert!(process.start_time > 0);
        assert_eq!(
            end_process(process.pid, process.start_time + 1)
                .unwrap_err()
                .code,
            "process_changed"
        );
        assert!(child.0.try_wait().unwrap().is_none());
        end_process(process.pid, process.start_time).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.0.try_wait().unwrap().is_none() {
            assert!(
                Instant::now() < deadline,
                "The owned test child did not exit"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    fn self_and_ancestors_are_protected_without_sending_signals() {
        let mut system = System::new();
        let list = read_list(&mut system);
        let current = list.iter().find(|p| p.pid == std::process::id()).unwrap();
        assert!(!current.can_terminate);
        assert_eq!(
            end_process(current.pid, current.start_time)
                .unwrap_err()
                .code,
            "protected_process"
        );
        if let Some(parent) = system
            .process(Pid::from_u32(std::process::id()))
            .and_then(Process::parent)
            .and_then(|pid| system.process(pid))
        {
            assert_eq!(
                ProcessPolicy::new(&system)
                    .validate(parent, parent.start_time())
                    .unwrap_err()
                    .code,
                "protected_process"
            );
        }
    }
    #[test]
    fn critical_names_are_protected_and_unknown_ownership_is_rejected() {
        assert!(protected_name(std::ffi::OsStr::new("SysCtrl.exe")));
        #[cfg(windows)]
        assert!(protected_name(std::ffi::OsStr::new("LSASS.EXE")));
        #[cfg(unix)]
        assert!(protected_name(std::ffi::OsStr::new("systemd")));
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().without_tasks(),
        );
        let current = system.process(Pid::from_u32(std::process::id())).unwrap();
        let missing_current = ProcessPolicy {
            current: None,
            protected: HashSet::new(),
        };
        assert_eq!(
            missing_current
                .validate(current, current.start_time())
                .unwrap_err()
                .code,
            "permission_denied"
        );
    }
}
