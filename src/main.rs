#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! LexiCode: a desktop dictionary and programming-term explainer backed by an
//! OpenAI-compatible LLM.

use lexicode::app;
use lexicode::settings::Settings;

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;

fn main() -> eframe::Result<()> {
    // The hotkey manager must be created on a thread that runs a message loop; the main
    // thread runs the winit event loop, so create it here and keep it alive.
    // 热键初始化失败不再直接退出：release 构建没有控制台，用户双击 exe 后什么也看不到。
    // 这里改成带着提示把窗口正常打开，界面里会显示「热键注册失败」的说明。
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => Some(manager),
        Err(e) => {
            eprintln!("初始化全局热键管理器失败：{e}");
            None
        }
    };

    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD);
    let hotkey_ok = match manager.as_ref().map(|manager| manager.register(hotkey)) {
        Some(Ok(())) => true,
        Some(Err(e)) => {
            eprintln!("注册全局热键 Ctrl+Alt+D 失败（可能被其他程序占用）：{e}");
            false
        }
        None => false,
    };

    // 窗口置顶 / 固定大小由 settings.json 决定（顶栏「置顶」按钮与设置页保存后会热更新）。
    let startup = Settings::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 720.0])
            .with_min_inner_size([460.0, 560.0])
            .with_title("LexiCode")
            .with_resizable(!startup.fixed_size)
            // 固定大小时连最大化按钮一起去掉（运行期切换由 app.rs 的 EnableButtons + sync_window_frame 补）。
            .with_maximize_button(!startup.fixed_size)
            .with_window_level(if startup.pinned {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }),
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "LexiCode",
        options,
        Box::new(move |cc| Ok(Box::new(app::LexiCodeApp::new(cc, hotkey_ok)))),
    );

    // Keep the manager alive for the whole lifetime of the application.
    drop(manager);
    result
}
