//! Bridge between Kiri's framework-independent [`KeyBinding`] and `egui` keyboard input.

use egui::{Event, Key, KeyboardShortcut, Modifiers};
use kiri_engine::KeyBinding;

/// Converts a normalized [`KeyBinding`] into an [`egui::KeyboardShortcut`].
#[must_use]
pub fn to_egui_shortcut(binding: &KeyBinding) -> Option<KeyboardShortcut> {
    let key = canonical_name_to_egui_key(&binding.key)?;
    let mut mods = Modifiers::NONE;
    if binding.primary {
        mods |= Modifiers::COMMAND;
    }
    if binding.alt {
        mods |= Modifiers::ALT;
    }
    if binding.shift {
        mods |= Modifiers::SHIFT;
    }
    Some(KeyboardShortcut::new(mods, key))
}

/// Converts a pressed [`egui::Key`] + [`egui::Modifiers`] into a [`KeyBinding`], if supported.
#[must_use]
pub fn from_egui_key(modifiers: Modifiers, key: Key) -> Option<KeyBinding> {
    let name = egui_key_to_canonical_name(key)?;
    Some(KeyBinding {
        primary: modifiers.command || modifiers.ctrl || modifiers.mac_cmd,
        alt: modifiers.alt,
        shift: modifiers.shift,
        key: name.to_owned(),
    })
}

/// Formats a [`KeyBinding`] for compact UI keycaps (`Cmd` on macOS, `Ctrl` on Windows/Linux).
#[must_use]
pub fn format_binding(ctx: &egui::Context, binding: &KeyBinding) -> String {
    if let Some(sc) = to_egui_shortcut(binding) {
        return ctx.format_shortcut(&sc).replace("Comma", ",");
    }
    binding.canonical_string()
}

/// Checks pressed shortcuts most-specific first (more modifiers first) and returns the matched
/// command ID. When `text_focused` is `true`, skips single-key bindings that conflict with typing.
pub fn match_and_consume_shortcut(
    ui: &mut egui::Ui,
    bindings: &[(String, KeyBinding)],
    text_focused: bool,
) -> Option<String> {
    let mut ordered: Vec<&(String, KeyBinding)> = bindings
        .iter()
        .filter(|(_, b)| !(text_focused && b.conflicts_with_text_editing()))
        .collect();
    // Match most-specific bindings (e.g. Ctrl+Shift+Z) before fewer modifiers (Ctrl+Z).
    ordered.sort_by(|a, b| {
        b.1.specificity()
            .cmp(&a.1.specificity())
            .then(a.0.cmp(&b.0))
    });

    for (cmd_id, binding) in ordered {
        let Some(shortcut) = to_egui_shortcut(binding) else {
            continue;
        };
        if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
            return Some(cmd_id.clone());
        }
    }
    None
}

/// Outcome of inspecting frame key events while recording a new shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureResult {
    /// No shortcut key press occurred this frame.
    None,
    /// User pressed `Escape` to cancel recording.
    Cancel,
    /// Captured a valid normalized shortcut binding.
    Captured(KeyBinding),
}

/// Inspects raw `egui` events for the first non-repeat key press suitable for shortcut binding.
#[must_use]
pub fn capture_shortcut_event(events: &[Event]) -> CaptureResult {
    for event in events {
        if let Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
        {
            if *key == Key::Escape {
                return CaptureResult::Cancel;
            }
            if let Some(binding) = from_egui_key(*modifiers, *key) {
                return CaptureResult::Captured(binding);
            }
        }
    }
    CaptureResult::None
}

fn canonical_name_to_egui_key(name: &str) -> Option<Key> {
    match name {
        "A" => Some(Key::A),
        "B" => Some(Key::B),
        "C" => Some(Key::C),
        "D" => Some(Key::D),
        "E" => Some(Key::E),
        "F" => Some(Key::F),
        "G" => Some(Key::G),
        "H" => Some(Key::H),
        "I" => Some(Key::I),
        "J" => Some(Key::J),
        "K" => Some(Key::K),
        "L" => Some(Key::L),
        "M" => Some(Key::M),
        "N" => Some(Key::N),
        "O" => Some(Key::O),
        "P" => Some(Key::P),
        "Q" => Some(Key::Q),
        "R" => Some(Key::R),
        "S" => Some(Key::S),
        "T" => Some(Key::T),
        "U" => Some(Key::U),
        "V" => Some(Key::V),
        "W" => Some(Key::W),
        "X" => Some(Key::X),
        "Y" => Some(Key::Y),
        "Z" => Some(Key::Z),
        "0" => Some(Key::Num0),
        "1" => Some(Key::Num1),
        "2" => Some(Key::Num2),
        "3" => Some(Key::Num3),
        "4" => Some(Key::Num4),
        "5" => Some(Key::Num5),
        "6" => Some(Key::Num6),
        "7" => Some(Key::Num7),
        "8" => Some(Key::Num8),
        "9" => Some(Key::Num9),
        "F1" => Some(Key::F1),
        "F2" => Some(Key::F2),
        "F3" => Some(Key::F3),
        "F4" => Some(Key::F4),
        "F5" => Some(Key::F5),
        "F6" => Some(Key::F6),
        "F7" => Some(Key::F7),
        "F8" => Some(Key::F8),
        "F9" => Some(Key::F9),
        "F10" => Some(Key::F10),
        "F11" => Some(Key::F11),
        "F12" => Some(Key::F12),
        "," => Some(Key::Comma),
        "." => Some(Key::Period),
        "/" => Some(Key::Slash),
        ";" => Some(Key::Semicolon),
        "'" => Some(Key::Quote),
        "[" => Some(Key::OpenBracket),
        "]" => Some(Key::CloseBracket),
        "\\" => Some(Key::Backslash),
        "-" => Some(Key::Minus),
        "=" => Some(Key::Equals),
        "`" => Some(Key::Backtick),
        "Space" => Some(Key::Space),
        "Enter" => Some(Key::Enter),
        "Tab" => Some(Key::Tab),
        "Backspace" => Some(Key::Backspace),
        "Delete" => Some(Key::Delete),
        "Escape" => Some(Key::Escape),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        "Up" => Some(Key::ArrowUp),
        "Down" => Some(Key::ArrowDown),
        "Left" => Some(Key::ArrowLeft),
        "Right" => Some(Key::ArrowRight),
        _ => None,
    }
}

