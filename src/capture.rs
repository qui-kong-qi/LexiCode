//! Grab the selected text from the foreground application.
//!
//! The MVP approach is the same trick most quick-lookup tools use: simulate Ctrl+C and read
//! the clipboard. It works in editors, browsers, terminals and Office without asking for
//! accessibility permissions.

use arboard::Clipboard;
use std::thread;
use std::time::{Duration, Instant};

/// 取到的文本是从哪里来的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSource {
    /// 前台应用里有选区，模拟的 Ctrl+C 复制到了新内容。
    Selection,
    /// 前台应用没有可复制的内容（没有选区），沿用了用户原来的剪贴板。
    Clipboard,
}

/// 一次取词的结果：文本 + 来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    pub text: String,
    pub source: CaptureSource,
}

/// Read the current clipboard text (empty string when there is none).
pub fn read_clipboard_text() -> Result<String, String> {
    let mut clipboard = Clipboard::new().map_err(|e| format!("无法访问剪贴板：{e}"))?;
    match clipboard.get_text() {
        Ok(text) => Ok(text),
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        Err(e) => Err(format!("读取剪贴板失败：{e}")),
    }
}

/// 把剪贴板写回取词前的文本，只能还原纯文本（图片 / 富文本还原不了）。
fn restore_clipboard(previous: Option<&str>) {
    let Some(text) = previous else {
        return;
    };
    if text.is_empty() {
        return;
    }
    if let Ok(mut clipboard) = Clipboard::new() {
        let _ = clipboard.set_text(text.to_string());
    }
}

/// 取词之后该怎么处理（纯逻辑，故意和剪贴板 / 键盘 API 解耦，方便单元测试）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CaptureOutcome {
    /// 真的复制到了选区；`restore` 是取词前那份剪贴板文本，取完要写回去。
    Selection {
        text: String,
        restore: Option<String>,
    },
    /// 前台应用没有选区，沿用了用户原来的剪贴板，不需要写回。
    Clipboard { text: String },
    /// 什么都没取到；如果剪贴板被刚才的 Ctrl+C 动过，`restore` 是要写回的原文本。
    Empty { restore: Option<String> },
}

/// 根据「取词前的剪贴板」「剪贴板序号有没有变」「读到的文本」决定这次取词算什么。
///
/// 只有剪贴板真的被改过、并且原先是非空纯文本时才会给出 `restore`。
pub(crate) fn decide(
    previous: Option<&str>,
    changed: bool,
    text: Option<String>,
) -> CaptureOutcome {
    let restore = if changed {
        previous.filter(|item| !item.is_empty()).map(str::to_string)
    } else {
        None
    };

    match text {
        Some(text) if changed => CaptureOutcome::Selection { text, restore },
        Some(text) => CaptureOutcome::Clipboard { text },
        None => CaptureOutcome::Empty { restore },
    }
}

