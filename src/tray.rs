//! 系统托盘图标（仅 Windows；其它平台是空实现）。
//!
//! 关闭主窗口时程序不退出，而是隐藏到托盘；托盘图标单击 / 双击恢复窗口，
//! 右键菜单提供「打开 LexiCode」与「退出」。隐藏期间 eframe 不跑界面帧，
//! 只在有事件（热键、托盘、后台请求）时跑 `App::logic`，并顺手把工作集换出，
//! 让后台占用尽量小。

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(windows))]
use eframe::egui;

/// 托盘图标被点击 / 菜单选了「打开」：请求恢复并前置主窗口。
static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
/// 托盘菜单选了「退出」：请求真正退出程序。
static QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);

/// 托盘窗口类名（单实例激活已有实例时用它找托盘窗口）。
#[cfg(windows)]
pub const TRAY_WINDOW_CLASS: &str = "LexiCodeTray";
/// 请求已有实例显示主窗口的私有消息（`WM_APP + 2`）。
/// 第二个 LexiCode 实例启动时把它 Post 到第一个实例的托盘窗口，复用托盘的显示流程。
pub const SHOW_REQUEST_MESSAGE: u32 = 0x8000 + 2;

/// 取走「显示窗口」请求（取到后自动清零）。
pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::SeqCst)
}

/// 取走「退出程序」请求（取到后自动清零）。
pub fn take_quit_request() -> bool {
    QUIT_REQUESTED.swap(false, Ordering::SeqCst)
}

/// 把当前进程的工作集尽量换出物理内存（Windows 专用；其它平台空操作）。
pub fn trim_working_set() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
        use windows::Win32::System::Threading::GetCurrentProcess;

        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(windows)]
mod imp {
    use super::{QUIT_REQUESTED, SHOW_REQUESTED};
    use eframe::egui;
    use std::sync::atomic::Ordering;
    use std::sync::OnceLock;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::HBRUSH;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        GetCursorPos, LoadIconW, PostMessageW, RegisterClassExW, SetForegroundWindow,
        TrackPopupMenu, HCURSOR, HICON, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN,
        TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW, WNDCLASS_STYLES, WS_OVERLAPPEDWINDOW,
    };

    /// 托盘回调消息（WM_APP + 1）。
    const WM_TRAY: u32 = WM_APP + 1;
    const MENU_SHOW: usize = 1;
    const MENU_QUIT: usize = 2;
    const TRAY_UID: u32 = 1;

    /// 托盘窗口类名（UTF-16，带结尾 0）。
    const TRAY_CLASS: &[u16] = &[
        b'L' as u16,
        b'e' as u16,
        b'x' as u16,
        b'i' as u16,
        b'C' as u16,
        b'o' as u16,
        b'd' as u16,
        b'e' as u16,
        b'T' as u16,
        b'r' as u16,
        b'a' as u16,
        b'y' as u16,
        0,
    ];

    /// eframe 的 `egui::Context`：托盘回调里用它唤醒事件循环。
    static APP_CTX: OnceLock<egui::Context> = OnceLock::new();

    pub struct Tray {
        hwnd: HWND,
    }

    // HWND 是主线程窗口句柄；Tray 随 LexiCodeApp 留在主线程。
    unsafe impl Send for Tray {}

    impl Tray {
        pub fn new(ctx: &egui::Context) -> Result<Self, String> {
            let _ = APP_CTX.set(ctx.clone());
            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("获取当前模块句柄失败：{e}"))?;
            let hinstance = HINSTANCE(hmodule.0);

            // 资源 ID 1 = 嵌在 exe 里的应用图标（见 build.rs）；用 `without_provenance`
            // 表达「整数 1 当指针用」，`std::ptr::dangling` 给的是对齐值 2，不是 1。
            let icon_id = PCWSTR::from_raw(std::ptr::without_provenance::<u16>(1));
            let hicon = unsafe {
                LoadIconW(Some(hinstance), icon_id).or_else(|_| LoadIconW(None, IDI_APPLICATION))
            }
            .map_err(|e| format!("加载托盘图标失败：{e}"))?;

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: WNDCLASS_STYLES(0),
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: hicon,
                hCursor: HCURSOR::default(),
                hbrBackground: HBRUSH::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR::from_raw(TRAY_CLASS.as_ptr()),
                hIconSm: hicon,
            };
            // 类已注册（同进程重入 / 重载）时 RegisterClassExW 返回 0，可以忽略。
            unsafe {
                RegisterClassExW(&wc);
            }

            let title: Vec<u16> = "LexiCode 托盘\0".encode_utf16().collect();
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    PCWSTR::from_raw(TRAY_CLASS.as_ptr()),
                    PCWSTR::from_raw(title.as_ptr()),
                    WS_OVERLAPPEDWINDOW,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("创建托盘窗口失败：{e}"))?;

            let nid = notify_data(hwnd, hicon);
            if !unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool() {
                let _ = unsafe { DestroyWindow(hwnd) };
                return Err("添加系统托盘图标失败".to_string());
            }

            Ok(Self { hwnd })
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            let nid = notify_data(self.hwnd, HICON::default());
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    fn notify_data(hwnd: HWND, hicon: HICON) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: hicon,
            ..Default::default()
        };
        let tip: Vec<u16> = "LexiCode · AI 编程词典（单击打开，右键退出）"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let n = tip.len().min(nid.szTip.len());
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        nid
    }

    fn request_show() {
        SHOW_REQUESTED.store(true, Ordering::SeqCst);
        if let Some(ctx) = APP_CTX.get() {
            ctx.request_repaint();
        }
    }

    fn request_quit() {
        QUIT_REQUESTED.store(true, Ordering::SeqCst);
        if let Some(ctx) = APP_CTX.get() {
            ctx.request_repaint();
        }
    }

    fn show_menu(hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let open: Vec<u16> = "打开 LexiCode\0".encode_utf16().collect();
            let quit: Vec<u16> = "退出\0".encode_utf16().collect();
            let _ = AppendMenuW(menu, MF_STRING, MENU_SHOW, PCWSTR::from_raw(open.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR::from_raw(quit.as_ptr()));
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut pt);
            // 文档要求：菜单弹出前先 SetForegroundWindow，否则点别处菜单不消失。
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                Some(0),
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            // 第二个实例请求显示主窗口（见 single_instance.rs）。
            msg if msg == super::SHOW_REQUEST_MESSAGE => {
                request_show();
                LRESULT(0)
            }
            WM_TRAY => {
                let event = (lparam.0 as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => request_show(),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                match (wparam.0 as u32) & 0xFFFF {
                    id if id == MENU_SHOW as u32 => request_show(),
                    id if id == MENU_QUIT as u32 => request_quit(),
                    _ => {}
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(windows)]
pub use imp::Tray;

#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub fn new(_ctx: &egui::Context) -> Result<Self, String> {
        Err("系统托盘仅支持 Windows".to_string())
    }
}
