//! Runtime command registry mapping stable command IDs to descriptors and handlers.

use std::collections::BTreeMap;

use kiri_core::{CommandDescriptor, CommandScope};
use serde_json::Value;

use crate::commands::command_descriptors;
use crate::engine::Engine;
use crate::error::EngineError;

/// Function signature for headless command handlers stored in [`CommandRegistry`].
pub type CommandHandler = fn(&mut Engine, &Value) -> Result<Value, EngineError>;

/// One registered entry in [`CommandRegistry`].
#[derive(Clone)]
pub struct RegisteredCommand {
    pub descriptor: CommandDescriptor,
    pub handler: Option<CommandHandler>,
}

/// Self-describing registry of every command supported by Kiri.
///
/// Both headless (`kiri-cli`, tests) and UI (`kiri-ui` menus, shortcuts, palette)
/// resolve command metadata and dispatch through this single table.
#[derive(Clone)]
pub struct CommandRegistry {
    commands: BTreeMap<String, RegisteredCommand>,
}

impl std::fmt::Debug for CommandRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandRegistry")
            .field("count", &self.commands.len())
            .finish()
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandRegistry {
    /// Builds the registry containing all Kiri built-in commands.
    #[must_use]
    pub fn new() -> Self {
        let mut commands = BTreeMap::new();
        for descriptor in command_descriptors() {
            let handler = match descriptor.scope {
                CommandScope::Headless => handler_for_id(&descriptor.id),
                CommandScope::Ui => None,
            };
            commands.insert(
                descriptor.id.clone(),
                RegisteredCommand {
                    descriptor,
                    handler,
                },
            );
        }
        Self { commands }
    }

    /// Returns descriptors for all registered commands in deterministic sorted ID order.
    #[must_use]
    pub fn list(&self) -> Vec<CommandDescriptor> {
        self.commands
            .values()
            .map(|entry| entry.descriptor.clone())
            .collect()
    }

    /// Looks up a command descriptor by ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&CommandDescriptor> {
        self.commands.get(id).map(|entry| &entry.descriptor)
    }

    /// Returns whether a command ID is registered.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.commands.contains_key(id)
    }

    /// Dispatches a command ID against `engine`.
    ///
    /// # Errors
    /// Returns [`EngineError::UnknownCommand`] if `id` is unregistered,
    /// [`EngineError::InvalidParams`] if `id` requires the UI window, or the handler error.
    pub fn dispatch(
        &self,
        engine: &mut Engine,
        command_id: &str,
        params: &Value,
    ) -> Result<Value, EngineError> {
        let Some(entry) = self.commands.get(command_id) else {
            return Err(EngineError::UnknownCommand(command_id.to_owned()));
        };
        if entry.descriptor.scope == CommandScope::Ui {
            return Err(EngineError::InvalidParams(format!(
                "command '{command_id}' requires the Kiri window"
            )));
        }
        let Some(handler) = entry.handler else {
            return Err(EngineError::Internal(format!(
                "command '{command_id}' has no registered handler"
            )));
        };
        handler(engine, params)
    }
}

fn handler_for_id(id: &str) -> Option<CommandHandler> {
    match id {
        "app.info" => Some(Engine::dispatch_app_info),
        "project.new" => Some(Engine::dispatch_project_new),
        "project.info" => Some(Engine::dispatch_project_info),
        "project.rename" => Some(Engine::dispatch_project_rename),
        "project.undo" => Some(Engine::dispatch_project_undo),
        "project.redo" => Some(Engine::dispatch_project_redo),
        "project.open" => Some(Engine::dispatch_project_open),
        "project.save" => Some(Engine::dispatch_project_save),
        "project.save_as" => Some(Engine::dispatch_project_save_as),
        "project.close" => Some(Engine::dispatch_project_close),
        "sequence.add" => Some(Engine::dispatch_sequence_add),
        "track.add" => Some(Engine::dispatch_track_add),
        "clip.add" => Some(Engine::dispatch_clip_add),
        "clip.remove" => Some(Engine::dispatch_clip_remove),
        "recent.list" => Some(Engine::dispatch_recent_list),
        "recent.clear" => Some(Engine::dispatch_recent_clear),
        "autosave.run" => Some(Engine::dispatch_autosave_run),
        "autosave.list" => Some(Engine::dispatch_autosave_list),
        "recovery.list" => Some(Engine::dispatch_recovery_list),
        "recovery.recover" => Some(Engine::dispatch_recovery_recover),
        "recovery.discard" => Some(Engine::dispatch_recovery_discard),
        "history.list" => Some(Engine::dispatch_history_list),
        "history.jump" => Some(Engine::dispatch_history_jump),
        "frame.render" => Some(Engine::dispatch_frame_render),
        "settings.get" => Some(Engine::dispatch_settings_get),
        "settings.set" => Some(Engine::dispatch_settings_set),
        "settings.reset" => Some(Engine::dispatch_settings_reset),
        "layout.get" => Some(Engine::dispatch_layout_get),
        "layout.set" => Some(Engine::dispatch_layout_set),
        "layout.reset" => Some(Engine::dispatch_layout_reset),
        "shortcuts.list" => Some(Engine::dispatch_shortcuts_list),
        "shortcuts.set" => Some(Engine::dispatch_shortcuts_set),
        "shortcuts.reset" => Some(Engine::dispatch_shortcuts_reset),
        "media.import" => Some(Engine::dispatch_media_import),
        "media.commit_import" => Some(Engine::dispatch_media_commit_import),
        "media.list" => Some(Engine::dispatch_media_list),
        "media.info" => Some(Engine::dispatch_media_info),
        "media.remove" => Some(Engine::dispatch_media_remove),
        "media.move" => Some(Engine::dispatch_media_move),
        "media.copy" => Some(Engine::dispatch_media_copy),
        "media.set_label" => Some(Engine::dispatch_media_set_label),
        "media.check_offline" => Some(Engine::dispatch_media_check_offline),
        "media.relink" => Some(Engine::dispatch_media_relink),
        "media.probe" => Some(Engine::dispatch_media_probe),
        "media.thumbnail" => Some(Engine::dispatch_media_thumbnail),
        "media.cache_stats" => Some(Engine::dispatch_media_cache_stats),
        "media.cache_clear" => Some(Engine::dispatch_media_cache_clear),
        "bin.create" => Some(Engine::dispatch_bin_create),
        "bin.rename" => Some(Engine::dispatch_bin_rename),
        "bin.remove" => Some(Engine::dispatch_bin_remove),
        "bin.set_label" => Some(Engine::dispatch_bin_set_label),
        "viewer.load" => Some(Engine::dispatch_viewer_load),
        "viewer.status" => Some(Engine::dispatch_viewer_status),
        "viewer.play" => Some(Engine::dispatch_viewer_play),
        "viewer.pause" => Some(Engine::dispatch_viewer_pause),
        "viewer.play_pause" => Some(Engine::dispatch_viewer_play_pause),
        "viewer.shuttle" => Some(Engine::dispatch_viewer_shuttle),
        "viewer.seek" => Some(Engine::dispatch_viewer_seek),
        "viewer.step" => Some(Engine::dispatch_viewer_step),
        "viewer.frame" => Some(Engine::dispatch_viewer_frame),
        "viewer.set_zoom" => Some(Engine::dispatch_viewer_set_zoom),
        "viewer.toggle_fullscreen" => Some(Engine::dispatch_viewer_toggle_fullscreen),
        "viewer.cache_stats" => Some(Engine::dispatch_viewer_cache_stats),
        "viewer.cache_clear" => Some(Engine::dispatch_viewer_cache_clear),
        _ => None,
    }
}
