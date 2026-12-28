---
trigger: always_on
---
# Never crash, never lose work (outranks features)
- No unwrap, expect, panic, todo, unimplemented outside tests. Return Result with context.
- unsafe is forbidden except in a small FFI module with a SAFETY comment on each block.
- Media and project files are hostile input: bounds-check, checked arithmetic, never divide by an unchecked rate, cap allocations.
- Workers run under catch_unwind and report errors to the UI.
- Atomic saves (temp file, fsync, rename). Journal edits for crash recovery.
- Every bug fix adds a test that failed before it.
