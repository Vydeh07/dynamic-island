use std::ptr::null;

use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
    System::Threading::CreateMutexW,
};

pub struct SingleInstance {
    handle: HANDLE,
}

impl SingleInstance {
    pub fn acquire() -> Option<Self> {
        let name: Vec<u16> = "Local\\DynamicIsland.NativeApp.v1"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let handle = CreateMutexW(null(), 0, name.as_ptr());

            let error = GetLastError();

            if handle.is_null() {
                return None;
            }

            if error == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);

                return None;
            }

            Some(Self { handle })
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
        }
    }
}
