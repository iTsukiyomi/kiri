//! Headless CLI entrypoint for Kiri.
//!
//! Stdout is reserved strictly for structured JSON output; logs and help go to stderr.

mod args;
mod exit;

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use args::{BatchSource, CliAction, USAGE, parse_args};
use exit::{EXIT_OK, exit_code_for};
use kiri_engine::{BatchStep, CommandError, CommandResponse, Engine, ErrorCode, read_capped_bytes};
use serde::Serialize;
use serde_json::{Value, json};
use tracing_subscriber::EnvFilter;

/// Maximum JSON input size read from a params file, batch file, or stdin (16 MiB).
const MAX_INPUT_BYTES: u64 = 16 * 1024 * 1024;

fn main() -> ExitCode {
    install_panic_hook();
    init_logging();
    let raw_args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let code = run(&raw_args);
    ExitCode::from(u8::try_from(code).unwrap_or(5))
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("unexpected panic");
        let resp: CommandResponse<Value> = CommandResponse::failure(
            "cli",
            CommandError::new(
                ErrorCode::InternalError,
                format!("internal error: {payload}"),
            ),
        );
        if let Ok(text) = serde_json::to_string_pretty(&resp) {
            let mut stdout = std::io::stdout().lock();
            let _ = writeln!(stdout, "{text}").and_then(|()| stdout.flush());
        }
    }));
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();
}

fn run(raw_args: &[OsString]) -> i32 {
    let action = match parse_args(raw_args) {
        Ok(action) => action,
        Err(msg) => {
            return print_error("cli", ErrorCode::InvalidParams, msg);
        }
    };

    match action {
        CliAction::Help => {
            let mut stderr = std::io::stderr().lock();
            let _ = write!(stderr, "{USAGE}");
            EXIT_OK
        }
        CliAction::List => {
            let engine = Engine::new();
            let payload = json!({
                "ok": true,
                "commands": engine.list_commands(),
            });
            write_json(&payload, EXIT_OK)
        }
        CliAction::Run {
            command,
            params_json,
            params_file,
            project_path,
            save_path,
            settings_path,
        } => run_single(
            &command,
            params_json.as_deref(),
            params_file.as_deref(),
            project_path.as_deref(),
            save_path.as_deref(),
            settings_path.as_deref(),
        ),
        CliAction::Batch {
            source,
            project_path,
            save_path,
            settings_path,
        } => run_batch(
            &source,
            project_path.as_deref(),
            save_path.as_deref(),
            settings_path.as_deref(),
        ),
    }
}

fn build_engine(settings_path: Option<&Path>) -> Engine {
    match settings_path {
        Some(path) => {
            let engine = Engine::with_settings_path(path.to_path_buf());
            if let Some(warning) = engine.settings_warning() {
                tracing::warn!("{warning}");
            }
            engine
        }
        None => Engine::new(),
    }
}

fn run_single(
    command: &str,
    params_json: Option<&str>,
    params_file: Option<&Path>,
    project_path: Option<&Path>,
    save_path: Option<&Path>,
    settings_path: Option<&Path>,
) -> i32 {
    let params = match load_params(params_json, params_file) {
        Ok(value) => value,
        Err(err) => return print_error(command, err.code, err.message),
    };

    let mut engine = build_engine(settings_path);
    if let Some(path) = project_path
        && let Err(err) = engine.open_project(path)
    {
        return print_error("project.open", err.code(), err.to_string());
    }

    let response = engine.execute_envelope(command, &params);
    if !response.ok {
        let code = response
            .error
            .as_ref()
            .map_or(ErrorCode::InternalError, |e| e.code);
        return write_json(&response, exit_code_for(code));
    }

    if let Some(path) = save_path
        && let Err(err) = engine.save_project(path)
    {
        return print_error("project.save", err.code(), err.to_string());
    }

    write_json(&response, EXIT_OK)
}

