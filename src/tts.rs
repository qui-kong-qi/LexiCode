//! Windows TTS 朗读：首次朗读把文本用 SAPI 合成为 WAV 缓存，之后直接播放缓存。
//!
//! 首次朗读某段文本时用 PowerShell + System.Speech 的 `SetOutputToWaveFile`
//! 生成 WAV 缓存到数据目录下的 `audio\<16 位十六进制 hash>.wav`（默认
//! `%APPDATA%\LexiCode\audio`，跟随 D-续1 的数据目录设置），随后用 Win32
//! `PlaySoundW` 异步播放；再次朗读同一文本时直接播放 WAV，不再启动 PowerShell。
//! 设置 `tts_cache = false`（`Speaker::speak_with_cache(text, false)`）时跳过 WAV
//! 缓存的读取与生成，直接用 PowerShell 即时朗读。生成失败（权限、脚本错误、超时等）
//! 时回退到旧的「PowerShell + System.Speech 直接朗读」路径（不缓存），保证仍能发声。
//! 非 Windows 平台 `speak` / `speak_with_cache` 返回 `Err`。

use crate::term::has_cjk;
use std::fs;
#[cfg(windows)]
use std::io::Write;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::{Child, Command, Stdio};
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(windows)]
use std::sync::Mutex;
#[cfg(windows)]
use std::time::{Duration, Instant};

/// 不创建控制台窗口；GUI 进程（windows_subsystem = "windows"）启动 powershell 时要用它，否则会闪黑框。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 缓存键的域分隔前缀：以后增加语音/语速/引擎设置时换掉版本号或追加标记，即可让旧缓存自然失效。
const CACHE_KEY_DOMAIN: &str = "sapi-wav-v1";

/// RIFF/WAVE 头固定 44 字节；缓存文件必须比头长才算有效（生成失败时可能留下 0 字节或空 WAV）。
const WAV_HEADER_BYTES: u64 = 44;

/// 等待 PowerShell 生成 WAV 的最长时间；超时按生成失败处理（杀掉子进程并回退直接朗读）。
#[cfg(windows)]
const WAV_GENERATION_TIMEOUT: Duration = Duration::from_secs(10);

