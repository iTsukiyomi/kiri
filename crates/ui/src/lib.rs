//! egui desktop shell for Kiri.
//!
//! This crate never touches FFmpeg or core storage internals directly;
//! all queries and mutations go through [`kiri_engine::Engine`].

pub mod app;
pub mod dock;
pub mod icons;
pub mod settings_window;
pub mod theme;

pub use app::KiriApp;
pub use icons::{Icon, paint_icon};
pub use theme::{ACCENT_PRESETS, AccentPreset, ThemeTokens, apply_theme, resolve_is_dark};
