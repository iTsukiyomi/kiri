# Step 48: Beat sync
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K48.1 beat and downbeat detection
- [ ] K48.2 beat markers, manual tap and edit
- [ ] K48.3 snap to beats
- [ ] K48.4 auto-cut selected clips to beats
- [ ] K48.5 pulse, flash and zoom presets driven by beats

## Settings to add in this step
- beat sensitivity

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- cuts land within one frame of markers
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