/// 生成 WAV 时的子进程轮询间隔（用于及时响应 `stop()`/`Drop` 的取消）。
#[cfg(windows)]
const GENERATION_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// 非 CJK 文本：优先选 en-US 语音（与旧版直接朗读行为一致）。
///
/// 输入是 UTF-8 文本、输出是 WAV 文件；文本放在 stdin，路径放在 `LEXICODE_TTS_WAV` 环境变量里。
/// 直接用 `[Console]::In.ReadToEnd()` 会按控制台代码页（中文系统上是 GBK）解码被重定向的 stdin，
/// UTF-8 中文会变成乱码；这里读取原始字节后显式按 UTF-8 解码，中英文都稳定。
#[cfg(windows)]
const WAV_SCRIPT_EN: &str = r#"
$ErrorActionPreference = 'Stop'
$synth = $null
try {
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    try { $synth.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet, [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [System.Globalization.CultureInfo]::GetCultureInfo('en-US')) } catch { }
    $stdin = [Console]::OpenStandardInput()
    $buffer = New-Object System.IO.MemoryStream
    $stdin.CopyTo($buffer)
    $text = [System.Text.Encoding]::UTF8.GetString($buffer.ToArray())
    $synth.SetOutputToWaveFile($env:LEXICODE_TTS_WAV)
    $synth.Speak($text)
    $synth.SetOutputToNull()
    $synth.Dispose()
    exit 0
} catch {
    if ($null -ne $synth) { try { $synth.Dispose() } catch { } }
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
"#;

/// CJK 文本：使用系统默认语音（中文系统上即 zh-CN 语音）。
#[cfg(windows)]
const WAV_SCRIPT_DEFAULT: &str = r#"
$ErrorActionPreference = 'Stop'
$synth = $null
try {
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $stdin = [Console]::OpenStandardInput()
    $buffer = New-Object System.IO.MemoryStream
    $stdin.CopyTo($buffer)
    $text = [System.Text.Encoding]::UTF8.GetString($buffer.ToArray())
    $synth.SetOutputToWaveFile($env:LEXICODE_TTS_WAV)
    $synth.Speak($text)
    $synth.SetOutputToNull()
    $synth.Dispose()
    exit 0
} catch {
    if ($null -ne $synth) { try { $synth.Dispose() } catch { } }
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
"#;

/// 兜底路径（不缓存）：非 CJK 文本优先选 en-US 语音，直接 `$synth.Speak($text)`。
#[cfg(windows)]
const DIRECT_SCRIPT_EN: &str = r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
try { $synth.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet, [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [System.Globalization.CultureInfo]::GetCultureInfo('en-US')) } catch { }
$stdin = [Console]::OpenStandardInput()
$buffer = New-Object System.IO.MemoryStream
$stdin.CopyTo($buffer)
$text = [System.Text.Encoding]::UTF8.GetString($buffer.ToArray())
$synth.Speak($text)
"#;

/// 兜底路径（不缓存）：CJK 文本使用系统默认语音直接朗读。
#[cfg(windows)]
const DIRECT_SCRIPT_DEFAULT: &str = r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$stdin = [Console]::OpenStandardInput()
$buffer = New-Object System.IO.MemoryStream
$stdin.CopyTo($buffer)
$text = [System.Text.Encoding]::UTF8.GetString($buffer.ToArray())
$synth.Speak($text)
"#;

/// Very small Windows TTS wrapper backed by the built-in SAPI speech synthesizer.
///
/// 音频会缓存为 WAV：首次生成用 PowerShell，之后直接用 Win32 `PlaySoundW` 异步播放。
/// `Speaker` 可以 clone，所有 clone 共享同一份播放/子进程状态。
/// `Drop` 时会停止播放，并杀掉仍在运行的 PowerShell 子进程。
#[derive(Clone)]
pub struct Speaker {
    inner: Arc<SpeechHandle>,
}

impl Speaker {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(SpeechHandle::new()),
        }
    }

    /// 朗读一段文本；空白文本直接返回 `Ok(())`。
    ///
    /// 等价于 `speak_with_cache(text, true)`：缓存命中时立即异步播放；首次朗读会同步等待
    /// WAV 生成（通常不到 1 秒），生成失败则回退到 PowerShell 直接朗读（不缓存）。
    pub fn speak(&self, text: &str) -> Result<(), String> {
        self.speak_with_cache(text, true)
    }

    /// 按 `tts_cache` 开关朗读一段文本；空白文本直接返回 `Ok(())`。
    ///
    /// - `use_cache == true`（设置 `tts_cache` 的默认值）：先查本机 WAV 缓存，命中就只播放、
    ///   不再启动 PowerShell；未命中先合成 WAV 再播放，生成失败回退直接朗读。
    /// - `use_cache == false`：跳过 WAV 缓存的读取与生成，直接用 PowerShell 即时朗读
    ///   （行为等价旧版直读路径，不写缓存文件）。
    pub fn speak_with_cache(&self, text: &str, use_cache: bool) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        self.inner.speak_with_cache(text, use_cache)
    }

    /// 立即停止当前朗读（异步 WAV 播放与兜底朗读子进程都会被停掉）。
    pub fn stop(&self) {
        self.inner.stop();
    }
}

impl Default for Speaker {
    fn default() -> Self {
        Self::new()
    }
}

/// 当前朗读的共享状态。放在 `Arc` 里，使最后一个 `Speaker` 释放时
/// `Drop` 能停掉播放并清理仍在运行的 PowerShell 子进程。
struct SpeechHandle {
    /// 串行化 `speak`：避免多个线程同时生成/播放导致缓存文件或子进程互相覆盖。
    #[cfg(windows)]
    speak_lock: Mutex<()>,
    #[cfg(windows)]
    state: Mutex<SpeechState>,
    /// 当前是否有 `PlaySoundW` 的异步 WAV 在播放；`stop()`/`Drop` 据此决定是否停播。
    #[cfg(windows)]
    playing_wav: AtomicBool,
}

#[cfg(windows)]
struct SpeechState {
    /// 正在生成 WAV 的 PowerShell 子进程（首次朗读时短暂存在）。
    generating: Option<Child>,
    /// 兜底直接朗读的 PowerShell 子进程。
    speaking: Option<Child>,
    /// 本次朗读是否已被 `stop()` 取消；生成循环看到后不再开始播放。
    cancelled: bool,
}

impl Drop for SpeechHandle {
    fn drop(&mut self) {
        #[cfg(windows)]
        self.stop();
    }
}

#[cfg(windows)]
impl SpeechHandle {
    fn new() -> Self {
        Self {
            speak_lock: Mutex::new(()),
            state: Mutex::new(SpeechState {
                generating: None,
                speaking: None,
                cancelled: false,
            }),
            playing_wav: AtomicBool::new(false),
        }
    }

