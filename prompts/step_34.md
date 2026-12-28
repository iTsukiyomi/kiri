# Step 34: Grade management
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K34.1 stills gallery and wipe compare
- [ ] K34.2 shot match
- [ ] K34.3 colour chart match
- [ ] K34.4 grade versions and groups
- [ ] K34.5 clip grid
- [ ] K34.6 LUT export
- [ ] K34.7 Simple/Pro mode switch over the same project

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- versions switch without losing work
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
