# QUICKSTART — clone to a live shell in ≤5 commands (integration-next)

Base branch: **`integration-next`** — the only line measured to boot to the
shell under QEMU/TCG (see `AGENTS.md` §1). The GitHub default branch
(`solo-integration`) does **not** boot at its tip; do not build on it.
Evidence classes used below: IMPLEMENTED · BUILT · TESTED · BOOTED ·
INTERACTIVELY VALIDATED (TCG-CI / TCG-local / KVM-local always labelled).

## The 5 commands

```sh
# 1. Clone the right branch (skip if you already have a checkout)
git clone -b integration-next git@github-cinelelo:cinelelo-droid/veridian-os.git veridian-os
cd veridian-os

# 2. Host prerequisites (once; see table below if already installed)
sudo apt-get install -y qemu-system-x86 ovmf binutils   # QEMU + OVMF 4M firmware
rustup target add x86_64-unknown-uefi --toolchain nightly-2026-09-02

# 3. Build, boot and sit at the shell — you type, Ctrl-] detaches
tools/run-userland-tcg.sh --interactive --run-root /tmp/veridian-run
```

That is clone → interactive session in three commands (two are one-time
prerequisite installs). At the `veridian> ` prompt try:

```
help
ls
cat hello.txt
run bye 7
ps
```

`help` lists every implemented command with a one-line usage; a command
with missing or wrong arguments answers `usage: <cmd> ...` and an unknown
one answers `unknown command: <name> - try help`.

`--run-root DIR` puts log/esp/ovmf/disks/target under one per-run root
(`tools/run-userland-tcg.sh:222`); without it, `--log` and `--esp` are both
required (`tools/run-userland-tcg.sh:230`). Add `--memory 512` to also stage
the optional `assistant` service and its model: at the default 256 MiB the
runner refuses the assistant's 96 MiB grant and drops it with a typed line
(`tools/run-userland-tcg.sh:187`), and `run ask` then reports the typed
absence. The guest never halts: `quit` parks the shell epoch, Ctrl-] (0x1d)
detaches you, and the runner kills QEMU when the attach exits
(`tools/serial-attach.py:10`, `tools/run-userland-tcg.sh:1701`).

## Prerequisites

| Need | How to get it | Verified on the orch3 host (2026-12-10) |
|---|---|---|
| `qemu-system-x86_64` | `qemu-system-x86` package | 8.2.2 at `/usr/bin/qemu-system-x86_64` |
| OVMF 4M pair | `ovmf` package | `/usr/share/OVMF/OVMF_CODE_4M.fd` + `OVMF_VARS_4M.fd` present |
| Pinned Rust | `rustup` + repo `rust-toolchain.toml` (`nightly-2026-09-02`, components rust-src/llvm-tools-preview/rustfmt/clippy, target `x86_64-unknown-none`) | toolchain installed under `~/.rustup/toolchains/` |
| UEFI target for the bootloader | `rustup target add x86_64-unknown-uefi --toolchain nightly-2026-09-02` (not in `rust-toolchain.toml`; CI adds it in `.github/workflows/tcg-smoke.yml:66`) | — (install step 2) |
| Host tools | `python3`, `tar`, `mkfifo`, `timeout`, `sha256sum`, `objcopy`/`llvm-objcopy` | `python3` 3.12.3; the runner checks each and dies naming the missing one (`tools/run-userland-tcg.sh:213`) |

POSIX only: the COM1 backend is a `-chardev pipe` FIFO pair, so the runner
needs `mkfifo` and a POSIX shell (`bash`, not `sh`). No KVM is required —
the runner pins `-cpu max -smp 1`; your accel choice is labelled evidence,
here TCG-local.

## The scripted gate (the same image, nobody typing)

```sh
tools/check-boot-smoke.sh            # build + boot + assert bring-up markers
tools/check-boot-smoke.sh --keep     # keep the run dir (ESP + serial.log)
```

