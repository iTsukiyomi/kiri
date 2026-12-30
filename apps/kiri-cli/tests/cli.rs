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
    assert!(commands.iter().any(|c| c["id"] == "history.list"));
    assert!(commands.iter().any(|c| c["id"] == "shortcuts.set"));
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

#[test]
fn settings_survive_cli_restart_and_corrupt_file_falls_back() {
    let dir = temp_dir("settings");
    let settings_path = dir.join("settings.json");
    let settings_arg = settings_path.to_str().unwrap();

    let set = Command::new(cli_bin())
        .args([
            "run",
            "settings.set",
            "--settings",
            settings_arg,
            "--params",
            r##"{"theme":"system","accent_color":"#6366f1","ui_scale":1.5}"##,
        ])
        .output()
        .unwrap();
    assert_eq!(set.status.code(), Some(0));
    let set_json: Value = serde_json::from_slice(&set.stdout).unwrap();
    assert_eq!(set_json["ok"], true);
    assert_eq!(set_json["data"]["theme"], "system");

    let get = Command::new(cli_bin())
        .args(["run", "settings.get", "--settings", settings_arg])
        .output()
        .unwrap();
    assert_eq!(get.status.code(), Some(0));
    let get_json: Value = serde_json::from_slice(&get.stdout).unwrap();
    assert_eq!(get_json["data"]["accent_color"], "#6366f1");
    assert_eq!(get_json["data"]["ui_scale"], 1.5);

    // Corrupt settings file must not crash and must return defaults with exit 0.
    let corrupt_path = dir.join("corrupt.json");
    fs::write(&corrupt_path, "{corrupt").unwrap();
    let corrupt = Command::new(cli_bin())
        .args([
            "run",
            "settings.get",
            "--settings",
            corrupt_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(corrupt.status.code(), Some(0));
    let corrupt_json: Value = serde_json::from_slice(&corrupt.stdout).unwrap();
    assert_eq!(corrupt_json["ok"], true);
    assert_eq!(corrupt_json["data"]["theme"], "dark");
    assert_eq!(corrupt_json["data"]["accent_color"], "#35b5b0");
    assert_eq!(corrupt_json["data"]["ui_scale"], 1.0);
    assert!(!corrupt.stderr.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn layout_reset_command_works_headlessly() {
    let dir = temp_dir("layout-cli");
    let settings_path = dir.join("settings.json");
    let settings_arg = settings_path.to_str().unwrap();

    let custom = r#"{"layout":{"kind":"tabs","active":0,"children":[{"kind":"pane","panel":"media"},{"kind":"pane","panel":"viewer"},{"kind":"pane","panel":"inspector"},{"kind":"pane","panel":"history"},{"kind":"pane","panel":"timeline"}]}}"#;
    let set = Command::new(cli_bin())
        .args([
            "run",
            "layout.set",
            "--settings",
            settings_arg,
            "--params",
            custom,
        ])
        .output()
        .unwrap();
    assert_eq!(set.status.code(), Some(0));
    let set_json: Value = serde_json::from_slice(&set.stdout).unwrap();
    assert_eq!(set_json["data"]["kind"], "tabs");

    let reset = Command::new(cli_bin())
        .args(["run", "layout.reset", "--settings", settings_arg])
        .output()
        .unwrap();
    assert_eq!(reset.status.code(), Some(0));
    let reset_json: Value = serde_json::from_slice(&reset.stdout).unwrap();
    assert_eq!(reset_json["data"]["kind"], "split");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn history_and_shortcuts_commands_work_headlessly() {
    let dir = temp_dir("history-shortcuts-cli");
    let settings_path = dir.join("settings.json");
    let settings_arg = settings_path.to_str().unwrap();

    // Batch creates a project, renames twice, lists history, and jumps back to index 1.
    let batch = serde_json::json!([
        { "command": "project.new", "params": { "name": "H0" } },
        { "command": "project.rename", "params": { "name": "H1" } },
        { "command": "project.rename", "params": { "name": "H2" } },
        { "command": "history.list" },
        { "command": "history.jump", "params": { "index": 1 } }
    ]);
    let batch_file = dir.join("hist.json");
    fs::write(&batch_file, batch.to_string()).unwrap();

    let out = Command::new(cli_bin())
        .args(["batch", batch_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["results"][3]["data"]["total_steps"], 3);
    assert_eq!(json["results"][4]["data"]["project"]["name"], "H1");

    // Rebind ui.about to Ctrl+K via CLI, verify conflict warning and persistence, then reset.
    let set = Command::new(cli_bin())
        .args([
            "run",
            "shortcuts.set",
            "--settings",
            settings_arg,
            "--params",
            r#"{"command_id":"ui.about","binding":"Ctrl+K"}"#,
        ])
        .output()
        .unwrap();
    assert_eq!(set.status.code(), Some(0));
    let set_json: Value = serde_json::from_slice(&set.stdout).unwrap();
    assert_eq!(set_json["data"]["conflicts"][0]["binding"], "Ctrl+K");

    let list = Command::new(cli_bin())
        .args(["run", "shortcuts.list", "--settings", settings_arg])
        .output()
        .unwrap();
    assert_eq!(list.status.code(), Some(0));
    let list_json: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list_json["data"]["conflicts"].as_array().unwrap().len(), 1);

    let reset = Command::new(cli_bin())
        .args(["run", "shortcuts.reset", "--settings", settings_arg])
        .output()
        .unwrap();
    assert_eq!(reset.status.code(), Some(0));
    let reset_json: Value = serde_json::from_slice(&reset.stdout).unwrap();
    assert!(
        reset_json["data"]["conflicts"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn autosave_recovery_and_sequence_clip_work_via_cli() {
    let dir = temp_dir("step04-cli");
    let settings_path = dir.join("settings.json");
    let settings_arg = settings_path.to_str().unwrap();

    // Create project + add edit + autosave WITHOUT saving project file.
    let batch = serde_json::json!([
        { "command": "project.new", "params": { "name": "Crash Test" } },
        { "command": "project.rename", "params": { "name": "Before Kill" } },
        { "command": "clip.add", "params": {
            "track_id": "seq-1-v1",
            "name": "Clip A",
            "source_id": "media-1",
            "start_ticks": 0,
            "duration_ticks": 254_016_000_000_i64
        }},
        { "command": "autosave.run" }
    ]);
    let batch_file = dir.join("edit.json");
    fs::write(&batch_file, batch.to_string()).unwrap();

    let out = Command::new(cli_bin())
        .args([
            "batch",
            batch_file.to_str().unwrap(),
            "--settings",
            settings_arg,
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let batch_json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let project_id = batch_json["results"][0]["data"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // A brand-new CLI process discovers and recovers the unsaved journal.
    let list = Command::new(cli_bin())
        .args(["run", "recovery.list", "--settings", settings_arg])
        .output()
        .unwrap();
    assert_eq!(list.status.code(), Some(0));
    let list_json: Value = serde_json::from_slice(&list.stdout).unwrap();
    let candidates = list_json["data"]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["project_id"], project_id);

    let saved_path = dir.join("recovered.kiri");
    let recover = Command::new(cli_bin())
        .args([
            "run",
            "recovery.recover",
            "--settings",
            settings_arg,
            "--params",
            &serde_json::json!({ "project_id": project_id }).to_string(),
            "--save",
            saved_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(recover.status.code(), Some(0));
    let rec_json: Value = serde_json::from_slice(&recover.stdout).unwrap();
    assert_eq!(rec_json["data"]["project"]["name"], "Before Kill");
    assert_eq!(rec_json["data"]["project"]["clip_count"], 1);
    assert!(saved_path.exists());

    // Journal was cleared by save, so recovery.list is now empty.
    let after = Command::new(cli_bin())
        .args(["run", "recovery.list", "--settings", settings_arg])
        .output()
        .unwrap();
    let after_json: Value = serde_json::from_slice(&after.stdout).unwrap();
    assert!(
        after_json["data"]["candidates"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn media_probe_import_bins_and_thumbnail_cache_work_via_cli() {
    let ffmpeg = kiri_engine::resolve_media_tool("ffmpeg");
    if Command::new(&ffmpeg).arg("-version").output().is_err() {
        return;
    }
    let dir = temp_dir("media_cli");
    let settings_path = dir.join("settings.json");
    let project_path = dir.join("lib.kiri");
    let still_path = dir.join("still.png");
    let broken_path = dir.join("corrupt.mp4");
    fs::write(&broken_path, b"broken bytes").unwrap();

    let status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=#5a92e8:s=64x36:d=1",
            "-frames:v",
            "1",
        ])
        .arg(&still_path)
        .status()
        .unwrap();
    assert!(status.success());

    let batch_steps = serde_json::json!([
        { "command": "project.new", "params": { "name": "CLI Library" } },
        { "command": "bin.create", "params": { "name": "Stills" } },
        { "command": "settings.set", "params": { "thumbnail_cache_mb": 64 } },
        {
            "command": "media.import",
            "params": {
                "paths": [still_path.to_str().unwrap(), broken_path.to_str().unwrap()]
            }
        }
    ]);
    let batch_file = dir.join("batch.json");
    fs::write(&batch_file, serde_json::to_vec(&batch_steps).unwrap()).unwrap();

    let out = Command::new(cli_bin())
        .args([
            "batch",
            batch_file.to_str().unwrap(),
            "--settings",
            settings_path.to_str().unwrap(),
            "--save",
            project_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["results"][3]["data"]["total_imported"], 1);
    assert_eq!(json["results"][3]["data"]["total_failed"], 1);

    let list_out = Command::new(cli_bin())
        .args([
            "run",
            "media.list",
            "--project",
            project_path.to_str().unwrap(),
            "--settings",
            settings_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(list_out.status.code(), Some(0));
    let list_json: Value = serde_json::from_slice(&list_out.stdout).unwrap();
    assert_eq!(list_json["data"]["total_count"], 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn viewer_load_step_zoom_and_frame_decode_work_via_cli() {
    let ffmpeg = kiri_engine::resolve_media_tool("ffmpeg");
    if Command::new(&ffmpeg).arg("-version").output().is_err() {
        return;
    }
    let dir = temp_dir("viewer_cli");
    let settings_path = dir.join("settings.json");
    let clip_path = dir.join("clip2997.mp4");
    let status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "smptebars=duration=0.5:size=128x72:rate=30000/1001",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&clip_path)
        .status()
        .unwrap();
    assert!(status.success());

    let batch_steps = serde_json::json!([
        { "command": "settings.set", "params": { "playback_resolution": "quarter" } },
        { "command": "viewer.load", "params": { "path": clip_path.to_str().unwrap() } },
        { "command": "viewer.step", "params": { "frames": 4 } },
        { "command": "viewer.set_zoom", "params": { "mode": "zoom", "factor": 1.5 } },
        { "command": "viewer.frame", "params": { "frame": 4 } }
    ]);
    let batch_file = dir.join("viewer_batch.json");
    fs::write(&batch_file, serde_json::to_vec(&batch_steps).unwrap()).unwrap();

    let out = Command::new(cli_bin())
        .args([
            "batch",
            batch_file.to_str().unwrap(),
            "--settings",
            settings_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["results"][2]["data"]["current_frame_index"], 4);
    assert_eq!(json["results"][4]["data"]["width"], 32);
    assert_eq!(json["results"][4]["data"]["height"], 18);
    assert_eq!(json["results"][4]["data"]["resolution"], "quarter");

    let _ = fs::remove_dir_all(&dir);
}
