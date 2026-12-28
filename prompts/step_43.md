# Step 43: Motion graphics templates
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K43.1 in, out and loop text animations
- [ ] K43.2 per character and word animators
- [ ] K43.3 shape animation
- [ ] K43.4 editable template format with exposed controls
- [ ] K43.5 responsive timing
- [ ] K43.6 SVG, Lottie and animated sticker import
- [ ] K43.7 data burn-in

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- a template edits without opening its internals
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
