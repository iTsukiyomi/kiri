//! Zero-dependency argument parser for `kiri-cli` supporting non-UTF-8 file paths.

use std::ffi::OsString;
use std::path::PathBuf;

/// Parsed CLI invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Help,
    List,
    Run {
        command: String,
        params_json: Option<String>,
        params_file: Option<PathBuf>,
        project_path: Option<PathBuf>,
        save_path: Option<PathBuf>,
        settings_path: Option<PathBuf>,
    },
    Batch {
        source: BatchSource,
        project_path: Option<PathBuf>,
        save_path: Option<PathBuf>,
        settings_path: Option<PathBuf>,
    },
}

/// Input source for `kiri-cli batch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchSource {
    Stdin,
    File(PathBuf),
}

/// Usage text printed to stderr for `--help` / `-h` so stdout remains strictly JSON.
pub const USAGE: &str = "\
Usage:
  kiri-cli list
  kiri-cli run <command> [--params <json> | --params-file <path>] [--project <path>] [--save <path>] [--settings <path>]
  kiri-cli batch <file | -> [--project <path>] [--save <path>] [--settings <path>]

Help output is written to stderr so stdout stays strictly JSON.
";

/// Parses command-line OS arguments (excluding `argv[0]`).
///
/// # Errors
/// Returns a human-readable error message when flags, encoding, or arguments are invalid.
pub fn parse_args(args: &[OsString]) -> Result<CliAction, String> {
    let Some(subcommand_os) = args.first() else {
        return Err("missing subcommand (expected 'list', 'run', or 'batch')".into());
    };
    let subcommand = require_utf8(subcommand_os, "subcommand")?;

    match subcommand {
        "-h" | "--help" | "help" => {
            if args.len() > 1 {
                return Err(format!(
                    "unexpected argument '{}' for '{subcommand}'",
                    args[1].to_string_lossy()
                ));
            }
            Ok(CliAction::Help)
        }
        "list" => {
            if args.len() > 1 {
                return Err(format!(
                    "unexpected argument '{}' for 'list'",
                    args[1].to_string_lossy()
                ));
            }
            Ok(CliAction::List)
        }
        "run" => parse_run(&args[1..]),
        "batch" => parse_batch(&args[1..]),
        other => Err(format!(
            "unknown subcommand '{other}' (expected 'list', 'run', or 'batch')"
        )),
    }
}

fn parse_run(args: &[OsString]) -> Result<CliAction, String> {
    let Some(command_os) = args.first() else {
        return Err("'run' requires a <command> argument".into());
    };
    let command = require_utf8(command_os, "command name")?;
    if command.starts_with('-') {
        return Err(format!("expected command name before option '{command}'"));
    }

    let mut params_json = None;
    let mut params_file = None;
    let mut project_path = None;
    let mut save_path = None;
    let mut settings_path = None;
    let mut i = 1_usize;

    while i < args.len() {
        let flag = require_utf8(&args[i], "option")?;
        match flag {
            "--params" => {
                if params_json.is_some() {
                    return Err("duplicate option '--params'".into());
                }
                if params_file.is_some() {
                    return Err("cannot specify both --params and --params-file".into());
                }
                let raw = take_os_value(args, &mut i, "--params")?;
                params_json = Some(require_utf8(&raw, "--params value")?.to_owned());
            }
            "--params-file" => {
                if params_file.is_some() {
                    return Err("duplicate option '--params-file'".into());
                }
                if params_json.is_some() {
                    return Err("cannot specify both --params and --params-file".into());
                }
                params_file = Some(PathBuf::from(take_os_value(args, &mut i, "--params-file")?));
            }
            "--project" => {
                if project_path.is_some() {
                    return Err("duplicate option '--project'".into());
                }
                project_path = Some(PathBuf::from(take_os_value(args, &mut i, "--project")?));
            }
            "--save" => {
                if save_path.is_some() {
                    return Err("duplicate option '--save'".into());
                }
                save_path = Some(PathBuf::from(take_os_value(args, &mut i, "--save")?));
            }
            "--settings" => {
                if settings_path.is_some() {
                    return Err("duplicate option '--settings'".into());
                }
                settings_path = Some(PathBuf::from(take_os_value(args, &mut i, "--settings")?));
            }
            other => return Err(format!("unknown option '{other}' for 'run'")),
        }
        i += 1;
    }

    Ok(CliAction::Run {
        command: command.to_owned(),
        params_json,
        params_file,
        project_path,
        save_path,
        settings_path,
    })
}

