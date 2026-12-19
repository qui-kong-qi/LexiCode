//! 单实例保护（仅 Windows 真正生效；其它平台是空实现）。
//!
//! 用命名互斥量 `Local\LexiCode.SingleInstance` 保证同一登录会话里只跑一个 LexiCode。
//! 第二个实例启动时不创建窗口：它先请已有实例的托盘窗口把主窗口恢复到前台
//! （托盘窗口的私有消息 `WM_APP + 2`，走和托盘单击相同的 `show_window` 流程），
//! 托盘窗口还没建好或托盘不可用时按标题直接恢复主窗口，然后自己退出。

/// 单实例锁。存活期间互斥量保持被占用；`Drop` 时关闭句柄。
pub struct InstanceGuard {
    #[cfg(windows)]
    handle: windows::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for InstanceGuard {}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

/// 当前登录会话内的互斥量名（`Local\` 前缀只在当前会话可见）。
#[cfg(windows)]
const MUTEX_NAME: &str = "Local\\LexiCode.SingleInstance";

/// 主窗口标题（与 `main.rs` 的 `with_title("LexiCode")` 保持一致）。
#[cfg(windows)]
const WINDOW_TITLE: &str = "LexiCode";

/// 尝试取得单实例锁。
///
/// - `Ok(Some(guard))`：本进程是第一个实例，`guard` 存活期间锁不释放；
/// - `Ok(None)`：已有实例在运行，调用方应调用 [`activate_existing`] 后退出；
/// - `Err(msg)`：系统 API 失败（少见；调用方可以按放行处理，避免完全起不来）。
pub fn acquire() -> Result<Option<InstanceGuard>, String> {
    #[cfg(windows)]
    {
        acquire_named(MUTEX_NAME)
    }
    #[cfg(not(windows))]
    {
        Ok(Some(InstanceGuard {}))
    }
}

/// 请已在运行的实例显示主窗口（最多等 5 秒，避免覆盖刚启动、托盘窗口还没建好的竞态）。
///
/// 返回是否成功把请求送到了已有实例；找不到时调用方也应退出，避免出现两个实例。
pub fn activate_existing() -> bool {
    #[cfg(windows)]
    {
        activate_existing_native(50, std::time::Duration::from_millis(100))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn acquire_named(name: &str) -> Result<Option<InstanceGuard>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` 在调用期间存活；不传安全属性，返回的句柄交给 `InstanceGuard` 关闭。
    let handle: HANDLE = unsafe { CreateMutexW(None, false, PCWSTR::from_raw(wide.as_ptr())) }
        .map_err(|e| format!("创建单实例互斥量失败：{e}"))?;
    // CreateMutexW 成功返回也可能表示「已有同名互斥量」，必须紧接着看 GetLastError。
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        unsafe {
            let _ = CloseHandle(handle);
        }
        Ok(None)
    } else {
        Ok(Some(InstanceGuard { handle }))
    }
}

#[cfg(windows)]
fn activate_existing_native(retries: u32, interval: std::time::Duration) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let class: Vec<u16> = crate::tray::TRAY_WINDOW_CLASS
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = WINDOW_TITLE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..retries {
        // 首选：给已有实例的托盘窗口发私有消息，走它自己的「显示窗口」流程
        // （会发 Visible(true) + Focus，并把最小化/隐藏的窗口恢复出来）。
        if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::from_raw(class.as_ptr()), PCWSTR::null()) } {
            let posted = unsafe {
                PostMessageW(
                    Some(hwnd),
                    crate::tray::SHOW_REQUEST_MESSAGE,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
            if posted.is_ok() {
                return true;
            }
        }
        // 兜底：托盘窗口还没建好（或托盘不可用）时，直接按标题找主窗口恢复并置前。
        if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR::from_raw(title.as_ptr())) } {
            unsafe {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
            }
            return true;
        }
        if attempt + 1 < retries {
            std::thread::sleep(interval);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn same_mutex_is_exclusive_until_first_guard_drops() {
        // 用带进程 id 的独立名字，避免和真实运行的 LexiCode 或其它测试撞名。
        let name = format!("Local\\LexiCode.Test.{}", std::process::id());
        let first = acquire_named(&name).expect("first acquire");
        assert!(first.is_some(), "第一个实例应拿到锁");

        let second = acquire_named(&name).expect("second acquire");
        assert!(second.is_none(), "第二个实例应被判定为已运行");

        drop(first);
        let third = acquire_named(&name).expect("third acquire");
        assert!(third.is_some(), "第一个实例退出后锁应可重新获取");
    }
}
