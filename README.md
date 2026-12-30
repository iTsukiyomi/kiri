# Kiri

A free, offline, lightweight video editor written in Rust. Still in early development — audio playback and timeline editing aren't built yet.

## What works right now

- **Import & organize media:** Bring in videos, audio, images, and image sequences. Sort, search, colour-label, inspect details, relink missing files, and group clips into bins.
- **Multi-select & move:** Drag-box, `Ctrl+Click`, `Shift+Click`, or `Ctrl+A` to pick multiple clips. Use `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Delete`, or drag clips onto bins (or breadcrumb folders — hold 1s to open).
- **Video preview:** Click any media item to preview it right away. Play/pause (`Space`, loops by default), step frames (`Left`/`Right`), shuttle (`J`/`K`/`L`), zoom/pan, fullscreen (`F`), and switch Full/Half/Quarter quality.
- **Safe projects & undo:** Save/open `.kiri` projects with autosaves, crash recovery, and unlimited undo/redo (`Ctrl+Z` / `Ctrl+Y`).
- **Workspace & CLI:** Rearrange panels, pick themes/accent colours, customize shortcuts in **Settings**, press `Ctrl+K` for commands, or run `kiri-cli` from the terminal.

## Build & run

Needs [Rust](https://rustup.rs/) (1.95+) and [FFmpeg](https://ffmpeg.org/) on your `PATH`.

```bash
cargo run --release -p kiri
cargo run --release -p kiri-cli -- list
```

## License

[GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html)
