---
name: edu-resume
description: Resume DeckCraft Edu work exactly where the last session stopped, from the saved project state (STATUS, ROADMAP, LOG, git). Use at the start of every session or when the user says "riprendi", "continua", "resume".
---

Follow the **Resume** procedure in `edu/docs/AI_GUIDE.md` (section "Session protocol"):

1. Read `edu/progress/STATUS.md`, the current phase in `edu/progress/ROADMAP.md`, the last 3 entries
   of `edu/progress/LOG.md`, `edu/docs/SEAMS.md` and `edu/progress/UPSTREAM_SYNC`.
2. Run `git status --short`, `git log --oneline -8` and `git branch --show-current`.
3. Remind the user to run `/edu-sync` if the last sync is `never` or older than 14 days.
4. If there are uncommitted changes that STATUS doesn't explain, report them and ask before touching them.
5. Reply in Italian, ≤ 10 lines: phase, last result, next action, blockers.
6. If STATUS has an unambiguous next action and the user's message didn't say otherwise,
   start it. Plan sub-steps into STATUS "In progress" first.
