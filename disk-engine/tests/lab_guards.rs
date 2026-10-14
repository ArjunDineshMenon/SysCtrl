//! These cases never authorize a physical-disk write or initialize a disk.
#[cfg(all(windows, feature = "recovery-lab"))]
#[test]
fn fixture_blank_probe_rejects_invalid_numbers_and_non_recovery_hosts() {
    use sysctrl_disk_engine::windows_device;
    assert!(windows_device::require_blank_storage_lab_disk(64).is_err());
    assert!(windows_device::require_blank_storage_lab_disk(u32::MAX).is_err());
    // Test the actual public fixture entry point on ordinary CI/developer
    // Windows. The environment guard must fail before opening a raw handle.
    if windows_device::require_qemu_recovery_context().is_err() {
        assert!(windows_device::require_blank_storage_lab_disk(0).is_err());
    }
}
