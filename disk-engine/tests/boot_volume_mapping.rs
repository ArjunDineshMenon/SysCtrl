//! Read-only Windows kernel namespace verification. No raw disk is opened.
#[cfg(windows)]
#[test]
fn volume_guid_and_drive_letter_resolve_to_the_same_kernel_device() {
    use sysctrl_disk_engine::{windows_device, windows_storage};
    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumeNameForVolumeMountPointW(root: *const u16, volume: *mut u16, size: u32) -> i32;
        fn QueryDosDeviceW(name: *const u16, target: *mut u16, size: u32) -> u32;
    }
    let system = windows_storage::system_directory().unwrap();
    let prefix = system
        .components()
        .next()
        .unwrap()
        .as_os_str()
        .to_string_lossy();
    let root = format!("{prefix}\\\0").encode_utf16().collect::<Vec<_>>();
    let mut volume = vec![0u16; 1024];
    assert_ne!(
        unsafe {
            GetVolumeNameForVolumeMountPointW(
                root.as_ptr(),
                volume.as_mut_ptr(),
                volume.len() as u32,
            )
        },
        0
    );
    let end = volume.iter().position(|v| *v == 0).unwrap();
    let volume = String::from_utf16(&volume[..end]).unwrap();
    let name = format!("{prefix}\0").encode_utf16().collect::<Vec<_>>();
    let mut direct = vec![0u16; 32768];
    assert_ne!(
        unsafe { QueryDosDeviceW(name.as_ptr(), direct.as_mut_ptr(), direct.len() as u32) },
        0
    );
    let end = direct.iter().position(|v| *v == 0).unwrap();
    let expected = String::from_utf16(&direct[..end]).unwrap();
    assert_eq!(
        windows_device::volume_nt_device_path(&volume).unwrap(),
        expected
    );
    for invalid in ["C:\\", "\\\\.\\PhysicalDrive0", "\\\\server\\share\\", ""] {
        assert!(windows_device::volume_nt_device_path(invalid).is_err());
    }
}
