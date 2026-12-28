# Step 01: Workspace skeleton and UI shell
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K01.1 Cargo workspace with the crates in AGENTS.md
- [ ] K01.2 native window with menu bar (only working items: Quit, About)
- [ ] K01.3 empty layout with media, viewer, inspector, timeline areas and empty-state text
- [ ] K01.4 theme tokens and icons
- [ ] K01.5 logging and panic hook
- [ ] K01.6 CI workflow running the gates
- [ ] K01.7 crates/engine: one API that opens, changes, queries and renders projects with no window; the UI is only a client of it
- [ ] K01.8 apps/kiri-cli: runs any registered command (kiri-cli run <command> with JSON params), lists commands with their parameter schemas, structured JSON output and error codes, meaningful exit codes
- [ ] K01.9 script mode: kiri-cli batch runs a JSON list of commands in order and stops on the first error

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- app opens and closes cleanly on Linux
- resizing to 1366x768 breaks nothing
- idle CPU near zero
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
