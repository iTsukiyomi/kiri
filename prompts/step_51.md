# Step 51: Smart masking
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K51.1 person and object mask (small segmentation model) with tracking
- [ ] K51.2 background removal and replacement
- [ ] K51.3 text behind subject
- [ ] K51.4 depth map effects and focus blur
- [ ] K51.5 relight
- [ ] K51.6 object removal as rendered job
- [ ] K51.7 face tracking, retouch and reshape

## Settings to add in this step
- mask quality

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- manual correction of a mask is possible
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
