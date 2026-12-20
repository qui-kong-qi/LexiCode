//! Windows TTS 朗读：支持在线音源（百度 / 有道 MP3）与离线 SAPI WAV，两种音频都会缓存。
//!
//! - 离线 SAPI：首次朗读某段文本时用 PowerShell + System.Speech 的 `SetOutputToWaveFile`
//!   生成 WAV 缓存到数据目录下的 `audio\<16 位十六进制 hash>.wav`（默认
//!   `%APPDATA%\LexiCode\audio`，跟随 D-续1 的数据目录设置），随后用 Win32
//!   `PlaySoundW` 异步播放；再次朗读同一文本时直接播放 WAV，不再启动 PowerShell。
//! - 在线音源：百度（`fanyi.baidu.com/gettts`，中文/英文整句）与有道词典
//!   （`dict.youdao.com/dictvoice`，适合短英文词/短语）。在线语音必须有缓存：先查
//!   `audio\<hash>.mp3`（按音源分域，百度/有道互不撞键），未命中则用 reqwest 下载 MP3
//!   并原子写入缓存，再用 WinMM MCI 异步播放。`TtsEngine::Auto` 对短英文先试有道再百度，
//!   其余只用百度；在线候选全部失败时回退离线 SAPI。
//! - 设置 `tts_cache = false`（`Speaker::speak_with_cache(text, false)`）时跳过缓存读写，
//!   直接用 PowerShell 即时朗读；在线音源依赖缓存，此模式下不使用（`speak_with_options`
//!   同样走 SAPI 直接朗读并返回 `UsedVoice::Sapi`）。
//! - 生成/下载失败（权限、脚本错误、超时、网络、响应不是 MP3 等）时回退到旧的
//!   「PowerShell + System.Speech 直接朗读」路径（不缓存），保证仍能发声。
//! - 非 Windows 平台 `speak` / `speak_with_cache` / `speak_with_options` 返回 `Err`。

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

/// 在线音源缓存键的域前缀：每个音源单独一个域，保证百度、有道与 SAPI WAV 永不撞键。
const BAIDU_CACHE_DOMAIN: &str = "baidu-mp3-v1";
const YOUDAO_CACHE_DOMAIN: &str = "youdao-mp3-v1";

/// RIFF/WAVE 头固定 44 字节；缓存文件必须比头长才算有效（生成失败时可能留下 0 字节或空 WAV）。
const WAV_HEADER_BYTES: u64 = 44;

/// 在线缓存 MP3 的有效下限：大于 1 KiB（错误 JSON、截断文件通常远小于该值）。
const CACHED_MP3_MIN_BYTES: usize = 1024;

/// 在线响应体被判为 MP3 的最小长度阈值：必须严格大于 512 字节
/// （拒绝 JSON 错误体与空响应，同时容纳没有 ID3 头的短帧）。
const MIN_MP3_BYTES: usize = 512;

/// 有道词典音色允许的最大字符数：超过后改用百度（有道对长文本返回 HTTP 500）。
const YOUDAO_MAX_CHARS: usize = 60;

/// 等待 PowerShell 生成 WAV 的最长时间；超时按生成失败处理（杀掉子进程并回退直接朗读）。
#[cfg(windows)]
const WAV_GENERATION_TIMEOUT: Duration = Duration::from_secs(10);

/// 生成 WAV 时的子进程轮询间隔（用于及时响应 `stop()`/`Drop` 的取消）。
#[cfg(windows)]
const GENERATION_POLL_INTERVAL: Duration = Duration::from_millis(10);

/// 在线 TTS 单次请求总超时；超时按该候选失败处理，继续下一个候选或回退 SAPI。
#[cfg(windows)]
const ONLINE_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// 在线 TTS 的连接超时。
#[cfg(windows)]
const ONLINE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// MCI 播放 MP3 时使用的固定别名（同一时刻只保留一个播放会话）。
#[cfg(windows)]
const MCI_ALIAS: &str = "lexicode_tts";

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

/// 朗读引擎设置：自动（在线优先）、百度、有道或离线 SAPI。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TtsEngine {
    /// 自动（在线优先）：短英文先试有道再百度，其余文本用百度；在线全失败回退 SAPI。
    Auto,
    /// 百度在线 TTS：中文/英文整句（失败回退 SAPI）。
    Baidu,
    /// 有道在线词典发音：适合短英文词/短语（失败回退百度，再回退 SAPI）。
    Youdao,
    /// 离线 Windows SAPI：只走本机 WAV 缓存/直接朗读，不联网。
    Sapi,
}

impl TtsEngine {
    /// 解析设置字符串：`"auto"` / `"baidu"` / `"youdao"` / `"sapi"`（忽略大小写与首尾空白）；
    /// 空值或未知值回退 `Auto`。
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "baidu" => Self::Baidu,
            "youdao" => Self::Youdao,
            "sapi" => Self::Sapi,
            _ => Self::Auto,
        }
    }

    /// 写回设置用的稳定字符串（`parse` 的逆操作）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Baidu => "baidu",
            Self::Youdao => "youdao",
            Self::Sapi => "sapi",
        }
    }

    /// 设置页下拉框展示用的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动（在线优先）",
            Self::Baidu => "在线 · 百度女声",
            Self::Youdao => "在线 · 有道（英文词）",
            Self::Sapi => "离线 · Windows SAPI",
        }
    }
}

