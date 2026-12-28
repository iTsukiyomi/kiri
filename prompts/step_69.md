# Step 69: Stress and hardening
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K69.1 fuzz media and project loading
- [ ] K69.2 long-session soak
- [ ] K69.3 memory and speed profiling against the budget
- [ ] K69.4 fix crashes and leaks only

## Settings to add in this step
None. Do not add any setting in this step.

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 8 hour soak without crash
- budget numbers recorded
- every item above works by hand and through its command, with tests (not for audit steps)
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
