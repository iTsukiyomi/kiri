# Step 40: Loudness and repair
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K40.1 EBU R128 / BS.1770 meters and normalise
- [ ] K40.2 noise and reverb reduction
- [ ] K40.3 auto ducking
- [ ] K40.4 music length fit
- [ ] K40.5 dialogue leveller
- [ ] K40.6 elastic time stretch

## Settings to add in this step
- loudness target

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- integrated loudness matches ffmpeg ebur128
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
