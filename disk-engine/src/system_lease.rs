//! Cross-process serialization for SysCtrl storage/boot mutations. This prevents
//! competing SysCtrl workers; it does not claim to control another administrator.
#[cfg(windows)]
mod native {
    use crate::EngineError;
    use std::{ffi::c_void, marker::PhantomData, rc::Rc};
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn ReleaseMutex(handle: *mut c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    pub struct SystemLease {
        handle: *mut c_void,
        _thread_owned: PhantomData<Rc<()>>,
    }
    impl SystemLease {
        pub fn try_acquire() -> Result<Self, EngineError> {
            let name = "Global\\SysCtrlRecoveryStorageMutationV1\0"
                .encode_utf16()
                .collect::<Vec<_>>();
            let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            let result = unsafe { WaitForSingleObject(handle, 0) };
            if result == 0 || result == 128 {
                return Ok(Self {
                    handle,
                    _thread_owned: PhantomData,
                });
            }
            unsafe { CloseHandle(handle) };
            Err(EngineError::RecoveryRequired("Another SysCtrl process holds the storage/boot mutation lease. Finish that operation before retrying.".into()))
        }
    }
    impl Drop for SystemLease {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.handle);
                CloseHandle(self.handle)
            };
        }
    }
}
#[cfg(windows)]
pub use native::SystemLease;
#[cfg(not(windows))]
pub struct SystemLease;
#[cfg(not(windows))]
impl SystemLease {
    pub fn try_acquire() -> Result<Self, crate::EngineError> {
        Ok(Self)
    }
}
