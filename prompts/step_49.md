# Step 49: Short-form tools
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K49.1 Shorts mode layout
- [ ] K49.2 safe-area guides per platform
- [ ] K49.3 auto reframe with subject tracking and manual fix
- [ ] K49.4 stickers and GIFs from open sets
- [ ] K49.5 thumbnail/cover maker

## Settings to add in this step
- default short preset

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 16:9 to 9:16 keeps the subject in frame on the sample set
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
