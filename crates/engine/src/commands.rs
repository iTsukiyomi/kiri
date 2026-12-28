//! Command descriptors and JSON schemas for registered engine commands.

use kiri_core::CommandDescriptor;
use serde_json::json;

/// Returns descriptors for every command registered in `kiri-engine`.
#[must_use]
pub fn command_descriptors() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.info".into(),
            title: "About Kiri".into(),
            description: "Returns application name, version, licence, and schema version.".into(),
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
            id: "project.new".into(),
            title: "New Project".into(),
            description: "Creates a new empty project and resets undo history.".into(),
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
            description: "Undoes the most recent undoable command on the active project.".into(),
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
            description: "Re-applies the most recently undone command on the active project."
                .into(),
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
            id: "frame.render".into(),
            title: "Render Frame".into(),
            description: "Renders the active project frame at the given tick headlessly.".into(),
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
            description: "Returns the active versioned application settings and layout.".into(),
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
                "Updates theme, accent colour, UI scale, or layout and persists them if configured."
                    .into(),
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "theme": { "type": "string", "enum": ["dark", "light", "system"] },
                    "editor_theme": { "type": "string", "enum": ["titanium", "basalt", "spruce", "ink"] },
                    "accent_color": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
                    "ui_scale": { "type": "number", "minimum": 0.75, "maximum": 2.0 },
                    "layout": layout_schema()
                }
            }),
            result_schema: settings_schema(),
        },
        CommandDescriptor {
            id: "settings.reset".into(),
            title: "Reset Settings".into(),
            description: "Resets all application settings and layout to defaults.".into(),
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
            undoable: false,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            result_schema: layout_schema(),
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
            "panel": { "type": "string", "enum": ["media", "viewer", "inspector", "timeline"] },
            "axis": { "type": "string", "enum": ["horizontal", "vertical"] },
            "shares": { "type": "array", "items": { "type": "number", "exclusiveMinimum": 0 } },
            "children": { "type": "array", "items": { "type": "object" } },
            "active": { "type": "integer", "minimum": 0 }
        }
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
            "layout": layout_schema()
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
