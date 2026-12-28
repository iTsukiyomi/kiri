# Step 14: Hardware acceleration
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K14.1 VA-API and Quick Sync on Linux, D3D11VA/QSV on Windows
- [ ] K14.2 zero or minimal copy upload
- [ ] K14.3 software fallback
- [ ] K14.4 performance overlay

## Settings to add in this step
- hardware decode on/off

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- report fps, CPU and RAM on the reference laptop
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
