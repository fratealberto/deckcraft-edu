---
name: edu-sync
description: Merge the latest upstream DeckCraft changes into edu/main, resolve seam conflicts, fix breakages in edu-* crates and record the sync. Use when the user asks to update from upstream or when the sync reminder appears.
---

Follow the **Upstream sync** procedure in `edu/docs/AI_GUIDE.md`:

1. Make sure the tree is clean. If it isn't, run the checkpoint procedure first.
2. Run `edu/scripts/edu-sync.sh` (add `--push` only if the user asked).
3. Exit code 2 = conflicts. Resolve them **only inside seams** (`edu/docs/SEAMS.md`, `git grep -n EDU-SEAM`):
   keep upstream's code and re-apply the seam minimally. Commit, then run `edu/scripts/check.sh --full`.
4. Review the "seam files touched" list and upstream's new commits (`git log --oneline <old>..main`)
   for overlap with Edu features (e.g. Mermaid, code blocks, extension points). Upstream solutions
   are preferred to ours: propose adopting them.
5. Fix any breakage in `edu-*` crates, then checkpoint with a LOG entry that summarises the sync and the findings.
