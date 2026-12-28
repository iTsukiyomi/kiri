# Step 37: Clip audio
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K37.1 gain, pan, fades on the clip
- [ ] K37.2 volume keyframes
- [ ] K37.3 normalise
- [ ] K37.4 detach and replace audio
- [ ] K37.5 channel mapping
- [ ] K37.6 sample-level zoom and edit
- [ ] K37.7 sync separate audio by waveform

## Settings to add in this step
- default fade length

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- sample-accurate tests pass
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
