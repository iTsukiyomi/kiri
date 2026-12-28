//! egui desktop shell for Kiri.
//!
//! This crate never touches FFmpeg or core storage internals directly;
//! all queries and mutations go through [`kiri_engine::Engine`].

pub mod app;
pub mod icons;
pub mod theme;

pub use app::KiriApp;
pub use icons::{Icon, paint_icon};
pub use theme::{ThemeTokens, apply_theme};
