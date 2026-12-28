# Step 70: Release
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K70.1 Arch package/AUR recipe, AppImage, Flatpak, Windows installer and portable
- [ ] K70.2 checksums
- [ ] K70.3 licence and attribution bundle
- [ ] K70.4 user guide
- [ ] K70.5 website-ready README

## Settings to add in this step
- update check on/off (off by default)

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- fresh machine install works on Linux and Windows
- every item above works by hand and through its command, with tests (not for audit steps)
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
