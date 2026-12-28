//! Logging initialization and non-panicking crash/panic hook for Kiri.
//!
//! Note: Windows release builds use `windows_subsystem = "windows"`, so stderr is
//! visible only when launched from a shell with redirected stderr or in debug builds.

use std::io::Write;
use std::panic::PanicHookInfo;

use tracing_subscriber::EnvFilter;

/// Default log filter when `RUST_LOG` is unset.
pub const DEFAULT_LOG_FILTER: &str = "info,wgpu_core=warn,wgpu_hal=warn,naga=warn";

/// Initializes structured logging to stderr.
///
/// Safe to call more than once; ignores already-initialized global subscriber errors.
pub fn init_logging() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(true)
        .try_init();
}

/// Installs a global panic hook that writes diagnostics directly to stderr.
///
/// Deliberately avoids calling `tracing` or `std::thread::current()` inside the
/// hook to prevent re-entrancy deadlocks or double panics during TLS teardown.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let report = format_panic_report(info);
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{report}");
        let _ = stderr.flush();
    }));
}

/// Formats a concise diagnostic message for a panic event.
#[must_use]
pub fn format_panic_report(info: &PanicHookInfo<'_>) -> String {
    let payload = info
        .payload()
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown panic payload");
    let location = info.location().map_or_else(
        || "unknown location".to_owned(),
        |loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()),
    );
    format!("Kiri encountered an unexpected error at {location}: {payload}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn init_logging_is_idempotent() {
        init_logging();
        init_logging();
    }
}
