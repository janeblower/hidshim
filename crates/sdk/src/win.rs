use std::io;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_MapCrToWin32Err, CONFIGRET, CR_SUCCESS,
};
use windows_sys::Win32::Foundation::ERROR_GEN_FAILURE;
use windows_sys::core::BOOL;
#[cfg(feature = "install")]
use windows_sys::core::HRESULT;

#[cfg(feature = "install")]
pub(crate) fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// `%ProgramData%` as the system knows it: the environment is whoever started the process's.
#[cfg(feature = "install")]
pub(crate) fn program_data() -> io::Result<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_ProgramData, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    };
    let mut path = std::ptr::null_mut();
    // SAFETY: the folder id is a static GUID; the out pointer is writable.
    let code = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_ProgramData,
            KF_FLAG_DEFAULT as u32,
            std::ptr::null_mut(),
            &mut path,
        )
    };
    let result = hr(code).map(|()| {
        // SAFETY: on success the shell returned a NUL-terminated string.
        let len = (0..).take_while(|&i| unsafe { *path.add(i) } != 0).count();
        // SAFETY: `len` characters precede the NUL.
        std::ffi::OsString::from_wide(unsafe { std::slice::from_raw_parts(path, len) }).into()
    });
    // SAFETY: the shell allocated the string, even on failure, and nothing uses it after.
    unsafe { CoTaskMemFree(path.cast()) };
    result
}

/// The Windows directory as the system knows it, whatever `%SystemRoot%` says.
#[cfg(feature = "install")]
pub(crate) fn windows_dir() -> io::Result<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    let mut buffer = [0u16; 260];
    // SAFETY: the buffer is writable for the length passed.
    let len =
        unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(std::ffi::OsString::from_wide(&buffer[..len]).into())
}

pub(crate) fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(feature = "install")]
pub(crate) fn hr(code: HRESULT) -> io::Result<()> {
    if code < 0 {
        Err(io::Error::from_raw_os_error(code))
    } else {
        Ok(())
    }
}

pub(crate) fn cr(code: CONFIGRET) -> io::Result<()> {
    if code == CR_SUCCESS {
        return Ok(());
    }
    // SAFETY: pure mapping function.
    let err = unsafe { CM_MapCrToWin32Err(code, ERROR_GEN_FAILURE) };
    Err(io::Error::from_raw_os_error(err as i32))
}

#[cfg(all(test, feature = "install"))]
mod tests {
    use super::*;

    #[test]
    fn known_folders_come_from_the_system_not_the_environment() {
        let windows = windows_dir().unwrap();
        assert!(windows.join("System32").is_dir(), "{}", windows.display());
        let data = program_data().unwrap();
        assert!(data.is_dir() && data.is_absolute(), "{}", data.display());
        assert_ne!(data, windows);
    }
}
