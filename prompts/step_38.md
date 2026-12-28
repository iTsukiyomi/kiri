# Step 38: Mixer
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K38.1 track faders, pan, mute, solo
- [ ] K38.2 buses, submixes, sends, VCA
- [ ] K38.3 track folders
- [ ] K38.4 automation read, write, touch, latch
- [ ] K38.5 multichannel and surround

## Settings to add in this step
- sample rate

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 24 tracks mix in real time
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
