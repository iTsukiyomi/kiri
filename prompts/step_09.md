# Step 09: Timeline basics
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K09.1 multiple video and audio tracks
- [ ] K09.2 add, remove, reorder, rename, lock, hide, mute, solo
- [ ] K09.3 move, copy, paste, duplicate, delete clips
- [ ] K09.4 linked video/audio and unlink
- [ ] K09.5 snapping
- [ ] K09.6 zoom and scroll
- [ ] K09.7 insert and overwrite
- [ ] K09.8 magnetic main track toggle

## Settings to add in this step
- default track layout
- snapping default

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 30 minute timeline with 500 clips scrolls smoothly
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
