---
trigger: always_on
---
# Headless first
- A feature is built in the engine and as a command before any UI for it.
- Everything runs without a window or display server: edit, preview a frame, export, settings.
- Commands have stable ids, JSON parameter schemas, JSON results and stable error codes.
- Objects (clips, tracks, effects) have stable ids that can be queried. Nothing depends on mouse position or selection unless passed as a parameter.
- Interactive features (capture, scrubbing, painting) expose their parameters and results as commands.
- Long work reports progress and can be cancelled.
