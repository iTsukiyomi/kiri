# Step 03: Commands, undo and shortcuts
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K03.1 command registry
- [ ] K03.2 unlimited undo/redo engine
- [ ] K03.3 history panel
- [ ] K03.4 command palette
- [ ] K03.5 shortcut editor with conflict warnings
- [ ] K03.6 own default keymap

## Settings to add in this step
- keyboard shortcuts

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- every menu item is a command
- rebinding persists
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
