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
                    "shortcuts": shortcuts_override_schema()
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
            "shortcuts": shortcuts_override_schema()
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
        "required": ["schema_version", "id", "name", "width", "height", "frame_rate", "revision", "can_undo", "can_redo"],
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
            "can_undo": { "type": "boolean" },
            "can_redo": { "type": "boolean" }
        }
    })
}
