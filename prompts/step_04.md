# Step 04: Project model and safety
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K04.1 tick time base and rational rates
- [ ] K04.2 project, sequence, track, clip model
- [ ] K04.3 new/open/save/save as/recent
- [ ] K04.4 documented versioned project format with migrations
- [ ] K04.5 autosave with rolling versions
- [ ] K04.6 crash-recovery journal
- [ ] K04.7 welcome screen

## Settings to add in this step
- autosave interval
- versions to keep

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- kill the process after an edit and recover it
- round-trip tests pass
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