    /// 锁被子线程 panic 污染时也继续使用：朗读状态只是缓存/子进程句柄，没有需要回滚的不变量。
    fn lock_state(&self) -> std::sync::MutexGuard<'_, SpeechState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn stop(&self) {
        let mut state = self.lock_state();
        state.cancelled = true;
        if let Some(mut child) = state.generating.take() {
            kill_child(&mut child);
        }
        if let Some(mut child) = state.speaking.take() {
            kill_child(&mut child);
        }
        if self.playing_wav.swap(false, Ordering::SeqCst) {
            stop_wav_playback();
        }
    }

    fn speak_with_cache(&self, text: &str, use_cache: bool) -> Result<(), String> {
        // 一次只允许一个 speak：避免并发 spawn PowerShell、同时写同一个缓存文件或互相打断。
        let _speak_guard = self
            .speak_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // 先停掉上一次的播放/子进程，并清掉取消标记。
        {
            let mut state = self.lock_state();
            state.cancelled = false;
            if let Some(mut child) = state.speaking.take() {
                kill_child(&mut child);
            }
            if let Some(mut child) = state.generating.take() {
                kill_child(&mut child);
            }
            if self.playing_wav.swap(false, Ordering::SeqCst) {
                stop_wav_playback();
            }
        }

        let path = audio_cache_path(text);

        // 1) 决定本次朗读的缓存策略：关闭 tts_cache 时不读也不写 WAV，直接走 PowerShell 即时朗读；
        //    开启且缓存命中（文件存在且大于 44 字节头）时直接 PlaySoundW，不再启动 PowerShell。
        let cached_valid = use_cache && is_valid_cached_wav(&path);
        match cache_plan(use_cache, cached_valid) {
            CachePlan::DirectOnly => return self.speak_direct(text),
            CachePlan::PlayCached => match self.play_wav(&path) {
                PlayOutcome::Started | PlayOutcome::Cancelled => return Ok(()),
                PlayOutcome::Failed => {
                    // 文件存在但播不出来（可能损坏）：删掉缓存，走重新生成或兜底。
                    let _ = fs::remove_file(&path);
                }
            },
            CachePlan::Generate => {}
        }

        // 2) 缓存未命中（或缓存损坏被删）：用 PowerShell 生成 WAV；成功则播放，失败则回退直接朗读。
        match self.generate_wav(text, &path) {
            GenerateOutcome::Ready => match self.play_wav(&path) {
                PlayOutcome::Started | PlayOutcome::Cancelled => return Ok(()),
                PlayOutcome::Failed => {
                    let _ = fs::remove_file(&path);
                }
            },
            GenerateOutcome::Cancelled => return Ok(()),
            GenerateOutcome::Failed => {
                let _ = fs::remove_file(&path);
            }
        }

        // 3) 兜底：PowerShell + System.Speech 直接朗读（不缓存），行为与旧版一致。
        self.speak_direct(text)
    }

    /// 播放缓存 WAV。整个「检查取消 → 启动播放 → 记录状态」都在 state 锁内完成，
    /// 避免 `stop()` 在两者之间插入后又被新的播放覆盖。
    fn play_wav(&self, path: &Path) -> PlayOutcome {
        let state = self.lock_state();
        if state.cancelled {
            // 生成/等待期间用户点了「停止朗读」：不要开始播放。
            return PlayOutcome::Cancelled;
        }
        if play_wav_file(path) {
            self.playing_wav.store(true, Ordering::SeqCst);
            PlayOutcome::Started
        } else {
            PlayOutcome::Failed
        }
    }

    /// 用 PowerShell 把 `text` 合成为 WAV 写入 `path`。
    ///
    /// 成功条件是：子进程正常退出（退出码 0）且 WAV 文件存在、大小超过 44 字节头。
    /// `stop()` 可以从其它线程取消：这里轮询等待子进程，发现取消就杀掉子进程并清理半截文件。
    fn generate_wav(&self, text: &str, path: &Path) -> GenerateOutcome {
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return GenerateOutcome::Failed;
            }
        }
        // 清掉可能残留的 0 字节/损坏文件，避免生成失败后又被当成缓存命中。
        let _ = fs::remove_file(path);

        let script = if has_cjk(text) {
            WAV_SCRIPT_DEFAULT
        } else {
            WAV_SCRIPT_EN
        };
        let mut command = powershell_command(script);
        command.env("LEXICODE_TTS_WAV", path);

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(_) => return GenerateOutcome::Failed,
        };
        let mut stdin = child.stdin.take();

        // 把子进程挂到共享状态里，`stop()`/`Drop` 才能在生成过程中把它杀掉。
        {
            let mut state = self.lock_state();
            if state.cancelled {
                drop(state);
                kill_child(&mut child);
                let _ = fs::remove_file(path);
                return GenerateOutcome::Cancelled;
            }
            state.generating = Some(child);
        }

        // 写入文本后关闭 stdin（drop），PowerShell 的 stdin 拷贝才会结束并开始合成。
        if let Some(mut stdin) = stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }

        let started = Instant::now();
        loop {
            let mut state = self.lock_state();
            if state.cancelled {
                if let Some(mut child) = state.generating.take() {
                    kill_child(&mut child);
                }
                drop(state);
                let _ = fs::remove_file(path);
                return GenerateOutcome::Cancelled;
            }

            let wait_result = state.generating.as_mut().map(Child::try_wait);
            match wait_result {
                Some(Ok(Some(status))) => {
                    state.generating = None;
                    drop(state);
                    if status.success() && is_valid_cached_wav(path) {
                        return GenerateOutcome::Ready;
                    }
                    let _ = fs::remove_file(path);
                    return GenerateOutcome::Failed;
                }
                Some(Ok(None)) => {
                    // 仍在生成，稍后再查。
                }
                Some(Err(_)) | None => {
                    if let Some(mut child) = state.generating.take() {
                        kill_child(&mut child);
                    }
                    drop(state);
                    let _ = fs::remove_file(path);
                    return GenerateOutcome::Failed;
                }
            }

            let timed_out = started.elapsed() >= WAV_GENERATION_TIMEOUT;
            if timed_out {
                if let Some(mut child) = state.generating.take() {
                    kill_child(&mut child);
                }
                drop(state);
                let _ = fs::remove_file(path);
                return GenerateOutcome::Failed;
            }
            drop(state);
            std::thread::sleep(GENERATION_POLL_INTERVAL);
        }
    }

    /// 兜底的直接朗读：spawn 一个 `powershell.exe` 子进程，由它 `$synth.Speak($text)`。
    /// 子进程句柄存进共享状态，`stop()`/`Drop` 时杀掉；不等待它结束（与旧实现一致）。
    fn speak_direct(&self, text: &str) -> Result<(), String> {
        let script = if has_cjk(text) {
            DIRECT_SCRIPT_DEFAULT
        } else {
            DIRECT_SCRIPT_EN
        };
        let mut command = powershell_command(script);

        let mut child = command
            .spawn()
            .map_err(|e| format!("无法启动 Windows 朗读引擎：{e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }

        let mut state = self.lock_state();
        if state.cancelled {
            // 启动子进程期间被 stop()/Drop 取消：别留下没人管的 powershell。
            drop(state);
            kill_child(&mut child);
            return Ok(());
        }
        if let Some(mut old) = state.speaking.replace(child) {
            kill_child(&mut old);
        }
        Ok(())
    }
}

#[cfg(not(windows))]
impl SpeechHandle {
    fn new() -> Self {
        Self {}
    }

    fn stop(&self) {}

    fn speak_with_cache(&self, _text: &str, _use_cache: bool) -> Result<(), String> {
        Err("当前平台不支持 Windows 语音朗读".to_string())
    }
}

/// 一次 `play_wav` 尝试的结果。
#[cfg(windows)]
enum PlayOutcome {
    /// 已开始异步播放。
    Started,
    /// 期间被 `stop()` 取消，没有播放。
    Cancelled,
    /// `PlaySoundW` 返回失败（文件损坏或音频设备不可用等）。
    Failed,
}

/// 一次 WAV 生成尝试的结果。
#[cfg(windows)]
enum GenerateOutcome {
    /// WAV 已生成且通过校验。
    Ready,
    /// 期间被 `stop()` 取消。
    Cancelled,
    /// 目录创建、启动进程、脚本执行、超时或文件校验失败。
    Failed,
}

/// 一次朗读采用的缓存策略，由 `tts_cache` 开关与缓存是否有效共同决定。
///
/// 抽成纯函数 `cache_plan` 便于单元测试覆盖四种组合，不触碰文件系统或音频设备。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum CachePlan {
    /// 缓存有效：直接用 `PlaySoundW` 播放，不启动 PowerShell。
    PlayCached,
    /// 缓存未命中：先用 PowerShell 生成 WAV，再播放。
    Generate,
    /// 关闭缓存：跳过 WAV 读写，直接用 PowerShell 即时朗读。
    DirectOnly,
}

