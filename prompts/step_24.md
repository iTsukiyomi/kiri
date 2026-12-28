# Step 24: Transitions
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K24.1 dissolve, dip, wipes (including luma), iris, push, slide, zoom, spin, page peel, cube
- [ ] K24.2 drag handles to set length
- [ ] K24.3 audio crossfades
- [ ] K24.4 default transition
- [ ] K24.5 animated previews

## Settings to add in this step
- default transition and duration

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- transitions with missing handles are explained
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
