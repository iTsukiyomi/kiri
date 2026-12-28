# Step 18: Keyframes
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K18.1 keyframe any numeric parameter
- [ ] K18.2 linear, bezier, hold, ease
- [ ] K18.3 keyframe lanes and navigator
- [ ] K18.4 copy and paste keyframes and attributes
- [ ] K18.5 motion path editing
- [ ] K18.6 dynamic zoom

## Settings to add in this step
- default keyframe interpolation

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- animation is identical at any preview resolution
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
