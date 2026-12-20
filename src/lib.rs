//! LexiCode core library.
//!
//! The binary entry point lives in `main.rs`; keeping the domain modules here
//! makes them available to integration tests without starting the GUI.

pub mod app;
pub mod autostart;
pub mod capture;
pub mod conflict;
pub mod hotkey;
pub mod i18n;
pub mod llm;
pub mod settings;
pub mod single_instance;
pub mod term;
pub mod theme;
pub mod tray;
pub mod tts;
pub mod uia;
pub mod wordbook;
