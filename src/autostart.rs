//! 开机自启动：写当前用户的 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! 下的 `LexiCode` 值（不需要管理员权限）。
//!
//! 启动命令固定带 `--minimized`：开机时静默驻留托盘，不弹主窗口。
//! 其它平台返回空实现（不报错）。

use std::path::{Path, PathBuf};

/// 开机自启动时传给 exe 的参数。
pub const MINIMIZED_ARG: &str = "--minimized";

/// 注册表 `Run` 键路径（`HKCU` 下）。
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 注册表值名。
const VALUE_NAME: &str = "LexiCode";

/// 拼出开机自启动命令（带引号的可执行文件路径 + `--minimized`）。
pub fn startup_command(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), MINIMIZED_ARG)
}

/// 当前 exe 路径（去掉 Windows `\\?\` 前缀，注册表里更好看）。
fn current_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败：{e}"))?;
    Ok(exe
        .strip_prefix(r"\\?\")
        .map(Path::to_path_buf)
        .unwrap_or(exe))
}

/// 开机自启动是否已开启。
pub fn is_enabled() -> Result<bool, String> {
    #[cfg(windows)]
    {
        imp::is_enabled()
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

/// 开启开机自启动（写入当前 exe 的路径 + `--minimized`）。
pub fn enable() -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::set_enabled(true, &current_exe()?)
    }
    #[cfg(not(windows))]
    {
        Err("开机自启动仅支持 Windows".to_string())
    }
}

/// 关闭开机自启动（删除注册表值；值本来不存在也算成功）。
pub fn disable() -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::set_enabled(false, &PathBuf::new())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

/// 按开关同步注册表（`true` 开、`false` 关）；供保存设置时调用。
pub fn sync(enabled: bool) -> Result<(), String> {
    if enabled {
        enable()
    } else {
        disable()
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    };

    use super::{startup_command, RUN_KEY, VALUE_NAME};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_run_key(
        access: windows::Win32::System::Registry::REG_SAM_FLAGS,
    ) -> Result<HKEY, String> {
        let path = wide(RUN_KEY);
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(path.as_ptr()),
                None,
                access,
                &mut hkey,
            )
        };
        if status == ERROR_SUCCESS {
            Ok(hkey)
        } else {
            Err(format!("打开注册表开机启动项失败（错误码 {}）", status.0))
        }
    }

    pub fn is_enabled() -> Result<bool, String> {
        let hkey = open_run_key(KEY_QUERY_VALUE)?;
        let name = wide(VALUE_NAME);
        let status = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR::from_raw(name.as_ptr()),
                None,
                None,
                None,
                None,
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        match status {
            ERROR_SUCCESS => Ok(true),
            ERROR_FILE_NOT_FOUND => Ok(false),
            other => Err(format!("读取开机启动项失败（错误码 {}）", other.0)),
        }
    }

    pub fn set_enabled(enabled: bool, exe: &Path) -> Result<(), String> {
        let hkey = open_run_key(KEY_SET_VALUE)?;
        let name = wide(VALUE_NAME);
        let status = if enabled {
            let command = startup_command(exe);
            // REG_SZ 要按 UTF-16 字节写入，包含结尾 0。
            let data: Vec<u8> = command
                .encode_utf16()
                .chain(std::iter::once(0))
                .flat_map(u16::to_le_bytes)
                .collect();
            unsafe {
                RegSetValueExW(
                    hkey,
                    PCWSTR::from_raw(name.as_ptr()),
                    None,
                    REG_SZ,
                    Some(&data),
                )
            }
        } else {
            unsafe { RegDeleteValueW(hkey, PCWSTR::from_raw(name.as_ptr())) }
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else if enabled {
            Err(format!("写入开机启动项失败（错误码 {}）", status.0))
        } else {
            Err(format!("删除开机启动项失败（错误码 {}）", status.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_path_and_adds_minimized_flag() {
        assert_eq!(
            startup_command(Path::new(r"D:\Program Files\LexiCode\lexicode.exe")),
            r#""D:\Program Files\LexiCode\lexicode.exe" --minimized"#
        );
    }

    #[test]
    fn minimized_arg_is_stable() {
        assert_eq!(MINIMIZED_ARG, "--minimized");
    }
}
