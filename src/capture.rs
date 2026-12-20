//! Grab the selected text from the foreground application.
//!
//! UI Automation (`uia::selection_text`, TextPattern) is tried first: on supported controls it
//! returns the selection without touching the clipboard or injecting keys. When UIA has no usable
//! selection, capture falls back to the MVP approach most quick-lookup tools use: simulate Ctrl+C
//! and read the clipboard. The fallback works in editors, browsers, terminals and Office without
//! asking for accessibility permissions.

use arboard::Clipboard;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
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

/// Upper bound for the UI Automation probe (also capped by the caller's `timeout`). `uia` does not
/// configure `IUIAutomation2` provider timeouts, so a stuck provider could otherwise block the
/// hotkey thread for seconds before Ctrl+C gets its turn.
const UIA_PROBE_TIMEOUT: Duration = Duration::from_millis(500);

/// Set while a UIA probe worker is still running. If a provider outlives the budget, later hotkey
/// presses skip UIA and go straight to Ctrl+C instead of stacking blocked threads; the worker
/// clears it when it eventually returns, so one slow call only disables UIA until it finishes.
static UIA_PROBE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

/// Clears [`UIA_PROBE_IN_FLIGHT`] when the probe worker exits, including on panic.
struct ProbeSlot;

impl Drop for ProbeSlot {
    fn drop(&mut self) {
        UIA_PROBE_IN_FLIGHT.store(false, Ordering::Release);
    }
}

/// Run `probe` on a dedicated worker thread and give up after `budget`.
///
/// UI Automation runs on a worker thread that owns no windows (the MTA model recommended by
/// Microsoft), and the budget keeps a hung provider from blocking the hotkey path. Returns `None`
/// when the probe finds nothing, panics, cannot be spawned, times out, or a previous probe is
/// still stuck; the caller then falls back to Ctrl+C.
fn probe_with_budget<P>(budget: Duration, probe: P) -> Option<String>
where
    P: FnOnce() -> Option<String> + Send + 'static,
{
    if budget.is_zero() {
        return None;
    }
    if UIA_PROBE_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        // A previous provider is still blocking its worker: skip UIA and fall back to Ctrl+C.
        return None;
    }
    let (tx, rx) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("lexicode-uia-probe".to_string())
        .spawn(move || {
            let _slot = ProbeSlot;
            let result = catch_unwind(AssertUnwindSafe(probe)).unwrap_or(None);
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        // No worker owns the slot in this case, so release it here.
        UIA_PROBE_IN_FLIGHT.store(false, Ordering::Release);
        return None;
    }
    // On timeout the worker keeps the slot until it returns and `ProbeSlot::drop` clears it. A
    // panic in the worker drops the sender, waking `recv_timeout` with `Disconnected` at once.
    rx.recv_timeout(budget).ok().flatten()
}

/// UIA-first capture policy with injectable back ends, so the fallback rules are unit-testable
/// without a desktop.
///
/// `probe_uia` returns the raw text reported by UI Automation and `copy_ctrl_c` performs the
/// existing modifier-wait + Ctrl+C + clipboard path. A UIA hit (after sanitizing) wins and
/// `copy_ctrl_c` is never called; otherwise the fallback result is returned unchanged.
fn copy_selection_with<U, C>(
    timeout: Duration,
    probe_uia: U,
    copy_ctrl_c: C,
) -> Result<Captured, String>
where
    U: FnOnce() -> Option<String>,
    C: FnOnce(Duration) -> Result<Captured, String>,
{
    let uia_text = catch_unwind(AssertUnwindSafe(probe_uia))
        .ok()
        .flatten()
        .and_then(|raw| crate::uia::sanitize_selection(&raw))
        .filter(|text| !text.is_empty());
    if let Some(text) = uia_text {
        return Ok(Captured {
            text,
            source: CaptureSource::Selection,
        });
    }
    copy_ctrl_c(timeout)
}

/// Read the selected text from the foreground window, preferring UI Automation.
///
/// Tries `uia::selection_text` first: a usable selection is returned as
/// [`CaptureSource::Selection`] without waiting for the hotkey modifiers, touching the clipboard or
/// sending Ctrl+C. When UIA finds nothing usable (no TextPattern, empty selection, unsupported
/// app, probe error or timeout), falls back to the existing Ctrl+C + clipboard path, whose
/// `Captured::source` still distinguishes a real selection from the old clipboard and which
/// restores the user's previous clipboard text (plain text only).
pub fn copy_selection(timeout: Duration) -> Result<Captured, String> {
    // Give UIA at most the caller's wait budget (500 ms in the app), capped so a slow provider
    // cannot stall the hotkey path for too long before the Ctrl+C fallback starts.
    let uia_budget = timeout.min(UIA_PROBE_TIMEOUT);
    copy_selection_with(
        timeout,
        move || probe_with_budget(uia_budget, crate::uia::selection_text),
        copy_selection_via_ctrl_c,
    )
}

