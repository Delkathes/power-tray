use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_EXPAND_SZ,
    RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::win::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "PowerTray";

pub fn command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

pub fn is_enabled() -> bool {
    let Ok(exe) = current_exe() else {
        return false;
    };
    read_value().is_some_and(|stored| stored.eq_ignore_ascii_case(&command_line(&exe)))
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    if enabled {
        write_value(&command_line(&current_exe()?))
    } else {
        remove_value()
    }
}

fn current_exe() -> Result<PathBuf> {
    std::env::current_exe().context("locate the running executable")
}

fn read_value() -> Option<String> {
    let subkey = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let mut size = 0u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }

    let length = (size as usize).min(buffer.len()) / 2;
    let units: Vec<u16> = buffer[..length * 2]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16(&units[..end]).ok()
}

fn write_value(value: &str) -> Result<()> {
    let subkey = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let mut key = HKEY(std::ptr::null_mut());
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        bail!("RegCreateKeyExW failed with Windows error {}", status.0);
    }

    let data = wide(value);
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len() * 2) };
    let status = unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes)) };
    let _ = unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS {
        bail!("RegSetValueExW failed with Windows error {}", status.0);
    }
    Ok(())
}

fn remove_value() -> Result<()> {
    let subkey = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let mut key = HKEY(std::ptr::null_mut());
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if status != ERROR_SUCCESS {
        bail!("RegOpenKeyExW failed with Windows error {}", status.0);
    }

    let status = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    let _ = unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        bail!("RegDeleteValueW failed with Windows error {}", status.0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Restore(Option<String>);

    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = match &self.0 {
                Some(value) => write_value(value),
                None => remove_value(),
            };
        }
    }

    #[test]
    fn wraps_executable_path_in_quotes() {
        assert_eq!(
            command_line(Path::new(r"C:\Program Files\power-tray\power-tray.exe")),
            r#""C:\Program Files\power-tray\power-tray.exe""#
        );
    }

    #[test]
    fn matches_only_the_exact_command_line() {
        let exe = Path::new(r"C:\Apps\power-tray.exe");
        let stored = command_line(exe);
        assert!(stored.eq_ignore_ascii_case(&command_line(exe)));
        assert!(!stored.eq_ignore_ascii_case(&command_line(Path::new(r"C:\Other\power-tray.exe"))));
        assert!(!stored.eq_ignore_ascii_case("C:\\Apps\\power-tray.exe"));
    }

    #[test]
    #[ignore = "writes and removes the real HKCU Run autostart entry"]
    fn system_roundtrip() -> Result<()> {
        let _restore = Restore(read_value());

        set_enabled(true)?;
        let expected = command_line(&current_exe()?);
        assert_eq!(read_value().as_deref(), Some(expected.as_str()));
        assert!(is_enabled());

        set_enabled(false)?;
        assert_eq!(read_value(), None);
        assert!(!is_enabled());

        Ok(())
    }
}