/// Simulate Ctrl+C in the foreground window and wait for the clipboard to update.
///
/// 返回的 `Captured::source` 会告诉调用方：这次是「真的复制到了选区」，还是「没选到东西，
/// 沿用了用户原来的剪贴板」。取到选区后会把用户原来的剪贴板文本写回去（只支持纯文本）。
pub fn copy_selection(timeout: Duration) -> Result<Captured, String> {
    // 全局热键是「按下瞬间」触发的，这时用户的手还按在 Ctrl/Alt 上。
    // 立刻发 Ctrl+C 会被目标程序当成 Ctrl+Alt+C（什么都复制不到），
    // 所以先等修饰键松开，再补一点点时间让目标程序处理完按键抬起。
    wait_modifiers_released(Duration::from_millis(800));
    thread::sleep(Duration::from_millis(30));

    // 先把用户原来的剪贴板存下来：模拟 Ctrl+C 会把它覆盖掉，取完词要还回去。
    let previous = read_clipboard_text().ok();

    let sequence_before = clipboard_sequence();
    send_ctrl_c()?;

    let deadline = Instant::now() + timeout;
    let mut changed = false;
    while Instant::now() < deadline {
        if clipboard_sequence() != sequence_before {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }

    // The clipboard owner may need a moment to actually publish the data.
    let read_deadline = if changed {
        Instant::now() + Duration::from_millis(400)
    } else {
        Instant::now() + Duration::from_millis(120)
    };

    let mut text: Option<String> = None;
    loop {
        match read_clipboard_text() {
            Ok(found) if !found.trim().is_empty() => {
                text = Some(found);
                break;
            }
            _ => {}
        }
        if Instant::now() >= read_deadline {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    match decide(previous.as_deref(), changed, text) {
        CaptureOutcome::Selection { text, restore } => {
            restore_clipboard(restore.as_deref());
            Ok(Captured {
                text,
                source: CaptureSource::Selection,
            })
        }
        // 没复制到新内容：说明前台应用没有选区，沿用了旧剪贴板（「先复制再按热键」）。
        CaptureOutcome::Clipboard { text } => Ok(Captured {
            text,
            source: CaptureSource::Clipboard,
        }),
        CaptureOutcome::Empty { restore } => {
            restore_clipboard(restore.as_deref());
            Err("没有取到文本：请先在任意应用里选中一个词，再按热键".to_string())
        }
    }
}
/// 等用户松开 Ctrl/Alt/Shift/Win（最多等 `timeout`）。
#[cfg(windows)]
fn wait_modifiers_released(timeout: Duration) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };

    let keys = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let held = keys
            .iter()
            .any(|vk| (unsafe { GetAsyncKeyState(i32::from(vk.0)) } as u16 & 0x8000) != 0);
        if !held {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(not(windows))]
fn wait_modifiers_released(_timeout: Duration) {}
#[cfg(windows)]
fn clipboard_sequence() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
fn clipboard_sequence() -> u32 {
    0
}

#[cfg(windows)]
fn send_ctrl_c() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_C, VK_CONTROL,
    };

    const fn key(vk: VIRTUAL_KEY, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: KEYBD_EVENT_FLAGS(flags),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    let events = [
        key(VK_CONTROL, 0),
        key(VK_C, 0),
        key(VK_C, KEYEVENTF_KEYUP.0),
        key(VK_CONTROL, KEYEVENTF_KEYUP.0),
    ];

    let sent = unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err("无法模拟 Ctrl+C（SendInput 被系统拒绝）".to_string());
    }
    Ok(())
}

#[cfg(not(windows))]
fn send_ctrl_c() -> Result<(), String> {
    Err("当前平台不支持模拟按键，请使用「从剪贴板取词」".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(text: &str, restore: Option<&str>) -> CaptureOutcome {
        CaptureOutcome::Selection {
            text: text.to_string(),
            restore: restore.map(str::to_string),
        }
    }

    #[test]
    fn changed_clipboard_with_text_is_a_selection_and_restores_previous() {
        let outcome = decide(Some("SENTINEL-CLIP"), true, Some("getUserById".to_string()));
        assert_eq!(outcome, selection("getUserById", Some("SENTINEL-CLIP")));
    }

    #[test]
    fn selection_without_previous_text_has_nothing_to_restore() {
        assert_eq!(
            decide(None, true, Some("getUserById".to_string())),
            selection("getUserById", None)
        );
        assert_eq!(
            decide(Some(""), true, Some("getUserById".to_string())),
            selection("getUserById", None)
        );
    }

    #[test]
    fn unchanged_clipboard_falls_back_to_old_clipboard_without_restoring() {
        let outcome = decide(
            Some("SENTINEL-CLIP"),
            false,
            Some("SENTINEL-CLIP".to_string()),
        );
        assert_eq!(
            outcome,
            CaptureOutcome::Clipboard {
                text: "SENTINEL-CLIP".to_string()
            }
        );
    }

    #[test]
    fn changed_clipboard_without_text_still_restores_previous() {
        let outcome = decide(Some("SENTINEL-CLIP"), true, None);
        assert_eq!(
            outcome,
            CaptureOutcome::Empty {
                restore: Some("SENTINEL-CLIP".to_string())
            }
        );
    }

    #[test]
    fn untouched_clipboard_without_text_has_nothing_to_restore() {
        assert_eq!(
            decide(Some("SENTINEL-CLIP"), false, None),
            CaptureOutcome::Empty { restore: None }
        );
        assert_eq!(
            decide(None, false, None),
            CaptureOutcome::Empty { restore: None }
        );
    }

    #[test]
    fn captured_keeps_its_text_and_source() {
        let captured = Captured {
            text: "getUserById".to_string(),
            source: CaptureSource::Selection,
        };
        assert_eq!(captured.text, "getUserById");
        assert_eq!(captured.source, CaptureSource::Selection);
        assert_ne!(captured.source, CaptureSource::Clipboard);
    }
}
