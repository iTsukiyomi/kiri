# Step 56: Delivery
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K56.1 render queue and batch
- [ ] K56.2 presets for common platforms
- [ ] K56.3 target file size
- [ ] K56.4 audio passthrough or lossless choice
- [ ] K56.5 hardware and software encoders, two-pass, smart render
- [ ] K56.6 GIF, image sequence, ProRes, DNx, FLAC/WAV
- [ ] K56.7 individual clips
- [ ] K56.8 chapters
- [ ] K56.9 watermark that the user adds
- [ ] K56.10 DCP/IMF
- [ ] K56.11 preflight check
- [ ] K56.12 optional upload through official platform APIs with the user's own login

## Settings to add in this step
- render queue behaviour
- hardware encode on/off

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- under-10-MB preset lands under 10 MB
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