/// 一次朗读实际使用的音色：在线（百度/有道）或离线 SAPI。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsedVoice {
    /// 在线音色：百度。
    Baidu,
    /// 在线音色：有道。
    Youdao,
    /// 离线音色：Windows SAPI。
    Sapi,
}

impl UsedVoice {
    /// 状态栏展示用的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Baidu => "在线音色 · 百度",
            Self::Youdao => "在线音色 · 有道",
            Self::Sapi => "离线音色 · SAPI",
        }
    }
}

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
    /// 只走离线 SAPI 路径；需要在线音源（百度/有道）请用 `speak_with_options`。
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

    /// 按引擎设置朗读一段文本，并返回实际使用的音色；空白文本直接返回 `Ok(UsedVoice::Sapi)`。
    ///
    /// - `engine == TtsEngine::Sapi` 或 `use_cache == false`：走离线 SAPI 路径
    ///   （`use_cache == false` 时跳过 WAV 缓存直接朗读）；在线音源依赖缓存，不在此模式使用。
    /// - 其余情况先尝试在线音源：先查 MP3 缓存，命中直接 MCI 播放；未命中下载并原子写入缓存
    ///   再播放。`Auto` 对短英文（`youdao_eligible`）先试有道再百度，其余文本只试百度；
    ///   `Baidu` 只试百度；`Youdao` 先试有道、再试百度。
    /// - 在线候选全部失败时回退离线 SAPI（等价 `speak_with_cache(text, true)` 的生成/播放路径），
    ///   返回 `Ok(UsedVoice::Sapi)`；只有 SAPI 也失败时才返回 `Err`。
    /// - 在线下载/播放期间被 `stop()` 取消时不再播放，返回 `Ok(UsedVoice::Sapi)`（不发声）。
    ///
    /// 与 `speak_with_cache` 共用同一把 `speak_lock` 串行化；开始前停掉上一次的播放/子进程。
    pub fn speak_with_options(
        &self,
        text: &str,
        use_cache: bool,
        engine: TtsEngine,
    ) -> Result<UsedVoice, String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(UsedVoice::Sapi);
        }
        self.inner.speak_with_options(text, use_cache, engine)
    }

    /// 立即停止当前朗读（异步 WAV/MP3 播放与兜底朗读子进程都会被停掉）。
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
    /// 当前是否有 MCI 的异步 MP3 在播放；`stop()`/`Drop` 据此决定是否停播。
    #[cfg(windows)]
    playing_mp3: AtomicBool,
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
            playing_mp3: AtomicBool::new(false),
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
        if self.playing_mp3.swap(false, Ordering::SeqCst) {
            stop_mp3_playback();
        }
    }

    /// 开始一次新的朗读前：清掉取消标记，停掉上一次的 WAV/MP3 播放与仍在运行的子进程。
    /// 调用方需持有 `speak_lock`。
    fn begin_speak(&self) {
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
        if self.playing_mp3.swap(false, Ordering::SeqCst) {
            stop_mp3_playback();
        }
    }

    fn speak_with_cache(&self, text: &str, use_cache: bool) -> Result<(), String> {
        // 一次只允许一个 speak：避免并发 spawn PowerShell、同时写同一个缓存文件或互相打断。
        let _speak_guard = self
            .speak_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.begin_speak();
        self.speak_sapi_locked(text, use_cache)
    }

    fn speak_with_options(
        &self,
        text: &str,
        use_cache: bool,
        engine: TtsEngine,
    ) -> Result<UsedVoice, String> {
        // 与 speak_with_cache 共用 speak_lock：在线下载/播放与 SAPI 生成不会并发执行。
        let _speak_guard = self
            .speak_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // 先停掉上一次的播放/子进程，并清掉取消标记。
        self.begin_speak();

        // 在线音源依赖 MP3 缓存：关闭缓存时只用 SAPI 直接朗读；引擎为 Sapi 时也只走离线路径。
        if engine == TtsEngine::Sapi || !use_cache {
            self.speak_sapi_locked(text, use_cache)?;
            return Ok(UsedVoice::Sapi);
        }

        let candidates = online_candidates(text, engine);
        match self.speak_online(text, candidates) {
            OnlineOutcome::Played(voice) => Ok(voice),
            // 期间被 stop() 取消：不播放、不回退 SAPI，按未使用在线音色处理（与 stop 语义一致）。
            OnlineOutcome::Cancelled => Ok(UsedVoice::Sapi),
            // 在线候选全部失败：回退离线 SAPI（与 speak_with_cache(text, true) 相同路径）。
            OnlineOutcome::Failed => {
                self.speak_sapi_locked(text, true)?;
                Ok(UsedVoice::Sapi)
            }
        }
    }

    /// 离线 SAPI 朗读（调用方需持有 `speak_lock` 且已调用 `begin_speak` 清掉上次状态）。
    ///
    /// `use_cache == true` 时优先播放/生成 `<data_dir>/audio/<hash>.wav`；`false` 时跳过缓存
    /// 直接朗读；WAV 生成或播放失败回退 PowerShell 直接朗读。
    fn speak_sapi_locked(&self, text: &str, use_cache: bool) -> Result<(), String> {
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

    /// 依次尝试在线音源候选：命中 MP3 缓存或下载成功就播放并返回实际音源。
    ///
    /// 缓存损坏/播放失败时删掉坏缓存并继续下一个候选；下载、校验或写缓存失败同样继续；
    /// 全部失败返回 `OnlineOutcome::Failed`，由调用方回退离线 SAPI。
    fn speak_online(&self, text: &str, candidates: &[UsedVoice]) -> OnlineOutcome {
        let client = match online_http_client() {
            Ok(client) => client,
            Err(_) => return OnlineOutcome::Failed,
        };

        for &provider in candidates {
            if self.is_cancelled() {
                return OnlineOutcome::Cancelled;
            }
            let Some(url) = online_tts_url(text, provider) else {
                continue;
            };
            let path = audio_cache_path_online(text, provider);

            // 1) 缓存命中（大于 1 KiB 的 MP3）：直接 MCI 播放，不再联网。
            if is_valid_cached_mp3(&path) {
                match self.play_mp3(&path) {
                    PlayOutcome::Started => return OnlineOutcome::Played(provider),
                    PlayOutcome::Cancelled => return OnlineOutcome::Cancelled,
                    PlayOutcome::Failed => {
                        // 文件存在但播不出来（可能已损坏）：删掉坏缓存，换下一个候选。
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                }
            }

            // 2) 缓存未命中：下载 MP3；失败则清掉可能残留的半截/坏缓存，继续下一个候选。
            let bytes = match fetch_mp3(&client, &url) {
                Ok(bytes) => bytes,
                Err(_) => {
                    if self.is_cancelled() {
                        return OnlineOutcome::Cancelled;
                    }
                    let _ = fs::remove_file(&path);
                    continue;
                }
            };
            // 等待网络期间用户点了「停止朗读」：不写缓存也不播放。
            if self.is_cancelled() {
                return OnlineOutcome::Cancelled;
            }
            // 3) 原子写入缓存（先写 .tmp 再重命名），成功后 MCI 播放。
            if write_cached_mp3(&path, &bytes).is_err() {
                let _ = fs::remove_file(&path);
                continue;
            }
            match self.play_mp3(&path) {
                PlayOutcome::Started => return OnlineOutcome::Played(provider),
                PlayOutcome::Cancelled => return OnlineOutcome::Cancelled,
                PlayOutcome::Failed => {
                    let _ = fs::remove_file(&path);
                    continue;
                }
            }
        }

        if self.is_cancelled() {
            OnlineOutcome::Cancelled
        } else {
            OnlineOutcome::Failed
        }
    }

    /// 播放缓存 MP3（MCI）。与 `play_wav` 一样，检查取消与启动播放都在 state 锁内完成。
    fn play_mp3(&self, path: &Path) -> PlayOutcome {
        let state = self.lock_state();
        if state.cancelled {
            // 下载/等待期间用户点了「停止朗读」：不要开始播放。
            return PlayOutcome::Cancelled;
        }
        if play_mp3_file(path) {
            self.playing_mp3.store(true, Ordering::SeqCst);
            PlayOutcome::Started
        } else {
            PlayOutcome::Failed
        }
    }

    /// 本次朗读是否已被 `stop()` 取消。
    fn is_cancelled(&self) -> bool {
        self.lock_state().cancelled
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

    fn speak_with_options(
        &self,
        _text: &str,
        _use_cache: bool,
        _engine: TtsEngine,
    ) -> Result<UsedVoice, String> {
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

/// 一次在线朗读尝试的结果。
#[cfg(windows)]
enum OnlineOutcome {
    /// 已成功开始播放，返回实际使用的在线音源。
    Played(UsedVoice),
    /// 期间被 `stop()` 取消，没有播放。
    Cancelled,
    /// 所有候选都失败（HTTP、响应校验、写缓存或播放失败）。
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

/// 某段文本对应的 SAPI 缓存 WAV 路径（只计算路径，不创建目录也不检查文件是否存在）。
///
/// 文本会先 trim（与 `Speaker::speak` 一致）；文件名是 16 位小写十六进制 hash 加 `.wav`。
pub fn audio_cache_path(text: &str) -> PathBuf {
    audio_cache_path_for(text, CACHE_KEY_DOMAIN)
}

/// 某段文本在指定缓存域下的缓存文件路径（只计算路径，不创建目录也不检查文件是否存在）。
///
/// - `domain == "sapi-wav-v1"`：SAPI WAV 缓存，键里混入 `has_cjk` 决定的语音标记，
///   与 `audio_cache_path` 完全一致，扩展名 `.wav`；
/// - 其它域（`"baidu-mp3-v1"` / `"youdao-mp3-v1"`）：在线 MP3 缓存，键为
///   `FNV-1a 64("<domain>\0<trim 后的文本>")`，扩展名 `.mp3`。
pub fn audio_cache_path_for(text: &str, domain: &str) -> PathBuf {
    let dir = audio_cache_dir();
    if domain == CACHE_KEY_DOMAIN {
        cache_file_path(&dir, text)
    } else {
        dir.join(format!("{:016x}.mp3", online_cache_key(text, domain)))
    }
}

/// 某段文本在指定在线音源下的 MP3 缓存路径（`Baidu` → 百度、`Youdao` → 有道）。
///
/// 百度与有道使用不同的缓存域，文件名 hash 不同，不会互相覆盖；`Sapi` 没有在线音源，
/// 返回 `audio_cache_path(text)`（SAPI WAV 路径）。
pub fn audio_cache_path_online(text: &str, provider: UsedVoice) -> PathBuf {
    match provider {
        UsedVoice::Baidu => audio_cache_path_for(text, BAIDU_CACHE_DOMAIN),
        UsedVoice::Youdao => audio_cache_path_for(text, YOUDAO_CACHE_DOMAIN),
        UsedVoice::Sapi => audio_cache_path(text),
    }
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
    // 正在播放的 WAV/MP3 可能被占用：先让本进程的异步播放停下来再删。
    #[cfg(windows)]
    {
        stop_wav_playback();
        stop_mp3_playback();
    }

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

/// 只把 `.wav` / `.mp3` 视为音频缓存文件（离线 SAPI WAV 与在线音源 MP3 缓存）。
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

/// 在线音源缓存键：FNV-1a 64 覆盖 `"<domain>\0<trim 后的文本>"`。
///
/// 缓存域里带音源名与版本，百度/有道/离线 SAPI 的键互不相同，文件不会互相覆盖。
fn online_cache_key(text: &str, domain: &str) -> u64 {
    let text = text.trim();
    let mut payload = Vec::with_capacity(domain.len() + text.len() + 1);
    payload.extend_from_slice(domain.as_bytes());
    payload.push(0);
    payload.extend_from_slice(text.as_bytes());
    fnv1a64(&payload)
}

/// 缓存 MP3 是否可用：文件存在、是普通文件且大于 1 KiB（`CACHED_MP3_MIN_BYTES`）。
#[cfg_attr(not(windows), allow(dead_code))]
fn is_valid_cached_mp3(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > CACHED_MP3_MIN_BYTES as u64)
        .unwrap_or(false)
}

/// trim 后文本是否适合用有道英文词典音色：只含可打印 ASCII（无换行/控制字符/非 ASCII），
/// 且字符数不超过 60。中文、长句、多行文本返回 `false`（有道会返回 HTTP 500）。
fn youdao_eligible(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.chars().count() <= YOUDAO_MAX_CHARS
        && text
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
}

/// 按引擎设置与文本决定在线候选的先后顺序。
///
/// - `Auto`：短英文先试有道再试百度，其余只试百度；
/// - `Baidu`：只试百度；
/// - `Youdao`：先试有道再试百度（有道失败时用百度兜底）；
/// - `Sapi`：没有在线候选（直接走离线路径）。
#[cfg_attr(not(windows), allow(dead_code))]
fn online_candidates(text: &str, engine: TtsEngine) -> &'static [UsedVoice] {
    const BAIDU_ONLY: &[UsedVoice] = &[UsedVoice::Baidu];
    const YOUDAO_THEN_BAIDU: &[UsedVoice] = &[UsedVoice::Youdao, UsedVoice::Baidu];
    match engine {
        TtsEngine::Auto => {
            if youdao_eligible(text) {
                YOUDAO_THEN_BAIDU
            } else {
                BAIDU_ONLY
            }
        }
        TtsEngine::Baidu => BAIDU_ONLY,
        TtsEngine::Youdao => YOUDAO_THEN_BAIDU,
        TtsEngine::Sapi => &[],
    }
}

/// 判断一段下载到的字节是否是合理的 MP3（而不是错误页/JSON/空响应）。
///
/// 规则：非空、不以 `{` / `[` 开头（排除 JSON 错误体），长度大于 512 字节，并满足其一：
/// 以 `ID3` 标签开头，或以 MPEG 帧同步字 `0xFF` + `(b1 & 0xE0) == 0xE0` 开头。
#[cfg_attr(not(windows), allow(dead_code))]
fn is_plausible_mp3(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len <= MIN_MP3_BYTES {
        return false;
    }
    let Some(&first) = bytes.first() else {
        return false;
    };
    if first == b'{' || first == b'[' {
        return false;
    }
    bytes.starts_with(b"ID3") || (first == 0xFF && bytes.get(1).is_some_and(|b1| b1 & 0xE0 == 0xE0))
}

/// 校验在线 TTS 的 HTTP 响应：要求 2xx 且响应体通过 `is_plausible_mp3`。
///
/// 只用于测试（真实下载路径在 `fetch_mp3` 里内联同一判断），故非 Windows 下允许未使用。
#[cfg_attr(not(windows), allow(dead_code))]
fn validate_mp3_response(status: u16, bytes: &[u8]) -> Result<(), String> {
    if !(200..300).contains(&status) {
        return Err(format!("在线朗读返回了 HTTP {status}"));
    }
    if !is_plausible_mp3(bytes) {
        return Err("在线朗读返回的不是有效 MP3".to_string());
    }
    Ok(())
}

/// 对应缓存文件的临时路径（与目标同目录，保证 `rename` 是同一卷上的原子替换）。
#[cfg_attr(not(windows), allow(dead_code))]
fn tmp_cache_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

/// 把下载到的 MP3 原子写入缓存：先写 `<path>.tmp`，再重命名覆盖目标文件。
///
/// 这样并发读到的要么是旧文件、要么是完整的新文件，不会看到写了一半的缓存。
#[cfg_attr(not(windows), allow(dead_code))]
fn write_cached_mp3(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = tmp_cache_path(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建音频缓存目录失败：{e}"))?;
    }
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入音频缓存失败：{e}"));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存音频缓存失败：{e}"));
    }
    Ok(())
}

/// URL 查询值百分号编码：保留 RFC 3986 unreserved（`A-Z a-z 0-9 - _ . ~`），
/// 其余字节（含空格、`&`、`=` 和非 ASCII 的 UTF-8 字节）编码为大写 `%XX`。
#[cfg_attr(not(windows), allow(dead_code))]
fn percent_encode(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len() * 3);
    for &byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// 百度翻译 TTS 的请求 URL：中文用 `zh`、其余用 `en`，语速固定 `spd=5`、`source=web`。
#[cfg_attr(not(windows), allow(dead_code))]
fn baidu_tts_url(text: &str) -> String {
    let lan = if has_cjk(text) { "zh" } else { "en" };
    format!(
        "https://fanyi.baidu.com/gettts?lan={lan}&text={}&spd=5&source=web",
        percent_encode(text)
    )
}

/// 有道词典发音的请求 URL：`type=2` 为美式发音，只适合短英文/词条。
#[cfg_attr(not(windows), allow(dead_code))]
fn youdao_tts_url(text: &str) -> String {
    format!(
        "https://dict.youdao.com/dictvoice?audio={}&type=2",
        percent_encode(text)
    )
}

/// 某个在线音源的请求 URL；`UsedVoice::Sapi` 没有在线音源，返回 `None`。
#[cfg_attr(not(windows), allow(dead_code))]
fn online_tts_url(text: &str, provider: UsedVoice) -> Option<String> {
    match provider {
        UsedVoice::Baidu => Some(baidu_tts_url(text)),
        UsedVoice::Youdao => Some(youdao_tts_url(text)),
        UsedVoice::Sapi => None,
    }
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

/// 构造在线 TTS 的 HTTP 客户端：10 秒总超时、5 秒连接超时，不附加额外请求头。
///
/// 默认 `reqwest` 的 native-tls 后端即可（百度/有道都是普通 HTTPS，无需自定义 UA）；
/// 不设置请求头是为了降低被风控拒绝的概率，也不打印任何用户文本。
#[cfg(windows)]
fn online_http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(ONLINE_FETCH_TIMEOUT)
        .connect_timeout(ONLINE_CONNECT_TIMEOUT)
        .build()
        .map_err(|e| format!("创建在线朗读 HTTP 客户端失败：{e}"))
}

/// 下载在线 TTS 音频并校验：要求 HTTP 2xx 且响应体是可信 MP3。
#[cfg(windows)]
fn fetch_mp3(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("在线朗读请求失败：{e}"))?;
    let status = response.status().as_u16();
    let bytes = response
        .bytes()
        .map_err(|e| format!("读取在线朗读音频失败：{e}"))?;
    validate_mp3_response(status, &bytes)?;
    Ok(bytes.to_vec())
}

