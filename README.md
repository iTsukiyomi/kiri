# Kiri

A free, offline, lightweight video editor written in Rust.

Kiri is built to run smoothly on modest hardware with no accounts, no cloud, no watermarks, and no locked features. It is being built step by step, so this page only lists what works today.

> **Early development:** Kiri is still in its early building phase. You can create projects, manage your media library, inspect files, and customize the workspace, while video playback and timeline editing are coming next.

## What you can do right now

- **Import and organize media:** Bring in videos, audio files, still images, and numbered image sequences by clicking **Import**, choosing a folder, or dragging and dropping files straight into the app. Large imports run in the background so the window stays responsive, and broken files show a clear error instead of stopping the rest.
- **Inspect your files:** Kiri reads file details using FFmpeg — container, codecs, pixel format, resolution, frame rate (including variable frame rate detection), duration, audio channels, sample rate, file size, and missing frames in image sequences.
- **Bins, labels, search, and views:** Group media into folders (bins), tag items with colour labels, search and sort your library, and switch between **Grid** and **List** views. Thumbnails generate in the background and are saved in a size-limited cache.
- **Offline media tracking:** If a file moves or gets deleted, Kiri marks it offline and lets you relink it right from the media panel or inspector.
- **Safe projects with crash recovery:** Create, open, save, and reopen `.kiri` projects with recent-project history on the Welcome screen, rolling autosaves, and a recovery banner that restores unsaved edits after an unexpected shutdown.
- **Unlimited undo, redo, and history:** Step back and forward through your edits or jump straight to any point in the **History** panel.
- **Customizable workspace:** Drag, tab, and resize panels however you like. Pick from four studio themes (Titanium, Basalt, Spruce, Midnight Ink) in Dark, Light, or System mode, choose an accent colour, adjust UI scale, and change autosave, thumbnail cache size, and keyboard shortcuts in **Settings**.
- **Command palette & keyboard control:** Press `Ctrl+K` to search and run actions from the keyboard.
- **Headless CLI (`kiri-cli`):** Almost every project, settings, and media action also works from the command line with JSON input and output, with no window needed.

## Running Kiri

### Requirements

- [Rust](https://rustup.rs/) (stable, version 1.95 or newer)
- [FFmpeg and FFprobe](https://ffmpeg.org/) installed on your `PATH` (used for reading media details and creating thumbnails)

### Build and run

```bash
# Desktop app
cargo run --release -p kiri

# Command-line tool
cargo run --release -p kiri-cli -- list
```

### Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Project layout

| Path | What lives here |
| --- | --- |
| `crates/core` | Time base (integer ticks), project model, undo history, settings, shortcuts |
| `crates/media` | File discovery, image sequences, FFmpeg probing, thumbnails, and cache |
| `crates/render` | Frame rendering |
| `crates/audio` | Audio crate (reserved for upcoming audio playback) |
| `crates/ai` | Optional AI crate (reserved for later) |
| `crates/engine` | Shared headless engine that powers both the app and the CLI |
| `crates/ui` | Native desktop interface built with `egui` |
| `apps/kiri` | Desktop app |
| `apps/kiri-cli` | Headless command-line tool |

## License

Kiri is free software licensed under the [GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html) license.
