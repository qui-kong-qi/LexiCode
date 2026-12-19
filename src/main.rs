#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! LexiCode: a desktop dictionary and programming-term explainer backed by an
//! OpenAI-compatible LLM.

use lexicode::app::{self, HotkeyStartup};
use lexicode::autostart;
use lexicode::hotkey;
use lexicode::settings::Settings;
use lexicode::single_instance;

use eframe::egui;
use global_hotkey::GlobalHotKeyManager;

fn main() -> eframe::Result<()> {
    // 单实例：已有 LexiCode 在跑时，请它把主窗口恢复到前台，然后自己直接退出。
    // `guard` 必须活到 `main` 结束，否则互斥量会提前释放、允许第二个实例出现。
    let _guard = match single_instance::acquire() {
        Ok(Some(guard)) => Some(guard),
        Ok(None) => {
            let activated = single_instance::activate_existing();
            if !activated {
                eprintln!("LexiCode 已在运行，但没能找到它的主窗口。");
            }
            return Ok(());
        }
        Err(e) => {
            eprintln!("单实例检查失败，继续启动：{e}");
            None
        }
    };

    // 窗口置顶 / 固定大小 / 热键都由 settings.json 决定（顶栏「置顶」按钮与设置页保存后会热更新）。
    let startup = Settings::load();
    // 开机自启动时带 `--minimized`：启动后只驻留托盘，不弹主窗口。
    let start_hidden = std::env::args()
        .skip(1)
        .any(|arg| arg == autostart::MINIMIZED_ARG);

    // 热键：配置里空/非法时 `Settings::load` 已经回退默认值，这里再解析一次拿到 (mods, code)。
    let spec = hotkey::normalize_hotkey(&startup.hotkey).unwrap_or_default();
    let label = spec.display();

    // The hotkey manager must be created on a thread that runs a message loop; the main
    // thread runs the winit event loop, so create it here and keep it alive.
    // 现在 manager 交给界面持有：运行期改键（设置页「应用」）要用同一个 manager 注销 / 重新注册。
    // 初始化失败不再直接退出：release 构建没有控制台，用户双击 exe 后什么也看不到。
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => Some(manager),
        Err(e) => {
            eprintln!("初始化全局热键管理器失败：{e}");
            None
        }
    };

    let (registered, error) = match manager.as_ref() {
        Some(manager) => match manager.register(spec.to_hotkey()) {
            Ok(()) => (Some(spec), None),
            Err(e) => {
                let msg = hotkey::describe_register_error(&e, &label);
                eprintln!("{msg}");
                (None, Some(msg))
            }
        },
        None => (
            None,
            Some(
                "初始化全局热键管理器失败，全局热键不可用；可在设置页换一个组合后重试。"
                    .to_string(),
            ),
        ),
    };

    let hotkey_startup = HotkeyStartup {
        manager,
        registered,
        label,
        error,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 720.0])
            .with_min_inner_size([460.0, 560.0])
            .with_title("LexiCode")
            // 窗口 / 任务栏图标；由 `assets/make_icon.py` 生成（64×64 RGBA）。
            .with_icon(egui::IconData {
                rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
                width: 64,
                height: 64,
            })
            .with_resizable(!startup.fixed_size)
            // 固定大小时连最大化按钮一起去掉（运行期切换由 app.rs 的 EnableButtons + sync_window_frame 补）。
            .with_maximize_button(!startup.fixed_size)
            .with_window_level(if startup.pinned {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            })
            .with_visible(!start_hidden),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "LexiCode",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::LexiCodeApp::new(
                cc,
                hotkey_startup,
                start_hidden,
            )))
        }),
    )
}
