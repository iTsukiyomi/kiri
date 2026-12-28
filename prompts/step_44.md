# Step 44: Caption tracks
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K44.1 subtitle tracks and editor
- [ ] K44.2 SRT, VTT, ASS import and export
- [ ] K44.3 CEA-608/708 where FFmpeg supports it
- [ ] K44.4 styles for all captions at once
- [ ] K44.5 two languages
- [ ] K44.6 burn-in or sidecar

## Settings to add in this step
- caption style default

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- timing survives round trip
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