/// 把 MCI 命令编码为以 NUL 结尾的 UTF-16（命令里的 NUL 字符会被忽略）。
#[cfg(windows)]
fn wide_command(command: &str) -> Vec<u16> {
    command
        .encode_utf16()
        .filter(|&unit| unit != 0)
        .chain(std::iter::once(0))
        .collect()
}

/// 向 MCI 发送一条命令，返回是否成功（`MCIERROR == 0`）。
#[cfg(windows)]
fn mci_send(command: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Multimedia::mciSendStringW;

    let wide = wide_command(command);
    // SAFETY: `wide` 是以 NUL 结尾的 UTF-16 字符串且在调用期间存活；不需要返回字符串
    // 与回调窗口，因此后两个参数都传 None。
    unsafe { mciSendStringW(PCWSTR::from_raw(wide.as_ptr()), None, None) == 0 }
}

/// 用 WinMM MCI 异步播放一个 MP3 文件；返回是否成功开始播放。
///
/// 先停掉并关闭同名 alias（`lexicode_tts`），避免上次播放残留导致 `open` 失败；
/// 打开或播放失败时清理 alias 并返回 `false`。
#[cfg(windows)]
fn play_mp3_file(path: &Path) -> bool {
    stop_mp3_playback();
    let open = format!(
        "open \"{}\" type mpegvideo alias {MCI_ALIAS}",
        path.display()
    );
    if !mci_send(&open) {
        stop_mp3_playback();
        return false;
    }
    if !mci_send(&format!("play {MCI_ALIAS}")) {
        stop_mp3_playback();
        return false;
    }
    true
}

