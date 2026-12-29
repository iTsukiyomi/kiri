# State

## Completed steps
- **Step 01: done** — Workspace skeleton and UI shell (`K01.1`-`K01.9`). Approved by user.
- **Step 02: done** — Settings window and dockable layout (`K02.1`-`K02.4`). Approved by user.
- **Step 03: done** — Commands, unlimited undo/redo, history panel, command palette, and shortcuts (`K03.1`-`K03.6`). Approved by user.
- **Step 04: done** — Project model and safety (`K04.1`-`K04.7`). Approved by user.

## Built in Step 04
- **Core (`kiri-core`):**
  - `crates/core/src/time.rs`: added `Tick::from_seconds_i64`, pure integer `Tick::to_timecode` (`HH:MM:SS:FF`), `FrameRate::FPS_23_976`, `FrameRate::FPS_50`, and `FrameRate::ALL_PRESETS`.
  - `crates/core/src/id.rs`: extracted `validate_id_value` + `define_id!` macro; added `SequenceId`, `TrackId`, and `ClipId` alongside `ProjectId`.
  - `crates/core/src/project.rs`: bumped `PROJECT_SCHEMA_VERSION = 2` (`MIN_PROJECT_SCHEMA_VERSION = 1`). Added `TrackKind` (`video` | `audio`), `Clip`, `Track` (unique clip IDs, non-overlapping interval check, `MAX_CLIPS_PER_TRACK = 100_000`), `Sequence` (default `V1` + `A1`, `MAX_TRACKS_PER_SEQUENCE = 256`), `Project.active_sequence_id` + `sequences` (`MAX_SEQUENCES_PER_PROJECT = 64`), `ProjectSummary` counts (`sequence_count`, `track_count`, `clip_count`), immutable edit helpers (`with_added_sequence`, `with_added_track`, `with_added_clip`, `with_removed_clip`), and `Project::from_json_bytes` with automatic **v1 → v2 migration**.
  - `crates/core/src/settings.rs`: added `autosave_interval_secs` (default `60`; valid `0` or `10..=3600`), `autosave_versions_to_keep` (default `5`; valid `1..=50`), `recent_projects` (max `10`, deduplicated most-recent-first), validators, and immutable helpers.
  - `crates/core/src/shortcut.rs`: added `ui.new_project` (`Ctrl+N`), `ui.open_project` (`Ctrl+O`), `ui.save_project` (`Ctrl+S`), and `ui.save_as` (`Ctrl+Shift+S`).
  - Added `CoreError::InvalidProjectModel`.
- **Engine (`kiri-engine`):**
  - `crates/engine/src/recovery.rs`: rolling atomic autosaves (`write_autosave`, `list_autosaves`, pruning newest `keep_count`) and append-only JSONL crash-recovery journal (`append_journal_entry` with `sync_all()`, `read_journal_entries` tolerating torn trailing line, `clear_journal`, `list_recovery_candidates`, 32 MiB cap).
  - `crates/engine/src/storage.rs`: updated `load_project_file` to preserve `INVALID_PARAMS` on malformed JSON while transparently migrating legacy v1 project files to v2.
  - `crates/engine/src/commands.rs`, `registry.rs`, `engine.rs`: registered `project.save_as`, `project.close`, `sequence.add`, `track.add`, `clip.add`, `clip.remove`, `recent.list`, `recent.clear`, `autosave.run`, `autosave.list`, `recovery.list`, `recovery.recover`, `recovery.discard`, `ui.new_project`, `ui.open_project`, `ui.save_project`, `ui.save_as`, and `ui.welcome`. Relaxed `project.save` `path` to optional (falls back to active `project_path`), updated `project_summary_schema` with `sequence_count`, `track_count`, and `clip_count`, wired `tracing.workspace = true` (zero new crates) for structured warnings/migration logs, and added `data_dir` + `tick_autosave(now_ms)` + `mark_clean_close()`.
  - `crates/engine/tests/headless.rs`: added headless tests for sequence/track/clip commands + undo, v1 → v2 migration + recent persistence, and rolling autosave pruning + torn-line journal recovery.
