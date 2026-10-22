//! Keep the fixed PowerShell helper tree attached to its Rust caller's lifetime.
//! Killing helpers does not prove that an external Storage-service request has
//! stopped. Recovery must still reconcile observed filesystem state on restart.
#[cfg(windows)]
mod native {
    use std::{ffi::c_void, io, os::windows::io::AsRawHandle, process::Child};
    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        process_time: i64,
        job_time: i64,
        flags: u32,
        minimum_working_set: usize,
        maximum_working_set: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io_counters: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            data: *const c_void,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    pub(crate) struct HelperLifetime(*mut c_void);
    impl HelperLifetime {
        pub(crate) fn attach(child: &mut Child) -> io::Result<Self> {
            // The fixed helper reads its script/request from stdin. Attach it
            // before sending either, so it cannot start storage operations
            // during the spawn-to-assignment interval.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let guard = Self(handle);
            let mut limits = ExtendedLimits::default();
            limits.basic.flags = 0x2000; // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            if unsafe {
                SetInformationJobObject(
                    handle,
                    9,
                    (&limits as *const ExtendedLimits).cast(),
                    std::mem::size_of::<ExtendedLimits>() as u32,
                )
            } == 0
                || unsafe { AssignProcessToJobObject(handle, child.as_raw_handle()) } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(guard)
        }
    }
    impl Drop for HelperLifetime {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use std::{
            io::{BufRead, BufReader},
            os::windows::process::CommandExt,
            process::{Command, Stdio},
        };
        fn sleeping_helper() -> Child {
            Command::new(
                crate::windows_storage::system_directory()
                    .unwrap()
                    .join("WindowsPowerShell/v1.0/powershell.exe"),
            )
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Write-Output READY; Start-Sleep -Seconds 60",
            ])
            .creation_flags(0x08000000)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
        }
        #[test]
        fn helper_exits_when_lifetime_handle_closes() {
            assert_eq!(std::mem::size_of::<ExtendedLimits>(), 144);
            let mut child = sleeping_helper();
            let lifetime = HelperLifetime::attach(&mut child).unwrap();
            let mut ready = String::new();
            BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut ready)
                .unwrap();
            assert_eq!(ready.trim(), "READY");
            assert!(child.try_wait().unwrap().is_none());
            let started = std::time::Instant::now();
            drop(lifetime);
            // Kill-on-close can report exit code zero. The evidence is that
            // the still-sleeping process terminates promptly, not its code.
            child.wait().unwrap();
            assert!(started.elapsed() < std::time::Duration::from_secs(5));
        }
        #[test]
        fn helper_owner_exit_probe() {
            if std::env::var_os("SYSCTRL_HELPER_OWNER_EXIT_PROBE").is_none() {
                return;
            }
            let mut helper = sleeping_helper();
            let _lifetime = HelperLifetime::attach(&mut helper).unwrap();
            let mut ready = String::new();
            BufReader::new(helper.stdout.take().unwrap())
                .read_line(&mut ready)
                .unwrap();
            assert_eq!(ready.trim(), "READY");
            println!("HELPER_PID={}", helper.id());
            use std::io::Write;
            std::io::stdout().flush().unwrap();
            ready.clear();
            std::io::stdin().read_line(&mut ready).unwrap();
            // No Drop implementation or caller cleanup executes.
            std::process::exit(86);
        }
        #[test]
        fn abrupt_caller_exit_terminates_its_helper() {
            #[link(name = "kernel32")]
            extern "system" {
                fn OpenProcess(access: u32, inherit: i32, process: u32) -> *mut c_void;
                fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
            }
            let mut owner = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "windows_helper::native::tests::helper_owner_exit_probe",
                    "--nocapture",
                ])
                .env("SYSCTRL_HELPER_OWNER_EXIT_PROBE", "1")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut reader = BufReader::new(owner.stdout.take().unwrap());
            let process_id = loop {
                let mut line = String::new();
                assert_ne!(
                    reader.read_line(&mut line).unwrap(),
                    0,
                    "Owner exited before reporting helper identity"
                );
                if let Some(id) = line.trim().strip_prefix("HELPER_PID=") {
                    break id.parse::<u32>().unwrap();
                }
            };
            // Hold a handle to this exact process before the caller exits;
            // querying a PID after death could accidentally observe reuse.
            let handle = unsafe { OpenProcess(0x00100000, 0, process_id) };
            assert!(!handle.is_null());
            use std::io::Write;
            owner.stdin.as_mut().unwrap().write_all(b"EXIT\n").unwrap();
            assert_eq!(owner.wait().unwrap().code(), Some(86));
            let result = unsafe { WaitForSingleObject(handle, 5000) };
            unsafe { CloseHandle(handle) };
            assert_eq!(result, 0, "Helper survived the abrupt owner exit");
        }
    }
}
#[cfg(windows)]
pub(crate) use native::HelperLifetime;
