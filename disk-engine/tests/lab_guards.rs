//! These cases never authorize a physical-disk write or initialize a disk.
#[cfg(feature = "recovery-lab")]
#[test]
fn fixture_serial_matches_only_the_owned_controller_and_namespace() {
    use sysctrl_disk_engine::windows_device::storage_lab_serial_matches;
    assert!(storage_lab_serial_matches("SYSCTRL_LAB_DATA", 512));
    assert!(storage_lab_serial_matches("SYSCTRL_LAB_DATA", 4096));
    assert!(storage_lab_serial_matches(
        "SYSCTRL_LAB_DATA    _00000001.",
        4096
    ));
    for serial in [
        "SYSCTRL_LAB_DATA    _00000002.",
        "SYSCTRL_LAB_DATA    _00000001.extra",
        "SYSCTRL_LAB_DATA_00000001.",
        "SYSCTRL_LAB_OTHER",
    ] {
        assert!(!storage_lab_serial_matches(serial, 4096));
    }
    assert!(!storage_lab_serial_matches(
        "SYSCTRL_LAB_DATA    _00000001.",
        512
    ));
    assert!(!storage_lab_serial_matches("SYSCTRL_LAB_DATA", 8192));
}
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
