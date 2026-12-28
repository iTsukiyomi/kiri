# Step 45: AI pack manager
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K45.1 optional model download with size, licence and checksum shown before download
- [ ] K45.2 CPU and GPU runtime
- [ ] K45.3 job queue
- [ ] K45.4 memory limit
- [ ] K45.5 delete packs

## Settings to add in this step
- model folder
- AI thread count

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- app is fully usable with no packs
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