- **CLI (`apps/kiri-cli`):**
  - Added `autosave_recovery_and_sequence_clip_work_via_cli` end-to-end test proving unsaved edits survive across separate CLI processes and recover headlessly via `recovery.list` + `recovery.recover`.
- **UI (`kiri-ui`):**
  - `crates/ui/src/welcome.rs`: calm studio Welcome screen with optional top crash-recovery banner (`Recover` / `Discard`, singular/plural edit count), left brand & action rail (`New Project`, `Open Project…`, Command Palette hint), and right `Recent projects` pane with `(missing)` status, `Clear` button, hover full-path tooltips, and clipped ellipsis truncation (`LayoutJob` + `TextWrapping::truncate_at_width`).
  - `crates/ui/src/project_dialogs.rs`: frameless movable always-centered `New Project` dialog (`1080p`/`720p`/`4K`, `24`/`25`/`30`/`60`/`29.97`/`59.94` fps).
  - Native OS file pickers (`Open Project…`, `Save As…`, and first-time `Save`) via `rfd = "0.16"` (MIT; Windows Explorer `IFileOpenDialog`/`IFileSaveDialog`, Linux `xdg-portal`) in `crates/ui/src/app.rs` running on a background thread under `catch_unwind` with `ctx.request_repaint()` so the UI never blocks. Filters to `*.kiri` and automatically appends `.kiri` when saving without an extension. Added `suggested_project_filename` + `ensure_kiri_extension` unit test.
  - `crates/ui/src/settings_window.rs`: added incremental **`Project`** sidebar category (`Autosave interval` segmented presets `Off | 30s | 1m | 2m | 5m` + `Versions to keep` slider `1..=50`), wired into draft diffing, search, and `Reset | Apply | Done`.
  - `crates/ui/src/command_palette.rs`: gated new project-dependent commands (`project.save_as`, `project.close`, `sequence.add`, `track.add`, `clip.add`, `clip.remove`, `autosave.run`, `autosave.list`, `ui.save_project`, `ui.save_as`) behind `has_project`.
  - `crates/ui/src/app.rs`: shows Welcome screen when no project is open, subtle top-right active project name + dirty dot when open, expanded `File` menu (`New Project…`, `Open Project…`, `Save`, `Save As…`, `Close Project`, `Settings…`, `Quit`) routed through `dispatch_command`, periodic `tick_autosave`, and clean journal clearing on quit/close.
  - `crates/ui/src/icons.rs`: added `Icon::Plus`, `Icon::Folder`, `Icon::Save`, and `Icon::Restore`.
