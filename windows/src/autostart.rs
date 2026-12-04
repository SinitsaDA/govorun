pub fn arch_label() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        "64-бит (x64)"
    }
    #[cfg(target_arch = "x86")]
    {
        "32-бит (x86)"
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    {
        std::env::consts::ARCH
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "Govorun";

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn is_enabled() -> bool {
        let subkey = wide_null(RUN_SUBKEY);
        let value = wide_null(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            )
        };
        if rc != 0 {
            return false;
        }
        let mut ty: u32 = 0;
        let mut cb: u32 = 0;
        let q = unsafe {
            RegQueryValueExW(
                hkey,
                value.as_ptr(),
                ptr::null_mut(),
                &mut ty,
                ptr::null_mut(),
                &mut cb,
            )
        };
        unsafe { RegCloseKey(hkey) };
        q == 0 && cb > 0
    }

    pub fn set_enabled(enable: bool) -> Result<(), String> {
        let subkey = wide_null(RUN_SUBKEY);
        let value = wide_null(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                ptr::null(),
                0,
                KEY_SET_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if rc != 0 {
            return Err(format!("Не удалось открыть ветку реестра автозапуска (код {rc})"));
        }

        let res = if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Не удалось определить путь к Govorun.exe: {e}"))?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wide = wide_null(&cmd);
            let bytes_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
            let rc_set = unsafe {
                RegSetValueExW(
                    hkey,
                    value.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    bytes_len,
                )
            };
            if rc_set != 0 {
                Err(format!("Не удалось записать параметр автозапуска (код {rc_set})"))
            } else {
                Ok(())
            }
        } else {
            let rc_del = unsafe { RegDeleteValueW(hkey, value.as_ptr()) };
            // ERROR_FILE_NOT_FOUND (2) is fine when disabling
            if rc_del != 0 && rc_del != 2 {
                Err(format!("Не удалось удалить параметр автозапуска (код {rc_del})"))
            } else {
                Ok(())
            }
        };

        unsafe { RegCloseKey(hkey) };
        res
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_enable: bool) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::{is_enabled, set_enabled};
