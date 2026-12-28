# Step 63: Accessibility, languages, onboarding
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K63.1 full keyboard use
- [ ] K63.2 screen reader labels
- [ ] K63.3 high contrast and reduced motion
- [ ] K63.4 translation system
- [ ] K63.5 interactive first-run tour
- [ ] K63.6 plain-language help search
- [ ] K63.7 keymap presets for people coming from other editors

## Settings to add in this step
- language
- reduced motion
- keymap preset

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- quick trim is possible by a first-time user without the manual
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
