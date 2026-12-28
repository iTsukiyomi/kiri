# Step 64: MCP server for AI coding agents
Follow AGENTS.md and .agents/rules/. Read docs/STATE.md first. Check that the previous step is done.

## Build exactly this
- [ ] K64.1 apps/kiri-mcp: MCP server using the official Rust SDK (check its current docs), stdio transport, built on crates/engine only, so it works with the app closed
- [ ] K64.2 tools generated from the command registry, with clear names, typed input schemas, structured results, read-only and destructive annotations, and errors that say what to do next
- [ ] K64.3 small set of higher-level tools: inspect project and timeline with pagination, import and probe media, build a rough cut from a list of clips and times, add captions, apply effects, export
- [ ] K64.4 let the client see its work: return a single frame, a contact sheet and a timeline summary as images or text
- [ ] K64.5 long jobs (export, transcription) return a job id with progress, result and cancel
- [ ] K64.6 safety: file access limited to folders the user allows, no arbitrary shell, never overwrite source media, overwrite or delete needs explicit confirmation, every edit undoable
- [ ] K64.7 live mode: when the editor is open, edits go through the running instance over a local socket so the user watches and can undo; no project is written by two processes at once
- [ ] K64.8 setup guide and tested config snippets for Claude Code, Antigravity, Codex and other MCP clients; kiri-cli mcp install prints them
- [ ] K64.9 a skill file that teaches a client the editing workflow and time format
- [ ] K64.10 end-to-end evaluation tasks: trim, join, caption, vertical reframe, export

## Settings to add in this step
- agent access on/off (off by default)
- allowed folders
- live control of the open editor on/off

## Strict limits
Do ONLY what is listed above and do not do anything other than this. No future features, no placeholder UI, no settings for things that do not exist, no unrelated refactors. If an item cannot be done properly, leave it out of the UI, record why in docs/STATE.md and tell me.

## Done when
- MCP Inspector lists and calls every tool
- a connected client imports clips, cuts, captions and exports with no window open, and the output plays
- paths outside allowed folders are refused
- only clients you actually tested are reported as working
- every item above has tests; all gates in AGENTS.md pass

Then update docs/STATE.md, commit, report what you verified and what you did not, and STOP.
