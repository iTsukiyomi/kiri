# Step 15: Proxies and render cache
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K15.1 background proxy generation
- [ ] K15.2 proxy toggle
- [ ] K15.3 automatic proxy suggestion for heavy media
- [ ] K15.4 preview render with green/yellow/red bar
- [ ] K15.5 cache manager

## Settings to add in this step
- proxy resolution and codec
- cache location and limit

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 4K clip edits smoothly via proxy
- export uses originals
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
