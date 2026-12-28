---
description: Run one build step, e.g. /step 05
---
1. Take the step number from the user's message.
2. Read AGENTS.md, .agents/rules/*, docs/STATE.md, then prompts/step_NN.md.
3. Confirm the previous step is marked done in STATE.md. If not, stop and say so. Remove any previous `kiri.exe` left in the repo root before building.
4. Load relevant skills, check crate docs, post a short plan.
5. Implement only that step. Run all gates and "Done when" checks.
6. Update STATE.md, replace any old root `kiri.exe` with the newly built `target/release/kiri.exe`, report, and ask the user for approval. After the user approves, delete the root `kiri.exe` and commit `"step NN: title"`, then stop.
IF you already read AGENTS.md, the rules or a skill in this conversation and it hasnt changed, dont read it again. Always read the new step file and docs/STATE.md
