# Step 02: Settings window and layout
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K02.1 settings window with search
- [ ] K02.2 settings stored in versioned file, corrupt file falls back to defaults
- [ ] K02.3 resizable, dockable, remembered panels
- [ ] K02.4 reset layout

## Settings to add in this step
- theme dark/light/system
- accent colour
- UI scale

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- settings survive restart
- a corrupted settings file does not crash
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