fn egui_key_to_canonical_name(key: Key) -> Option<&'static str> {
    match key {
        Key::A => Some("A"),
        Key::B => Some("B"),
        Key::C => Some("C"),
        Key::D => Some("D"),
        Key::E => Some("E"),
        Key::F => Some("F"),
        Key::G => Some("G"),
        Key::H => Some("H"),
        Key::I => Some("I"),
        Key::J => Some("J"),
        Key::K => Some("K"),
        Key::L => Some("L"),
        Key::M => Some("M"),
        Key::N => Some("N"),
        Key::O => Some("O"),
        Key::P => Some("P"),
        Key::Q => Some("Q"),
        Key::R => Some("R"),
        Key::S => Some("S"),
        Key::T => Some("T"),
        Key::U => Some("U"),
        Key::V => Some("V"),
        Key::W => Some("W"),
        Key::X => Some("X"),
        Key::Y => Some("Y"),
        Key::Z => Some("Z"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::F1 => Some("F1"),
        Key::F2 => Some("F2"),
        Key::F3 => Some("F3"),
        Key::F4 => Some("F4"),
        Key::F5 => Some("F5"),
        Key::F6 => Some("F6"),
        Key::F7 => Some("F7"),
        Key::F8 => Some("F8"),
        Key::F9 => Some("F9"),
        Key::F10 => Some("F10"),
        Key::F11 => Some("F11"),
        Key::F12 => Some("F12"),
        Key::Comma => Some(","),
        Key::Period => Some("."),
        Key::Slash => Some("/"),
        Key::Semicolon => Some(";"),
        Key::Quote => Some("'"),
        Key::OpenBracket => Some("["),
        Key::CloseBracket => Some("]"),
        Key::Backslash => Some("\\"),
        Key::Minus => Some("-"),
        Key::Equals | Key::Plus => Some("="),
        Key::Backtick => Some("`"),
        Key::Space => Some("Space"),
        Key::Enter => Some("Enter"),
        Key::Tab => Some("Tab"),
        Key::Backspace => Some("Backspace"),
        Key::Delete => Some("Delete"),
        Key::Escape => Some("Escape"),
        Key::Home => Some("Home"),
        Key::End => Some("End"),
        Key::PageUp => Some("PageUp"),
        Key::PageDown => Some("PageDown"),
        Key::ArrowUp => Some("Up"),
        Key::ArrowDown => Some("Down"),
        Key::ArrowLeft => Some("Left"),
        Key::ArrowRight => Some("Right"),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use kiri_engine::default_keymap;

    #[test]
    fn every_default_binding_converts_to_egui_shortcut() {
        for (cmd_id, binding) in default_keymap() {
            assert!(
                to_egui_shortcut(&binding).is_some(),
                "failed converting default binding for {cmd_id}: {binding:?}"
            );
        }
    }

    #[test]
    fn matches_more_specific_shortcut_before_fewer_modifiers() {
        let ctx = egui::Context::default();
        let bindings = vec![
            (
                "project.undo".to_owned(),
                KeyBinding::parse("Ctrl+Z").unwrap(),
            ),
            (
                "project.redo".to_owned(),
                KeyBinding::parse("Ctrl+Shift+Z").unwrap(),
            ),
        ];
        let input = egui::RawInput {
            events: vec![Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
            }],
            ..Default::default()
        };
        let mut matched = None;
        let mut out = ctx.run_ui(input, |ui| {
            matched = match_and_consume_shortcut(ui, &bindings, false);
        });
        out.textures_delta.clear();
        assert_eq!(matched.as_deref(), Some("project.redo"));
    }

    #[test]
    fn capture_handles_cancel_and_roundtrips_binding() {
        let cancel = capture_shortcut_event(&[Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        assert_eq!(cancel, CaptureResult::Cancel);

        let captured = capture_shortcut_event(&[Event::Key {
            key: Key::K,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
        }]);
        let CaptureResult::Captured(b) = captured else {
            assert!(matches!(captured, CaptureResult::Captured(_)));
            return;
        };
        assert_eq!(b.canonical_string(), "Ctrl+Shift+K");
    }
}
