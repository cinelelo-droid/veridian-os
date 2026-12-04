# L5 — clean-room reproduction: what I could verify, and the documentation gap

**Verdict: NOT REPRODUCED end-to-end by this lane. The attempt is recorded here
in full so the failure is not mistaken for a pass.** Worktree
`veridian-wt/n5-cleanroom` (detached at `e639737f9`, `git status` clean, no
`target/` at start), cold target dir `/tmp/clean-target-1`, no lane harness.

## What was run (exact commands, in order)

1. **The documented command, on the host as-is** (`docs/QUICKSTART.md:38`):
   ```text
   tools/run-userland-tcg.sh --log kernel/logs/clean-boot.log --esp /tmp/clean-esp
   → [ERROR] qemu-system-x86_64 not found        (exit 1)
   ```
2. **Same command with QEMU on PATH** (`PATH="/c/Program Files/qemu:$PATH"`):
   it proceeds through manifest parsing and
   `[BUILD] CARGO_TARGET_DIR=.../n5-cleanroom/target`, starts the Windows
   cargo build and exits **101** before staging. No further diagnosis was
   completed (see §3).

## The gap this exposes

`docs/QUICKSTART.md` lists the *tool* prerequisites correctly (`mkfifo`,
`llvm-objcopy`, OVMF, `qemu-system-x86_64`) but **never states the host
platform**. Every one of those tools is POSIX-shaped in the way the runner
uses them:

* `mkfifo` — the COM1 backend is a `-chardev pipe` pair of host FIFOs
  (`tools/run-userland-tcg.sh:442`), which Git Bash/MSYS cannot provide;
* OVMF — the runner searches `/usr/share/OVMF/*.fd` and `/usr/share/qemu/`
  paths (`find_ovmf_args`), none of which exist on a Windows QEMU install
  (`C:/Program Files/qemu/share/edk2-*.fd`);
* `qemu-system-x86_64` is assumed to be **on PATH**; on Windows the installer
  does not add it.

So an outsider on Windows fails at step 1 with a message that names none of
these constraints, and the document gives no pointer to the working path
(inside WSL). An outsider on a POSIX host is plausibly fine — but **this lane
did not verify that end-to-end**, so it is not claimed.

## What was NOT run, and why

Steps 2–4 of the task (cold build, headless boot, ordered marker assertions,
second full run, wall times) were **not completed**: the cold build and boot
ride the shared `.lck-qemu` mutex, which stayed held by other lanes for the
whole ~50-minute window I could hold (observed mtimes 10:13 → 10:38 → 10:44,
with an active `qemu-system-x86_64.exe` throughout). I stopped the queued run
rather than park a second boot behind it. No image hash, no marker order, no
wall times are reported — none were observed, and none are guessed.

## What an honest outsider can do today

* On **Linux/WSL (Ubuntu)**: follow `docs/QUICKSTART.md` §Prerequisites, then
  the one command. This is the path the document implicitly assumes; verify it
  before publishing the criterion as met.
* On **Windows**: there is no documented path. State it, or point at WSL.

## Documentation fix (applied in this commit)

`docs/QUICKSTART.md` §Prerequisites now opens with a **Host platform** bullet:

> The runner is POSIX-only. It needs a POSIX shell with `mkfifo`, a QEMU whose
> firmware lives under `/usr/share/OVMF` (or `/usr/share/qemu/OVMF.fd`), and
> `qemu-system-x86_64` on `PATH`. On Windows, run it inside WSL (Ubuntu);
> Git Bash cannot provide the FIFO serial backend or the OVMF paths, and the
> Windows QEMU installer does not export `qemu-system-x86_64`.

It also names `bash` (not `sh`) because the runner uses `set -euo pipefail`
and arrays. That is the whole fix this attempt earned: the tool list was
already correct, the *host contract* was the missing sentence.
