//! 热键冲突白名单（C-续4 的可选能力）。
//!
//! 只按用户显式写进设置页白名单的 exe 名匹配进程；默认列表为空 = 绝不结束任何进程。
//! 「结束」动作必须由界面在用户确认后才调用 [`terminate`]，本模块不主动杀进程。

use std::collections::BTreeSet;

/// 把设置页输入（逗号/分号/换行分隔）规范化成小写 exe 名列表：
/// `YoudaoDict`、`YoudaoDict.exe`、`C:\Program Files\Youdao\YoudaoDict.EXE` 都归一成 `youdaodict.exe`。
pub fn normalize_process_names(input: &str) -> Vec<String> {
    let mut names = BTreeSet::new();
    for raw in input.split([',', '，', ';', '；', '\n', '\r']) {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let base = raw.rsplit(['\\', '/']).next().unwrap_or(raw).trim();
        if base.is_empty() {
            continue;
        }
        let lower = base.to_ascii_lowercase();
        if lower.ends_with(".exe") {
            names.insert(lower);
        } else {
            names.insert(format!("{lower}.exe"));
        }
    }
    names.into_iter().collect()
}

/// 当前正在运行、且命中白名单的进程：`(exe 名, pid)`。永远跳过自己。
#[cfg(windows)]
pub fn find_running(names: &[String]) -> Vec<(String, u32)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    if names.is_empty() {
        return Vec::new();
    }
    let self_pid = std::process::id();
    let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(handle) => handle,
        Err(_) => return Vec::new(),
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = Vec::new();
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while ok {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
        if entry.th32ProcessID != self_pid && names.iter().any(|name| name == &exe) {
            found.push((exe, entry.th32ProcessID));
        }
        ok = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

#[cfg(not(windows))]
pub fn find_running(_names: &[String]) -> Vec<(String, u32)> {
    Vec::new()
}

/// 结束给定 pid（只应在用户确认后调用）。跳过 pid 0/4 和自身。
#[cfg(windows)]
pub fn terminate(pids: &[u32]) -> Result<usize, String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    let self_pid = std::process::id();
    let mut count = 0usize;
    for &pid in pids {
        if pid == 0 || pid == 4 || pid == self_pid {
            continue;
        }
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let ok = TerminateProcess(handle, 1).is_ok();
                let _ = CloseHandle(handle);
                if ok {
                    count += 1;
                }
            }
        }
    }
    if count == 0 {
        Err("没有成功关闭任何进程（可能权限不足，或进程已经退出）".to_string())
    } else {
        Ok(count)
    }
}

#[cfg(not(windows))]
pub fn terminate(_pids: &[u32]) -> Result<usize, String> {
    Err("仅 Windows 支持关闭白名单进程".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_process_names_adds_exe_and_dedups() {
        let names = normalize_process_names(
            "YoudaoDict, wechat.exe；YoudaoDict.exe\n C:\\Tools\\FooBar.EXE;",
        );
        assert_eq!(names, vec!["foobar.exe", "wechat.exe", "youdaodict.exe"]);
        assert!(normalize_process_names("  , ;\n ").is_empty());
    }

    #[test]
    fn find_running_with_empty_whitelist_never_matches() {
        assert!(find_running(&[]).is_empty());
    }
}