/// 根据 `tts_cache` 开关与缓存是否有效选择朗读路径。
#[cfg_attr(not(windows), allow(dead_code))]
fn cache_plan(use_cache: bool, cached_valid: bool) -> CachePlan {
    if !use_cache {
        CachePlan::DirectOnly
    } else if cached_valid {
        CachePlan::PlayCached
    } else {
        CachePlan::Generate
    }
}

/// 音频缓存目录：数据目录下的 `audio`，默认 `%APPDATA%\LexiCode\audio`。
///
/// 跟随 D-续1 的数据目录设置（`Settings.data_dir` 与 `LEXICODE_DATA_DIR`）；
/// `settings::audio_dir_for` 已处理非法配置的回退，本函数不会失败。
pub fn audio_cache_dir() -> PathBuf {
    crate::settings::audio_dir_for(&crate::settings::Settings::load())
}

/// 某段文本对应的缓存 WAV 路径（只计算路径，不创建目录也不检查文件是否存在）。
///
/// 文本会先 trim（与 `Speaker::speak` 一致）；文件名是 16 位小写十六进制 hash 加 `.wav`。
pub fn audio_cache_path(text: &str) -> PathBuf {
    cache_file_path(&audio_cache_dir(), text)
}

/// 清除当前数据目录下音频缓存目录里的 WAV/MP3 缓存文件，返回实际删除的文件数。
///
/// 目录不存在时返回 `Ok(0)`；只清理缓存目录顶层的音频文件，不递归、不动其它文件。
pub fn clear_audio_cache() -> Result<usize, String> {
    clear_audio_cache_in(&audio_cache_dir())
}

