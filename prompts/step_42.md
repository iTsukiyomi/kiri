# Step 42: Titles
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K42.1 text and shape layers edited on the viewer
- [ ] K42.2 system and bundled open fonts
- [ ] K42.3 stroke, shadow, glow, background, gradient, curved text
- [ ] K42.4 complex scripts, right-to-left, emoji and colour fonts
- [ ] K42.5 title presets
- [ ] K42.6 rolling and crawling titles

## Settings to add in this step
- default title font

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- Hindi, Gujarati, Japanese and Arabic text shape correctly
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
