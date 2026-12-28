# Step 17: Transform and compositing
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K17.1 position, scale, rotation, anchor, crop, flip, opacity
- [ ] K17.2 on-viewer handles
- [ ] K17.3 blend modes
- [ ] K17.4 picture in picture
- [ ] K17.5 sequence aspect presets 16:9, 9:16, 1:1, 4:5
- [ ] K17.6 canvas background colour, blur or image

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- preview and export match in golden tests
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