/// `clear_audio_cache` 的实现（目录可注入，便于测试时不碰真实的 `%APPDATA%\LexiCode`）。
fn clear_audio_cache_in(dir: &Path) -> Result<usize, String> {
    if !dir.exists() {
        return Ok(0);
    }
    // 正在播放的 WAV 可能被占用：先让本进程的异步播放停下来再删。
    #[cfg(windows)]
    stop_wav_playback();

    let mut removed = 0usize;
    let entries = fs::read_dir(dir).map_err(|e| format!("读取音频缓存目录失败：{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取音频缓存目录失败：{e}"))?;
        let path = entry.path();
        if !path.is_file() || !has_audio_cache_extension(&path) {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => removed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("删除音频缓存文件失败：{e}")),
        }
    }
    Ok(removed)
}

/// 只把 `.wav` / `.mp3` 视为音频缓存文件（为后续 Edge TTS 的 MP3 缓存留出空间）。
fn has_audio_cache_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("wav") || ext.eq_ignore_ascii_case("mp3"))
        .unwrap_or(false)
}

/// 计算（trim 后的）文本对应的缓存键。
fn cache_key(text: &str) -> u64 {
    let text = text.trim();
    // 语音选择由 `has_cjk` 决定（非 CJK 选 en-US，CJK 用默认语音），把它写进键里；
    // 以后增加语音/语速设置时改 `CACHE_KEY_DOMAIN` 或在这里追加标记即可让旧缓存自然失效。
    let voice = if has_cjk(text) { "zh-default" } else { "en-US" };
    let mut payload = Vec::with_capacity(CACHE_KEY_DOMAIN.len() + voice.len() + text.len() + 2);
    payload.extend_from_slice(CACHE_KEY_DOMAIN.as_bytes());
    payload.push(0);
    payload.extend_from_slice(voice.as_bytes());
    payload.push(0);
    payload.extend_from_slice(text.as_bytes());
    fnv1a64(&payload)
}

/// 文本在指定缓存目录下的 WAV 路径。
fn cache_file_path(dir: &Path, text: &str) -> PathBuf {
    dir.join(format!("{:016x}.wav", cache_key(text)))
}

/// FNV-1a 64 位哈希：算法固定、不依赖 Rust 版本，保证跨版本/跨运行缓存键稳定。
fn fnv1a64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// 缓存文件是否存在且大小超过 44 字节的 WAV 头。
#[cfg_attr(not(windows), allow(dead_code))]
fn is_valid_cached_wav(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > WAV_HEADER_BYTES)
        .unwrap_or(false)
}

