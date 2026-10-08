/// Serialize GPU setters with disk mutations: an unstable clock change must
/// never be initiated while a partition operation is running.
pub static SYSTEM_MUTATION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Report the actual process token, rather than assuming that group membership
/// or the executable manifest implies that UAC consent has already been given.
#[cfg(target_os = "windows")]
pub fn is_administrator() -> bool {
    use std::{ffi::c_void, mem::size_of};
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0;
        let result = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        let _ = CloseHandle(token);
        result.is_ok() && elevation.TokenIsElevated != 0
    }
}

#[cfg(target_os = "linux")]
pub fn is_administrator() -> bool {
    // Effective UID is the authority used by the driver, not environment variables.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn is_administrator() -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn system_directory() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buffer = vec![0u16; 32768];
    let length = unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buffer))
    } as usize;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    buffer.truncate(length);
    Some(std::ffi::OsString::from_wide(&buffer).into())
}
