# Step 50: Templates and brand kit
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K50.1 user templates with replaceable slots
- [ ] K50.2 create template from a sequence
- [ ] K50.3 fill slots from selected clips
- [ ] K50.4 brand kit of colours, fonts, logo
- [ ] K50.5 import and export template packs

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- template from one project works in another
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
