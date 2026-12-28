# Step 05: Media import and library
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K05.1 import files and folders, drag and drop
- [ ] K05.2 probe metadata including VFR detection
- [ ] K05.3 bins, labels, search, sort, list and grid
- [ ] K05.4 thumbnails generated in background
- [ ] K05.5 image sequences and stills
- [ ] K05.6 offline media state

## Settings to add in this step
- thumbnail cache size

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- 100 mixed files import without freezing UI
- broken file shows an error
- every item above works by hand and through its command, with tests (not for audit steps)
- every new feature that reads or changes a project or media also works from kiri-cli with no window or display, with JSON params and results, covered by a headless test; panels and pointer gestures call the same engine commands
- all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
