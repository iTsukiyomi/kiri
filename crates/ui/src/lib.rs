//! egui desktop shell for Kiri.
//!
//! This crate never touches FFmpeg or core storage internals directly;
//! all queries and mutations go through [`kiri_engine::Engine`].

pub mod app;
pub mod command_palette;
pub mod dock;
pub mod history_panel;
pub mod icons;
pub mod inspector_panel;
pub mod media_panel;
pub mod project_dialogs;
pub mod settings_window;
pub mod shortcuts;
pub mod theme;
pub mod viewer_gpu;
pub mod viewer_panel;
pub mod welcome;

pub use app::KiriApp;
pub use icons::{Icon, paint_icon};
pub use theme::{ACCENT_PRESETS, AccentPreset, ThemeTokens, apply_theme, resolve_is_dark};
