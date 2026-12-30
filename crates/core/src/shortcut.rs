//! Framework-independent keyboard shortcut model, Kiri's own default keymap,
//! override validation, and conflict detection.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Maximum serialized byte length allowed for a shortcut string.
pub const MAX_SHORTCUT_STRING_LEN: usize = 64;

/// Maximum number of user shortcut overrides stored in settings.
pub const MAX_SHORTCUT_OVERRIDES: usize = 256;

/// Maximum byte length for a command identifier key in a shortcut override map.
pub const MAX_COMMAND_ID_LEN: usize = 128;

/// Normalized cross-platform keyboard shortcut binding.
///
/// `primary` represents `Ctrl` on Windows/Linux and `Cmd` on macOS.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct KeyBinding {
    pub primary: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl KeyBinding {
    /// Constructs a validated binding from modifier flags and a canonical key name.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidShortcut`] if `key` is not a recognized key name.
    pub fn new(primary: bool, alt: bool, shift: bool, key: &str) -> Result<Self, CoreError> {
        let normalized_key = normalize_key_name(key)
            .ok_or_else(|| CoreError::InvalidShortcut(format!("unsupported key '{key}'")))?;
        Ok(Self {
            primary,
            alt,
            shift,
            key: normalized_key.to_owned(),
        })
    }

    /// Parses a human-readable shortcut string such as `"Ctrl+Shift+Z"`, `"Ctrl+,"`, or `"F1"`.
    ///
    /// Accepts `Ctrl`, `Control`, `Cmd`, `Command`, or `Primary` for `primary`, and `Option` for
    /// `alt` (case-insensitive).
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidShortcut`] on empty, oversized, duplicate-modifier, or unknown tokens.
    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidShortcut(
                "shortcut cannot be empty".into(),
            ));
        }
        if trimmed.len() > MAX_SHORTCUT_STRING_LEN {
            return Err(CoreError::InvalidShortcut(format!(
                "shortcut exceeds maximum length of {MAX_SHORTCUT_STRING_LEN} bytes"
            )));
        }

        // Preserve a literal trailing `+` key token if written as `Ctrl++` or `+`.
        let tokens: Vec<&str> = if trimmed == "+" {
            vec!["+"]
        } else if let Some(prefix) = trimmed.strip_suffix("++") {
            let mut parts: Vec<&str> = prefix.split('+').collect();
            parts.push("+");
            parts
        } else {
            trimmed.split('+').collect()
        };

        let mut primary = false;
        let mut alt = false;
        let mut shift = false;
        let mut key: Option<&'static str> = None;

        for (idx, part) in tokens.iter().enumerate() {
            let tok = part.trim();
            if tok.is_empty() {
                return Err(CoreError::InvalidShortcut(format!(
                    "empty segment in shortcut '{trimmed}'"
                )));
            }
            let is_last = idx + 1 == tokens.len();
            if !is_last {
                match tok.to_ascii_lowercase().as_str() {
                    "ctrl" | "control" | "cmd" | "command" | "primary" => {
                        if primary {
                            return Err(CoreError::InvalidShortcut(format!(
                                "duplicate primary modifier in '{trimmed}'"
                            )));
                        }
                        primary = true;
                    }
                    "alt" | "option" => {
                        if alt {
                            return Err(CoreError::InvalidShortcut(format!(
                                "duplicate alt modifier in '{trimmed}'"
                            )));
                        }
                        alt = true;
                    }
                    "shift" => {
                        if shift {
                            return Err(CoreError::InvalidShortcut(format!(
                                "duplicate shift modifier in '{trimmed}'"
                            )));
                        }
                        shift = true;
                    }
                    other => {
                        return Err(CoreError::InvalidShortcut(format!(
                            "unknown modifier '{other}' in '{trimmed}'"
                        )));
                    }
                }
            } else {
                let normalized = normalize_key_name(tok).ok_or_else(|| {
                    CoreError::InvalidShortcut(format!("unsupported key '{tok}' in '{trimmed}'"))
                })?;
                key = Some(normalized);
            }
        }

        let Some(final_key) = key else {
            return Err(CoreError::InvalidShortcut(format!(
                "missing key in shortcut '{trimmed}'"
            )));
        };

        Ok(Self {
            primary,
            alt,
            shift,
            key: final_key.to_owned(),
        })
    }

    /// Formats the binding in canonical normalized form (e.g., `"Ctrl+Shift+Z"`, `"Ctrl+,"`).
    #[must_use]
    pub fn canonical_string(&self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.primary {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    /// Number of modifier keys held (higher specificity must be matched before lower specificity).
    #[must_use]
    pub const fn specificity(&self) -> u8 {
        (self.primary as u8) + (self.alt as u8) + (self.shift as u8)
    }

    /// Returns whether this binding could interfere with typing inside a focused text input.
    #[must_use]
    pub fn conflicts_with_text_editing(&self) -> bool {
        if self.primary || self.alt {
            return false;
        }
        // Function keys and Escape do not insert text.
        !(self.key == "Escape" || is_function_key(&self.key))
    }
}

fn is_function_key(key: &str) -> bool {
    matches!(
        key,
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12"
    )
}

/// Normalizes a key name or symbol to Kiri's closed canonical key table.
#[must_use]
pub fn normalize_key_name(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "a" => Some("A"),
        "b" => Some("B"),
        "c" => Some("C"),
        "d" => Some("D"),
        "e" => Some("E"),
        "f" => Some("F"),
        "g" => Some("G"),
        "h" => Some("H"),
        "i" => Some("I"),
        "j" => Some("J"),
        "k" => Some("K"),
        "l" => Some("L"),
        "m" => Some("M"),
        "n" => Some("N"),
        "o" => Some("O"),
        "p" => Some("P"),
        "q" => Some("Q"),
        "r" => Some("R"),
        "s" => Some("S"),
        "t" => Some("T"),
        "u" => Some("U"),
        "v" => Some("V"),
        "w" => Some("W"),
        "x" => Some("X"),
        "y" => Some("Y"),
        "z" => Some("Z"),
        "0" => Some("0"),
        "1" => Some("1"),
        "2" => Some("2"),
        "3" => Some("3"),
        "4" => Some("4"),
        "5" => Some("5"),
        "6" => Some("6"),
        "7" => Some("7"),
        "8" => Some("8"),
        "9" => Some("9"),
        "f1" => Some("F1"),
        "f2" => Some("F2"),
        "f3" => Some("F3"),
        "f4" => Some("F4"),
        "f5" => Some("F5"),
        "f6" => Some("F6"),
        "f7" => Some("F7"),
        "f8" => Some("F8"),
        "f9" => Some("F9"),
        "f10" => Some("F10"),
        "f11" => Some("F11"),
        "f12" => Some("F12"),
        "," | "comma" => Some(","),
        "." | "period" => Some("."),
        "/" | "slash" => Some("/"),
        ";" | "semicolon" => Some(";"),
        "'" | "quote" => Some("'"),
        "[" | "openbracket" | "bracketleft" => Some("["),
        "]" | "closebracket" | "bracketright" => Some("]"),
        "\\" | "backslash" => Some("\\"),
        "-" | "minus" => Some("-"),
        "=" | "+" | "equals" | "equal" | "plus" => Some("="),
        "`" | "backtick" => Some("`"),
        "space" => Some("Space"),
        "enter" | "return" => Some("Enter"),
        "tab" => Some("Tab"),
        "backspace" => Some("Backspace"),
        "delete" | "del" => Some("Delete"),
        "escape" | "esc" => Some("Escape"),
        "home" => Some("Home"),
        "end" => Some("End"),
        "pageup" | "pgup" => Some("PageUp"),
        "pagedown" | "pgdown" => Some("PageDown"),
        "arrowup" | "up" => Some("Up"),
        "arrowdown" | "down" => Some("Down"),
        "arrowleft" | "left" => Some("Left"),
        "arrowright" | "right" => Some("Right"),
        _ => None,
    }
}

/// Kiri's own original default keymap for currently implemented commands.
#[must_use]
pub fn default_keymap() -> BTreeMap<String, KeyBinding> {
    let entries: [(&str, bool, bool, bool, &str); 25] = [
        ("app.quit", true, false, false, "Q"),
        ("layout.reset", true, false, true, "0"),
        ("project.redo", true, false, false, "Y"),
        ("project.undo", true, false, false, "Z"),
        ("ui.about", false, false, false, "F1"),
        ("ui.command_palette", true, false, false, "K"),
        ("ui.copy_media", true, false, false, "C"),
        ("ui.cut_media", true, false, false, "X"),
        ("ui.delete_media", false, false, false, "Delete"),
        ("ui.import_media", true, false, false, "I"),
        ("ui.new_project", true, false, false, "N"),
        ("ui.open_project", true, false, false, "O"),
        ("ui.paste_media", true, false, false, "V"),
        ("ui.save_as", true, false, true, "S"),
        ("ui.save_project", true, false, false, "S"),
        ("ui.select_all_media", true, false, false, "A"),
        ("ui.settings", true, false, false, ","),
        ("viewer.play_pause", false, false, false, "Space"),
        ("viewer.shuttle_forward", false, false, false, "L"),
        ("viewer.shuttle_reverse", false, false, false, "J"),
        ("viewer.shuttle_stop", false, false, false, "K"),
        ("viewer.step_back", false, false, false, "Left"),
        ("viewer.step_forward", false, false, false, "Right"),
        ("viewer.toggle_fullscreen", false, false, false, "F"),
        ("viewer.zoom_fit", false, false, true, "Z"),
    ];
    let mut map = BTreeMap::new();
    for (cmd_id, primary, alt, shift, key) in entries {
        map.insert(
            cmd_id.to_owned(),
            KeyBinding {
                primary,
                alt,
                shift,
                key: key.to_owned(),
            },
        );
    }
    map
}

/// Resolves the effective keymap by overlaying validated user overrides onto [`default_keymap`].
///
/// An override entry of `None` explicitly unbinds that command.
#[must_use]
pub fn resolve_keymap(
    overrides: &BTreeMap<String, Option<String>>,
) -> BTreeMap<String, KeyBinding> {
    let mut effective = default_keymap();
    for (cmd_id, maybe_raw) in overrides {
        match maybe_raw {
            None => {
                effective.remove(cmd_id);
            }
            Some(raw) => {
                if let Ok(binding) = KeyBinding::parse(raw) {
                    effective.insert(cmd_id.clone(), binding);
                }
            }
        }
    }
    effective
}

/// Describes two or more commands bound to the exact same normalized shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConflict {
    pub binding: String,
    pub command_ids: Vec<String>,
}

/// Finds all shortcut collisions in `effective` in deterministic sorted order.
#[must_use]
pub fn find_conflicts(effective: &BTreeMap<String, KeyBinding>) -> Vec<ShortcutConflict> {
    let mut by_binding: BTreeMap<KeyBinding, Vec<String>> = BTreeMap::new();
    for (cmd_id, binding) in effective {
        by_binding
            .entry(binding.clone())
            .or_default()
            .push(cmd_id.clone());
    }
    let mut conflicts = Vec::new();
    for (binding, mut command_ids) in by_binding {
        if command_ids.len() > 1 {
            command_ids.sort();
            conflicts.push(ShortcutConflict {
                binding: binding.canonical_string(),
                command_ids,
            });
        }
    }
    conflicts
}

/// Validates a user shortcut override map against size, key-format, and command-ID rules.
///
/// # Errors
/// Returns [`CoreError::InvalidShortcut`] if any limit or syntax rule is violated.
pub fn validate_shortcut_overrides(
    overrides: &BTreeMap<String, Option<String>>,
) -> Result<(), CoreError> {
    if overrides.len() > MAX_SHORTCUT_OVERRIDES {
        return Err(CoreError::InvalidShortcut(format!(
            "too many shortcut overrides (max {MAX_SHORTCUT_OVERRIDES})"
        )));
    }
    for (cmd_id, maybe_raw) in overrides {
        if cmd_id.trim().is_empty()
            || cmd_id.len() > MAX_COMMAND_ID_LEN
            || !cmd_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return Err(CoreError::InvalidShortcut(format!(
                "invalid command id '{cmd_id}'"
            )));
        }
        if let Some(raw) = maybe_raw {
            let _ = KeyBinding::parse(raw)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_normalizes_and_rejects_bad_shortcuts() {
        let b1 = KeyBinding::parse("  ctrl + shift + z ").unwrap();
        assert_eq!(b1.canonical_string(), "Ctrl+Shift+Z");
        assert_eq!(b1.specificity(), 2);

        let b2 = KeyBinding::parse("Command+Comma").unwrap();
        assert_eq!(b2.canonical_string(), "Ctrl+,");

        let b3 = KeyBinding::parse("option+arrowleft").unwrap();
        assert_eq!(b3.canonical_string(), "Alt+Left");

        let b4 = KeyBinding::parse("f1").unwrap();
        assert_eq!(b4.canonical_string(), "F1");
        assert!(!b4.conflicts_with_text_editing());

        let space = KeyBinding::parse("Space").unwrap();
        assert!(space.conflicts_with_text_editing());

        for bad in [
            "",
            "   ",
            "Ctrl+",
            "Ctrl+Ctrl+Z",
            "Super+X",
            "Ctrl+UnknownKey",
            "Ctrl++Shift+Z",
        ] {
            assert!(
                KeyBinding::parse(bad).is_err(),
                "expected error for {bad:?}"
            );
        }
    }

    #[test]
    fn default_keymap_has_zero_conflicts() {
        let defaults = default_keymap();
        assert!(!defaults.is_empty());
        assert!(find_conflicts(&defaults).is_empty());
        assert_eq!(defaults["project.redo"].canonical_string(), "Ctrl+Y");
        assert_eq!(defaults["ui.delete_media"].canonical_string(), "Delete");
    }

    #[test]
    fn resolve_and_conflict_detection_work() {
        let mut overrides = BTreeMap::new();
        overrides.insert("ui.about".into(), Some("Ctrl+K".into()));
        overrides.insert("app.quit".into(), None);

        assert!(validate_shortcut_overrides(&overrides).is_ok());
        let effective = resolve_keymap(&overrides);
        assert!(!effective.contains_key("app.quit"));

        let conflicts = find_conflicts(&effective);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].binding, "Ctrl+K");
        assert_eq!(
            conflicts[0].command_ids,
            vec!["ui.about".to_owned(), "ui.command_palette".to_owned()]
        );
    }

    #[test]
    fn validates_override_count_and_command_id_chars() {
        let mut bad_id = BTreeMap::new();
        bad_id.insert("bad id!".into(), Some("F2".into()));
        assert!(validate_shortcut_overrides(&bad_id).is_err());

        let mut too_many = BTreeMap::new();
        for i in 0..=MAX_SHORTCUT_OVERRIDES {
            too_many.insert(format!("cmd.{i}"), None);
        }
        assert!(validate_shortcut_overrides(&too_many).is_err());
    }
}