/// 停止并关闭本进程用于 TTS 的 MCI 播放（别名可能尚未打开，失败忽略）。
#[cfg(windows)]
fn stop_mp3_playback() {
    let _ = mci_send(&format!("stop {MCI_ALIAS}"));
    let _ = mci_send(&format!("close {MCI_ALIAS}"));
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

    /// 构造一段以 `ID3` 开头、长度超过 512 字节的伪 MP3（只用于字节级校验测试）。
    fn fake_id3_mp3(len: usize) -> Vec<u8> {
        let mut bytes = vec![b'I', b'D', b'3'];
        bytes.resize(len, 0x11);
        bytes
    }

    /// 构造一段以 MPEG 帧同步字（`0xFF 0xFB`）开头的伪 MP3。
    fn fake_frame_mp3(len: usize) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xFB];
        bytes.resize(len, 0x55);
        bytes
    }

    #[test]
    fn tts_engine_parse_and_labels_roundtrip() {
        assert_eq!(TtsEngine::parse("auto"), TtsEngine::Auto);
        assert_eq!(TtsEngine::parse("baidu"), TtsEngine::Baidu);
        assert_eq!(TtsEngine::parse("youdao"), TtsEngine::Youdao);
        assert_eq!(TtsEngine::parse("sapi"), TtsEngine::Sapi);
        // 未知值与空串一律回退自动。
        assert_eq!(TtsEngine::parse(""), TtsEngine::Auto);
        assert_eq!(TtsEngine::parse("edge"), TtsEngine::Auto);
        // 已知值忽略大小写与首尾空白。
        assert_eq!(TtsEngine::parse(" BAIDU "), TtsEngine::Baidu);
        assert_eq!(TtsEngine::parse("YouDao"), TtsEngine::Youdao);

        for engine in [
            TtsEngine::Auto,
            TtsEngine::Baidu,
            TtsEngine::Youdao,
            TtsEngine::Sapi,
        ] {
            assert_eq!(TtsEngine::parse(engine.as_str()), engine);
            assert!(!engine.label().is_empty());
        }
        assert_eq!(TtsEngine::Auto.as_str(), "auto");
        assert_eq!(TtsEngine::Baidu.as_str(), "baidu");
        assert_eq!(TtsEngine::Youdao.as_str(), "youdao");
        assert_eq!(TtsEngine::Sapi.as_str(), "sapi");
        assert_eq!(TtsEngine::Auto.label(), "自动（在线优先）");
        assert_eq!(TtsEngine::Baidu.label(), "在线 · 百度女声");
        assert_eq!(TtsEngine::Youdao.label(), "在线 · 有道（英文词）");
        assert_eq!(TtsEngine::Sapi.label(), "离线 · Windows SAPI");

        assert_eq!(UsedVoice::Baidu.label(), "在线音色 · 百度");
        assert_eq!(UsedVoice::Youdao.label(), "在线音色 · 有道");
        assert_eq!(UsedVoice::Sapi.label(), "离线音色 · SAPI");
    }

    #[test]
    fn youdao_eligibility_matches_short_ascii_rule() {
        assert!(youdao_eligible("hello"));
        assert!(youdao_eligible("  hello  "), "两端空白应被忽略");
        assert!(youdao_eligible("getUserById"));
        assert!(youdao_eligible("hello world"));
        assert!(youdao_eligible(&"a".repeat(60)), "恰好 60 字符仍可用有道");

        assert!(!youdao_eligible(&"a".repeat(61)), "超过 60 字符不能用有道");
        assert!(!youdao_eligible("你好"));
        assert!(!youdao_eligible("hello 世界"), "混入非 ASCII 不能用有道");
        assert!(!youdao_eligible("hello\nworld"), "含换行不能用有道");
        assert!(!youdao_eligible("hello\tworld"), "含制表符不能用有道");
        assert!(!youdao_eligible(""));
        assert!(!youdao_eligible("   "));
    }

    #[test]
    fn online_candidates_follow_engine_and_text() {
        // Auto：短英文先有道再百度；中文、长文本只试百度。
        assert_eq!(
            online_candidates("hello", TtsEngine::Auto),
            [UsedVoice::Youdao, UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates("getUserById", TtsEngine::Auto),
            [UsedVoice::Youdao, UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates("你好，世界", TtsEngine::Auto),
            [UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates(&"word ".repeat(20), TtsEngine::Auto),
            [UsedVoice::Baidu]
        );

        // Baidu：只试百度；Youdao：有道失败时用百度兜底；Sapi：没有在线候选。
        assert_eq!(
            online_candidates("hello", TtsEngine::Baidu),
            [UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates("你好", TtsEngine::Baidu),
            [UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates("hello", TtsEngine::Youdao),
            [UsedVoice::Youdao, UsedVoice::Baidu]
        );
        assert_eq!(
            online_candidates("你好", TtsEngine::Youdao),
            [UsedVoice::Youdao, UsedVoice::Baidu]
        );
        assert!(online_candidates("hello", TtsEngine::Sapi).is_empty());
    }

    #[test]
    fn online_cache_paths_are_mp3_and_provider_scoped() {
        let baidu = audio_cache_path_online("hello", UsedVoice::Baidu);
        let youdao = audio_cache_path_online("hello", UsedVoice::Youdao);
        let sapi = audio_cache_path("hello");

        assert_eq!(baidu.extension().and_then(|ext| ext.to_str()), Some("mp3"));
        assert_eq!(youdao.extension().and_then(|ext| ext.to_str()), Some("mp3"));
        assert_eq!(sapi.extension().and_then(|ext| ext.to_str()), Some("wav"));
        // 同一文本在百度/有道/SAPI 下必须是不同文件，互不覆盖。
        assert_ne!(baidu, youdao);
        assert_ne!(baidu, sapi);
        assert_ne!(youdao, sapi);
        assert_eq!(
            audio_cache_path_online(" hello ", UsedVoice::Baidu),
            baidu,
            "trim 后同一文本应得到同一路径"
        );
        assert_eq!(
            audio_cache_path_online("hello", UsedVoice::Baidu),
            baidu,
            "同文本同音源路径应确定"
        );
        assert_eq!(
            audio_cache_path_online("hello", UsedVoice::Sapi),
            sapi,
            "Sapi 没有在线缓存，回退 SAPI WAV 路径"
        );
        // 三个缓存都在同一个音频缓存目录下，且在线缓存文件名为 16 位小写十六进制 hash。
        assert_eq!(baidu.parent(), sapi.parent());
        assert_eq!(youdao.parent(), sapi.parent());
        assert!(baidu.starts_with(audio_cache_dir()));
        let stem = baidu
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        assert_eq!(stem.len(), 16);
        assert!(stem
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        // `audio_cache_path_for` 与 `audio_cache_path_online` 使用同一缓存域。
        assert_eq!(audio_cache_path_for("hello", BAIDU_CACHE_DOMAIN), baidu);
        assert_eq!(audio_cache_path_for("hello", YOUDAO_CACHE_DOMAIN), youdao);
        assert_eq!(audio_cache_path_for("hello", CACHE_KEY_DOMAIN), sapi);
    }

    #[test]
    fn percent_encode_escapes_query_specials() {
        let encoded = percent_encode("你好 world&x=1");
        assert_eq!(encoded, "%E4%BD%A0%E5%A5%BD%20world%26x%3D1");
        assert!(encoded.is_ascii(), "编码结果应只含 ASCII");
        for ch in [' ', '&', '=', '?', '#', '+', '/'] {
            assert!(!encoded.contains(ch), "原始分隔符 {ch:?} 不应出现");
        }

        // RFC 3986 unreserved 字符原样保留，其余字符编码为大写 %XX。
        assert_eq!(percent_encode("AZaz09-_.~"), "AZaz09-_.~");
        assert_eq!(percent_encode("a b"), "a%20b");
        assert_eq!(percent_encode("+"), "%2B");
        assert_eq!(percent_encode(""), "");
    }

    #[test]
    fn is_plausible_mp3_rejects_json_and_garbage() {
        assert!(is_plausible_mp3(&fake_id3_mp3(600)), "ID3 标签开头");
        assert!(is_plausible_mp3(&fake_frame_mp3(600)), "MPEG 帧同步开头");
        assert!(
            is_plausible_mp3(&fake_id3_mp3(MIN_MP3_BYTES + 1)),
            "大于 512 字节可接受"
        );
        assert!(
            !is_plausible_mp3(&fake_id3_mp3(MIN_MP3_BYTES)),
            "恰好 512 字节拒绝"
        );

        assert!(!is_plausible_mp3(b"{\"err\":1}"), "JSON 错误体");
        let long_json = format!("{{\"err\":1,\"pad\":\"{}\"}}", "x".repeat(600));
        assert!(long_json.len() > MIN_MP3_BYTES);
        assert!(!is_plausible_mp3(long_json.as_bytes()), "长 JSON 也拒绝");
        assert!(!is_plausible_mp3(b"[1,2,3]"), "JSON 数组拒绝");
        assert!(!is_plausible_mp3(&[]), "空响应");
        assert!(!is_plausible_mp3(b"ID3"), "太短");
        assert!(
            !is_plausible_mp3(&fake_id3_mp3(MIN_MP3_BYTES - 1)),
            "不足 512 字节拒绝"
        );

        let garbage = vec![0u8; 600];
        assert!(!is_plausible_mp3(&garbage), "0x00 开头的随机字节");
        let mut bad_sync = vec![0u8; 600];
        bad_sync[0] = 0xFF;
        bad_sync[1] = 0x1F;
        assert!(
            !is_plausible_mp3(&bad_sync),
            "0xFF 开头但第二字节不是帧同步"
        );
    }

    #[test]
    fn validate_mp3_response_checks_status_and_body() {
        let good = fake_frame_mp3(600);
        assert!(validate_mp3_response(200, &good).is_ok());
        assert!(validate_mp3_response(206, &good).is_ok(), "任意 2xx 均可");
        assert!(validate_mp3_response(500, &good).is_err());
        assert!(validate_mp3_response(404, &good).is_err());
        assert!(validate_mp3_response(200, b"{\"err\":1}").is_err());
        assert!(validate_mp3_response(200, &[]).is_err());

        let err = validate_mp3_response(500, b"oops").unwrap_err();
        assert!(err.contains("500"), "错误信息应带状态码：{err}");
    }

    #[test]
    fn write_cached_mp3_is_atomic_and_leaves_no_tmp() {
        let dir = unique_temp_dir("mp3-write");
        let path = dir.join("audio").join("abcdef0123456789.mp3");
        let bytes = fake_id3_mp3(2048);

        write_cached_mp3(&path, &bytes).unwrap();
        assert!(path.is_file(), "应自动创建父目录并写出缓存文件");
        assert_eq!(fs::read(&path).unwrap(), bytes, "写入内容应逐字节一致");
        assert!(
            !tmp_cache_path(&path).exists(),
            "临时文件应被重命名掉，不残留 .tmp"
        );
        assert_eq!(tmp_cache_path(&path), path.with_extension("mp3.tmp"));

        // 重复写入：覆盖为新内容，仍不残留临时文件。
        let newer = fake_frame_mp3(3000);
        write_cached_mp3(&path, &newer).unwrap();
        assert_eq!(fs::read(&path).unwrap(), newer);
        assert!(!tmp_cache_path(&path).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_valid_cached_mp3_requires_more_than_one_kib() {
        let dir = unique_temp_dir("mp3-cache");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip.mp3");

        assert!(!is_valid_cached_mp3(&path), "不存在不算有效缓存");

        fs::write(&path, vec![0u8; CACHED_MP3_MIN_BYTES]).unwrap();
        assert!(!is_valid_cached_mp3(&path), "恰好 1 KiB 不算有效缓存");

        fs::write(&path, fake_id3_mp3(CACHED_MP3_MIN_BYTES + 1)).unwrap();
        assert!(is_valid_cached_mp3(&path), "大于 1 KiB 才算有效缓存");

        let nested = dir.join("nested");
        fs::create_dir_all(&nested).unwrap();
        assert!(!is_valid_cached_mp3(&nested), "目录不是缓存文件");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn online_tts_urls_use_expected_endpoints() {
        let baidu = online_tts_url("hello world", UsedVoice::Baidu).expect("百度有在线音源");
        assert!(baidu.starts_with("https://fanyi.baidu.com/gettts?"));
        assert!(baidu.contains("lan=en"));
        assert!(baidu.contains("text=hello%20world"));
        assert!(baidu.contains("spd=5"));
        assert!(baidu.contains("source=web"));
        assert!(!baidu.contains(' '), "查询值里的空格应被编码");

        let baidu_zh = online_tts_url("你好", UsedVoice::Baidu).expect("百度有在线音源");
        assert!(baidu_zh.contains("lan=zh"), "中文应选 zh 音色");
        assert!(baidu_zh.contains("text=%E4%BD%A0%E5%A5%BD"));

        let youdao = online_tts_url("hello world", UsedVoice::Youdao).expect("有道有在线音源");
        assert!(youdao.starts_with("https://dict.youdao.com/dictvoice?"));
        assert!(youdao.contains("audio=hello%20world"));
        assert!(youdao.contains("type=2"));

        assert_eq!(online_tts_url("hello", UsedVoice::Sapi), None);
    }

    #[test]
    fn online_cache_key_is_deterministic_and_domain_scoped() {
        assert_eq!(
            online_cache_key("hello", BAIDU_CACHE_DOMAIN),
            online_cache_key(" hello ", BAIDU_CACHE_DOMAIN),
            "trim 后同一文本应得到同一键"
        );
        assert_ne!(
            online_cache_key("hello", BAIDU_CACHE_DOMAIN),
            online_cache_key("hello", YOUDAO_CACHE_DOMAIN),
            "不同音源必须用不同缓存键"
        );
        assert_ne!(
            online_cache_key("hello", BAIDU_CACHE_DOMAIN),
            online_cache_key("world", BAIDU_CACHE_DOMAIN)
        );
        assert_ne!(
            online_cache_key("hello", BAIDU_CACHE_DOMAIN),
            cache_key("hello"),
            "在线缓存与 SAPI 缓存键互不冲突"
        );
        // 域与文本之间用 NUL 分隔，避免 "ab"+"c" 与 "b"+"ac" 这类拼接歧义。
        assert_ne!(online_cache_key("ab", "c"), online_cache_key("b", "ac"));

        let path = audio_cache_path_online("hello", UsedVoice::Baidu);
        let expected = format!("{:016x}", online_cache_key("hello", BAIDU_CACHE_DOMAIN));
        assert_eq!(
            path.file_stem().and_then(|stem| stem.to_str()),
            Some(expected.as_str())
        );
    }
}
