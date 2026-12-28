# Step 12: Basic export
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K12.1 export sequence to H.264/AAC MP4 and VP9/AV1 WebM
- [ ] K12.2 resolution, fps, quality
- [ ] K12.3 audio only
- [ ] K12.4 still frame
- [ ] K12.5 progress, cancel, never leave a half file at the target name

## Settings to add in this step
- default export folder

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- exported file length matches timeline to the frame
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
