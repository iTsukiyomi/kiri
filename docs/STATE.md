# State

## Completed steps
- **Step 01: done** — Workspace skeleton and UI shell (`K01.1`-`K01.9`). Approved by user.

## Built in Step 01
- **Cargo workspace (`Cargo.toml`, `.gitignore`):** `edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, `GPL-3.0-or-later`, workspace lints forbidding `unsafe_code` and denying `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`.
  - Crates: `crates/core` (`kiri-core`), `crates/media` (`kiri-media`), `crates/render` (`kiri-render`), `crates/audio` (`kiri-audio`), `crates/ai` (`kiri-ai`), `crates/engine` (`kiri-engine`), `crates/ui` (`kiri-ui`).
  - Apps: `apps/kiri` (`kiri`, wgpu + egui 0.38.1), `apps/kiri-cli` (`kiri-cli`, headless, zero GUI deps).
  - Dependencies point downward only: `kiri-ui` and `kiri-cli` depend solely on `kiri-engine` for project/command access.
- **Core (`kiri-core`):**
  - `TICKS_PER_SECOND = 254_016_000_000`, `Tick(i64)` with checked arithmetic, `FrameRate` with validated non-zero numerator/denominator (enforced on serde deserialization as well as constructors).
  - `ProjectId` validated on construction and deserialization; `Project` with invariant validation, `ProjectSummary`, immutable `with_name`.
  - `CommandDescriptor`, `CommandError`, `ErrorCode` (`SCREAMING_SNAKE_CASE`), `CommandResponse`, `BatchStep` (`deny_unknown_fields`), `BatchStepResult`, `BatchResponse`, bounded `UndoStack`.
- **Render (`kiri-render`):**
  - `FrameBuffer` (RGBA8, deterministic FNV-1a checksum) and `render_empty_frame` with `MAX_FRAME_BYTES` (256 MiB) allocation cap.
- **Engine (`kiri-engine`):**
  - Headless `Engine` API (`new_project`, `open_project`, `save_project`, `render_frame`, `list_commands`, `execute`, `execute_envelope`, `execute_batch`).
  - Registered commands with JSON schemas: `app.info`, `project.new`, `project.info`, `project.rename`, `project.undo`, `project.redo`, `project.open`, `project.save`, `frame.render`.
  - Atomic saves (same-dir unique temp file with collision retry and long/non-UTF-8 filename handling, `sync_all`, rename, Unix parent-dir `sync_all`) and byte-capped reads (16 MiB).
  - Re-exports command/protocol types so UI and CLI never depend directly on `kiri-core`.
- **UI shell (`kiri-ui` + `apps/kiri`):**
  - Calm dark theme active by default (`ThemeTokens::dark()`; `ThemeTokens::light()` also defined and WCAG AA contrast-tested) on an 8 px spacing grid with single muted teal accent.
  - Original geometric vector icons painted via `egui::Painter` (`KiriMark`, `Media`, `Viewer`, `Inspector`, `Timeline`, `Info`, `Quit`).
  - Menu bar with working `File -> Quit` (`Ctrl+Q` / `Cmd+Q`) and `Help -> About` dialog backed by the `app.info` engine command (`Escape` closes dialog).
  - Empty `Media`, `Viewer`, `Inspector`, and `Timeline` panels with centered next-step empty-state text, no placeholder buttons/tabs/menus/settings.
  - `apps/kiri/src/diagnostics.rs`: `tracing-subscriber` stderr logging (`EnvFilter`) and direct-to-stderr non-reentrant panic hook.
- **Headless CLI (`apps/kiri-cli`):**
  - `list`, `run <command> [--params <json> | --params-file <path>] [--project <path>] [--save <path>]`, and `batch <file | -> [--project <path>] [--save <path>]`.
  - Zero-dependency `args_os()` parser (supports non-UTF-8 file paths, rejects duplicate/conflicting flags, logs and help go to stderr, stdout strictly JSON).
  - Exit codes: `0` OK, `2` invalid input/validation, `3` unknown command, `4` project not found / IO, `5` render / internal error.
  - Batch mode runs sequentially and stops on the first error.
- **CI (`.github/workflows/ci.yml`):**
  - `ubuntu-latest` and `windows-latest` matrix with `permissions: contents: read`, Rust cache, Linux UI deps, and all 4 gates (`fmt --check`, `clippy --all-targets -- -D warnings`, `test`, `build --release`).
- **Project rule update:** Updated `AGENTS.md` and `.agents/workflows/step.md` to require user approval before committing each step.

## Measured numbers (Windows 11 / MSVC, release build)
- `kiri.exe`: `14,732,288` bytes (~14.05 MB)
- `kiri-cli.exe`: `1,425,920` bytes (~1.36 MB)
- `kiri.exe` settled idle RAM (`t=4s..7s`): `169.6 MB` (target `< 250 MB`)
- `kiri.exe` settled idle CPU (`t=4s..7s`, 3s window): `0.0000 s` delta (~0%)
- `cargo test`: 36 passed, 0 failed (`kiri`: 1, `kiri-cli`: 3 unit + 4 integration, `kiri-core`: 13, `kiri-engine`: 8, `kiri-render`: 2, `kiri-ui`: 5).

## Known issues & unverified items
- **Not verified on Linux:** Build, Wayland/X11 window open/close, and CI `apt-get` package list were not executed on Linux (no Rust toolchain installed in WSL `archlinux`, and `DISPLAY` is empty).
- **Not verified visually by hand:** Interactive `1366x768` window resizing, menu interaction, and About dialog rendering were exercised in headless `egui` unit tests and process open/close smoke tests, not visually inspected on screen by the agent.
- **Windows release stderr:** `apps/kiri` uses `windows_subsystem = "windows"` in release builds, so stderr logs/panics are only visible when launched with redirected stderr or in debug builds (a crash-log file can be added later if desired).
- **Minor follow-ups deferred from Step 01 review:** `NEXT_PROJECT_SEQ` starts at `1` per process (CLI runs create `proj-1` unless overridden); `crates/render` uses a 4-byte push loop for empty frames (fine for Step 01, optimize if needed for large frames); `Icon::Info`/`Icon::Quit` are currently unused outside tests.
- **No settings added** in Step 01.

## Decisions
- Used `eframe`/`egui` `0.38.1` (`wgpu 30.0.2`), which requires `rust-version = "1.95"` and uses `eframe::App::ui`, `egui::Panel`, and `Context::set_style_of` / `set_theme`.
- Built a minimal zero-dependency `args_os()` CLI parser in `kiri-cli` instead of `clap` to keep stdout strictly JSON and keep the CLI binary small (~1.36 MB).
- Re-exported `kiri-core` protocol types from `kiri-engine` so `kiri-ui` and `kiri-cli` satisfy the strict layer boundary in `AGENTS.md`.
- Removed unused `kiri-media`, `kiri-audio`, and `kiri-ai` entries from `[workspace.dependencies]` (while keeping all three crates in `[workspace.members]`) until later steps wire them in, keeping builds warning-free.