fn run_batch(
    source: &BatchSource,
    project_path: Option<&Path>,
    save_path: Option<&Path>,
    settings_path: Option<&Path>,
) -> i32 {
    let raw = match read_batch_source(source) {
        Ok(bytes) => bytes,
        Err(err) => return print_error("batch", err.code, err.message),
    };
    let steps: Vec<BatchStep> = match serde_json::from_slice(&raw) {
        Ok(steps) => steps,
        Err(err) => {
            return print_error(
                "batch",
                ErrorCode::InvalidParams,
                format!("invalid batch JSON (expected array of {{command, params}}): {err}"),
            );
        }
    };

    let mut engine = build_engine(settings_path);
    if let Some(path) = project_path
        && let Err(err) = engine.open_project(path)
    {
        return print_error("project.open", err.code(), err.to_string());
    }

    let response = engine.execute_batch(&steps);
    if !response.ok {
        let code = response
            .failed_step
            .and_then(|idx| response.results.get(idx))
            .and_then(|res| res.error.as_ref())
            .map_or(ErrorCode::InternalError, |e| e.code);
        return write_json(&response, exit_code_for(code));
    }

    if let Some(path) = save_path
        && let Err(err) = engine.save_project(path)
    {
        return print_error("project.save", err.code(), err.to_string());
    }

    write_json(&response, EXIT_OK)
}

fn load_params(
    params_json: Option<&str>,
    params_file: Option<&Path>,
) -> Result<Value, CommandError> {
    let bytes = match (params_json, params_file) {
        (Some(raw), None) => raw.as_bytes().to_vec(),
        (None, Some(path)) => {
            read_capped_bytes(path, MAX_INPUT_BYTES).map_err(|err| err.to_command_error())?
        }
        (None, None) => return Ok(json!({})),
        (Some(_), Some(_)) => {
            return Err(CommandError::new(
                ErrorCode::InvalidParams,
                "cannot specify both --params and --params-file",
            ));
        }
    };
    serde_json::from_slice(&bytes).map_err(|err| {
        CommandError::new(
            ErrorCode::InvalidParams,
            format!("invalid params JSON: {err}"),
        )
    })
}

fn read_batch_source(source: &BatchSource) -> Result<Vec<u8>, CommandError> {
    match source {
        BatchSource::File(path) => {
            read_capped_bytes(path, MAX_INPUT_BYTES).map_err(|err| err.to_command_error())
        }
        BatchSource::Stdin => {
            let mut buffer = Vec::new();
            let limit = MAX_INPUT_BYTES.saturating_add(1);
            std::io::stdin()
                .lock()
                .take(limit)
                .read_to_end(&mut buffer)
                .map_err(|err| {
                    CommandError::new(ErrorCode::IoError, format!("failed to read stdin: {err}"))
                })?;
            if u64::try_from(buffer.len()).unwrap_or(u64::MAX) > MAX_INPUT_BYTES {
                return Err(CommandError::new(
                    ErrorCode::InvalidParams,
                    format!("batch stdin exceeded max size of {MAX_INPUT_BYTES} bytes"),
                ));
            }
            Ok(buffer)
        }
    }
}

fn print_error(command: &str, code: ErrorCode, message: impl Into<String>) -> i32 {
    let resp: CommandResponse<Value> =
        CommandResponse::failure(command, CommandError::new(code, message));
    write_json(&resp, exit_code_for(code))
}

fn write_json<T: Serialize>(value: &T, exit_code: i32) -> i32 {
    let serialized = match serde_json::to_string_pretty(value) {
        Ok(text) => text,
        Err(err) => {
            tracing::error!(error = %err, "failed to serialize JSON output");
            return exit_code_for(ErrorCode::InternalError);
        }
    };
    let mut stdout = std::io::stdout().lock();
    if let Err(err) = writeln!(stdout, "{serialized}").and_then(|()| stdout.flush()) {
        tracing::error!(error = %err, "failed to write JSON output to stdout");
        return exit_code_for(ErrorCode::IoError);
    }
    exit_code
}