Exit codes (`tools/check-boot-smoke.sh:60`): `0` PASS, `2` BOOT-FAIL (a
marker went missing, a forbidden line fired, or QEMU died early), `3`
HARNESS-FAIL (build/tooling/environment). A pass proves, in order: the
pre-claim init spine (initramfs → registry → virtio-blk → vfs → console),
then on the claimed UART the `U3WIRE` banner, the `veridian> ` prompt, and
the injected `ls` / `ps` / `run bye 7` / `run nosuchprobe` legs
(`tools/check-boot-smoke.sh:13`). The full scripted userland tour (every
manifest member exercised) is the same runner without `--interactive`:
`tools/run-userland-tcg.sh --run-root /tmp/veridian-run` — designed exit is
the outer timeout (default 1500 s), status 124 expected.

Host-only gate, no boot: `tools/check-all.sh` (offline; host suites +
manifest-feature compile gate). It proves nothing boots.

## Known blockers — execution record for this host (2026-12-10, lane17)

This quickstart was executed end-to-end on the orch3 host at
`integration-next` @ `5eb7e7b75`. It stops at two points, in this order:

1. **Disk — a full checkout needs headroom this host does not have.**
   `git worktree add … origin/integration-next` failed with
   exit 128, `Sem espaço livre no dispositivo`, after writing part of
   `kernel/logs/r21-2/…`: the tracked tree is 4928 MB of which
   `kernel/logs/` alone is 4816 MB (measured with `git ls-tree -r -l`),
   while the host had 1.3 GB free (99% on `/`). Workaround used for this
   lane: sparse checkout excluding `kernel/logs/` (132 MB) — builds and
   boots were **not** attempted: plano-v2 §0.6 stops builds/boots below
   8 GB free and everything below 5 GB. Free disk (or exclude
   `kernel/logs/`) before step 3.
2. **P0 — local TCG boot red at the pin (known signature).** While the P0
   (lane6) is open, a local TCG boot on this host reproducibly stops at
   the banner `veridian shell (u4)` with no `veridian> ` prompt and
   `[CONSOLE] ERR streak suppressed≈1000` (0 of 4 local boots at the pin;
   plano-v2 §1) — the shell blocks in `fs_open("tmpfs")` during rc boot.
   That signature is the known P0, not a quickstart error: use the CI leg
   as runtime evidence meanwhile (label it **TCG-CI**: `.github/workflows/
   tcg-smoke.yml` runs `tools/check-boot-smoke.sh --timeout 1200` on every
   push, any branch).

Everything before those two points was executed and observed on this host:
prerequisite probes (QEMU 8.2.2, OVMF 4M pair, pinned toolchain, python3
3.12.3), `python3 tools/manifest.py check` → `all 21 expected members
declared` (exit 0), and both runners' `--help` (exit 0). So: clone and
prerequisites are TESTED here; build+boot are BLOCKED on disk, and behind
the disk, on the P0.

## Orch3 host budget notes (this host only)

- Cargo: `export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target-native
  CARGO_BUILD_JOBS=3` (at most 3 cargo builds host-wide; expect lock waits);
  the runner defaults `CARGO_TARGET_DIR` to `$run_root/target` when
  `--run-root` is given (`tools/run-userland-tcg.sh:226`).
- QEMU slots: lanes boot only through `tools/with-qemu-slot.sh <slot>`
  with a per-run `RUN_ROOT`. **That wrapper is not on `integration-next`
  yet** — it lives on `orch3/lane9-ci` (`tools/with-qemu-slot.sh`,
  `bbf9ffb1e` lineage). Lane17's slot is 1 (native group).

## Honest boundary

- Scripted legs inject bytes into COM1; they are BOOTED evidence, never
  INTERACTIVELY VALIDATED. Only a human session (step 3, typed by the user)
  can earn that class, and only once the P0 stops the boot before the
  prompt on this host.
- TCG only in this document: `-accel tcg -cpu max -smp 1`, 256 MiB (512
  with the assistant). No KVM or hardware claims.
- Programs are added via `manifest/userland.toml` + `tools/manifest.py
  check`; see `docs/USERLAND.md` for the crate shape.
