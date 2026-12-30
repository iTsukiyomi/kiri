//! Command descriptors and JSON schemas for registered engine commands.

use kiri_core::{CommandDescriptor, CommandScope};
use serde_json::json;

/// Returns descriptors for every command registered in `kiri-engine`.
#[must_use]
pub fn command_descriptors() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.info".into(),
            title: "About Metadata".into(),
            description: "Returns application name, version, licence, and schema version.".into(),
            category: "Help".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["name", "version", "license", "schema_version", "description"],
                "properties": {
                    "name": { "type": "string" },
                    "version": { "type": "string" },
                    "license": { "type": "string" },
                    "schema_version": { "type": "integer", "minimum": 1 },
                    "description": { "type": "string" }
                }
            }),
        },
        CommandDescriptor {
            id: "app.quit".into(),
            title: "Quit".into(),
            description: "Closes the Kiri window.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "project.new".into(),
            title: "New Project".into(),
            description: "Creates a new empty project and resets undo history.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["name"],
                "additionalProperties": false,
                "properties": {
                    "name": { "type": "string", "minLength": 1, "maxLength": 128, "pattern": "\\S", "description": "Non-empty trimmed name (max 128 UTF-8 bytes)." },
                    "width": { "type": "integer", "minimum": 1, "maximum": 16384 },
                    "height": { "type": "integer", "minimum": 1, "maximum": 16384 },
                    "fps_num": { "type": "integer", "minimum": 1, "maximum": 4294967295_u64 },
                    "fps_den": { "type": "integer", "minimum": 1, "maximum": 4294967295_u64 }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "project.info".into(),
            title: "Project Info".into(),
            description: "Returns metadata and undo/redo state for the active project.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "project.rename".into(),
            title: "Rename Project".into(),
            description: "Changes the name of the active project.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["name"],
                "additionalProperties": false,
                "properties": {
                    "name": { "type": "string", "minLength": 1, "maxLength": 128 }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "project.undo".into(),
            title: "Undo".into(),
            description: "Undoes the most recent edit on the active project.".into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["applied", "project"],
                "properties": {
                    "applied": { "type": "boolean" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "project.redo".into(),
            title: "Redo".into(),
            description: "Re-applies the most recently undone edit on the active project.".into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["applied", "project"],
                "properties": {
                    "applied": { "type": "boolean" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "project.open".into(),
            title: "Open Project".into(),
            description: "Loads and validates a Kiri project JSON file from disk.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["path"],
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string", "minLength": 1, "pattern": "\\S" }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "project.save".into(),
            title: "Save Project".into(),
            description: "Saves the active project atomically to a JSON file.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string", "minLength": 1, "pattern": "\\S" }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["path", "project"],
                "properties": {
                    "path": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "project.save_as".into(),
            title: "Save Project As".into(),
            description:
                "Saves the active project atomically to a new path and updates recent files.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["path"],
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string", "minLength": 1, "pattern": "\\S" }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["path", "project"],
                "properties": {
                    "path": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "project.close".into(),
            title: "Close Project".into(),
            description: "Closes the active project cleanly and clears its crash-recovery journal."
                .into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["closed"],
                "properties": {
                    "closed": { "type": "boolean" }
                }
            }),
        },
        CommandDescriptor {
            id: "sequence.add".into(),
            title: "Add Sequence".into(),
            description: "Adds a new sequence with default V1/A1 tracks to the active project."
                .into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["name"],
                "additionalProperties": false,
                "properties": {
                    "name": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "width": { "type": "integer", "minimum": 1, "maximum": 16384 },
                    "height": { "type": "integer", "minimum": 1, "maximum": 16384 },
                    "fps_num": { "type": "integer", "minimum": 1, "maximum": 4294967295_u64 },
                    "fps_den": { "type": "integer", "minimum": 1, "maximum": 4294967295_u64 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["sequence_id", "project"],
                "properties": {
                    "sequence_id": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "track.add".into(),
            title: "Add Track".into(),
            description: "Adds a video or audio track to a sequence in the active project.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["name", "kind"],
                "additionalProperties": false,
                "properties": {
                    "sequence_id": { "type": "string", "minLength": 1 },
                    "name": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "kind": { "type": "string", "enum": ["video", "audio"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["track_id", "project"],
                "properties": {
                    "track_id": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "clip.add".into(),
            title: "Add Clip".into(),
            description: "Places a non-overlapping clip onto a track using integer ticks.".into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "name", "source_id", "start_ticks", "duration_ticks"],
                "additionalProperties": false,
                "properties": {
                    "sequence_id": { "type": "string", "minLength": 1 },
                    "track_id": { "type": "string", "minLength": 1 },
                    "name": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "source_id": { "type": "string", "minLength": 1, "maxLength": 512 },
                    "start_ticks": { "type": "integer", "minimum": 0 },
                    "duration_ticks": { "type": "integer", "minimum": 1 },
                    "source_in_ticks": { "type": "integer", "minimum": 0 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["clip_id", "project"],
                "properties": {
                    "clip_id": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "clip.remove".into(),
            title: "Remove Clip".into(),
            description: "Removes a clip from a track by ID.".into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id"],
                "additionalProperties": false,
                "properties": {
                    "sequence_id": { "type": "string", "minLength": 1 },
                    "track_id": { "type": "string", "minLength": 1 },
                    "clip_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "recent.list".into(),
            title: "List Recent Projects".into(),
            description: "Returns recently opened project paths, newest first.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["recent_projects"],
                "properties": {
                    "recent_projects": { "type": "array", "items": { "type": "string" } }
                }
            }),
        },
        CommandDescriptor {
            id: "recent.clear".into(),
            title: "Clear Recent Projects".into(),
            description: "Clears the remembered recent projects list.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["recent_projects"],
                "properties": {
                    "recent_projects": { "type": "array", "items": { "type": "string" } }
                }
            }),
        },
        CommandDescriptor {
            id: "autosave.run".into(),
            title: "Run Autosave".into(),
            description:
                "Writes a rolling autosave snapshot of the active project and prunes old versions."
                    .into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["project_id", "path", "filename", "timestamp_ms", "revision", "byte_len"],
                "properties": {
                    "project_id": { "type": "string" },
                    "path": { "type": "string" },
                    "filename": { "type": "string" },
                    "timestamp_ms": { "type": "integer" },
                    "revision": { "type": "integer" },
                    "byte_len": { "type": "integer" }
                }
            }),
        },
        CommandDescriptor {
            id: "autosave.list".into(),
            title: "List Autosaves".into(),
            description: "Lists rolling autosave snapshots for the active or given project ID."
                .into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "project_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["versions"],
                "properties": {
                    "versions": { "type": "array", "items": { "type": "object" } }
                }
            }),
        },
        CommandDescriptor {
            id: "recovery.list".into(),
            title: "List Recovery Journals".into(),
            description: "Lists unrecovered projects with dirty crash-recovery journals.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["candidates"],
                "properties": {
                    "candidates": { "type": "array", "items": { "type": "object" } }
                }
            }),
        },
        CommandDescriptor {
            id: "recovery.recover".into(),
            title: "Recover Project".into(),
            description: "Restores a project and its edit history from a crash-recovery journal."
                .into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["project_id"],
                "additionalProperties": false,
                "properties": {
                    "project_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["project", "recovered_entries"],
                "properties": {
                    "project": project_summary_schema(),
                    "recovered_entries": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        CommandDescriptor {
            id: "recovery.discard".into(),
            title: "Discard Recovery Journal".into(),
            description: "Deletes a crash-recovery journal without recovering it.".into(),
            category: "File".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["project_id"],
                "additionalProperties": false,
                "properties": {
                    "project_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["discarded"],
                "properties": {
                    "discarded": { "type": "boolean" }
                }
            }),
        },
        CommandDescriptor {
            id: "history.list".into(),
            title: "List History".into(),
            description: "Returns all recorded undo/redo history entries and the active cursor."
                .into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: history_snapshot_schema(),
        },
        CommandDescriptor {
            id: "history.jump".into(),
            title: "Jump to History State".into(),
            description: "Moves the active project directly to the given history entry index."
                .into(),
            category: "Edit".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["index"],
                "additionalProperties": false,
                "properties": {
                    "index": { "type": "integer", "minimum": 0 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["project", "history"],
                "properties": {
                    "project": project_summary_schema(),
                    "history": history_snapshot_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "frame.render".into(),
            title: "Render Frame".into(),
            description: "Renders the active project frame at the given tick headlessly.".into(),
            category: "Project".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "tick": { "type": "integer", "minimum": 0, "maximum": 9223372036854775807_i64 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["width", "height", "tick", "layer_count", "byte_len", "checksum_fnv1a"],
                "properties": {
                    "width": { "type": "integer", "minimum": 1 },
                    "height": { "type": "integer", "minimum": 1 },
                    "tick": { "type": "integer", "minimum": 0, "maximum": 9223372036854775807_i64 },
                    "layer_count": { "type": "integer", "minimum": 0 },
                    "byte_len": { "type": "integer", "minimum": 0 },
                    "checksum_fnv1a": { "type": "string" }
                }
            }),
        },
        CommandDescriptor {
            id: "settings.get".into(),
            title: "Get Settings".into(),
            description:
                "Returns the active versioned application settings, layout, and shortcuts.".into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: settings_schema(),
        },
        CommandDescriptor {
            id: "settings.set".into(),
            title: "Update Settings".into(),
            description:
                "Updates theme, editor theme, accent colour, UI scale, layout, or shortcuts.".into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "theme": { "type": "string", "enum": ["dark", "light", "system"] },
                    "editor_theme": { "type": "string", "enum": ["titanium", "basalt", "spruce", "ink"] },
                    "accent_color": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
                    "ui_scale": { "type": "number", "minimum": 0.75, "maximum": 2.0 },
                    "layout": layout_schema(),
                    "shortcuts": shortcuts_override_schema(),
                    "autosave_interval_secs": { "type": "integer", "minimum": 0, "maximum": 3600 },
                    "autosave_versions_to_keep": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }),
            result_schema: settings_schema(),
        },
        CommandDescriptor {
            id: "settings.reset".into(),
            title: "Reset Settings".into(),
            description: "Resets all application settings, layout, and shortcuts to defaults."
                .into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: settings_schema(),
        },
        CommandDescriptor {
            id: "layout.get".into(),
            title: "Get Layout".into(),
            description: "Returns the active dockable panel layout tree.".into(),
            category: "View".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: layout_schema(),
        },
        CommandDescriptor {
            id: "layout.set".into(),
            title: "Set Layout".into(),
            description: "Validates and applies a dockable panel layout tree.".into(),
            category: "View".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["layout"],
                "additionalProperties": false,
                "properties": {
                    "layout": layout_schema()
                }
            }),
            result_schema: layout_schema(),
        },
        CommandDescriptor {
            id: "layout.reset".into(),
            title: "Reset Layout".into(),
            description: "Resets the workspace panel layout to the default arrangement.".into(),
            category: "View".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: layout_schema(),
        },
        CommandDescriptor {
            id: "shortcuts.list".into(),
            title: "List Shortcuts".into(),
            description: "Lists effective keyboard shortcuts, overrides, and active conflicts."
                .into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: shortcuts_snapshot_schema(),
        },
        CommandDescriptor {
            id: "shortcuts.set".into(),
            title: "Set Shortcut".into(),
            description: "Rebinds or unbinds a command's keyboard shortcut and persists it.".into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["command_id", "binding"],
                "additionalProperties": false,
                "properties": {
                    "command_id": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "binding": { "type": ["string", "null"] }
                }
            }),
            result_schema: shortcuts_snapshot_schema(),
        },
        CommandDescriptor {
            id: "shortcuts.reset".into(),
            title: "Reset Shortcuts".into(),
            description: "Resets one command's shortcut or all shortcuts to Kiri defaults.".into(),
            category: "Settings".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "command_id": { "type": "string", "minLength": 1, "maxLength": 128 }
                }
            }),
            result_schema: shortcuts_snapshot_schema(),
        },
        CommandDescriptor {
            id: "ui.new_project".into(),
            title: "New Project…".into(),
            description: "Opens the New Project dialog.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.open_project".into(),
            title: "Open Project…".into(),
            description: "Opens a project file dialog.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.save_project".into(),
            title: "Save".into(),
            description: "Saves the active project (prompts for a path if unsaved).".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.save_as".into(),
            title: "Save As…".into(),
            description: "Saves the active project to a new file path.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.welcome".into(),
            title: "Welcome Screen".into(),
            description: "Shows the Welcome screen.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.settings".into(),
            title: "Settings…".into(),
            description: "Opens the Settings window.".into(),
            category: "File".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.command_palette".into(),
            title: "Command Palette…".into(),
            description: "Searches and runs any Kiri command from the keyboard.".into(),
            category: "View".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.history".into(),
            title: "History".into(),
            description: "Focuses the History panel.".into(),
            category: "View".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.import_media".into(),
            title: "Import Media…".into(),
            description: "Opens the system picker to import video, audio, or image files.".into(),
            category: "Media".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "ui.import_folder".into(),
            title: "Import Folder…".into(),
            description: "Opens the system picker to import a folder of media recursively.".into(),
            category: "Media".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
        CommandDescriptor {
            id: "media.import".into(),
            title: "Import Media Paths".into(),
            description: "Discovers files, folders, and image sequences, probes metadata (including VFR), and adds them to the project library.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["paths"],
                "additionalProperties": false,
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "bin_id": { "type": ["string", "null"] },
                    "recursive": { "type": "boolean" },
                    "detect_sequences": { "type": "boolean" }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["imported_ids", "skipped", "errors", "total_imported", "total_failed", "truncated", "project"],
                "properties": {
                    "imported_ids": { "type": "array", "items": { "type": "string" } },
                    "skipped": { "type": "array", "items": { "type": "string" } },
                    "errors": { "type": "array", "items": { "type": "object" } },
                    "total_imported": { "type": "integer", "minimum": 0 },
                    "total_failed": { "type": "integer", "minimum": 0 },
                    "truncated": { "type": "boolean" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.commit_import".into(),
            title: "Commit Probed Media".into(),
            description: "Commits pre-probed media items (from background import workers) into the project library.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["items"],
                "additionalProperties": false,
                "properties": {
                    "items": { "type": "array", "items": { "type": "object" }, "minItems": 1 },
                    "bin_id": { "type": ["string", "null"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["imported_ids", "skipped", "total_imported", "project"],
                "properties": {
                    "imported_ids": { "type": "array", "items": { "type": "string" } },
                    "skipped": { "type": "array", "items": { "type": "string" } },
                    "total_imported": { "type": "integer", "minimum": 0 },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.list".into(),
            title: "List Media".into(),
            description: "Lists, filters, searches, and sorts media items and bins in the active project.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "bin_id": { "type": ["string", "null"] },
                    "include_subbins": { "type": "boolean" },
                    "search": { "type": "string" },
                    "label": { "type": ["string", "null"], "enum": ["none", "teal", "cobalt", "amber", "rose", "iris", "sage", null] },
                    "kind": { "type": ["string", "null"], "enum": ["video", "audio", "image", "image_sequence", null] },
                    "offline_only": { "type": "boolean" },
                    "sort_by": { "type": "string", "enum": ["name", "date_added", "duration", "kind", "label", "resolution", "frame_rate", "file_size"] },
                    "sort_order": { "type": "string", "enum": ["asc", "desc"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["items", "bins", "total_count"],
                "properties": {
                    "items": { "type": "array", "items": { "type": "object" } },
                    "bins": { "type": "array", "items": { "type": "object" } },
                    "total_count": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        CommandDescriptor {
            id: "media.info".into(),
            title: "Media Info".into(),
            description: "Returns full metadata, VFR detection, and offline state for one media item.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["media_id"],
                "additionalProperties": false,
                "properties": {
                    "media_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "media.remove".into(),
            title: "Remove Media".into(),
            description: "Removes media items from the project library without deleting source files.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["media_ids"],
                "additionalProperties": false,
                "properties": {
                    "media_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["removed", "project"],
                "properties": {
                    "removed": { "type": "integer", "minimum": 0 },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.move".into(),
            title: "Move Media to Bin".into(),
            description: "Moves media items into a bin (or root when bin_id is null).".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["media_ids", "bin_id"],
                "additionalProperties": false,
                "properties": {
                    "media_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "bin_id": { "type": ["string", "null"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["moved", "project"],
                "properties": {
                    "moved": { "type": "integer", "minimum": 0 },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.copy".into(),
            title: "Copy Media to Bin".into(),
            description: "Duplicates media library entries into a bin (or root when bin_id is null) without duplicating source files.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["media_ids", "bin_id"],
                "additionalProperties": false,
                "properties": {
                    "media_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "bin_id": { "type": ["string", "null"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["copied_ids", "copied", "project"],
                "properties": {
                    "copied_ids": { "type": "array", "items": { "type": "string" } },
                    "copied": { "type": "integer", "minimum": 0 },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "ui.select_all_media".into(),
            title: "Select All Media".into(),
            description: "Selects all visible media items in the current bin.".into(),
            category: "Edit".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "ui.copy_media".into(),
            title: "Copy Media".into(),
            description: "Copies selected media items to the Media clipboard.".into(),
            category: "Edit".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "ui.cut_media".into(),
            title: "Cut Media".into(),
            description: "Cuts selected media items to move into another bin on paste.".into(),
            category: "Edit".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "ui.paste_media".into(),
            title: "Paste Media".into(),
            description: "Pastes copied or cut media items into the currently open bin.".into(),
            category: "Edit".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "ui.delete_media".into(),
            title: "Delete Media".into(),
            description: "Removes selected media items from the project without deleting source files on disk.".into(),
            category: "Edit".into(),
            scope: CommandScope::Ui,
            undoable: true,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "media.set_label".into(),
            title: "Set Media Label".into(),
            description: "Assigns a colour label to one or more media items.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["media_ids", "label"],
                "additionalProperties": false,
                "properties": {
                    "media_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "label": { "type": "string", "enum": ["none", "teal", "cobalt", "amber", "rose", "iris", "sage"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["updated", "project"],
                "properties": {
                    "updated": { "type": "integer", "minimum": 0 },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.check_offline".into(),
            title: "Check Offline Media".into(),
            description: "Checks whether imported media source files exist on disk and refreshes offline flags.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "media_ids": { "type": "array", "items": { "type": "string" } }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["checked", "offline_ids", "online_ids"],
                "properties": {
                    "checked": { "type": "integer", "minimum": 0 },
                    "offline_ids": { "type": "array", "items": { "type": "string" } },
                    "online_ids": { "type": "array", "items": { "type": "string" } }
                }
            }),
        },
        CommandDescriptor {
            id: "media.relink".into(),
            title: "Relink Media".into(),
            description: "Relinks an offline or moved media item to a new file path and re-probes metadata.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["media_id", "path"],
                "additionalProperties": false,
                "properties": {
                    "media_id": { "type": "string", "minLength": 1 },
                    "path": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["media_id", "path", "project"],
                "properties": {
                    "media_id": { "type": "string" },
                    "path": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "media.probe".into(),
            title: "Probe Media File".into(),
            description: "Probes container, codec, dimensions, rational frame rate, duration, and VFR timing for a file.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["path"],
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["path", "kind", "metadata"],
                "properties": {
                    "path": { "type": "string" },
                    "kind": { "type": "string" },
                    "metadata": { "type": "object" }
                }
            }),
        },
        CommandDescriptor {
            id: "media.thumbnail".into(),
            title: "Generate Media Thumbnail".into(),
            description: "Generates or fetches a cached thumbnail frame for a media item or path.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "media_id": { "type": "string", "minLength": 1 },
                    "path": { "type": "string", "minLength": 1 },
                    "max_width": { "type": "integer", "minimum": 16, "maximum": 512 },
                    "max_height": { "type": "integer", "minimum": 16, "maximum": 512 }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["cached", "width", "height", "byte_len"],
                "properties": {
                    "cached": { "type": "boolean" },
                    "width": { "type": "integer", "minimum": 0 },
                    "height": { "type": "integer", "minimum": 0 },
                    "byte_len": { "type": "integer", "minimum": 0 },
                    "cache_path": { "type": ["string", "null"] }
                }
            }),
        },
        CommandDescriptor {
            id: "media.cache_stats".into(),
            title: "Thumbnail Cache Stats".into(),
            description: "Returns entry count, byte usage, limit, and directory for the thumbnail cache.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["entry_count", "total_bytes", "max_bytes"],
                "properties": {
                    "entry_count": { "type": "integer", "minimum": 0 },
                    "total_bytes": { "type": "integer", "minimum": 0 },
                    "max_bytes": { "type": "integer", "minimum": 0 },
                    "cache_dir": { "type": ["string", "null"] }
                }
            }),
        },
        CommandDescriptor {
            id: "media.cache_clear".into(),
            title: "Clear Thumbnail Cache".into(),
            description: "Removes all cached thumbnail images from memory and disk.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "required": ["entry_count", "total_bytes", "max_bytes"],
                "properties": {
                    "entry_count": { "type": "integer", "minimum": 0 },
                    "total_bytes": { "type": "integer", "minimum": 0 },
                    "max_bytes": { "type": "integer", "minimum": 0 },
                    "cache_dir": { "type": ["string", "null"] }
                }
            }),
        },
        CommandDescriptor {
            id: "bin.create".into(),
            title: "Create Bin".into(),
            description: "Creates a new folder (bin) in the project media library.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["name"],
                "additionalProperties": false,
                "properties": {
                    "name": { "type": "string", "minLength": 1, "maxLength": 256 },
                    "parent_id": { "type": ["string", "null"] },
                    "label": { "type": "string", "enum": ["none", "teal", "cobalt", "amber", "rose", "iris", "sage"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["bin_id", "project"],
                "properties": {
                    "bin_id": { "type": "string" },
                    "project": project_summary_schema()
                }
            }),
        },
        CommandDescriptor {
            id: "bin.rename".into(),
            title: "Rename Bin".into(),
            description: "Renames an existing media bin.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["bin_id", "name"],
                "additionalProperties": false,
                "properties": {
                    "bin_id": { "type": "string", "minLength": 1 },
                    "name": { "type": "string", "minLength": 1, "maxLength": 256 }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "bin.remove".into(),
            title: "Remove Bin".into(),
            description: "Removes a bin while safely moving nested bins and media to its parent.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["bin_id"],
                "additionalProperties": false,
                "properties": {
                    "bin_id": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "bin.set_label".into(),
            title: "Set Bin Label".into(),
            description: "Assigns a colour label to a media bin.".into(),
            category: "Media".into(),
            scope: CommandScope::Headless,
            undoable: true,
            params_schema: json!({
                "type": "object",
                "required": ["bin_id", "label"],
                "additionalProperties": false,
                "properties": {
                    "bin_id": { "type": "string", "minLength": 1 },
                    "label": { "type": "string", "enum": ["none", "teal", "cobalt", "amber", "rose", "iris", "sage"] }
                }
            }),
            result_schema: project_summary_schema(),
        },
        CommandDescriptor {
            id: "viewer.load".into(),
            title: "Load Media in Viewer".into(),
            description: "Loads a project media item or file path into the viewer for playback and inspection.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "media_id": { "type": "string", "minLength": 1 },
                    "path": { "type": "string", "minLength": 1 }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.status".into(),
            title: "Viewer Status".into(),
            description: "Returns active viewer state, playback resolution, and frame cache stats.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({
                "type": "object",
                "required": ["viewer", "playback_resolution", "frame_cache"],
                "properties": {
                    "viewer": { "type": "object" },
                    "playback_resolution": { "type": "string", "enum": ["full", "half", "quarter"] },
                    "frame_cache": { "type": "object" }
                }
            }),
        },
        CommandDescriptor {
            id: "viewer.play".into(),
            title: "Play".into(),
            description: "Starts forward playback in the viewer.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.pause".into(),
            title: "Pause".into(),
            description: "Pauses viewer playback.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.play_pause".into(),
            title: "Play / Pause".into(),
            description: "Toggles playback in the viewer.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.shuttle".into(),
            title: "Shuttle Playback".into(),
            description: "Controls JKL shuttle speed (reverse, stop, forward).".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["action"],
                "additionalProperties": false,
                "properties": {
                    "action": { "type": "string", "enum": ["reverse", "stop", "forward"] }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.seek".into(),
            title: "Seek Viewer".into(),
            description: "Moves the viewer playhead to an exact integer frame or tick.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "frame": { "type": "integer", "minimum": 0 },
                    "tick": { "type": "integer", "minimum": 0 }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.step".into(),
            title: "Step Frame".into(),
            description: "Steps the viewer forward or backward by an exact number of frames (CFR and VFR).".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["frames"],
                "additionalProperties": false,
                "properties": {
                    "frames": { "type": "integer" }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.frame".into(),
            title: "Decode Viewer Frame".into(),
            description: "Decodes and colour-converts a frame through the shared render path and bounded cache.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "frame": { "type": "integer", "minimum": 0 },
                    "tick": { "type": "integer", "minimum": 0 },
                    "resolution": { "type": "string", "enum": ["full", "half", "quarter"] }
                }
            }),
            result_schema: json!({
                "type": "object",
                "required": ["frame_index", "pts_ticks", "width", "height", "color_matrix", "color_range", "cached", "byte_len", "checksum_fnv1a"],
                "properties": {
                    "frame_index": { "type": "integer" },
                    "pts_ticks": { "type": "integer" },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "color_matrix": { "type": "string" },
                    "color_range": { "type": "string" },
                    "cached": { "type": "boolean" },
                    "byte_len": { "type": "integer" },
                    "checksum_fnv1a": { "type": "string" }
                }
            }),
        },
        CommandDescriptor {
            id: "viewer.set_zoom".into(),
            title: "Set Viewer Zoom".into(),
            description: "Switches viewer framing between fit-to-view and an explicit zoom factor.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "required": ["mode"],
                "additionalProperties": false,
                "properties": {
                    "mode": { "type": "string", "enum": ["fit", "zoom"] },
                    "factor": { "type": "number", "minimum": 0.1, "maximum": 8.0 }
                }
            }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.toggle_fullscreen".into(),
            title: "Toggle Fullscreen".into(),
            description: "Toggles fullscreen mode for the editor viewer.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.cache_stats".into(),
            title: "Frame Cache Stats".into(),
            description: "Returns decoded frame cache usage, limit, hits, misses, and evictions.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "viewer.cache_clear".into(),
            title: "Clear Frame Cache".into(),
            description: "Clears all decoded frames from memory.".into(),
            category: "Viewer".into(),
            scope: CommandScope::Headless,
            undoable: false,
            params_schema: json!({ "type": "object", "additionalProperties": false }),
            result_schema: json!({ "type": "object" }),
        },
        CommandDescriptor {
            id: "ui.about".into(),
            title: "About Kiri".into(),
            description: "Shows version, licence, and project schema information.".into(),
            category: "Help".into(),
            scope: CommandScope::Ui,
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
        },
    ]
}

fn layout_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["kind"],
        "additionalProperties": false,
        "properties": {
            "kind": { "type": "string", "enum": ["pane", "split", "tabs"] },
            "panel": { "type": "string", "enum": ["media", "viewer", "inspector", "history", "timeline"] },
            "axis": { "type": "string", "enum": ["horizontal", "vertical"] },
            "shares": { "type": "array", "items": { "type": "number", "exclusiveMinimum": 0 } },
            "children": { "type": "array", "items": { "type": "object" } },
            "active": { "type": "integer", "minimum": 0 }
        }
    })
}

fn shortcuts_override_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "additionalProperties": { "type": ["string", "null"] }
    })
}

fn settings_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["schema_version", "theme", "editor_theme", "accent_color", "ui_scale", "layout"],
        "additionalProperties": false,
        "properties": {
            "schema_version": { "type": "integer", "minimum": 1 },
            "theme": { "type": "string", "enum": ["dark", "light", "system"] },
            "editor_theme": { "type": "string", "enum": ["titanium", "basalt", "spruce", "ink"] },
            "accent_color": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
            "ui_scale": { "type": "number", "minimum": 0.75, "maximum": 2.0 },
            "layout": layout_schema(),
            "shortcuts": shortcuts_override_schema(),
            "autosave_interval_secs": { "type": "integer", "minimum": 0, "maximum": 3600 },
            "autosave_versions_to_keep": { "type": "integer", "minimum": 1, "maximum": 50 },
            "recent_projects": { "type": "array", "items": { "type": "string" } },
            "thumbnail_cache_mb": { "type": "integer", "minimum": 16, "maximum": 4096 },
            "playback_resolution": { "type": "string", "enum": ["full", "half", "quarter"] }
        }
    })
}

