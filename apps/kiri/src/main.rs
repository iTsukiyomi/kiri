#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Kiri native window entrypoint.

mod diagnostics;

use std::process::ExitCode;

use eframe::{NativeOptions, Renderer};
use kiri_engine::{APP_NAME, Engine, default_settings_path};
use kiri_ui::KiriApp;
use kiri_ui::theme::{DEFAULT_WINDOW_SIZE, MIN_WINDOW_SIZE};

fn main() -> ExitCode {
    diagnostics::init_logging();
    diagnostics::install_panic_hook();

    tracing::info!(
        app = APP_NAME,
        version = env!("CARGO_PKG_VERSION"),
        "starting Kiri"
    );

    let engine = match default_settings_path() {
        Some(path) => {
            let engine = Engine::with_settings_path(path);
            if let Some(warning) = engine.settings_warning() {
                tracing::warn!("{warning}");
            }
            engine
        }
        None => {
            tracing::warn!(
                "could not resolve per-user settings directory; using in-memory defaults"
            );
            Engine::new()
        }
    };

    let options = NativeOptions {
        renderer: Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size(DEFAULT_WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE),
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            Ok(Box::new(KiriApp::new_with_wgpu(
                &cc.egui_ctx,
                cc.wgpu_render_state.as_ref(),
                engine,
            )))
        }),
    );

    match result {
        Ok(()) => {
            tracing::info!("Kiri closed cleanly");
            ExitCode::SUCCESS
        }
        Err(err) => {
            tracing::error!(error = %err, "failed to run Kiri window");
            ExitCode::FAILURE
        }
    }
}
