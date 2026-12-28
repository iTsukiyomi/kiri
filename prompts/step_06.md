# Step 06: Video playback engine
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K06.1 FFmpeg decode behind crates/media trait
- [ ] K06.2 wgpu viewer with correct colour matrix and range
- [ ] K06.3 play, pause, scrub, frame step, JKL
- [ ] K06.4 frame cache with limit
- [ ] K06.5 fit and zoom
- [ ] K06.6 fullscreen

## Settings to add in this step
- playback resolution (full, half, quarter)

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 23.976, 29.97, 60 and VFR clips step accurately
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
