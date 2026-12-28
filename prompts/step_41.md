# Step 41: Recording and sound library
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K41.1 voice-over recording with countdown and punch-in (ADR)
- [ ] K41.2 take layers
- [ ] K41.3 teleprompter
- [ ] K41.4 foley style sampler
- [ ] K41.5 local sound library with licence field

## Settings to add in this step
- input device
- monitoring

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- recording survives a device error without losing the take
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
