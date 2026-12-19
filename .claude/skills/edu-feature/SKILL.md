---
name: edu-feature
description: Turn a new wish or change request for DeckCraft Edu into documented requirements, roadmap tasks and design decisions before any code is written. Use when the user describes a new feature, extension or change of scope.
---

The user's request is in the arguments or in the message. Procedure:

1. Read `edu/docs/VISION.md`, `edu/docs/ARCHITECTURE.md` and `edu/progress/ROADMAP.md` to place the request.
2. Check whether upstream DeckCraft or an existing `edu-*` crate already covers it (reuse before writing).
3. Ask the user (in Italian) only about genuine ambiguities. Propose a recommendation, not a survey.
4. Update `VISION.md` (new or changed requirement with ID and acceptance criteria, or the out-of-scope
   table), `ROADMAP.md` (tasks in the right phase), `DECISIONS.md` (design choices),
   `ARCHITECTURE.md` / `FORMATS.md` if the design or a schema changes, and `STATUS.md` if the next action changes.
5. Commit the docs: `edu(docs): <feature>` and summarise to the user what was planned.
