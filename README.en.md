# LexiCode

**AI programming dictionary & desktop translator for Windows.** Select an identifier, an English word, an error message, or a whole sentence in any app and press `Ctrl+Alt+D`: LexiCode splits `camelCase` / `snake_case`, explains it in coding context, translates it, reads it aloud, and saves it to a local wordbook.

[![CI](https://github.com/qui-kong-qi/LexiCode/actions/workflows/ci.yml/badge.svg)](https://github.com/qui-kong-qi/LexiCode/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/qui-kong-qi/LexiCode?color=2563eb)](https://github.com/qui-kong-qi/LexiCode/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/qui-kong-qi/LexiCode/total?color=0ea5e9)](https://github.com/qui-kong-qi/LexiCode/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-22c55e.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078d4)](https://github.com/qui-kong-qi/LexiCode/releases)

English | [简体中文](README.md)

<a href="https://github.com/qui-kong-qi/LexiCode/releases/latest"><img src="docs/images/social-preview.png" alt="LexiCode — AI programming dictionary for Windows" width="880"></a>

[![demo](docs/images/demo.gif)](docs/images/demo.gif)

**Download / install**: grab a prebuilt package from [Releases](https://github.com/qui-kong-qi/LexiCode/releases/latest): the installer `lexicode-v<version>-windows-x64-setup.exe` (NSIS, per-user install, no admin rights) or the portable `lexicode-v<version>-windows-x64.zip` (extract and run `lexicode.exe`). The latest published release is `v0.3.0` (2026-12-20), with both the installer and the portable zip available; the release assets also include `.sha256` files and `SHA256SUMS.txt` for verification (the `v0.2.0` portable zip remains available). On first run, open **Settings** and paste your API key (or set the `DEEPSEEK_API_KEY` environment variable). Windows 10/11 x64; current release artifacts are unsigned and may trigger a SmartScreen warning — see [docs/SIGNING.md](docs/SIGNING.md).

## Why not a plain translation extension or a chat box?

Plain translation tools translate `getUserById` as one opaque word and chat boxes require switching windows, copying, pasting, and re-explaining context every time. LexiCode chains **capture → split → streaming coding-context explanation → save/speak** into one hotkey press:

| Case | Plain translator / chat box | LexiCode |
| --- | --- | --- |
| `getUserById` | Literal whole-word translation; `get` / `User` / `By` / `Id` stay invisible | Splits roots, then explains them in code context |
| `XMLHttpRequest`, `HTTPServer` | Acronyms get chopped or mistranslated | Keeps acronym boundaries: `XML` / `Http` / `Request`, `HTTP` / `Server` |
| `Vec<T>`, `Option<Vec<T>>` | Generic angle brackets are treated as punctuation and stripped | Preserves generics; strips only a matching outermost `<...>` (`<Vec<T>>` → `Vec<T>`) |
| Capture | Select → copy → switch window → paste | Select → press hotkey; UI Automation first, `Ctrl+C` fallback with clipboard restore |
| Keeping results | Lost when the window closes | Auto/manual add to a SQLite wordbook; CSV / Anki / TXT import-export; TTS |

## Who is it for?

- Developers reading English codebases, error messages, or docs who want a quick term check without leaving the current app.
- Learners who want to understand `camelCase` / `snake_case` / acronym roots and *why* an identifier is named that way.
- Windows users who want hotkey-driven lookup / translation with a wordbook, TTS, and offline dictionary-style use.

## Features

- **Identifier splitting & coding-context explanations**: `camelCase`, `PascalCase`, `snake_case`, `kebab-case`, digit boundaries, acronym boundaries; normalizes surrounding quotes/punctuation; preserves generics.
- **LLM backend**: OpenAI-compatible `/chat/completions`, DeepSeek (`deepseek-flash`) by default; any compatible Base URL / model works. Lookups and sentence translation use **streaming (SSE)**; the non-streaming `explain()` / `explain_text()` functions remain in the library for compatibility and tests. Optional `thinking` flag is sent only to `api.deepseek.com` and retried without it on 400/422.
- **Streaming output (SSE)**: sends `stream: true` with `stream_options: { "include_usage": true }`; parses `data:` lines, `[DONE]`, usage-only final chunks, and in-stream error objects. The result area renders incrementally: a spinner plus 模型思考中… / 模型翻译中… while waiting for the first chunk, then 正在生成… / 正在生成「term」…; after completion the usage line, `lookups` stats, and `lookup_cache` are updated as usual. Save / Re-explain are disabled while streaming; `lookup_seq` discards stale streams after switching terms; a mid-stream error keeps the partial text and shows 生成中断：{e}（已保留已生成的部分内容） without caching or counting it. Requests rejected with 400/422 mentioning `thinking` or `stream_options` are retried once without the offending field.
- **Answer styles**: *Compact* (150–250 words, `max_tokens` capped at 600) and *Detailed* (six sections), with an inline usage line (`input / output tokens`).
- **Sentence translation**: pasting/selecting a sentence switches to text mode (`翻译 / 要点 / 术语说明`), up to 2000 characters, not saved to the wordbook.
- **Query cache & usage stats**: SQLite `lookup_cache` keyed by term + style + model + language + prompt version; cache hits cost 0 tokens; `lookups` records daily/total queries and output tokens.
- **8 explanation languages**: Simplified Chinese, English, Japanese, Korean, French, German, Spanish, Russian (term/identifiers stay as-is).
- **Wordbook**: SQLite, upsert, search, delete, CSV / Anki / TXT import-export (reversible TXT block format).
- **Capture**: Windows UI Automation TextPattern first (500 ms budget, non-blocking), `Ctrl+C` fallback with clipboard restore; selection vs. clipboard is reported.
- **Global hotkey & conflict handling**: configurable hotkey (default `Ctrl+Alt+D`), conflict prompt card with retry / change hotkey, optional whitelist process termination (requires explicit confirmation).
- **TTS**: selectable speech engine — `auto` (online first), `baidu`, `youdao`, or offline `sapi`. Online voices use public Baidu / Youdao HTTP MP3 endpoints played through Windows MCI (`mciSendStringW`), no API key required; `auto` tries Youdao then Baidu for short English terms (≤60 printable ASCII chars) and Baidu for other text; failures fall back through the candidate list to SAPI. SAPI remains PowerShell + `System.Speech`, WAV cache + async `PlaySoundW`, `CREATE_NO_WINDOW`; stop speaks (also stops online playback), cache toggle, speech-engine dropdown, and clear cache (removes top-level `.wav` / `.mp3`).
- **Desktop integration**: tray icon, close-to-tray with working-set trim, start with Windows (HKCU Run), single-instance activation of the existing window, custom icon.
- **Installer & optional code signing**: NSIS installer (per-user install to `%LOCALAPPDATA%\Programs\LexiCode`, Start-menu/desktop shortcuts, HKCU uninstall entry, keeps `%APPDATA%\LexiCode` on uninstall); `release.yml` publishes zip + `-setup.exe` + `.sha256` + `SHA256SUMS.txt` and optionally signs with `signtool` when signing secrets are configured. See [docs/SIGNING.md](docs/SIGNING.md).
- **Appearance & language**: auto/light/dark theme, zh-CN / en-US UI, pin-on-top, fixed-size window, custom data directory with copy migration and env override.

## Screenshots

| Compact answer (with usage line) | Detailed answer | Cache hit (0 tokens) |
| --- | --- | --- |
| ![Compact](docs/images/compact.png) | ![Detailed](docs/images/detailed.png) | ![Cache hit](docs/images/cache-hit.png) |

| Main window (dark) | English UI (light) | Hotkey conflict prompt |
| --- | --- | --- |
| ![Main](docs/images/main-dark.png) | ![English](docs/images/light-en-result.png) | ![Hotkey conflict](docs/images/hotkey-conflict.png) |

Settings page (top / middle / bottom):

![Settings top](docs/images/settings-top.png)
![Settings middle](docs/images/settings-mid.png)
![Settings bottom](docs/images/settings-bottom.png)

Streaming in progress and the speech section of Settings (v0.3):

| Streaming in progress | Settings · Speech section (engine dropdown) |
| --- | --- |
| ![Streaming](docs/images/streaming.png) | ![Speech settings](docs/images/settings-tts.png) |

## Quick start

1. Download the installer (`-setup.exe`) or the portable zip from [Releases](https://github.com/qui-kong-qi/LexiCode/releases/latest); install, or extract the zip and run `lexicode.exe`.
2. Open **Settings → Model & API** and fill in your API key (or set `DEEPSEEK_API_KEY`). Default Base URL: `https://api.deepseek.com`, default model: `deepseek-flash`.
3. Select any word or sentence in another app and press `Ctrl+Alt+D`. The window shows the split/explanation (or translation for sentences); **朗读** speaks, **加入生词本** saves it.

Install with the NSIS package (v0.3.0 and later; `lexicode-v0.3.0-windows-x64-setup.exe` is available on the Releases page): run it; it installs per-user, adds Start-menu/desktop shortcuts, registers an uninstall entry under "Settings → Apps", and keeps `%APPDATA%\LexiCode` on uninstall. Exit LexiCode from the tray before installing or upgrading. Signing is optional and no certificate is configured yet, so the released artifacts are unsigned and may show a SmartScreen warning; certificate setup and local signing are covered in [docs/SIGNING.md](docs/SIGNING.md). Verify downloads against the `.sha256` files / `SHA256SUMS.txt` on the release page.

Build from source (Rust stable + MSVC toolchain on Windows):

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --release --locked
```

`cargo test` is fully offline: no network, no real LLM calls, no API key needed.

To build the installer locally, install NSIS and run `makensis /DVERSION=<version> /DOUTFILE=lexicode-v<version>-windows-x64-setup.exe installer\lexicode.nsi` after `cargo build --release --locked` (see [docs/SIGNING.md](docs/SIGNING.md)).

## Configuration

Settings live in `%APPDATA%\LexiCode\settings.json`; the full field table (19 fields) and JSON example are documented in the [Chinese README](README.md#配置). Main fields:

| Field | Default | Notes |
| --- | --- | --- |
| `api_key` | empty | Or `DEEPSEEK_API_KEY` env fallback (not persisted on save) |
| `base_url` | `https://api.deepseek.com` | Any OpenAI-compatible endpoint |
| `model` | `deepseek-flash` | Model name |
| `max_tokens` | `800` | Compact answers are additionally capped at 600 |
| `temperature` | `0.2` | |
| `answer_style` | `compact` | `compact` / `detailed` |
| `explain_language` | `zh-CN` | 8 languages |
| `ui_language` | `zh-CN` | `zh-CN` / `en-US` |
| `theme` | `auto` | `auto` / `light` / `dark` |
| `hotkey` | `Ctrl+Alt+D` | e.g. `Ctrl+Shift+F9` |
| `data_dir` | empty | Absolute dir override; `LEXICODE_DATA_DIR` wins |
| `tts_cache` | `true` | WAV/MP3 cache under `<data dir>/audio`; `false` forces SAPI and writes no cache |
| `tts_engine` | `auto` | Speech engine: `auto` (online first) / `baidu` / `youdao` / `sapi`; invalid falls back to `auto` |
| `start_with_windows` | `false` | HKCU Run with `--minimized` |
| `pinned` / `fixed_size` | `false` | Window preferences |
| `conflict_processes` | `[]` | Hotkey-conflict whitelist (exe names) |
| `auto_save`, `thinking` | `false` | Auto-save answers; DeepSeek thinking mode |

Data location: `%APPDATA%\LexiCode` by default (`settings.json`, `wordbook.db`, `audio/` with WAV/MP3 caches). Change it in Settings or via `LEXICODE_DATA_DIR`; migration copies the wordbook and audio cache and keeps the old directory.

## Known limitations

- Windows-only; no macOS/Linux support or testing.
- Streaming (SSE) depends on the endpoint; if no trailing usage chunk is returned there is no usage line and the lookup counts as 0 tokens; a mid-stream error keeps the partial text in the UI but does not cache it or count it as completed; total timeout is 120 s.
- UIA capture was verified on Notepad and a few apps on the dev machine, not on a full app matrix (admin windows, Electron, terminals may fall back to `Ctrl+C`).
- Tray icon does not re-register after an Explorer restart (`WM_TASKBARCREATED` not implemented).
- English UI covers main UI strings; backend error messages and tray menu remain Chinese.
- Online voices depend on public Baidu/Youdao HTTP endpoints; endpoint changes, rate limits, or no network fall back to SAPI. `tts_cache = false` forces SAPI (online voices require the cache). Edge TTS is not used (its endpoint's TLS handshake is reset on the dev machine).
- `v0.3.0` is released (2026-12-20): tag `v0.3.0`; CI run 50589684566 and Release run 50589698117 succeeded on GitHub Actions, including the runner NSIS build, checksum, and release steps. Release assets: `lexicode-v0.3.0-windows-x64.zip` (5,550,054 B), `lexicode-v0.3.0-windows-x64-setup.exe` (4,088,154 B), `.sha256` files, and `SHA256SUMS.txt`. The local installer build (4,086,729 B) differs slightly from the runner build; both build fine. Signing is optional and no certificate is configured, so released artifacts are unsigned (SmartScreen warning); the signing path has not been verified with a real certificate.
- No auto-update, MSI, or crash reporting/telemetry.

See [CHANGELOG.md](CHANGELOG.md), [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md), and [docs/SIGNING.md](docs/SIGNING.md) for the complete status, P2 items, and signing details.

## Project status

- **v0.2.0 released** (2026-12-20): `main` at `7e8f80f`; tag `v0.2.0`; Release assets `lexicode-v0.2.0-windows-x64.zip` (5,518,950 B) + `.sha256` (97 B); CI and Release workflows pass on GitHub Actions (runs 50580646101 / 50580631828).
- **v0.3.0 released** (2026-12-20): `main` at `35841e6` (`35841e6d76322939e37dc6bd92fa248ce0f80f3d`); tag `v0.3.0` on the same commit; Release `v0.3.0` published 2026-12-20T06:15:25Z (14:15 Beijing time, not a draft or prerelease): https://github.com/qui-kong-qi/LexiCode/releases/tag/v0.3.0 . Release assets: `lexicode-v0.3.0-windows-x64.zip` (5,550,054 B, SHA-256 `cd0a99e7ecf6aa12c40c71307fca87bd3fab5fb655838fea1948a120d66a2082`), `lexicode-v0.3.0-windows-x64-setup.exe` (4,088,154 B, SHA-256 `76ed4e05c83250c96b731ffa876b0c8c7336d439b7fe65f4f89e86e4c499f8f8`), `.sha256` files (97 B / 103 B), and `SHA256SUMS.txt` (203 B); CI run 50589684566 and Release run 50589698117 succeeded; downloaded assets matched the SHA-256 values. The portable zip's `lexicode.exe` is built by CI on the runner.
- v0.3.0 local checks (2026-12-20): **172 passed = 132 unit + 40 integration**; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release --locked` all green; local release exe **12,187,648 bytes**, built 2026-12-20 13:47:52, SHA-256 `60110C720318D29131FFB2E99596BB53337286B05117FD1CEE42A5D6F747EEFA`, VERSIONINFO `0.3.0` (dev-machine build, not the Release asset).
- v0.3 real-device E2E (2026-12-20): streaming output (first half visible at ~1.5 s plus spinner, done at 4.9 s, usage line and cache working), cache hits, `tts_engine=auto` using the Youdao online voice for `getUserById` (MP3 5,184 B), `tts_engine=baidu` using Baidu for Chinese text (MP3 12,384 B), stop speaking, changing/saving the speech-engine dropdown (`tts_engine=auto` persisted), and no clipping in zh/dark settings. Local installer test: `makensis` built `lexicode-v0.3.0-windows-x64-setup.exe` (4,086,729 B, 2026-12-20 13:54:07); silent install/launch/uninstall verified, `%APPDATA%\LexiCode` kept. The runner-built setup asset (4,088,154 B) differs slightly from the local build (environment/NSIS version difference). See the Chinese README's status section for the authoritative record.
- Signing: no certificate is configured, so the v0.3.0 release artifacts (like v0.2.0) are **unsigned** (SmartScreen warning); the optional signing path (workflow code) has not been verified with a real certificate. See [docs/SIGNING.md](docs/SIGNING.md).

## Contributing

Issues and PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) (the file is in Chinese). Bug reports: include version/commit, Windows version, steps, expected vs. actual, and whether a custom Base URL/model is used; **never paste API keys, `settings.json`, or `wordbook.db`**. Development checks are offline.

If LexiCode helps you, a ⭐ **Star** and sharing it with others help the project get discovered.

## Support this project

Donations are **optional and voluntary** — they never affect the MIT license or any feature. Stars, issues, and sharing are just as valuable. The available channels, setup steps for maintainers (in mainland China the recommended combination is an **Afdian / 爱发电** page plus a **WeChat 赞赏码** QR code), privacy/tax notes, and configuration examples are documented in [docs/DONATE.md](docs/DONATE.md) (in Chinese). `.github/FUNDING.yml` is pre-wired as a commented template; once the maintainer fills in a real URL, GitHub will show the **Sponsor** button on the repository page.

## License

[MIT](LICENSE) © 2026 LexiCode contributors.
