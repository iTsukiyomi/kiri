# Step 61: Collaboration
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K61.1 shared project on a LAN or shared folder
- [ ] K61.2 bin and timeline locking
- [ ] K61.3 merge and compare timelines
- [ ] K61.4 timecoded review comments export/import
- [ ] K61.5 self-hosted only

## Settings to add in this step
- user display name

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- two users cannot silently overwrite each other
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
