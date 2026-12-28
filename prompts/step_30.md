# Step 30: Basic colour
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K30.1 exposure, contrast, highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance
- [ ] K30.2 auto colour and white balance
- [ ] K30.3 original looks with intensity
- [ ] K30.4 LUT import (.cube)
- [ ] K30.5 copy and paste grades
- [ ] K30.6 before/after

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 32-bit float linear pipeline with golden tests
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