fn history_snapshot_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["entries", "cursor", "total_steps", "can_undo", "can_redo"],
        "properties": {
            "entries": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["index", "command_id", "label", "revision"],
                    "properties": {
                        "index": { "type": "integer", "minimum": 0 },
                        "command_id": { "type": "string" },
                        "label": { "type": "string" },
                        "revision": { "type": "integer", "minimum": 0 }
                    }
                }
            },
            "cursor": { "type": "integer", "minimum": 0 },
            "total_steps": { "type": "integer", "minimum": 0 },
            "can_undo": { "type": "boolean" },
            "can_redo": { "type": "boolean" }
        }
    })
}

fn shortcuts_snapshot_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["shortcuts", "conflicts"],
        "properties": {
            "shortcuts": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["command_id", "title", "category", "is_overridden", "conflicts_with"],
                    "properties": {
                        "command_id": { "type": "string" },
                        "title": { "type": "string" },
                        "category": { "type": "string" },
                        "default_binding": { "type": ["string", "null"] },
                        "binding": { "type": ["string", "null"] },
                        "is_overridden": { "type": "boolean" },
                        "conflicts_with": { "type": "array", "items": { "type": "string" } }
                    }
                }
            },
            "conflicts": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["binding", "command_ids"],
                    "properties": {
                        "binding": { "type": "string" },
                        "command_ids": { "type": "array", "items": { "type": "string" } }
                    }
                }
            }
        }
    })
}

fn project_summary_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "required": [
            "schema_version",
            "id",
            "name",
            "width",
            "height",
            "frame_rate",
            "revision",
            "sequence_count",
            "track_count",
            "clip_count",
            "can_undo",
            "can_redo"
        ],
        "properties": {
            "schema_version": { "type": "integer" },
            "id": { "type": "string" },
            "name": { "type": "string" },
            "width": { "type": "integer" },
            "height": { "type": "integer" },
            "frame_rate": {
                "type": "object",
                "required": ["num", "den"],
                "properties": {
                    "num": { "type": "integer" },
                    "den": { "type": "integer" }
                }
            },
            "revision": { "type": "integer" },
            "sequence_count": { "type": "integer", "minimum": 0 },
            "track_count": { "type": "integer", "minimum": 0 },
            "clip_count": { "type": "integer", "minimum": 0 },
            "media_count": { "type": "integer", "minimum": 0 },
            "bin_count": { "type": "integer", "minimum": 0 },
            "can_undo": { "type": "boolean" },
            "can_redo": { "type": "boolean" }
        }
    })
}
