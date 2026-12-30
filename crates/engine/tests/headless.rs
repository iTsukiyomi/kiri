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

#[test]
fn settings_persist_across_restart_and_reset() {
    let dir = temp_dir("settings-persist");
    let settings_path = dir.join("config").join("settings.json");

    let mut engine = Engine::with_settings_path(settings_path.clone());
    assert!(engine.settings_warning().is_none());

    let updated = engine.execute_envelope(
        "settings.set",
        &json!({
            "theme": "light",
            "editor_theme": "basalt",
            "accent_color": "#3B82F6",
            "ui_scale": 1.25
        }),
    );
    assert!(updated.ok, "settings.set failed: {:?}", updated.error);
    let data = updated.data.unwrap();
    assert_eq!(data["schema_version"], 1);
    assert_eq!(data["theme"], "light");
    assert_eq!(data["editor_theme"], "basalt");
    assert_eq!(data["accent_color"], "#3b82f6");
    assert_eq!(data["ui_scale"], 1.25);

    // No stray temp files should remain after atomic save.
    let entries: Vec<_> = fs::read_dir(settings_path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1);

    // Simulate restart with a fresh engine pointing at the same file.
    let mut restarted = Engine::with_settings_path(settings_path.clone());
    assert!(restarted.settings_warning().is_none());
    let loaded = restarted.execute_envelope("settings.get", &json!({}));
    assert!(loaded.ok);
    let loaded_data = loaded.data.unwrap();
    assert_eq!(loaded_data["theme"], "light");
    assert_eq!(loaded_data["accent_color"], "#3b82f6");
    assert_eq!(loaded_data["ui_scale"], 1.25);

    // Reset restores defaults and persists.
    let reset = restarted.execute_envelope("settings.reset", &json!({}));
    assert!(reset.ok);
    let reset_data = reset.data.unwrap();
    assert_eq!(reset_data["theme"], "dark");
    assert_eq!(reset_data["accent_color"], "#35b5b0");
    assert_eq!(reset_data["ui_scale"], 1.0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_oversized_and_wrong_version_settings_fall_back_to_defaults() {
    let dir = temp_dir("settings-corrupt");

    let cases: [(&str, &str); 3] = [
        ("corrupt.json", "{ broken json"),
        (
            "wrong_version.json",
            r##"{"schema_version":99,"theme":"light","accent_color":"#35b5b0","ui_scale":1.0,"layout":{"kind":"pane","panel":"viewer"}}"##,
        ),
        (
            "invalid_scale.json",
            r##"{"schema_version":1,"theme":"dark","accent_color":"#35b5b0","ui_scale":9.0,"layout":{"kind":"pane","panel":"viewer"}}"##,
        ),
    ];

    for (name, content) in cases {
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        let engine = Engine::with_settings_path(path.clone());
        assert!(
            engine.settings_warning().is_some(),
            "expected warning for {name}"
        );
        assert_eq!(engine.settings().theme, kiri_engine::ThemeMode::Dark);
        assert_eq!(engine.settings().accent_color.as_str(), "#35b5b0");
        assert!((engine.settings().ui_scale - 1.0).abs() < f32::EPSILON);
        // Corrupt file must not be silently overwritten on load.
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
    }

    let huge = dir.join("huge.json");
    let file = fs::File::create(&huge).unwrap();
    file.set_len(kiri_engine::MAX_SETTINGS_FILE_BYTES + 1)
        .unwrap();
    drop(file);
    let engine = Engine::with_settings_path(huge);
    assert!(engine.settings_warning().is_some());
    assert_eq!(engine.settings().theme, kiri_engine::ThemeMode::Dark);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn layout_commands_validate_persist_and_reset() {
    let dir = temp_dir("layout");
    let path = dir.join("settings.json");

    let custom_layout = json!({
        "kind": "tabs",
        "active": 1,
        "children": [
            { "kind": "pane", "panel": "media" },
            { "kind": "pane", "panel": "viewer" },
            { "kind": "pane", "panel": "inspector" },
            { "kind": "pane", "panel": "history" },
            { "kind": "pane", "panel": "timeline" }
        ]
    });

    let mut engine = Engine::with_settings_path(path.clone());
    let set = engine.execute_envelope("layout.set", &json!({ "layout": custom_layout }));
    assert!(set.ok, "layout.set failed: {:?}", set.error);

    let restarted = Engine::with_settings_path(path.clone());
    let got = serde_json::to_value(&restarted.settings().layout).unwrap();
    assert_eq!(got, custom_layout);

    // Invalid layout (missing panel) must be rejected without mutating saved state.
    let bad = engine.execute_envelope(
        "layout.set",
        &json!({ "layout": { "kind": "pane", "panel": "viewer" } }),
    );
    assert!(!bad.ok);
    assert_eq!(bad.error.unwrap().code, ErrorCode::ValidationError);
    assert_eq!(
        serde_json::to_value(&engine.settings().layout).unwrap(),
        custom_layout
    );

    let reset = engine.execute_envelope("layout.reset", &json!({}));
    assert!(reset.ok);
    assert_eq!(
        engine.settings().layout,
        kiri_engine::LayoutNode::default_workspace()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn settings_set_validates_atomically_on_invalid_params() {
    let mut engine = Engine::new();
    let bad = engine.execute_envelope(
        "settings.set",
        &json!({
            "theme": "light",
            "accent_color": "not-a-color"
        }),
    );
    assert!(!bad.ok);
    assert_eq!(bad.error.unwrap().code, ErrorCode::ValidationError);
    // Theme must remain unchanged because the command failed validation.
    assert_eq!(engine.settings().theme, kiri_engine::ThemeMode::Dark);
}

#[test]
fn registry_distinguishes_headless_and_ui_commands() {
    let mut engine = Engine::new();
    let commands = engine.list_commands();
    assert!(commands.iter().any(|c| c.id == "history.list"));
    assert!(commands.iter().any(|c| c.id == "shortcuts.set"));
    assert!(commands.iter().any(|c| c.id == "ui.command_palette"));

    let ui_err = engine.execute_envelope("ui.settings", &json!({}));
    assert!(!ui_err.ok);
    assert_eq!(ui_err.error.unwrap().code, ErrorCode::InvalidParams);
}

#[test]
fn unlimited_history_and_jump_work_headlessly() {
    let mut engine = Engine::new();
    let _ = engine
        .execute("project.new", &json!({ "name": "H0" }))
        .unwrap();
    for i in 1..=140 {
        let _ = engine
            .execute("project.rename", &json!({ "name": format!("H{i}") }))
            .unwrap();
    }

    let list = engine.execute_envelope("history.list", &json!({}));
    assert!(list.ok);
    let data = list.data.unwrap();
    assert_eq!(data["total_steps"], 141);
    assert_eq!(data["cursor"], 140);
    assert_eq!(data["can_undo"], true);
    assert_eq!(data["can_redo"], false);

    let jumped = engine.execute_envelope("history.jump", &json!({ "index": 3 }));
    assert!(jumped.ok);
    let jdata = jumped.data.unwrap();
    assert_eq!(jdata["project"]["name"], "H3");
    assert_eq!(jdata["history"]["cursor"], 3);
    assert_eq!(jdata["history"]["can_undo"], true);
    assert_eq!(jdata["history"]["can_redo"], true);

    let oob = engine.execute_envelope("history.jump", &json!({ "index": 999 }));
    assert!(!oob.ok);
    assert_eq!(oob.error.unwrap().code, ErrorCode::InvalidParams);
}

#[test]
fn shortcuts_rebind_conflict_warn_persist_and_reset() {
    let dir = temp_dir("shortcuts");
    let path = dir.join("settings.json");

    let mut engine = Engine::with_settings_path(path.clone());
    let initial = engine.execute_envelope("shortcuts.list", &json!({}));
    assert!(initial.ok);
    assert!(
        initial.data.unwrap()["conflicts"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Rebind ui.about to Ctrl+K (conflicts with ui.command_palette default).
    let rebound = engine.execute_envelope(
        "shortcuts.set",
        &json!({ "command_id": "ui.about", "binding": "ctrl+k" }),
    );
    assert!(rebound.ok, "shortcuts.set failed: {:?}", rebound.error);
    let rdata = rebound.data.unwrap();
    let conflicts = rdata["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["binding"], "Ctrl+K");

    // Persistence across restart.
    let restarted = Engine::with_settings_path(path.clone());
    let snap = restarted.shortcuts_snapshot();
    assert_eq!(snap.conflicts.len(), 1);
    let about_entry = snap
        .shortcuts
        .iter()
        .find(|s| s.command_id == "ui.about")
        .unwrap();
    assert_eq!(about_entry.binding.as_deref(), Some("Ctrl+K"));
    assert!(about_entry.is_overridden);

    // Reset single command clears conflict and persists.
    let mut restarted = restarted;
    let reset_one = engine_exec_ok(
        &mut restarted,
        "shortcuts.reset",
        &json!({ "command_id": "ui.about" }),
    );
    assert!(reset_one["conflicts"].as_array().unwrap().is_empty());

    // Unbinding a default command stores null override cleanly.
    let unbound = engine_exec_ok(
        &mut restarted,
        "shortcuts.set",
        &json!({ "command_id": "ui.about", "binding": null }),
    );
    let entry = unbound["shortcuts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["command_id"] == "ui.about")
        .unwrap();
    assert!(entry["binding"].is_null());
    assert_eq!(entry["is_overridden"], true);

    // Unknown command or bad binding rejected cleanly.
    let bad_cmd = restarted.execute_envelope(
        "shortcuts.set",
        &json!({ "command_id": "no.such.cmd", "binding": "F2" }),
    );
    assert_eq!(bad_cmd.error.unwrap().code, ErrorCode::UnknownCommand);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_step02_settings_migrates_history_panel_without_warning() {
    let dir = temp_dir("legacy-settings");
    let path = dir.join("settings.json");
    let step02_json = r##"{
        "schema_version": 1,
        "theme": "light",
        "editor_theme": "spruce",
        "accent_color": "#8b8dff",
        "ui_scale": 1.25,
        "layout": {
            "kind": "split",
            "axis": "vertical",
            "shares": [0.69, 0.31],
            "children": [
                {
                    "kind": "split",
                    "axis": "horizontal",
                    "shares": [0.20, 0.60, 0.20],
                    "children": [
                        { "kind": "pane", "panel": "media" },
                        { "kind": "pane", "panel": "viewer" },
                        { "kind": "pane", "panel": "inspector" }
                    ]
                },
                { "kind": "pane", "panel": "timeline" }
            ]
        }
    }"##;
    fs::write(&path, step02_json).unwrap();
    let engine = Engine::with_settings_path(path);
    assert!(engine.settings_warning().is_none());
    assert_eq!(engine.settings().theme, kiri_engine::ThemeMode::Light);
    assert_eq!(
        engine.settings().editor_theme,
        kiri_engine::EditorTheme::Spruce
    );
    assert_eq!(engine.settings().accent_color.as_str(), "#8b8dff");
    assert!(engine.settings().layout.validate().is_ok());

    let _ = fs::remove_dir_all(&dir);
}

fn engine_exec_ok(engine: &mut Engine, id: &str, params: &serde_json::Value) -> serde_json::Value {
    let resp = engine.execute_envelope(id, params);
    assert!(resp.ok, "{id} failed: {:?}", resp.error);
    resp.data.unwrap()
}

#[test]
fn sequence_track_clip_commands_and_undo_work_headlessly() {
    let mut engine = Engine::new();
    let created = engine_exec_ok(&mut engine, "project.new", &json!({ "name": "Multi" }));
    assert_eq!(created["schema_version"], kiri_core::PROJECT_SCHEMA_VERSION);
    assert_eq!(created["sequence_count"], 1);
    assert_eq!(created["track_count"], 2);

    let seq = engine_exec_ok(
        &mut engine,
        "sequence.add",
        &json!({ "name": "Teaser", "width": 1280, "height": 720, "fps_num": 24, "fps_den": 1 }),
    );
    let seq_id = seq["sequence_id"].as_str().unwrap().to_owned();
    assert_eq!(seq["project"]["sequence_count"], 2);

    let trk = engine_exec_ok(
        &mut engine,
        "track.add",
        &json!({ "sequence_id": seq_id, "name": "V2", "kind": "video" }),
    );
    let trk_id = trk["track_id"].as_str().unwrap().to_owned();

    let clip = engine_exec_ok(
        &mut engine,
        "clip.add",
        &json!({
            "sequence_id": seq_id,
            "track_id": trk_id,
            "name": "Shot 1",
            "source_id": "src-a",
            "start_ticks": 0,
            "duration_ticks": 254_016_000_000_i64
        }),
    );
    let clip_id = clip["clip_id"].as_str().unwrap().to_owned();
    assert_eq!(clip["project"]["clip_count"], 1);

    // Overlapping clip must be rejected cleanly.
    let overlap = engine.execute_envelope(
        "clip.add",
        &json!({
            "sequence_id": seq_id,
            "track_id": trk_id,
            "name": "Bad",
            "source_id": "src-b",
            "start_ticks": 1000,
            "duration_ticks": 5000
        }),
    );
    assert!(!overlap.ok);
    assert_eq!(overlap.error.unwrap().code, ErrorCode::ValidationError);

    let _ = engine_exec_ok(
        &mut engine,
        "clip.remove",
        &json!({ "sequence_id": seq_id, "track_id": trk_id, "clip_id": clip_id }),
    );
    assert_eq!(engine.project().unwrap().clip_count(), 0);

    // Undo restores the removed clip.
    let undone = engine_exec_ok(&mut engine, "project.undo", &json!({}));
    assert_eq!(undone["project"]["clip_count"], 1);
}

#[test]
fn v1_project_migrates_to_v2_and_recent_list_persists() {
    let dir = temp_dir("v1-migrate");
    let settings_path = dir.join("settings.json");
    let legacy_path = dir.join("old.kiri");
    let save_as_path = dir.join("migrated.kiri");

    let v1_json = r#"{
        "schema_version": 1,
        "id": "proj-v1",
        "name": "Old Project",
        "width": 1920,
        "height": 1080,
        "frame_rate": { "num": 30, "den": 1 },
        "revision": 4
    }"#;
    fs::write(&legacy_path, v1_json).unwrap();

    let mut engine = Engine::with_settings_path(settings_path.clone());
    let opened = engine_exec_ok(
        &mut engine,
        "project.open",
        &json!({ "path": legacy_path.to_str().unwrap() }),
    );
    assert_eq!(opened["schema_version"], kiri_core::PROJECT_SCHEMA_VERSION);
    assert_eq!(opened["sequence_count"], 1);
    assert_eq!(opened["revision"], 4);

    let _ = engine_exec_ok(
        &mut engine,
        "project.save_as",
        &json!({ "path": save_as_path.to_str().unwrap() }),
    );
    assert!(save_as_path.exists());

    let recent = engine_exec_ok(&mut engine, "recent.list", &json!({}));
    let list = recent["recent_projects"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], save_as_path.to_str().unwrap());

    let _ = engine_exec_ok(&mut engine, "recent.clear", &json!({}));
    let cleared = engine_exec_ok(&mut engine, "recent.list", &json!({}));
    assert!(cleared["recent_projects"].as_array().unwrap().is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rolling_autosave_prunes_old_versions_and_journal_recovers_after_crash() {
    let dir = temp_dir("autosave-journal");
    let settings_path = dir.join("settings.json");

    let mut engine = Engine::with_settings_path(settings_path.clone());
    let _ = engine_exec_ok(
        &mut engine,
        "settings.set",
        &json!({ "autosave_interval_secs": 10, "autosave_versions_to_keep": 2 }),
    );
    let created = engine_exec_ok(&mut engine, "project.new", &json!({ "name": "Unsafe" }));
    let project_id = created["id"].as_str().unwrap().to_owned();

    // Perform 4 edits and trigger 4 rolling autosaves at distinct timestamps.
    for i in 1..=4 {
        let _ = engine_exec_ok(
            &mut engine,
            "project.rename",
            &json!({ "name": format!("Edit {i}") }),
        );
        let ts = 1_700_000_000_000_u64 + (i as u64) * 1000;
        let _ = kiri_engine::write_autosave(
            engine.data_dir().unwrap(),
            engine.project().unwrap(),
            engine.settings().autosave_versions_to_keep,
            ts,
        )
        .unwrap();
    }

    let autosaves = engine_exec_ok(&mut engine, "autosave.list", &json!({}));
    let versions = autosaves["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2, "expected pruning to keep newest 2");
    assert_eq!(versions[0]["revision"], 4);
    assert_eq!(versions[1]["revision"], 3);

    // Append a torn trailing line to simulate a mid-write hard crash.
    let journal_path = kiri_engine::journal_file_path(engine.data_dir().unwrap(), &project_id);
    assert!(journal_path.exists());
    let mut raw = fs::read_to_string(&journal_path).unwrap();
    raw.push_str(r#"{"seq":99,"broken"#);
    fs::write(&journal_path, raw).unwrap();

    // Simulate process death by dropping engine without saving/closing cleanly.
    drop(engine);

    let mut restarted = Engine::with_settings_path(settings_path);
    let candidates = engine_exec_ok(&mut restarted, "recovery.list", &json!({}));
    let cands = candidates["candidates"].as_array().unwrap();
    assert_eq!(cands.len(), 1);
    assert_eq!(cands[0]["project_id"], project_id);
    assert_eq!(cands[0]["project_name"], "Edit 4");

    let recovered = engine_exec_ok(
        &mut restarted,
        "recovery.recover",
        &json!({ "project_id": project_id }),
    );
    assert_eq!(recovered["project"]["name"], "Edit 4");
    assert_eq!(recovered["recovered_entries"], 4);

    // Saving cleanly removes the dirty recovery journal.
    let saved_path = dir.join("recovered.kiri");
    let _ = engine_exec_ok(
        &mut restarted,
        "project.save_as",
        &json!({ "path": saved_path.to_str().unwrap() }),
    );
    assert!(!journal_path.exists());
    let after_save = engine_exec_ok(&mut restarted, "recovery.list", &json!({}));
    assert!(after_save["candidates"].as_array().unwrap().is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn media_import_bins_labels_search_sort_thumbnails_and_offline_relink() {
    use std::process::Command;

    let ffmpeg = kiri_engine::resolve_media_tool("ffmpeg");
    assert!(
        Command::new(&ffmpeg).arg("-version").output().is_ok(),
        "ffmpeg not found at {:?}",
        ffmpeg
    );

    let dir = temp_dir("media_step05");
    let media_dir = dir.join("fixtures");
    fs::create_dir_all(&media_dir).unwrap();
    let settings_path = dir.join("settings.json");

    let video_path = media_dir.join("alpha.mp4");
    let audio_path = media_dir.join("tone.wav");
    let still_path = media_dir.join("hero.png");
    let broken_path = media_dir.join("broken.mp4");
    fs::write(&broken_path, b"not a valid mp4 container").unwrap();

    // Generate tiny real video (1s, 64x36, 15fps), audio (1s sine), still, and 3-frame sequence with gap.
    let status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=64x36:rate=15",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&video_path)
        .status()
        .unwrap();
    assert!(status.success());

    let status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
        ])
        .arg(&audio_path)
        .status()
        .unwrap();
    assert!(status.success());

    let status = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=teal:s=64x36:d=1",
            "-frames:v",
            "1",
        ])
        .arg(&still_path)
        .status()
        .unwrap();
    assert!(status.success());

    for idx in [1_u32, 2, 4] {
        let frame_path = media_dir.join(format!("seq_{idx:04}.png"));
        let status = Command::new(&ffmpeg)
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=#e0a648:s=64x36:d=1",
                "-frames:v",
                "1",
            ])
            .arg(&frame_path)
            .status()
            .unwrap();
        assert!(status.success());
    }

    let mut engine = Engine::with_settings_path(settings_path);
    let _ = engine_exec_ok(&mut engine, "project.new", &json!({ "name": "Media Test" }));

    // Import folder + broken file directly: valid items succeed, broken reports error.
    let imported = engine_exec_ok(
        &mut engine,
        "media.import",
        &json!({
            "paths": [media_dir.to_str().unwrap()],
            "recursive": true,
            "detect_sequences": true
        }),
    );
    assert_eq!(imported["total_imported"], 4);
    assert_eq!(imported["total_failed"], 1);
    assert!(
        imported["errors"].as_array().unwrap()[0]["path"]
            .as_str()
            .unwrap()
            .contains("broken.mp4")
    );

    // Verify list, search, sort, image sequence metadata.
    let listed = engine_exec_ok(
        &mut engine,
        "media.list",
        &json!({ "sort_by": "name", "sort_order": "asc" }),
    );
    assert_eq!(listed["total_count"], 4);
    let items = listed["items"].as_array().unwrap();
    let seq_item = items
        .iter()
        .find(|it| it["kind"] == "image_sequence")
        .unwrap();
    assert_eq!(seq_item["metadata"]["sequence_frame_count"], 3);
    assert_eq!(seq_item["metadata"]["sequence_missing_frames"], 1);
    let video_item = items.iter().find(|it| it["kind"] == "video").unwrap();
    let video_id = video_item["id"].as_str().unwrap().to_owned();

    // Bins + move + labels + search.
    let bin = engine_exec_ok(&mut engine, "bin.create", &json!({ "name": "B-Roll" }));
    let bin_id = bin["bin_id"].as_str().unwrap().to_owned();
    let _ = engine_exec_ok(
        &mut engine,
        "media.move",
        &json!({ "media_ids": [&video_id], "bin_id": &bin_id }),
    );
    let _ = engine_exec_ok(
        &mut engine,
        "media.set_label",
        &json!({ "media_ids": [&video_id], "label": "cobalt" }),
    );
    let in_bin = engine_exec_ok(
        &mut engine,
        "media.list",
        &json!({ "bin_id": &bin_id, "label": "cobalt", "search": "alpha" }),
    );
    assert_eq!(in_bin["total_count"], 1);

    // Thumbnails + cache stats + cache clear + thumbnail_cache_mb setting.
    let _ = engine_exec_ok(
        &mut engine,
        "settings.set",
        &json!({ "thumbnail_cache_mb": 128 }),
    );
    let thumb = engine_exec_ok(
        &mut engine,
        "media.thumbnail",
        &json!({ "media_id": &video_id, "max_width": 96, "max_height": 54 }),
    );
    assert_eq!(thumb["cached"], false);
    assert!(thumb["width"].as_u64().unwrap() > 0);
    let thumb_cached = engine_exec_ok(
        &mut engine,
        "media.thumbnail",
        &json!({ "media_id": &video_id, "max_width": 96, "max_height": 54 }),
    );
    assert_eq!(thumb_cached["cached"], true);
    let stats = engine_exec_ok(&mut engine, "media.cache_stats", &json!({}));
    assert_eq!(stats["entry_count"], 1);
    assert_eq!(stats["max_bytes"], 128_u64 * 1024 * 1024);
    let cleared = engine_exec_ok(&mut engine, "media.cache_clear", &json!({}));
    assert_eq!(cleared["entry_count"], 0);

    // Offline detection + relink.
    let moved_video = dir.join("relocated_alpha.mp4");
    fs::rename(&video_path, &moved_video).unwrap();
    let check = engine_exec_ok(&mut engine, "media.check_offline", &json!({}));
    let offline_ids = check["offline_ids"].as_array().unwrap();
    assert_eq!(offline_ids.len(), 1);
    assert_eq!(offline_ids[0], video_id);

    let _ = engine_exec_ok(
        &mut engine,
        "media.relink",
        &json!({ "media_id": &video_id, "path": moved_video.to_str().unwrap() }),
    );
    let info = engine_exec_ok(&mut engine, "media.info", &json!({ "media_id": &video_id }));
    assert_eq!(info["offline"], false);

    // Removing bin safely re-parents media back to root without losing it.
    let _ = engine_exec_ok(&mut engine, "bin.remove", &json!({ "bin_id": &bin_id }));
    let after_rm = engine_exec_ok(&mut engine, "media.info", &json!({ "media_id": &video_id }));
    assert!(after_rm["bin_id"].is_null());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn viewer_steps_23_976_29_97_60_and_vfr_clips_and_caches_frames() {
    use std::process::Command;

    let ffmpeg = kiri_engine::resolve_media_tool("ffmpeg");
    assert!(Command::new(&ffmpeg).arg("-version").output().is_ok());

    let dir = temp_dir("viewer_step06");
    let settings_path = dir.join("settings.json");

    // Generate 23.976, 29.97, and 60 fps short MP4 fixtures.
    let specs = [
        ("c23976.mp4", "24000/1001", 24000_u32, 1001_u32),
        ("c2997.mp4", "30000/1001", 30000_u32, 1001_u32),
        ("c60.mp4", "60", 60_u32, 1_u32),
    ];
    let mut engine = Engine::with_settings_path(settings_path);
    let _ = engine_exec_ok(&mut engine, "project.new", &json!({ "name": "Playback" }));

    for (name, rate_str, _num, _den) in specs {
        let path = dir.join(name);
        let status = Command::new(&ffmpeg)
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc=duration=0.5:size=128x72:rate={rate_str}"),
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-colorspace",
                "bt709",
                "-color_range",
                "tv",
            ])
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());

        let loaded = engine_exec_ok(
            &mut engine,
            "viewer.load",
            &json!({ "path": path.to_str().unwrap() }),
        );
        assert_eq!(loaded["loaded"], true);
        assert_eq!(loaded["current_frame_index"], 0);
        assert!(loaded["frame_count"].as_i64().unwrap() >= 8);

        let stepped = engine_exec_ok(&mut engine, "viewer.step", &json!({ "frames": 3 }));
        assert_eq!(stepped["current_frame_index"], 3);
        let back = engine_exec_ok(&mut engine, "viewer.step", &json!({ "frames": -1 }));
        assert_eq!(back["current_frame_index"], 2);
    }

    // JKL shuttle progression: L -> 1 -> 2 -> 4, K -> 0, J -> -1 -> -2.
    assert_eq!(
        engine_exec_ok(
            &mut engine,
            "viewer.shuttle",
            &json!({ "action": "forward" })
        )["shuttle_rate"],
        1
    );
    assert_eq!(
        engine_exec_ok(
            &mut engine,
            "viewer.shuttle",
            &json!({ "action": "forward" })
        )["shuttle_rate"],
        2
    );
    assert_eq!(
        engine_exec_ok(
            &mut engine,
            "viewer.shuttle",
            &json!({ "action": "forward" })
        )["shuttle_rate"],
        4
    );
    assert_eq!(
        engine_exec_ok(&mut engine, "viewer.shuttle", &json!({ "action": "stop" }))["shuttle_rate"],
        0
    );
    assert_eq!(
        engine_exec_ok(
            &mut engine,
            "viewer.shuttle",
            &json!({ "action": "reverse" })
        )["shuttle_rate"],
        -1
    );
    assert_eq!(
        engine_exec_ok(
            &mut engine,
            "viewer.shuttle",
            &json!({ "action": "reverse" })
        )["shuttle_rate"],
        -2
    );

    // Zoom & fullscreen toggles.
    let zoomed = engine_exec_ok(
        &mut engine,
        "viewer.set_zoom",
        &json!({ "mode": "zoom", "factor": 2.0 }),
    );
    assert_eq!(zoomed["zoom_mode"]["mode"], "zoom");
    let fs_on = engine_exec_ok(&mut engine, "viewer.toggle_fullscreen", &json!({}));
    assert_eq!(fs_on["fullscreen"], true);
    let fs_off = engine_exec_ok(&mut engine, "viewer.toggle_fullscreen", &json!({}));
    assert_eq!(fs_off["fullscreen"], false);

    // Playback resolution setting + frame decode caching (miss -> hit) + half scaling.
    let _ = engine_exec_ok(
        &mut engine,
        "settings.set",
        &json!({ "playback_resolution": "half" }),
    );
    let f_miss = engine_exec_ok(&mut engine, "viewer.frame", &json!({ "frame": 1 }));
    assert_eq!(f_miss["cached"], false);
    assert_eq!(f_miss["width"], 64);
    assert_eq!(f_miss["height"], 36);
    assert_eq!(f_miss["color_matrix"], "bt709");
    assert_eq!(f_miss["color_range"], "limited");
    let f_hit = engine_exec_ok(&mut engine, "viewer.frame", &json!({ "frame": 1 }));
    assert_eq!(f_hit["cached"], true);
    assert_eq!(f_hit["checksum_fnv1a"], f_miss["checksum_fnv1a"]);

    let stats = engine_exec_ok(&mut engine, "viewer.cache_stats", &json!({}));
    assert_eq!(stats["entry_count"], 1);
    assert_eq!(stats["hits"], 1);
    let cleared = engine_exec_ok(&mut engine, "viewer.cache_clear", &json!({}));
    assert_eq!(cleared["entry_count"], 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn media_copy_duplicates_items_into_target_bin_and_undoes_cleanly() {
    let dir = temp_dir("media-copy");
    let settings_path = dir.join("settings.json");
    let mut engine = Engine::with_settings_path(settings_path);
    let _ = engine_exec_ok(&mut engine, "project.new", &json!({ "name": "Copy Test" }));

    let committed = engine_exec_ok(
        &mut engine,
        "media.commit_import",
        &json!({
            "items": [
                { "name": "clip_a.mp4", "path": "C:/media/clip_a.mp4", "kind": "video" },
                { "name": "clip_b.wav", "path": "C:/media/clip_b.wav", "kind": "audio" }
            ]
        }),
    );
    let ids = committed["imported_ids"].as_array().unwrap();
    let id_a = ids[0].as_str().unwrap().to_owned();
    let id_b = ids[1].as_str().unwrap().to_owned();

    let bin = engine_exec_ok(&mut engine, "bin.create", &json!({ "name": "Clips" }));
    let bin_id = bin["bin_id"].as_str().unwrap().to_owned();

    let copied = engine_exec_ok(
        &mut engine,
        "media.copy",
        &json!({ "media_ids": [&id_a, &id_b], "bin_id": &bin_id }),
    );
    assert_eq!(copied["copied"], 2);
    let copied_ids = copied["copied_ids"].as_array().unwrap();
    assert_ne!(copied_ids[0].as_str().unwrap(), id_a);
    assert_ne!(copied_ids[1].as_str().unwrap(), id_b);

    // Originals stay in root, duplicates land in Clips bin.
    let in_root = engine_exec_ok(&mut engine, "media.list", &json!({}));
    assert_eq!(in_root["total_count"], 2);
    let in_bin = engine_exec_ok(&mut engine, "media.list", &json!({ "bin_id": &bin_id }));
    assert_eq!(in_bin["total_count"], 2);

    // Missing bin or unknown media fails cleanly.
    assert!(
        !engine
            .execute_envelope(
                "media.copy",
                &json!({ "media_ids": [&id_a], "bin_id": "bin-nope" })
            )
            .ok
    );
    assert!(
        !engine
            .execute_envelope(
                "media.copy",
                &json!({ "media_ids": ["med-nope"], "bin_id": null })
            )
            .ok
    );

    // Single undo removes both copied items while keeping originals intact.
    let _ = engine_exec_ok(&mut engine, "project.undo", &json!({}));
    let in_bin_after_undo =
        engine_exec_ok(&mut engine, "media.list", &json!({ "bin_id": &bin_id }));
    assert_eq!(in_bin_after_undo["total_count"], 0);
    assert_eq!(engine.project().unwrap().media.len(), 2);

    let _ = fs::remove_dir_all(&dir);
}
