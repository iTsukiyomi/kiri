# Step 53: Smart assist
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K53.1 scene cut detection
- [ ] K53.2 long video to short clip suggestions from transcript
- [ ] K53.3 auto rough cut proposal for review
- [ ] K53.4 search media by words spoken, visuals and faces, stored locally
- [ ] K53.5 slate text reading
- [ ] K53.6 eye contact correction and body effects, optional pack

## Settings to add in this step
- media indexing on/off

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- nothing is applied without review
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
