# Step 10: Trimming
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K10.1 razor/split at playhead
- [ ] K10.2 delete left or right of playhead
- [ ] K10.3 edge trim
- [ ] K10.4 ripple, roll, slip, slide
- [ ] K10.5 rate stretch
- [ ] K10.6 ripple delete and close gap
- [ ] K10.7 extend edit
- [ ] K10.8 trim view with both frames
- [ ] K10.9 multiple edit points
- [ ] K10.10 smart insert, close-up and sync bin quick edit actions

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- property tests: no overlaps or negative durations
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
