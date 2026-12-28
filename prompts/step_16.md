# Step 16: Media management
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K16.1 metadata editor
- [ ] K16.2 ratings, keywords and keyword ranges
- [ ] K16.3 smart bins
- [ ] K16.4 relink by name, timecode, hash
- [ ] K16.5 consolidate and archive project
- [ ] K16.6 unused media cleanup
- [ ] K16.7 verified copy on ingest

## Settings to add in this step
- ingest behaviour

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- moved folder relinks in one action
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
