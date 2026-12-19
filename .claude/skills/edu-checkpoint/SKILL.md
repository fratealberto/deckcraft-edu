---
name: edu-checkpoint
description: Save DeckCraft Edu progress — run checks, update STATUS/ROADMAP/LOG/CHANGELOG and other affected docs, and make a local commit. Use after each completed step, before the session ends, or when the user says "salva", "checkpoint", "save".
---

Follow the **Checkpoint** procedure in `edu/docs/AI_GUIDE.md`:

1. Run `edu/scripts/check.sh` (use `--full` if seams were touched or a phase is closing).
2. Update `edu/progress/STATUS.md`: state, "In progress" sub-steps, and a **next action** precise
   enough for a cold start (files, commands, open questions). Update the date.
3. Tick finished tasks in `edu/progress/ROADMAP.md`. Append an entry to `edu/progress/LOG.md`.
4. Update every other affected document listed in the AI_GUIDE file map (CHANGELOG, DECISIONS,
   SEAMS, LIBRARIES, VISION, ARCHITECTURE, FORMATS, README, DEVELOPER_GUIDE). Docs must match the code.
5. `git add` the relevant files and commit locally: `edu(<area>): <summary>` with a `Refs:` trailer
   (requirement/decision IDs). If checks fail, use a `wip(<area>): …` commit and record the failure in STATUS.
6. Do **not** push unless the user asks. Report in Italian what was saved and what comes next.
