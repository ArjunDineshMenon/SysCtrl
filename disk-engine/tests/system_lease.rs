#[cfg(windows)]
#[test]
fn another_worker_cannot_mutate_while_the_process_lease_is_held() {
    use sysctrl_disk_engine::system_lease::SystemLease;
    let lease = SystemLease::try_acquire().unwrap();
    // Mutex ownership is recursive on one thread, so use a second thread.
    assert!(std::thread::spawn(|| SystemLease::try_acquire().is_err())
        .join()
        .unwrap());
    assert!(child("blocked"));
    drop(lease);
    // The second child starts only after the parent's kernel handle is
    // released; its success is a real cross-process observation.
    assert!(child("available"));
}

#[cfg(windows)]
fn child(expected: &str) -> bool {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_process_lease_probe", "--nocapture"])
        .env("SYSCTRL_TEST_PROCESS_LEASE", expected)
        .output()
        .unwrap()
        .status
        .success()
}

#[cfg(windows)]
#[test]
fn child_process_lease_probe() {
    let Ok(expected) = std::env::var("SYSCTRL_TEST_PROCESS_LEASE") else {
        return;
    };
    use sysctrl_disk_engine::system_lease::SystemLease;
    let result = SystemLease::try_acquire();
    match expected.as_str() {
        "blocked" => assert!(
            result.is_err(),
            "A competing process acquired the kernel lease"
        ),
        "available" => assert!(result.is_ok(), "Released kernel lease remained unavailable"),
        _ => panic!("Unknown child test mode"),
    }
}
