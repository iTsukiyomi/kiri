#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_kiri-cli")
}

fn temp_dir(label: &str) -> PathBuf {
    let seq = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "kiri-cli-test-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn list_outputs_valid_json_with_schemas() {
    let output = Command::new(cli_bin()).arg("list").output().unwrap();
    assert_eq!(output.status.code(), Some(0));

    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], true);
    let commands = json["commands"].as_array().unwrap();
    assert!(commands.iter().any(|c| c["id"] == "app.info"));
    assert!(
        commands
            .iter()
            .all(|c| c["params_schema"]["type"] == "object")
    );
}

#[test]
fn run_creates_saves_queries_and_renders_headlessly() {
    let dir = temp_dir("run");
    let project_path = dir.join("demo.kiri");

    let create = Command::new(cli_bin())
        .args([
            "run",
            "project.new",
            "--params",
            r#"{"name":"CLI Edit","width":32,"height":18}"#,
            "--save",
            project_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(create.status.code(), Some(0));
    let created: Value = serde_json::from_slice(&create.stdout).unwrap();
    assert_eq!(created["ok"], true);
    assert_eq!(created["data"]["name"], "CLI Edit");

    let render = Command::new(cli_bin())
        .args([
            "run",
            "frame.render",
            "--project",
            project_path.to_str().unwrap(),
            "--params",
            r#"{"tick":0}"#,
        ])
        .output()
        .unwrap();
    assert_eq!(render.status.code(), Some(0));
    let rendered: Value = serde_json::from_slice(&render.stdout).unwrap();
    assert_eq!(rendered["ok"], true);
    assert_eq!(rendered["data"]["byte_len"], 32 * 18 * 4);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn returns_meaningful_exit_codes_for_errors() {
    let unknown = Command::new(cli_bin())
        .args(["run", "nope.command"])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(3));
    let unknown_json: Value = serde_json::from_slice(&unknown.stdout).unwrap();
    assert_eq!(unknown_json["error"]["code"], "UNKNOWN_COMMAND");

    let bad_json = Command::new(cli_bin())
        .args(["run", "app.info", "--params", "{broken"])
        .output()
        .unwrap();
    assert_eq!(bad_json.status.code(), Some(2));
    let bad_json_val: Value = serde_json::from_slice(&bad_json.stdout).unwrap();
    assert_eq!(bad_json_val["error"]["code"], "INVALID_PARAMS");

    let missing_file = Command::new(cli_bin())
        .args([
            "run",
            "project.info",
            "--project",
            "definitely_missing_kiri_file.kiri",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_file.status.code(), Some(4));
    let missing_json: Value = serde_json::from_slice(&missing_file.stdout).unwrap();
    assert_eq!(missing_json["error"]["code"], "PROJECT_NOT_FOUND");
}

#[test]
fn batch_runs_in_order_and_stops_on_first_error() {
    let dir = temp_dir("batch");
    let project_path = dir.join("batch.kiri");

    let ok_batch = serde_json::json!([
        { "command": "project.new", "params": { "name": "Step A" } },
        { "command": "project.rename", "params": { "name": "Step B" } },
        { "command": "frame.render", "params": { "tick": 0 } }
    ]);
    let batch_file = dir.join("ok.json");
    fs::write(&batch_file, ok_batch.to_string()).unwrap();

    let out_ok = Command::new(cli_bin())
        .args([
            "batch",
            batch_file.to_str().unwrap(),
            "--save",
            project_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out_ok.status.code(), Some(0));
    let ok_json: Value = serde_json::from_slice(&out_ok.stdout).unwrap();
    assert_eq!(ok_json["ok"], true);
    assert_eq!(ok_json["completed_steps"], 3);

    // Pipe failing batch via stdin.
    let failing = serde_json::json!([
        { "command": "project.info" },
        { "command": "does.not.exist" },
        { "command": "project.rename", "params": { "name": "Never" } }
    ]);
    let mut child = Command::new(cli_bin())
        .args(["batch", "-", "--project", project_path.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(failing.to_string().as_bytes())
        .unwrap();
    drop(child.stdin.take());
    let out_fail = child.wait_with_output().unwrap();
    assert_eq!(out_fail.status.code(), Some(3));
    let fail_json: Value = serde_json::from_slice(&out_fail.stdout).unwrap();
    assert_eq!(fail_json["ok"], false);
    assert_eq!(fail_json["completed_steps"], 1);
    assert_eq!(fail_json["failed_step"], 1);

    let _ = fs::remove_dir_all(&dir);
}
