# DeckCraft Edu — Developer guide (how to start, how to keep going)

Contents: [A. One-time setup](#a-one-time-setup) · [B. Daily workflow](#b-daily-workflow) ·
[C. Upstream sync](#c-periodic-upstream-sync) · [D. Working with the AI](#d-working-with-the-ai) ·
[E. Contributing upstream](#e-contributing-upstream-later) · [F. Troubleshooting](#f-troubleshooting) ·
[G. Windows builds](#g-windows-builds)

---

## A. One-time setup

Target: Ubuntu on **WSL2** (Windows 11 with WSLg, so GUI apps work). Plain Linux works the same way.

### A1. Fork on GitHub
Open <https://github.com/storytold/deckcraft> → **Fork** → keep the name or choose your own.
Copy the fork URL (e.g. `https://github.com/<you>/deckcraft.git`).

### A2. Run the bootstrap script (inside WSL)
The project kit lives on Windows at `C:\Users\<you>\Documents\Devel\Scuola\craftOffice`, which is
`/mnt/c/Users/<you>/Documents/Devel/Scuola/craftOffice` in WSL.

```bash
bash /mnt/c/Users/<you>/Documents/Devel/Scuola/craftOffice/edu/scripts/bootstrap.sh \
     https://github.com/<you>/deckcraft.git  ~/dev/deckcraft-edu
```

The script is safe to re-run. It:
1. installs system packages (compiler, `pkg-config`, ALSA, X11/Wayland/Vulkan runtime libs; asks for `sudo`);
2. installs **rustup** + the stable toolchain, `rustfmt`, `clippy`, the `wasm32-unknown-unknown` target and `trunk` (the web bundler);
3. clones your fork, adds the `upstream` remote, fast-forwards `main` to `upstream/main`;
4. creates the `edu/main` branch;
5. copies the kit (`edu/`, `.claude/skills/edu-*`, `.github/workflows/edu-ci.yml`), adds the
   one-line seam S0 to `CLAUDE.md` and commits;
6. runs a smoke build (headless render of the sample deck). Skip it with `SKIP_BUILD=1`.

> Keep the clone on the **Linux file system** (`~/…`), not under `/mnt/c`: Rust builds there are much faster.
> The first build compiles hundreds of crates and takes minutes.

Then clone the fonts beside the repo, so builds embed them and the full gate passes (upstream's
`.cargo/config.toml` points `CRAFT_FONTS_DIR` at `../craft-fonts`; D-025):
```bash
git clone --depth 1 https://github.com/storytold/craft-fonts ../craft-fonts   # from the repo folder, ~150 MB
```

### A3. First run
```bash
cd ~/dev/deckcraft-edu
cargo run --release -p deckcraft             # desktop app (opens a window through WSLg)
cargo run --release -p deckcraft-cli -- --help
cargo xtask wasm                             # check that the web build compiles
# serve the web app locally: see apps/deckcraft-web (trunk), e.g. `cd apps/deckcraft-web && trunk serve`
```

### A4. Open the project in VS Code (Remote-WSL) with the Claude Code extension
All AI work happens through the **Claude Code extension for VS Code**. No terminal CLI is installed or used.
1. On Windows, VS Code: install the **WSL** extension (`ms-vscode-remote.remote-wsl`).
2. Open the clone *inside* WSL: from a WSL shell run `code ~/dev/deckcraft-edu`, or in VS Code use
   F1 → *WSL: Open Folder in WSL…*. The status bar must show `WSL: Ubuntu`.
3. In that window open Extensions and install, choosing **Install in WSL**:
   **Claude Code**, **rust-analyzer** (types, go-to-definition, inline errors: essential when
   learning Rust), **Even Better TOML**, and optionally **CodeLLDB** (Rust debugger).
4. Open the Claude Code panel and type **`/edu-resume`**.

The extension runs on the WSL side, so `cargo`, `git` and the `edu/scripts` run in Linux, where the project lives.

### A5. Push your work branch (when you want a backup on GitHub)
`git push -u origin edu/main`

---

## B. Daily workflow

| When | Command | Effect |
|------|---------|--------|
| Start of a session | `/edu-resume` | The AI reads STATUS/ROADMAP/LOG, checks git and the sync age, and tells you where you are |
| After each finished step (the AI does this by itself) | `/edu-checkpoint` | Runs checks, updates docs and progress, makes a local commit |
| Before closing (tokens running out, end of day) | `/edu-checkpoint` | Same, and leaves a precise "next action" |
| New idea or requirement | `/edu-feature <description>` | Updates VISION/ROADMAP/DECISIONS before any code |
| Every ~2 weeks, or when reminded | `/edu-sync` | Merges upstream updates (see C) |

Manual checks at any time:
```bash
edu/scripts/check.sh           # quick: fmt + clippy + tests + wasm check of edu-* crates, sync reminder
edu/scripts/check.sh --full    # upstream's full gate (cargo xtask ci), slow
```

---

## C. Periodic upstream sync

```bash
edu/scripts/edu-sync.sh            # fetch upstream, update main, merge into edu/main, quick checks
edu/scripts/edu-sync.sh --full     # same, with the full gate
edu/scripts/edu-sync.sh --push     # also push main and edu/main to your fork
```
- The working tree must be clean (checkpoint first).
- **On conflicts** the script stops and lists the files. Conflicts should be only in seam files
  (`git grep -n EDU-SEAM`). Resolve them by keeping upstream's code and re-applying the seam,
  then `git add … && git commit`, then `edu/scripts/check.sh --full`. Or just ask the AI: `/edu-sync`.
- The script prints which upstream changes touched seam files: review those first.
- `check.sh` reminds you when the last sync is older than 14 days (`EDU_SYNC_MAX_DAYS` overrides this).
- CI: `.github/workflows/edu-ci.yml` runs only when started by hand (GitHub → Actions → *edu-ci* →
  *Run workflow*). To make it nightly later, uncomment its `schedule:` block.

---

## D. Working with the AI

Write in Italian; the AI keeps the repository in English. Useful prompts:

| You say | What happens |
|---------|--------------|
| `/edu-resume` | Resume exactly where we stopped |
| `/edu-checkpoint` | Save progress now |
| `/edu-feature voglio …` | Turn a new wish into requirements and tasks |
| `/edu-sync` | Update from upstream and fix breakages |
| "spiegami come funziona <crate/modulo>" | Explanation, with Rust concepts |
| "verifica che documentazione e codice siano allineati" | Audits docs against the code and fixes the drift |

If the AI ever seems to lack context, tell it: *"rileggi edu/docs/AI_GUIDE.md e edu/progress/STATUS.md"*.

---

## E. Contributing upstream (later)

When the PoC works: open an issue or discussion upstream presenting the generic extension hook
(seams S1–S5), with screenshots and a link to the fork. For a PR, create a branch from
`upstream/main` and cherry-pick only the upstreamable seam commits (see `SEAMS.md`, column
*Upstreamable*). Follow upstream's `AGENTS.md` and contributor rules.

---

## F. Troubleshooting

| Symptom | Fix |
|---------|-----|
| `bash\r: No such file or directory` | Windows line endings: `sed -i 's/\r$//' edu/scripts/*.sh` |
| The app window doesn't open in WSL | Update WSL (`wsl --update` from Windows), check that `echo $DISPLAY $WAYLAND_DISPLAY` is not empty. If the GPU fails, try `WGPU_BACKEND=gl cargo run -p deckcraft`. |
| Linker or ALSA errors | Re-run bootstrap step 1 (`sudo apt-get install build-essential pkg-config libasound2-dev`) |
| Slow builds | Clone must be under `~`, not `/mnt/c`. Use `cargo build` (debug) while iterating. |
| `cargo xtask layers` fails after adding a crate | Register the crate's layer (seam S6) |

---

## G. Windows builds

**Never build the WSL clone from Windows** (for example `cargo build` in `\\wsl.localhost\Ubuntu\home\…`).
It is technically possible but: file access over that share is very slow, Windows and Linux builds
would fight over the same `target/` folder, two different gits on the same working tree produce
spurious changes (file modes, line endings), and some build tools fail on UNC paths. (D-021)

| Option | When | How |
|--------|------|-----|
| **1. Cross-compile in WSL, GNU target** (default) | Quick Windows test of your changes | `edu/scripts/build-windows.sh` (installs `mingw-w64` and the `x86_64-pc-windows-gnu` target the first time). Output: `target/x86_64-pc-windows-gnu/release/deckcraft.exe`. You can start it straight from WSL: interop opens it on the Windows desktop. `--copy <windows-dir>` copies it, e.g. to `/mnt/c/Users/<you>/Apps/`. `edu/scripts/remove-windows-toolchain.sh --interactive` removes the build output, the Rust target and the mingw-w64 packages again, asking before each step (`--yes` removes all without asking; `--dry-run` only prints the commands; `--keep-build` keeps the `.exe`; without arguments it only prints its help). |
| **2. Cross-compile in WSL, MSVC target** | If option 1 fails, or to match official builds | `cargo install --locked cargo-xwin` and `sudo apt-get install -y clang lld`, then `cargo xwin build --release -p deckcraft --target x86_64-pc-windows-msvc`. xwin downloads the Microsoft CRT/SDK, so you must accept Microsoft's licence. |
| **3. Separate native clone on Windows** | Debugging Windows-only behaviour | Install `rustup-init.exe` and *Visual Studio Build Tools* ("Desktop development with C++"), then `git clone` your fork into `C:\dev\deckcraft-edu`. Exchange work only through git (push from WSL, pull on Windows). |

Option 1 was verified in P0.7 (D-023): `deckcraft.exe` builds in WSL and runs on Windows. Options 2 and 3 remain fallbacks.
The same applies to `edu-runner` (F5c), but for WSL users the Linux binary is enough (D-014).