fn parse_batch(args: &[OsString]) -> Result<CliAction, String> {
    let Some(source_os) = args.first() else {
        return Err("'batch' requires a <file | -> argument".into());
    };
    if let Some(source_str) = source_os.to_str()
        && source_str.starts_with('-')
        && source_str != "-"
    {
        return Err(format!(
            "expected batch file path or '-' before '{source_str}'"
        ));
    }

    let source = if source_os == "-" {
        BatchSource::Stdin
    } else {
        BatchSource::File(PathBuf::from(source_os))
    };

    let mut project_path = None;
    let mut save_path = None;
    let mut settings_path = None;
    let mut i = 1_usize;

    while i < args.len() {
        match require_utf8(&args[i], "option")? {
            "--project" => {
                if project_path.is_some() {
                    return Err("duplicate option '--project'".into());
                }
                project_path = Some(PathBuf::from(take_os_value(args, &mut i, "--project")?));
            }
            "--save" => {
                if save_path.is_some() {
                    return Err("duplicate option '--save'".into());
                }
                save_path = Some(PathBuf::from(take_os_value(args, &mut i, "--save")?));
            }
            "--settings" => {
                if settings_path.is_some() {
                    return Err("duplicate option '--settings'".into());
                }
                settings_path = Some(PathBuf::from(take_os_value(args, &mut i, "--settings")?));
            }
            other => return Err(format!("unknown option '{other}' for 'batch'")),
        }
        i += 1;
    }

    Ok(CliAction::Batch {
        source,
        project_path,
        save_path,
        settings_path,
    })
}

fn take_os_value(args: &[OsString], index: &mut usize, flag: &str) -> Result<OsString, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("option '{flag}' requires a value"))
}

fn require_utf8<'a>(value: &'a OsString, label: &str) -> Result<&'a str, String> {
    value
        .to_str()
        .ok_or_else(|| format!("{label} must be valid UTF-8"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn parses_list_run_and_batch() {
        assert_eq!(parse_args(&s(&["list"])).unwrap(), CliAction::List);
        assert_eq!(
            parse_args(&s(&[
                "run",
                "project.new",
                "--params",
                r#"{"name":"Demo"}"#,
                "--save",
                "out.kiri"
            ]))
            .unwrap(),
            CliAction::Run {
                command: "project.new".into(),
                params_json: Some(r#"{"name":"Demo"}"#.into()),
                params_file: None,
                project_path: None,
                save_path: Some(PathBuf::from("out.kiri")),
                settings_path: None,
            }
        );
        assert_eq!(
            parse_args(&s(&["batch", "-", "--project", "in.kiri"])).unwrap(),
            CliAction::Batch {
                source: BatchSource::Stdin,
                project_path: Some(PathBuf::from("in.kiri")),
                save_path: None,
                settings_path: None,
            }
        );
        assert_eq!(
            parse_args(&s(&["run", "settings.get", "--settings", "s.json"])).unwrap(),
            CliAction::Run {
                command: "settings.get".into(),
                params_json: None,
                params_file: None,
                project_path: None,
                save_path: None,
                settings_path: Some(PathBuf::from("s.json")),
            }
        );
    }

    #[test]
    fn rejects_conflicting_duplicate_or_missing_options() {
        assert!(parse_args(&s(&[])).is_err());
        assert!(parse_args(&s(&["run"])).is_err());
        assert!(parse_args(&s(&["help", "extra"])).is_err());
        assert!(
            parse_args(&s(&[
                "run",
                "app.info",
                "--params",
                "{}",
                "--params-file",
                "p.json"
            ]))
            .is_err()
        );
        assert!(parse_args(&s(&["run", "app.info", "--params", "{}", "--params", "{}"])).is_err());
        assert!(
            parse_args(&s(&[
                "batch",
                "-",
                "--project",
                "a.kiri",
                "--project",
                "b.kiri"
            ]))
            .is_err()
        );
        assert!(parse_args(&s(&["run", "app.info", "--params"])).is_err());
        assert!(parse_args(&s(&["batch", "--project", "a.kiri"])).is_err());
    }
}
