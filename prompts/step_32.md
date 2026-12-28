# Step 32: Curves and wheels
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K32.1 lift, gamma, gain, offset and log wheels
- [ ] K32.2 shadow/highlight ranges and HDR zones
- [ ] K32.3 RGB curves
- [ ] K32.4 hue vs hue/sat/luma and sat curves
- [ ] K32.5 colour warper
- [ ] K32.6 RGB mixer

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- controls are reachable by keyboard
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