/// 构造启动 PowerShell 的命令（隐藏窗口、stdin 管道、stdout/stderr 丢弃）。
#[cfg(windows)]
fn powershell_command(script: &str) -> Command {
    let mut command = Command::new(powershell_exe());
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
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

/// 优先用系统自带的 Windows PowerShell 5.1（System.Speech 就绪），找不到再退回 PATH。
#[cfg(windows)]
fn powershell_exe() -> &'static str {
    const SYSTEM_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    if Path::new(SYSTEM_POWERSHELL).exists() {
        SYSTEM_POWERSHELL
    } else {
        "powershell.exe"
    }
}

/// 杀掉并回收子进程（进程可能已自行退出，失败忽略）。
#[cfg(windows)]
fn kill_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// 用 Win32 `PlaySoundW` 异步播放 WAV 文件；返回是否成功开始播放。
#[cfg(windows)]
fn play_wav_file(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};

    // 路径按宽字符编码并以 NUL 结尾；`wide` 在调用返回前一直存活。
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` 是有效的以 NUL 结尾的 UTF-16 字符串，`PlaySoundW` 只读取它；
    // `SND_ASYNC | SND_FILENAME | SND_NODEFAULT` 让播放异步进行、按文件名打开，
    // 且播放失败时不响系统默认提示音。
    let ok = unsafe {
        PlaySoundW(
            PCWSTR::from_raw(wide.as_ptr()),
            None,
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
        )
    };
    ok.as_bool()
}

/// 立即停止本进程当前的 `PlaySoundW` 异步播放（`pszSound` 为 NULL、标志为 0）。
#[cfg(windows)]
fn stop_wav_playback() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_FLAGS};

    // SAFETY: `pszSound` 为 NULL 时 `PlaySoundW` 只停止本进程正在播放的 WAV，不读取任何指针参数。
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// 测试专用临时目录：带进程 id 与纳秒时间戳，避免并行测试互相撞名。
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("lexicode-tts-{tag}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn fnv1a64_matches_known_vectors() {
        // 标准 FNV-1a 64 测试向量，保证缓存键算法不随 Rust 版本变化。
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn cache_key_is_stable_and_matches_pinned_vectors() {
        // 固定值对应 FNV-1a 64("sapi-wav-v1\0<voice>\0<text>")：
        // 若这些值变了，说明缓存键算法或域前缀被改动，旧缓存会全部失效。
        assert_eq!(cache_key("hello"), 0x955a_e9e1_2c7e_d707);
        assert_eq!(cache_key("Vec<T>"), 0xc979_a7d2_6e78_bf15);
        assert_eq!(cache_key("你好"), 0x6b62_afde_c437_7169);
        assert_eq!(
            cache_key("hello"),
            cache_key("hello"),
            "同一文本缓存键应稳定"
        );
    }

    #[test]
    fn different_texts_get_different_cache_keys() {
        let samples = [
            "hello",
            "HELLO",
            "hello world",
            "Vec<T>",
            "HashMap<T>",
            "你好",
            "你好，世界",
            "变量",
            "vari",
        ];
        for (i, a) in samples.iter().enumerate() {
            for b in &samples[i + 1..] {
                assert_ne!(
                    cache_key(a),
                    cache_key(b),
                    "{a:?} 与 {b:?} 的缓存键不应相同"
                );
            }
        }
        // speak 会先 trim，所以带前后空白的同一文本应命中同一缓存。
        assert_eq!(cache_key("  hello  "), cache_key("hello"));
        assert_eq!(cache_key("\t你好\n"), cache_key("你好"));
    }

    #[test]
    fn audio_cache_paths_live_under_the_audio_dir() {
        let path = audio_cache_path("Vec<T>");
        let dir = audio_cache_dir();

        assert_eq!(
            dir,
            crate::settings::audio_dir_for(&crate::settings::Settings::load()),
            "audio_cache_dir 应跟随 D-续1 的数据目录设置"
        );
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("wav"));

        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("缓存文件名应有 stem");
        assert_eq!(stem.len(), 16, "hash 应固定为 16 位十六进制");
        assert!(
            stem.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "文件名只能含小写十六进制字符：{stem}"
        );

        assert_eq!(audio_cache_path("Vec<T>"), cache_file_path(&dir, "Vec<T>"));
        // speak 先 trim，带空白的同一文本应得到同一路径。
        assert_eq!(audio_cache_path("  Vec<T>  "), path);

        // 目录可注入：自定义缓存目录时，路径也落在该目录下。
        let custom = unique_temp_dir("custom-audio");
        let custom_path = cache_file_path(&custom, "hello");
        assert_eq!(custom_path.parent(), Some(custom.as_path()));
        assert_eq!(
            custom_path.file_name(),
            audio_cache_path("hello").file_name()
        );

        // 数据目录设置（D-续1）：默认 <app_data>/audio；配置绝对路径的 data_dir 后缓存跟着走；
        // 非法（相对）data_dir 回退默认目录。这里只算路径，不创建目录、不读写真实缓存。
        // 若环境变量 LEXICODE_DATA_DIR 生效，它会覆盖 settings.data_dir，故跳过这部分断言。
        if std::env::var_os("LEXICODE_DATA_DIR").is_none() {
            let default_dir = crate::settings::audio_dir_for(&crate::settings::Settings::default());
            assert_eq!(
                default_dir,
                crate::settings::app_data_dir().join("audio"),
                "默认（未配置 data_dir）时音频缓存在 <app_data>/audio"
            );

            let custom_data = unique_temp_dir("custom-data");
            let custom_settings = crate::settings::Settings {
                data_dir: custom_data.to_string_lossy().into_owned(),
                ..crate::settings::Settings::default()
            };
            let custom_audio_dir = crate::settings::audio_dir_for(&custom_settings);
            assert_eq!(
                custom_audio_dir,
                custom_data.join("audio"),
                "配置 data_dir 后音频缓存应放到 <data_dir>/audio"
            );
            assert_eq!(
                cache_file_path(&custom_audio_dir, "hello"),
                custom_data
                    .join("audio")
                    .join(audio_cache_path("hello").file_name().unwrap()),
                "缓存文件名规则与目录无关"
            );

            let relative_settings = crate::settings::Settings {
                data_dir: "relative\\data".to_string(),
                ..crate::settings::Settings::default()
            };
            assert_eq!(
                crate::settings::audio_dir_for(&relative_settings),
                default_dir,
                "非法 data_dir 应回退默认数据目录"
            );
        }
    }

    #[test]
    fn tts_cache_defaults_on_and_legacy_config_keeps_it_enabled() {
        // 纯逻辑（不写盘）：Settings.tts_cache 默认开启；旧配置缺字段时也默认开启，显式 false 才关闭。
        assert!(crate::settings::Settings::default().tts_cache);

        let legacy: crate::settings::Settings =
            serde_json::from_str(r#"{"api_key":"sk-old"}"#).expect("旧配置应能反序列化");
        assert!(legacy.tts_cache, "旧配置缺 tts_cache 字段时应默认开启");

        let disabled: crate::settings::Settings =
            serde_json::from_str(r#"{"tts_cache":false}"#).expect("tts_cache=false 应能反序列化");
        assert!(!disabled.tts_cache);
    }

    #[test]
    fn audio_cache_dir_follows_lexicode_data_dir_env() {
        // 正常 `cargo test` 下没有 LEXICODE_DATA_DIR 时跳过；手动验证数据目录覆盖时可运行：
        // `$env:LEXICODE_DATA_DIR = '<临时绝对目录>'; cargo test --lib audio_cache_dir_follows`
        // 此时缓存目录应变成 `<LEXICODE_DATA_DIR>/audio`，且不创建/不触碰真实缓存目录。
        let Some(env_dir) = std::env::var_os("LEXICODE_DATA_DIR") else {
            return;
        };
        let env_dir = PathBuf::from(env_dir);
        assert!(
            env_dir.is_absolute(),
            "LEXICODE_DATA_DIR 应是绝对路径：{}",
            env_dir.display()
        );

        let dir = audio_cache_dir();
        assert_eq!(
            dir,
            env_dir.join("audio"),
            "LEXICODE_DATA_DIR 应覆盖音频缓存目录"
        );
        let path = audio_cache_path("hello");
        assert_eq!(
            path,
            env_dir
                .join("audio")
                .join(audio_cache_path("hello").file_name().unwrap()),
            "缓存 WAV 路径应落在 LEXICODE_DATA_DIR 下的 audio 目录"
        );
    }

    #[test]
    fn cache_plan_respects_the_tts_cache_switch() {
        assert_eq!(
            cache_plan(true, true),
            CachePlan::PlayCached,
            "开启缓存且命中：直接播放 WAV"
        );
        assert_eq!(
            cache_plan(true, false),
            CachePlan::Generate,
            "开启缓存未命中：先生成 WAV"
        );
        assert_eq!(
            cache_plan(false, true),
            CachePlan::DirectOnly,
            "关闭缓存：即使已有 WAV 也直接朗读"
        );
        assert_eq!(
            cache_plan(false, false),
            CachePlan::DirectOnly,
            "关闭缓存：跳过 WAV 读写，直接朗读"
        );
    }

    #[test]
    fn cached_wav_must_exist_and_exceed_the_header() {
        let dir = unique_temp_dir("wav-check");
        fs::create_dir_all(&dir).unwrap();

        assert!(!is_valid_cached_wav(&dir.join("missing.wav")));

        let header_only = dir.join("header-only.wav");
        fs::write(&header_only, vec![0u8; 44]).unwrap();
        assert!(
            !is_valid_cached_wav(&header_only),
            "恰好 44 字节头不算有效缓存"
        );

        let tiny = dir.join("tiny.wav");
        fs::write(&tiny, b"RIFF").unwrap();
        assert!(!is_valid_cached_wav(&tiny));

        let valid = dir.join("valid.wav");
        fs::write(&valid, vec![0u8; 45]).unwrap();
        assert!(is_valid_cached_wav(&valid), "大于 44 字节头才算有效缓存");

        // 目录本身不是缓存文件。
        let nested = dir.join("nested");
        fs::create_dir_all(&nested).unwrap();
        assert!(!is_valid_cached_wav(&nested));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_file_filter_only_accepts_audio_extensions() {
        for name in ["a.wav", "A.WAV", "clip.mp3", "x.Mp3"] {
            assert!(has_audio_cache_extension(Path::new(name)), "{name}");
        }
        for name in ["notes.txt", "a.wav.bak", "wav", "archive.tar.gz", ".wav"] {
            assert!(!has_audio_cache_extension(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn clear_audio_cache_returns_zero_for_missing_dir() {
        let dir = unique_temp_dir("missing");
        assert!(!dir.exists());
        assert_eq!(clear_audio_cache_in(&dir).unwrap(), 0);
        assert!(!dir.exists(), "清理不存在的缓存目录不应创建它");
    }

    #[test]
    fn clear_audio_cache_removes_only_top_level_audio_files() {
        let dir = unique_temp_dir("clear");
        fs::create_dir_all(dir.join("nested")).unwrap();
        fs::write(dir.join("a.wav"), b"x").unwrap();
        fs::write(dir.join("b.WAV"), b"x").unwrap();
        fs::write(dir.join("c.mp3"), b"x").unwrap();
        fs::write(dir.join("notes.txt"), b"keep").unwrap();
        fs::write(dir.join("nested").join("d.wav"), b"x").unwrap();

        let removed = clear_audio_cache_in(&dir).unwrap();
        assert_eq!(removed, 3);
        assert!(!dir.join("a.wav").exists());
        assert!(!dir.join("b.WAV").exists());
        assert!(!dir.join("c.mp3").exists());
        assert!(dir.join("notes.txt").exists(), "非音频文件不应被清除");
        assert!(
            dir.join("nested").join("d.wav").exists(),
            "只清理缓存目录顶层的文件"
        );

        // 再清一次已经没有可删的音频缓存了。
        assert_eq!(clear_audio_cache_in(&dir).unwrap(), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blank_text_is_a_noop() {
        // 空白文本不应启动 PowerShell，也不应触碰音频设备或缓存。
        let speaker = Speaker::new();
        assert!(speaker.speak("").is_ok());
        assert!(speaker.speak("  \t\r\n ").is_ok());
        speaker.stop();
    }

    #[test]
    fn speak_with_cache_blank_text_is_a_noop_in_both_modes() {
        // 空白文本在 tts_cache 开/关两种模式下都不应启动 PowerShell、不写缓存、不碰音频设备。
        let speaker = Speaker::new();
        assert!(speaker.speak_with_cache("", true).is_ok());
        assert!(speaker.speak_with_cache("  \t\r\n ", false).is_ok());
        speaker.stop();
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_speak_returns_a_chinese_error() {
        let speaker = Speaker::new();
        for err in [
            speaker.speak("hello").unwrap_err(),
            speaker.speak_with_cache("hello", false).unwrap_err(),
        ] {
            assert!(err.contains("不支持"), "错误信息应为中文：{err}");
        }
    }
}
