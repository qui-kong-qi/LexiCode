use crate::term::has_cjk;
use std::io::Write;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// 不创建控制台窗口；GUI 进程（windows_subsystem = "windows"）启动 powershell 时要用它，否则会闪黑框。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Very small Windows TTS wrapper backed by the built-in SAPI speech synthesizer.
///
/// It intentionally avoids a native speech SDK so the first version has no extra runtime
/// dependency. The process is kept so a new pronunciation can interrupt the previous one.
#[derive(Clone)]
pub struct Speaker {
    current: Arc<SpeechHandle>,
}

/// Holds the currently speaking `powershell.exe` child process.
/// Implemented on the shared inner value so that dropping the last `Speaker`
/// (i.e. the app exiting) kills a pronunciation that is still in progress.
struct SpeechHandle {
    current: Mutex<Option<Child>>,
}

impl Drop for SpeechHandle {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.current.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Speaker {
    pub fn new() -> Self {
        Self {
            current: Arc::new(SpeechHandle {
                current: Mutex::new(None),
            }),
        }
    }

    pub fn speak(&self, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }

        let prefer_english = !has_cjk(text);
        let script = if prefer_english {
            r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
try { $synth.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet, [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [System.Globalization.CultureInfo]::GetCultureInfo('en-US')) } catch { }
$text = [Console]::In.ReadToEnd()
$synth.Speak($text)
"#
        } else {
            r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$text = [Console]::In.ReadToEnd()
$synth.Speak($text)
"#
        };

        let exe =
            if std::path::Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
                .exists()
            {
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
            } else {
                "powershell.exe"
            };

        let mut guard = self
            .current
            .current
            .lock()
            .map_err(|_| "朗读进程状态被污染".to_string())?;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        let mut command = Command::new(exe);
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);

        let mut child = command
            .spawn()
            .map_err(|e| format!("无法启动 Windows 朗读引擎：{e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        *guard = Some(child);
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.current.current.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Default for Speaker {
    fn default() -> Self {
        Self::new()
    }
}