/// Simulate Ctrl+C in the foreground window and wait for the clipboard to update.
///
/// 返回的 `Captured::source` 会告诉调用方：这次是「真的复制到了选区」，还是「没选到东西，
/// 沿用了用户原来的剪贴板」。取到选区后会把用户原来的剪贴板文本写回去（只支持纯文本）。
fn copy_selection_via_ctrl_c(timeout: Duration) -> Result<Captured, String> {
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
    use std::sync::Mutex;

    /// `UIA_PROBE_IN_FLIGHT` is process-wide, so the tests that hold the probe slot must not run
    /// at the same time.
    static PROBE_SLOT_TEST_LOCK: Mutex<()> = Mutex::new(());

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

    fn fallback(text: &str, source: CaptureSource) -> Captured {
        Captured {
            text: text.to_string(),
            source,
        }
    }

    #[test]
    fn uia_hit_returns_selection_without_calling_ctrl_c() {
        let fallback_called = std::cell::Cell::new(false);
        let captured = copy_selection_with(
            Duration::from_millis(500),
            || Some("  getUserById \r\n".to_string()),
            |_| {
                fallback_called.set(true);
                Ok(fallback("from ctrl+c", CaptureSource::Clipboard))
            },
        )
        .expect("a UIA hit should succeed");

        assert!(
            !fallback_called.get(),
            "Ctrl+C fallback must not run when UIA returns a selection"
        );
        assert_eq!(captured.text, "getUserById");
        assert_eq!(captured.source, CaptureSource::Selection);
    }

    #[test]
    fn uia_miss_falls_back_to_ctrl_c() {
        let captured = copy_selection_with(
            Duration::from_millis(500),
            || None,
            |timeout| {
                assert_eq!(timeout, Duration::from_millis(500));
                Ok(fallback("from clipboard", CaptureSource::Clipboard))
            },
        )
        .expect("the fallback result should be returned");

        assert_eq!(captured.text, "from clipboard");
        assert_eq!(captured.source, CaptureSource::Clipboard);
    }

    #[test]
    fn whitespace_only_or_rejected_uia_text_falls_back_to_ctrl_c() {
        let unusable = [
            " \t\r\n\u{3000} ".to_string(),
            "alpha\nbeta\ngamma".to_string(),
        ];
        for raw in unusable {
            let fallback_called = std::cell::Cell::new(false);
            let captured = copy_selection_with(
                Duration::from_millis(500),
                move || Some(raw),
                |_| {
                    fallback_called.set(true);
                    Ok(fallback("old clipboard", CaptureSource::Clipboard))
                },
            )
            .expect("the fallback result should be returned");

            assert!(
                fallback_called.get(),
                "unusable UIA text must fall back to Ctrl+C"
            );
            assert_eq!(captured.text, "old clipboard");
            assert_eq!(captured.source, CaptureSource::Clipboard);
        }
    }

    #[test]
    fn panicking_uia_probe_falls_back_to_ctrl_c() {
        let fallback_called = std::cell::Cell::new(false);
        let captured = copy_selection_with(
            Duration::from_millis(500),
            || -> Option<String> { panic!("simulated UIA failure") },
            |_| {
                fallback_called.set(true);
                Ok(fallback("from clipboard", CaptureSource::Selection))
            },
        )
        .expect("the fallback result should be returned");

        assert!(fallback_called.get());
        assert_eq!(captured.text, "from clipboard");
        assert_eq!(captured.source, CaptureSource::Selection);
    }

    #[test]
    fn fallback_error_is_propagated_when_uia_finds_nothing() {
        let result = copy_selection_with(
            Duration::from_millis(500),
            || None,
            |_| Err("没有取到文本：请先在任意应用里选中一个词，再按热键".to_string()),
        );
        assert_eq!(
            result,
            Err("没有取到文本：请先在任意应用里选中一个词，再按热键".to_string())
        );
    }

    #[test]
    fn uia_probe_over_budget_returns_none_and_skips_while_stuck() {
        let _guard = PROBE_SLOT_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let probe = move || {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
            Some("late selection".to_string())
        };

        let begin = Instant::now();
        assert_eq!(probe_with_budget(Duration::from_millis(80), probe), None);
        assert!(
            begin.elapsed() < Duration::from_millis(600),
            "a stuck UIA probe must not block past its budget"
        );

        // Wait until the first worker is actually blocked inside the probe: a second probe must
        // then be skipped instead of stacking another blocked worker.
        started_rx
            .recv_timeout(Duration::from_millis(500))
            .expect("the first probe should have started");
        let second = Instant::now();
        assert_eq!(
            probe_with_budget(Duration::from_secs(2), || Some("unreachable".to_string())),
            None
        );
        assert!(second.elapsed() < Duration::from_millis(200));

        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_millis(500);
        while UIA_PROBE_IN_FLIGHT.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(
            !UIA_PROBE_IN_FLIGHT.load(Ordering::Acquire),
            "the slot must be released once the stuck worker finishes"
        );
    }

    #[test]
    fn panicking_uia_worker_releases_the_probe_slot() {
        let _guard = PROBE_SLOT_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(
            probe_with_budget(Duration::from_millis(500), || -> Option<String> {
                panic!("simulated UIA worker panic")
            }),
            None
        );
        let deadline = Instant::now() + Duration::from_millis(500);
        while UIA_PROBE_IN_FLIGHT.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!UIA_PROBE_IN_FLIGHT.load(Ordering::Acquire));
    }
}
