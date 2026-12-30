# Kiri: rules for every agent session
Kiri is a free, offline, lightweight video editor in Rust, from 10-second trims to long-form finishing.

## Read first, every session
1. This file and every file in .agents/rules/
2. docs/STATE.md (what exists)
3. Only the current step file in prompts/
4. docs/research.md instead of re-researching
5. If a previous test binary (`kiri.exe`) exists in the repo root, remove it before building the current step.

## Scope law (highest priority after never-crash)
- Build exactly what the current step lists. Nothing else.
- No placeholder buttons, menus, panels, tabs or settings for future features. If it is visible, it works.
- A setting is added only in the step that implements the feature it controls.
- Do not start the next step. Do not refactor unrelated code.
- If the step is unclear or blocked, say so and stop. Never fake it, stub it or mock it silently.

## Before writing code
- List the installed skills (ECC and others) related to Rust and to this step's technology, read each, follow them.
- Check current crate docs (Context7 or docs.rs) before using any API. Never invent APIs.
- Write a short plan: files, types, tests.

## Stack
Rust stable, Cargo workspace. UI: egui + wgpu. Media: FFmpeg through rsmpeg, only inside crates/media. Audio: cpal. Effects: WGSL with a CPU fallback where export needs it. Project index: SQLite. Targets: Linux (Arch, Wayland and X11) and Windows 10/11. Licence: GPL-3.0-or-later.

## Layout
crates/core (time, project model, commands, undo; no UI, no OS)
crates/media (decode, encode, probe, cache)
crates/render (compositor, effects, colour)
crates/audio (mixer, DSP)
crates/ai (optional packs)
crates/ui (egui only)
crates/engine (headless API over core, media, render, audio; no UI)
apps/kiri (window app)
apps/kiri-cli (command line)
Dependencies point downward only. ui never touches FFmpeg. ui and cli reach the project only through engine.

## Architecture laws
- Every user action is a Command (id, typed params, undoable). UI, shortcuts, palette and tests all use it.
- Time is integer ticks (254016000000 per second) and rational frame rates. Never float seconds in the model.
- Editing is non-destructive. Source files are never modified.
- UI thread never blocks: decode, render, export and AI run as cancellable jobs with progress.
- Preview and export use the same render graph.

## Gates before "done"
cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test; cargo build --release.
Run the app and exercise each "Done when" item. For every step or fix that touches the UI, launch the built app yourself, capture real screenshots of the main window, open menus, and modified dialogs, inspect every screenshot visually (fixing any clipping, alignment, padding, contrast, or colour issues before asking the user to approve). Report what you actually ran. If you could not verify something, say "not verified".

## GitHub and README style
- Keep everything visible on GitHub (repo description, `README.md`, release notes, and public docs) friendly, humanized, and written in simple everyday words. Avoid stiff jargon or marketing hype.
- Never over-exaggerate or bloat `README.md`. Keep it short, simple, and limited to what actually works right now.
- Always update `README.md` at the end of every step so it reflects what Kiri can actually do right now.
- Only push to GitHub when the user explicitly asks to push.

## End of step
Update docs/STATE.md (built, known issues, decisions) and README.md (what Kiri can do as of this step, in simple wording). Delete any previous `kiri.exe` in the repo root, then copy the newly built release binary (`target/release/kiri.exe` on Windows) to the repo root (`./kiri.exe`) so the user can double-click/run it directly (keep `/kiri.exe` in `.gitignore`). Do not commit yet: report what you verified and ask the user for approval first. Only after the user approves the step, delete `./kiri.exe` from the repo root and commit `"step NN: title"`. Only push to GitHub when the user explicitly says to push. Stop.
