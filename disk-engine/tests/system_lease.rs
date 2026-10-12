#[cfg(windows)]
#[test]
fn another_worker_cannot_mutate_while_the_process_lease_is_held() {
    use sysctrl_disk_engine::system_lease::SystemLease;
    let lease = SystemLease::try_acquire().unwrap();
    // Mutex ownership is recursive on one thread, so use a second thread.
    assert!(std::thread::spawn(|| SystemLease::try_acquire().is_err())
        .join()
        .unwrap());
    drop(lease);
    assert!(std::thread::spawn(|| SystemLease::try_acquire().is_ok())
        .join()
        .unwrap());
}
