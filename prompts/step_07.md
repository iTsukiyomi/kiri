# Step 07: Audio playback and sync
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K07.1 cpal output with audio as master clock
- [ ] K07.2 resampling
- [ ] K07.3 volume and mute
- [ ] K07.4 audio meters
- [ ] K07.5 audio-only files

## Settings to add in this step
- audio output device
- buffer size

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 10 minute clip stays in sync
- device unplug does not crash
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
