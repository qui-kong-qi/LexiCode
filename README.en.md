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

**Download**: grab `lexicode-v0.2.0-windows-x64.zip` from [Releases](https://github.com/qui-kong-qi/LexiCode/releases/latest), extract it, and run `lexicode.exe`. On first run, open **Settings** and paste your API key (or set the `DEEPSEEK_API_KEY` environment variable). Windows 10/11 x64.

## Why not a plain translation extension or a chat box?

Plain translation tools translate `getUserById` as one opaque word and chat boxes require switching windows, copying, pasting, and re-explaining context every time. LexiCode chains **capture → split → coding-context explanation → save/speak** into one hotkey press:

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
- **LLM backend**: OpenAI-compatible `/chat/completions` (non-streaming), DeepSeek (`deepseek-flash`) by default; any compatible Base URL / model works. Optional `thinking` flag is sent only to `api.deepseek.com` and retried without it on 400/422.
- **Answer styles**: *Compact* (150–250 words, `max_tokens` capped at 600) and *Detailed* (six sections), with an inline usage line (`input / output tokens`).
- **Sentence translation**: pasting/selecting a sentence switches to text mode (`翻译 / 要点 / 术语说明`), up to 2000 characters, not saved to the wordbook.
- **Query cache & usage stats**: SQLite `lookup_cache` keyed by term + style + model + language + prompt version; cache hits cost 0 tokens; `lookups` records daily/total queries and output tokens.
- **8 explanation languages**: Simplified Chinese, English, Japanese, Korean, French, German, Spanish, Russian (term/identifiers stay as-is).
- **Wordbook**: SQLite, upsert, search, delete, CSV / Anki / TXT import-export (reversible TXT block format).
- **Capture**: Windows UI Automation TextPattern first (500 ms budget, non-blocking), `Ctrl+C` fallback with clipboard restore; selection vs. clipboard is reported.
- **Global hotkey & conflict handling**: configurable hotkey (default `Ctrl+Alt+D`), conflict prompt card with retry / change hotkey, optional whitelist process termination (requires explicit confirmation).
- **TTS**: offline Windows SAPI via PowerShell, WAV cache + async `PlaySoundW`, stop button, cache toggle and clear.
- **Desktop integration**: tray icon, close-to-tray with working-set trim, start with Windows (HKCU Run), single-instance activation of the existing window, custom icon.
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

## Quick start

1. Download and extract the zip from [Releases](https://github.com/qui-kong-qi/LexiCode/releases/latest), then run `lexicode.exe`.
2. Open **Settings → Model & API** and fill in your API key (or set `DEEPSEEK_API_KEY`). Default Base URL: `https://api.deepseek.com`, default model: `deepseek-flash`.
3. Select any word or sentence in another app and press `Ctrl+Alt+D`. The window shows the split/explanation (or translation for sentences); **朗读** speaks, **加入生词本** saves it.

Build from source (Rust stable + MSVC toolchain on Windows):

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --release --locked
```

`cargo test` is fully offline: no network, no real LLM calls, no API key needed.

## Configuration

Settings live in `%APPDATA%\LexiCode\settings.json`; the full field table and JSON example are documented in the [Chinese README](README.md#配置). Main fields:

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
| `tts_cache` | `true` | WAV cache under `<data dir>/audio` |
| `start_with_windows` | `false` | HKCU Run with `--minimized` |
| `pinned` / `fixed_size` | `false` | Window preferences |
| `conflict_processes` | `[]` | Hotkey-conflict whitelist (exe names) |
| `auto_save`, `thinking` | `false` | Auto-save answers; DeepSeek thinking mode |

Data location: `%APPDATA%\LexiCode` by default (`settings.json`, `wordbook.db`, `audio/`). Change it in Settings or via `LEXICODE_DATA_DIR`; migration copies the wordbook and audio cache and keeps the old directory.

## Known limitations

- Windows-only; no macOS/Linux support or testing.
- Non-streaming requests (up to 120 s); UIA capture was verified on Notepad and a few apps on the dev machine, not on a full app matrix (admin windows, Electron, terminals may fall back to `Ctrl+C`).
- Tray icon does not re-register after an Explorer restart (`WM_TASKBARCREATED` not implemented).
- English UI covers main UI strings; backend error messages and tray menu remain Chinese.
- No installer, code signing, or auto-update; SmartScreen may warn on first run.
- Edge TTS / online voices are not implemented; SAPI + WAV cache only.

See [CHANGELOG.md](CHANGELOG.md) and [docs/roadmap-v0.2.md](docs/roadmap-v0.2.md) for the complete status and P2 items.

## Project status

- **v0.2.0 released** (2026-12-20): `main` at `7e8f80f`/`fadfbef`/`9cc5b60`; tag `v0.2.0`; Release assets `lexicode-v0.2.0-windows-x64.zip` (5,518,950 B) + `.sha256`; CI and Release workflows pass on GitHub Actions.
- **Tests (local, 2026-12-20)**: **157 passed = 117 unit + 40 integration**; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release --locked` all green; release exe 12,114,944 bytes, SHA-256 `F9F68C9F09B3BCD4026534BE6F24D581DCE32064A927E4CA461137A169A21AC6` (see the Chinese README's status section for the authoritative record).
- Real-device E2E on Windows 11 covered: sentence translation/layout, compact/detailed usage lines, cache hits, en-US explanations, TTS WAV cache/stop, theme & UI language switching, data-dir migration, hotkey-conflict prompt → whitelist confirm → retry, UIA/hotkey capture + clipboard restore, single-instance cases.

## Contributing

Issues and PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) (the file is in Chinese). Bug reports: include version/commit, Windows version, steps, expected vs. actual, and whether a custom Base URL/model is used; **never paste API keys, `settings.json`, or `wordbook.db`**. Development checks are offline.

If LexiCode helps you, a ⭐ **Star** and sharing it with others help the project get discovered.

## License

[MIT](LICENSE) © 2026 LexiCode contributors.
