#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use kiri_core::{BatchStep, ErrorCode, Tick};
use kiri_engine::{Engine, MAX_PROJECT_FILE_BYTES};
use serde_json::json;

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "kiri-engine-test-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn lists_commands_with_object_json_schemas() {
    let engine = Engine::new();
    let commands = engine.list_commands();
    assert!(!commands.is_empty());

    for cmd in &commands {
        assert!(!cmd.id.is_empty());
        assert!(!cmd.title.is_empty());
        assert_eq!(cmd.params_schema["type"], "object");
        assert_eq!(cmd.result_schema["type"], "object");
    }

    assert!(commands.iter().any(|c| c.id == "app.info"));
    assert!(commands.iter().any(|c| c.id == "project.new"));
    assert!(commands.iter().any(|c| c.id == "frame.render"));
}

#[test]
fn app_info_returns_metadata_without_open_project() {
    let mut engine = Engine::new();
    let resp = engine.execute_envelope("app.info", &json!({}));
    assert!(resp.ok);
    let data = resp.data.unwrap();
    assert_eq!(data["name"], "Kiri");
    assert_eq!(data["license"], "GPL-3.0-or-later");
}

#[test]
fn project_lifecycle_rename_undo_redo_and_render() {
    let mut engine = Engine::new();

    let created = engine.execute_envelope(
        "project.new",
        &json!({ "name": "Draft", "width": 64, "height": 36, "fps_num": 24, "fps_den": 1 }),
    );
    assert!(created.ok);
    let created_data = created.data.unwrap();
    assert_eq!(created_data["name"], "Draft");
    assert_eq!(created_data["width"], 64);
    assert_eq!(created_data["can_undo"], false);

    let renamed = engine.execute_envelope("project.rename", &json!({ "name": "Final Cut?" }));
    assert!(renamed.ok);
    assert_eq!(renamed.data.unwrap()["name"], "Final Cut?");

    let undone = engine.execute_envelope("project.undo", &json!({}));
    assert!(undone.ok);
    let undo_data = undone.data.unwrap();
    assert_eq!(undo_data["applied"], true);
    assert_eq!(undo_data["project"]["name"], "Draft");

    let redone = engine.execute_envelope("project.redo", &json!({}));
    assert!(redone.ok);
    let redo_data = redone.data.unwrap();
    assert_eq!(redo_data["applied"], true);
    assert_eq!(redo_data["project"]["name"], "Final Cut?");

    let rendered = engine.execute_envelope("frame.render", &json!({ "tick": 0 }));
    assert!(rendered.ok);
    let render_data = rendered.data.unwrap();
    assert_eq!(render_data["width"], 64);
    assert_eq!(render_data["height"], 36);
    assert_eq!(render_data["layer_count"], 0);
    assert_eq!(render_data["byte_len"], 64 * 36 * 4);
    assert!(render_data["checksum_fnv1a"].as_str().is_some());

    let buf = engine.render_frame(Tick::ZERO).unwrap();
    assert_eq!(buf.byte_len(), 64 * 36 * 4);
}

#[test]
fn save_and_open_project_roundtrip_atomically() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("nested").join("demo.kiri");

    let mut engine = Engine::new();
    let _ = engine
        .execute("project.new", &json!({ "name": "Saved Edit" }))
        .unwrap();
    let saved = engine.execute_envelope("project.save", &json!({ "path": path }));
    assert!(saved.ok, "save failed: {:?}", saved.error);
    assert!(path.exists());

    // No stray temp files should remain after atomic rename.
    let entries: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1);

    let mut fresh = Engine::new();
    let opened = fresh.execute_envelope("project.open", &json!({ "path": path }));
    assert!(opened.ok);
    assert_eq!(opened.data.unwrap()["name"], "Saved Edit");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_unknown_command_extra_params_and_missing_project() {
    let mut engine = Engine::new();

    let unknown = engine.execute_envelope("does.not.exist", &json!({}));
    assert!(!unknown.ok);
    assert_eq!(unknown.error.unwrap().code, ErrorCode::UnknownCommand);

    let extra = engine.execute_envelope("app.info", &json!({ "bogus": 1 }));
    assert!(!extra.ok);
    assert_eq!(extra.error.unwrap().code, ErrorCode::InvalidParams);

    let no_proj = engine.execute_envelope("project.info", &json!({}));
    assert!(!no_proj.ok);
    assert_eq!(no_proj.error.unwrap().code, ErrorCode::ProjectNotFound);
}

#[test]
fn rejects_corrupt_and_oversized_project_files() {
    let dir = temp_dir("hostile");
    let corrupt = dir.join("corrupt.kiri");
    fs::write(&corrupt, "{ not json").unwrap();

    let mut engine = Engine::new();
    let err = engine.execute_envelope("project.open", &json!({ "path": corrupt }));
    assert!(!err.ok);
    assert_eq!(err.error.unwrap().code, ErrorCode::InvalidParams);

    let huge = dir.join("huge.kiri");
    let file = fs::File::create(&huge).unwrap();
    file.set_len(MAX_PROJECT_FILE_BYTES + 1).unwrap();
    drop(file);

    let huge_err = engine.execute_envelope("project.open", &json!({ "path": huge }));
    assert!(!huge_err.ok);
    assert_eq!(huge_err.error.unwrap().code, ErrorCode::InvalidParams);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn batch_executes_in_order_and_stops_on_first_error() {
    let mut engine = Engine::new();
    let steps = vec![
        BatchStep {
            command: "project.new".into(),
            params: json!({ "name": "Batch One" }),
        },
        BatchStep {
            command: "project.rename".into(),
            params: json!({ "name": "Batch Two" }),
        },
        BatchStep {
            command: "unknown.cmd".into(),
            params: json!({}),
        },
        BatchStep {
            command: "project.rename".into(),
            params: json!({ "name": "Should Never Run" }),
        },
    ];

    let batch = engine.execute_batch(&steps);
    assert!(!batch.ok);
    assert_eq!(batch.total_steps, 4);
    assert_eq!(batch.completed_steps, 2);
    assert_eq!(batch.failed_step, Some(2));
    assert_eq!(batch.results.len(), 3);
    assert_eq!(
        batch.results[2].error.as_ref().unwrap().code,
        ErrorCode::UnknownCommand
    );

    let info = engine.project_summary().unwrap();
    assert_eq!(info.name, "Batch Two");
}

#[test]
fn noop_rename_does_not_bump_revision_or_push_undo() {
    let mut engine = Engine::new();
    let _ = engine
        .execute("project.new", &json!({ "name": "Same" }))
        .unwrap();
    let resp = engine.execute_envelope("project.rename", &json!({ "name": "  Same  " }));
    assert!(resp.ok);
    let data = resp.data.unwrap();
    assert_eq!(data["revision"], 0);
    assert_eq!(data["can_undo"], false);
}