- **Docs & rules:** Added [`docs/PROJECT_FORMAT.md`](file:///d:/kiri/docs/PROJECT_FORMAT.md) documenting schema v2, integer tick base, validation bounds, v1 → v2 migration, rolling autosaves, and crash-recovery journals; updated `.agents/rules/03-ui.md` incremental Settings sidebar categories (`Application`, `Project`, `Shortcuts`).

## Built in Step 03
- **Core (`kiri-core`):**
  - `crates/core/src/shortcut.rs`: framework-independent `KeyBinding` parser/normalizer (`primary` = Ctrl/Cmd, `alt`, `shift`, closed key allowlist, text-editing conflict detection, specificity ordering), Kiri's own conflict-free default keymap (`app.quit` `Ctrl+Q`, `layout.reset` `Ctrl+Shift+0`, `project.undo` `Ctrl+Z`, `project.redo` `Ctrl+Shift+Z`, `ui.about` `F1`, `ui.command_palette` `Ctrl+K`, `ui.settings` `Ctrl+,`), override validator (capped at 256 entries), and `find_conflicts` detector.
  - `crates/core/src/command.rs`: upgraded `UndoStack` to **unlimited** depth with labeled `HistoryEntry` records, `HistorySnapshot` cursor metadata, and direct `jump_to(index)` support. Added `CommandScope` (`headless` | `ui`) and `category` to `CommandDescriptor`.
  - `crates/core/src/settings.rs`: added `PanelId::History` (tabbed cleanly beside `Inspector` in the default workspace layout), `Settings.shortcuts: BTreeMap<String, Option<String>>` (`#[serde(default)]`, `None` explicitly unbinds), and `LayoutNode::migrate_missing_panels()` to upgrade persisted Step 02 layouts seamlessly without losing user theme/accent/scale/split shares.
  - Added `CoreError::InvalidShortcut`.
- **Engine (`kiri-engine`):**
  - `crates/engine/src/registry.rs`: runtime `CommandRegistry` mapping every command ID (both `Headless` and `Ui`) to its descriptor and handler. Attempting to run a `Ui` command headlessly returns `INVALID_PARAMS`.
  - `crates/engine/src/commands.rs` & `engine.rs`: registered `history.list`, `history.jump`, `shortcuts.list`, `shortcuts.set`, `shortcuts.reset`, `app.quit`, `ui.settings`, `ui.command_palette`, `ui.history`, and `ui.about`. `project.new`/`project.open`/`project.rename` record labeled history states; `shortcuts.set` normalizes, detects conflicts, and persists atomically.
  - `crates/engine/src/settings_storage.rs`: automatically migrates legacy Step 02 layouts missing `PanelId::History` on load while keeping strict validation on explicit `layout.set` calls.
- **UI (`kiri-ui`):**
  - `crates/ui/src/shortcuts.rs`: converts `KeyBinding` <-> `egui::KeyboardShortcut`, formats keycaps cleanly, captures recorded shortcuts (`Esc` cancels recording), and matches shortcuts most-specific first (skipping text-editing-conflicting single keys while typing).
  - `crates/ui/src/history_panel.rs` (`PanelId::History` dock island): quiet sub-header with `Undo`/`Redo` buttons and state count, clickable jump-to-state rows with borderless tonal active row + `3 px` left accent bar, dimmed redoable entries, and calm centered empty state when no project is open.
  - `crates/ui/src/command_palette.rs`: frameless `520 px` upper-center modal (`Ctrl+K`) with soft dimmed scrim, auto-focused recessed search bar, prefix-ranked multi-term filtering, disabled-state dimming, live effective shortcut keycap chips, and full keyboard nav (`Up`/`Down`/`Enter`/`Esc`).
  - `crates/ui/src/settings_window.rs`: added incremental **`Shortcuts`** sidebar category right beneath `Application` (sorted by category then title, clickable recessed keycap recorder, `×` unbind, `↺` reset-to-default left of pill so every keycap locks to one vertical spine, red conflict summary banner + warning triangle badges + tooltips, unified `Reset | Apply | Done` draft workflow, and shared header search across both categories).
  - `crates/ui/src/app.rs` & `theme.rs`: routed **every menu item** (`File`, `Edit`, `View`, `Help`), shortcut trigger, and palette choice through `dispatch_command(ctx, command_id)`. Added `Edit` menu (`Undo`/`Redo` disabled cleanly when unavailable), `View -> Command Palette…` and `View -> History`, `menu_row_button_enabled`, `MENU_WIDTH = 236 px`, and silent skip for `Ctrl+Z`/`Ctrl+Shift+Z` when no undo/redo history exists.
  - Added vector icons in `crates/ui/src/icons.rs`: `Undo`, `Redo`, `History`, `Keyboard`, `Command`, `Warning`.
- **CLI tests (`apps/kiri-cli/tests/cli.rs`):** Added headless end-to-end tests for `history.list`, `history.jump`, `shortcuts.list`, `shortcuts.set` (conflict warning + persistence), and `shortcuts.reset`.
- **Rules (`.agents/rules/03-ui.md`):** Updated incremental Settings sidebar list (`Application`, `Shortcuts`) and `MENU_WIDTH = 236 px`.

## Built in Step 02
- **Core (`kiri-core/src/settings.rs`):**
  - `SETTINGS_SCHEMA_VERSION = 1`, `ThemeMode` (`dark`, `light`, `system`), `EditorTheme` (`titanium`, `basalt`, `spruce`, `ink`; `#[serde(default)]` for backwards compatibility), `AccentColor` (validated normalized `#rrggbb`, default `#35b5b0`), `ui_scale` (`0.75..=2.0`, finite, default `1.0`).
  - Framework-independent dock layout tree: `PanelId` (`media`, `viewer`, `inspector`, `timeline`), `LayoutAxis` (`horizontal`, `vertical`), `LayoutNode` (`pane`, `split`, `tabs`) with strict hostile-input validation (max depth 16, max nodes 64, max children 16, finite positive shares whose sum is finite and positive, valid active tab index, every panel appears exactly once).
  - `Settings` (`deny_unknown_fields`) with immutable update helpers and `approx_eq`.
- **Engine (`kiri-engine`):**
  - Extracted shared `write_bytes_atomic` helper in `storage.rs` for both projects and settings.
  - Added `settings_storage.rs`: zero-dep per-user config path (`%APPDATA%\kiri\settings.json` on Windows, `Library/Application Support/kiri/settings.json` on macOS, `$XDG_CONFIG_HOME` / `~/.config/kiri/settings.json` on Linux), 1 MiB size cap, `load_settings_file` (missing -> silent defaults; corrupt/oversized/bad-schema -> defaults + warning without overwriting the corrupt file), atomic `save_settings_file`.
  - Added `Engine::with_settings_path`, `settings()`, `settings_path()`, `settings_warning()`, `clear_settings_warning()`, `save_settings()`. No-op settings commits skip disk writes.
  - Registered 6 new commands with JSON schemas (`additionalProperties: false`): `settings.get`, `settings.set`, `settings.reset`, `layout.get`, `layout.set`, `layout.reset`.
- **Headless CLI (`apps/kiri-cli`):**
  - Added `--settings <path>` option on `run` and `batch` (supports non-UTF-8 paths via `OsString`). Corrupt settings warnings log to stderr so stdout stays strictly JSON and exit code stays `0`.
- **UI (`kiri-ui` + `apps/kiri`):**
  - Added `egui_tiles = "0.19"` (`default-features = false`, `MIT OR Apache-2.0`, `#![forbid(unsafe_code)]`) for resizable, drag-and-drop dockable panels and tabs (`crates/ui/src/dock.rs`).
  - Bidirectional `layout_to_tree` / `tree_to_layout` conversion collapsing single-child tab wrappers, running `simplify()` before saving on pointer release, and calling `layout.set` via `kiri-engine`.
  - `SimplificationOptions` configured with `prune_single_child_tabs: true`, `all_panes_must_have_tabs: true`, `join_nested_linear_containers: true`, `flatten_tabs_in_tabs: true`.
  - Searchable Settings window (`crates/ui/src/settings_window.rs`, `File -> Settings...` / `Ctrl+,`): `.title_bar(false)`, `.movable(false)` with slim `36 px` draggable header featuring a minimalist collapsible inline search icon + pill input (`Ctrl+F` toggles, `Escape` collapses search first then cancels), always re-centered on open (`center_dialog_pos`) and clamped inside viewport (`clamp_dialog_pos`), **live preview** on every click/drag (Theme, Editor theme, Accent, UI scale, Reset) with persistence ONLY on **`Apply`** (saves & stays open) or **`Done`** (saves & closes); closing with `×` or `Escape` reverts live preview to saved settings. Modern `48 px` bottom footer bar (`Reset` ghost left + `Unsaved` dot | `Apply` secondary outline + `Done` primary filled using `contrast_text_on`).
  - **NLE studio Settings sidebar & aligned controls (`crates/ui/src/settings_window.rs` + `theme.rs`):** Recessed matte left category rail (`144 px` wide, `tokens.sidebar_bg()`, `1 px` right `tokens.border` hairline) with full-bleed `32 px` rows, borderless tonal active wash (`tokens.sidebar_active_bg()`), and a crisp `3 px × 16 px` rounded vertical accent indicator bar flush on the left edge (strictly incremental: only `Application` exists in Step 02). Open content pane anchored by a quiet `Application` heading strip + hairline, `item_spacing.y = 0` for clean rhythm with zero clipping/scrollbar at default size (`688 × 504 px`), 3-tone miniature UI preview chips (`canvas_bg` rail + `panel_header_bg` strip + `panel_bg` body) for all 4 `EditorTheme` tiles, fixed-height `26 px` recessed `keycap_bg` hex input well, and all controls (`Dark | Light | System`, `Editor theme`, swatches + hex, `UI scale` slider/readout/preset track) flush to one right spine.
  - `About Kiri` dialog shares the exact same movable, always-centered slim frameless `draw_dialog_header` chrome.
  - **Compact dropdown menus (`crates/ui/src/theme.rs` + `app.rs`):** `menu_config`, `menu_row_button` (fixed `MENU_WIDTH = 216 px`, `28 px` rows, optional icon, monospace keycap shortcut chips formatted with `format_compact_shortcut` so `Ctrl+Comma` renders as `Ctrl+,`), and `menu_divider` (`9 px` vertical zone).
  - **Floating Island Panels workspace (`crates/ui/src/dock.rs`):** Dock panels sit on recessed `canvas_bg` with `WORKSPACE_GUTTER = 6 px` gutters and crisp `1 px` outer borders (`paint_island_borders`), **Framed Pill** active tabs (`panel_bg` fill + `1 px` border + accent icon + `galley_with_override_text_color`, no detached underline), full-rect background fill, horizontally & vertically centered empty states with muted icons, fitted 16:9 `Viewer` stage well with safe-frame corner ticks, and ultra-subtle non-interactive `Timeline` lane guide hairlines.
  - **Kiri Theme Pack (`.agents/rules/03-ui.md` + `crates/ui/src/theme.rs`):** 4 studio `EditorTheme` palettes (`titanium`, `basalt`, `spruce`, `ink`), each with Dark + Light polarities (`menu_bg`, `menu_hover_bg`, `keycap_bg`, `control_bg`, `border_strong`, `error`, `contrast_text_on`), 6 studio accents (`Teal`, `Cobalt`, `Iris`, `Amber`, `Rose`, `Sage`), `widgets.active.fg_stroke` kept at `tokens.text_primary` (preventing `egui 0.38` `strong_text_color()` inversion), desktop `text_styles` scale (`Small: 11.5`, `Keycap: 11.0`, `Body: 13.5`, `Button: 13.0`, `Monospace: 12.5`, `Heading: 15.5`), `ThemePreference`, `zoom_with_keyboard = false`, and `set_zoom_factor`.
  - `apps/kiri/src/main.rs` loads `Engine::with_settings_path(default_settings_path())`.
  - Added `Icon::Settings`, `Icon::Search`, and `Icon::Close`.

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
- **Step 04:**
  - `kiri.exe`: `16,564,736` bytes (~15.80 MB, `+676,352` bytes / `+0.65 MB` vs Step 03; includes `rfd 0.16.1` `+43 KB` native file picker delta)
  - `kiri-cli.exe`: `2,419,200` bytes (~2.31 MB, `+510,976` bytes / `+0.49 MB` vs Step 03; unchanged by `rfd`)
  - `kiri.exe` settled idle RAM (`t=3s..6s`, Welcome screen): `187.9 MB` -> `187.9 MB` (target `< 250 MB`)
  - `kiri.exe` settled idle CPU (`t=3s..6s`, 3s window): `0 s` delta
  - `cargo test`: 87 passed, 0 failed (`kiri`: 1, `kiri-cli`: 3 unit + 8 integration, `kiri-core`: 27, `kiri-engine`: 19, `kiri-render`: 2, `kiri-ui`: 27).
  - Real kill-and-recover verified live: seeded unsaved edits via `kiri-cli`, launched `kiri.exe` (recovery banner shown with truncated recent paths), hard-killed `kiri.exe` (`Kill()`), relaunched (banner survived), clicked **Recover** live and landed in workspace showing `Recovered Documentary ●`.
  - Clean exit verified in initial empty Welcome launch (`CloseMainWindow` + `WaitForExit(3000)` -> `True`).
- **Step 03:**
  - `kiri.exe`: `15,888,384` bytes (~15.15 MB, `+583,168` bytes / `+0.56 MB` vs Step 02; zero new dependencies)
  - `kiri-cli.exe`: `1,908,224` bytes (~1.82 MB, `+265,216` bytes / `+0.25 MB` vs Step 02)
  - `kiri.exe` settled idle RAM (`t=5s..8s`): `171.5 MB` -> `171.5 MB` (target `< 250 MB`)
  - `kiri.exe` settled idle CPU (`t=5s..8s`, 3s window): `0 s` delta
  - `cargo test`: 78 passed, 0 failed (`kiri`: 1, `kiri-cli`: 3 unit + 7 integration, `kiri-core`: 24, `kiri-engine`: 16, `kiri-render`: 2, `kiri-ui`: 25).
  - Clean exit verified in both Dark and Light launches (`CloseMainWindow` + `WaitForExit(3000)` -> `True`).
- **Step 02:**
  - `kiri.exe`: `15,305,216` bytes (~14.60 MB, `+572,928` bytes / `+0.55 MB` vs Step 01)
  - `kiri-cli.exe`: `1,643,008` bytes (~1.57 MB, `+217,088` bytes / `+0.21 MB` vs Step 01)
  - `kiri.exe` settled idle RAM (`t=5s..8s`): `178.1 MB` -> `178.1 MB` (target `< 250 MB`)
  - `kiri.exe` settled idle CPU (`t=5s..8s`, 3s window): `0.0156 s` delta
  - `cargo test`: 60 passed, 0 failed (`kiri`: 1, `kiri-cli`: 3 unit + 6 integration, `kiri-core`: 19, `kiri-engine`: 12, `kiri-render`: 2, `kiri-ui`: 17).
  - Clean exit verified in both Dark and Light launches (`CloseMainWindow` + `WaitForExit(3000)` -> `True`).
- **Step 01 baseline:**
  - `kiri.exe`: `14,732,288` bytes (~14.05 MB); `kiri-cli.exe`: `1,425,920` bytes (~1.36 MB)
  - `kiri.exe` settled idle RAM (`t=4s..7s`): `169.6 MB`; CPU delta (`3s`): `0.0000 s`
  - `cargo test`: 36 passed, 0 failed.

## Known issues & unverified items
- **Not verified on Linux:** Build, Wayland/X11 window open/close, `$XDG_CONFIG_HOME` config/autosave/journal loading, and system theme detection were not executed on Linux.
- **Not verified visually / interactively in Step 04:** Multi-minute real-time autosave timer wait (verified directly via `autosave.run` + headless unit/CLI tests), `Save As…` native Explorer dialog screenshot (uses the same `rfd` worker helper verified with `Open Kiri Project`), `Settings -> Project` in Light polarity (Dark verified; Light `Application` sidebar verified with `Project` listed), and `CloseMainWindow` clean-exit check returning `False` in the synthetic multi-window automation runs (whereas the clean initial launch exited `True` with `INFO kiri: Kiri closed cleanly`).
- **Verified visually via real DPI-aware screenshots (Step 04):** Empty Welcome (Dark), Welcome with crash-recovery banner + truncated long recent paths + `(missing)` label (Dark & Light), `New Project` dialog (Dark), native Windows Explorer `Open Kiri Project` picker (Dark, `RESPONDING=True`), recovered workspace with `Recovered Documentary ●` dirty indicator (Dark), expanded `File` menu with disabled project-only items on Welcome (Dark), `Settings -> Project` (`Autosave interval` segmented track + `Versions to keep` slider aligned to spine, Dark), and `Settings -> Application` showing 3-category sidebar (Light).
- **Not verified visually by hand (Steps 02-03):** Interactive mouse drag-and-drop docking, divider resizing, dialog header dragging, `ThemeMode::System` live OS theme switching, `960x540` at `200%` UI scale, live key-capture recording via keyboard presses in `Settings -> Shortcuts`, and a populated `History` panel with an open project were verified via automated tests rather than interactive desktop playtesting.
- **CLI `batch --settings` partial persistence:** `settings.set` / `layout.set` inside a batch write immediately to `--settings` (unlike `--save` for project files, which writes only if all batch steps succeed).
- **Windows release stderr:** `apps/kiri` uses `windows_subsystem = "windows"` in release builds, so stderr logs/panics are only visible when launched with redirected stderr or in debug builds.
- **Minor follow-ups deferred from reviews:** `NEXT_PROJECT_SEQ` starts at `1` per process; `crates/render` uses a 4-byte push loop for empty frames; `Icon::Info`/`Icon::Quit` and Step 01 panel default/min width constants in `theme.rs` are only referenced in tests; `read_capped_bytes` maps `NotFound` to `EngineError::ProjectNotFound` even when called for settings/params files.
- **Settings added in Step 02:** `theme` (`dark` / `light` / `system`), `editor_theme` (`titanium` / `basalt` / `spruce` / `ink`), `accent_color` (`#rrggbb`), `ui_scale` (`0.75..=2.0`), and dock `layout` (`LayoutNode`).
- **Pre-existing dirty file:** `.agents/workflows/step.md` was already modified locally before Step 02 and should be excluded from the Step 02 commit unless intended.

## Decisions
- Added `egui_tiles = { version = "0.19", default-features = false }` (only 1 crate added to `Cargo.lock`, `MIT OR Apache-2.0`, `#![forbid(unsafe_code)]`, `+0.63 MB` release binary delta) to provide reliable drag-and-drop docking, tabbing, and resizing for `K02.3`.
- Added `rfd = "0.16"` (MIT, resolved `0.16.1`, `+43 KB` release delta on Windows; `kiri-cli` unaffected) for native OS Open/Save file pickers (`Open Project…`, `Save As…`, first-time `Save`) running off the UI thread so Kiri never forces manual path entry or freezes during dialog interaction.
- Stored layout as a framework-independent validated `LayoutNode` tree in `kiri-core` instead of enabling `egui_tiles`'s `serde` feature so `kiri-core`/`kiri-engine`/`kiri-cli` remain completely UI-free and headless.
- Disabled `egui`'s built-in `zoom_with_keyboard` so `Ctrl+=`/`Ctrl+-`/`Ctrl+0` cannot silently drift from persisted `settings.ui_scale`.
- Used `eframe`/`egui` `0.38.1` (`wgpu 30.0.2`), which requires `rust-version = "1.95"` and uses `eframe::App::ui`, `egui::Panel`, and `Context::set_style_of` / `set_theme`.
- Built a minimal zero-dependency `args_os()` CLI parser in `kiri-cli` instead of `clap` to keep stdout strictly JSON and keep the CLI binary small (~1.56 MB).
- Re-exported `kiri-core` protocol and settings types from `kiri-engine` so `kiri-ui` and `kiri-cli` satisfy the strict layer boundary in `AGENTS.md`.
- Removed unused `kiri-media`, `kiri-audio`, and `kiri-ai` entries from `[workspace.dependencies]` (while keeping all three crates in `[workspace.members]`) until later steps wire them in, keeping builds warning-free.
