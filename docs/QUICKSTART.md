# QUICKSTART — boot the OS in one command (Track U.10)

VeridianOS is an x86_64 capability-based microkernel (`no_std` Rust) with a
native service-domain userland: registry, a virtio-blk driver, a vfs server,
a tmpfs write provider, a serial console, a shell, and an assistant service
all run as separate ring-3 domains behind the pm spawn door. One scripted
TCG boot takes the image from the bootloader banner to a live `veridian>`
prompt on COM1 — `tools/run-userland-tcg.sh` is that boot, and it is the
core of this document.

## Prerequisites

- **Host platform.** The runner is POSIX-only: it needs a POSIX shell with
  `mkfifo` (the COM1 backend is a `-chardev pipe` FIFO pair), a QEMU whose
  firmware sits under `/usr/share/OVMF` (or `/usr/share/qemu/OVMF.fd`), and
  `qemu-system-x86_64` on `PATH`. On Windows, run the command inside WSL
  (Ubuntu); Git Bash cannot provide the FIFO backend or the OVMF paths, and the
  Windows QEMU installer does not export `qemu-system-x86_64`. Use `bash`, not
  `sh` — the script uses `set -euo pipefail` and arrays. Under WSL with the
  repo on `/mnt/c`, also keep `--log` on the Linux filesystem
  (`--log /tmp/boot.log`, then copy it back): the COM1 backend is a FIFO pair
  derived from that path (`${log_path%.log}.com1`), and drvfs cannot create
  FIFOs — the run dies with `mkfifo: … Operation not supported` after a
  successful build.

- **rustup + the pinned toolchain.** `rust-toolchain.toml` selects
  `nightly-2026-09-02` inside the repo (rust-src + llvm-tools-preview +
  rustfmt + clippy). If it is missing:
  `rustup toolchain install nightly-2026-09-02 --component rust-src,llvm-tools-preview,rustfmt,clippy`
- **Rust targets** (on that toolchain): `x86_64-unknown-none` — the kernel
  and every userland ELF, declared in `rust-toolchain.toml` — and
  `x86_64-unknown-uefi` — the bootloader:
  `rustup target add x86_64-unknown-uefi --toolchain nightly-2026-09-02`.
- **`qemu-system-x86_64`** (6.2 verified). TCG only — the runner pins
  `-accel tcg -cpu max -smp 1`; `dma-translation` is probed off the
  build's `-device intel-iommu,help` output, `intremap` passed explicit.
- **OVMF firmware** (`ovmf` package): the runner looks for
  `/usr/share/OVMF/OVMF_CODE_4M.fd` + `OVMF_VARS_4M.fd`, then the
  unversioned names, then a combined `OVMF.fd`.
- **Host tools**: `python3` (`tools/manifest.py` roster +
  `tools/build_d1_disk.py`), `tar`, `mkfifo`, `timeout`, `sha256sum`,
  `llvm-objcopy` or `objcopy`.
- **`assist_engine/fixtures/stories260k.gguf`** present in the tree for the
  `run ask` / `ask` legs (tracked in-repo — the D1 disk embeds it as
  `model.gguf`). The `--no-assistant` profile stages without it and both
  ask legs report the wire's typed absence — still honest evidence.

## The one command

```sh
tools/run-userland-tcg.sh --log kernel/logs/track-u10-boot.log --esp /tmp/veridian-esp
```

`--log` (serial log base — the guest's COM1 drains into it verbatim) and
`--esp` (a scratch ESP dir) are required; `--run-root DIR` places
log/esp/ovmf/disks/target under one root instead. See
`tools/run-userland-tcg.sh --help` for the remaining knobs (`--no-assistant`,
`--repeat`, `--timeout`, `--memory`, `--debug`).

The script then:

1. builds the bootloader (uefi), the kernel, and `init` for
   `x86_64-unknown-none`, then every member `manifest/userland.toml`
   declares — the tar member list is `tools/manifest.py members`' output,
   never a script-local list;
2. builds the D1 VRD1FS disk (with `model.gguf` when the assistant member
   is staged);
3. boots QEMU-TCG (q35, intel-iommu, virtio-blk, `-m 256`, `-smp 1`,
   COM1 on a `-chardev pipe` pair);
4. injects a fixed command script into the guest's RX FIFO — every send
   gated on the next `[SHELL] cmd=` marker or a leg's completion marker,
   never wall-clock, so TCG jitter cannot desync it;
5. scans the log for ordered marker chains (boot → service domains →
   console claim → prompt → every command → the exit legs), causality
   order pairs, fail patterns, and count-pinned corroboration — the
   verdict lands in `<log-base>.cmd.txt` (`iter1_marker_chains=
   all_present_in_order`, `exit_status=0`).

The designed exit is the outer `timeout` (default 1500 s — the
assistant's ~150k-word staging leg sets the floor): `quit` parks the
shell's console epoch, it does not halt the machine. Expect the run to
take minutes under TCG, not seconds.

## What the boot produces (verbatim shapes in the log)

| Step | What lands on COM1 |
|---|---|
| banner | `[BOOT] VeridianOS Bootloader v0.1.0` → `[KERN] VeridianOS boot` → the Phase-V transition banner → `[init] Initramfs loaded successfully at ring 3!` |
| services spawn (manifest order) | `registry.elf` probe → `blk_driver.elf'…`/`'blk' plumbed` → `assistant.elf` → `vfs_server.elf` → `console.elf` → `tmpfs.elf` → `shell.elf`, each `'<name>' plumbed` after its DDENV corroboration; then `[SPAWN] door thread armed` + `[SPAWN] registered as pm` |
| console claim | `[CONSOLE] uart ioport enabled` → `irq4 bound` → `irq4 armed` → `irq4 fired` on the first injected LF |
| prompt | `[SHELL] prompt up`; every reply ends with `veridian> ` |
| `help` | `commands: help echo ls cat stat tail write append rm ask run kill status ps domains mounts hello quit` + the per-verb help rows |
| `ls` | `[SHELL] ls ns=vfs entries=5` and `[SHELL] ls ns=tmpfs entries=0` — both providers enumerate |
| `cat hello.txt` | `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` verbatim (56 bytes off the blk provider) |
| `run fetch` | `[SPAWN] run fetch -> band 0`; the spawned `user-fetch.elf` reads hello.txt while the shell holds its own vfs session: `[FETCH] ns=vfs path=hello.txt bytes=56` → `[FETCH] exit` |
| `run ask` | after the assistant's model stages (`[ASSIST] serving door=97`): `[ASK] sid=` → `[ASK] emitted=<tokens>` → `[ASK] exit` |
| `run bench` | `[BENCH] iters=4096` → `[BENCH] done` → `[BENCH] exit` |
| `ask Once upon a time` | the shell's own ASSIST session: `[SHELL] ask sid=` → generated token bytes on the console → `[SHELL] ask done bytes=` — real tokens off the staged model, not the spawned demo |
| `ps` | `processes (pm door LIST):` then `  pid N live <name>` / `exit` / `kill` rows — init + the service bands + the spawned programs — plus the `spawn bands used=L/T` footer |
| `write tmp:hello.tmp AABBCCDD` + `cat tmp:hello.tmp` | the tmpfs write path: `[SHELL] write name=tmp:hello.tmp bytes=8`, the 8 bytes back verbatim |
| `write blk:ro.tmp` | typed `read-only` — the blk provider stays read-only forever (R-U-4) |
| `run missing` / `run registry` | both typed `no-such-program` — M-U-1a binds `run` to `user-<name>.elf` members only, so a service ELF can never be spawned |
| `cat nosuch.txt` | typed `not-found` |
| `run bye` | `[BYE] alive` → `[BYE] exit` — SYS_PROCESS_EXIT; its dead band is reaped by the next RUN's lazy sweep |
| `run filereader` | binds vfs+tmpfs epochs while the shell holds its own sessions: `[FR] bound vfs=1 tmpfs=1` → `[FR] vfs hello.txt bytes=56` → `[FR] parking epochs-held vfs+tmpfs` (parks, never exits — a live band) |
| `run hello` | `[HELLO] alive` → `[HELLO] done` → parks live — two of the four spawn bands held at once |
| `kill <pid>` | `[SPAWN] killed band 0` → `killed pid=N`; the next `ps` serves the `  pid N kill hello` killed-state row beside filereader's still-parked `live` row |
| `quit` | `console epoch released`, `[SHELL] parked` — park, not shutdown |

Kernel SYS_PRINT writes share COM1 — `[SCHED] IPC_TIMEOUT_ARMED …`
lines interleave mid-string inside console writes (the named n-U-2
hygiene carry: kernel debug prints vs the domain-claimed UART). That is
the documented evidence shape, not corruption.

## Adding a program to the image

A program is a `no_std` crate on `userland_rt` (entry trampoline, DDENV
corroboration, the door-call helpers — `docs/USERLAND.md` has the crate
shape) plus one `[[member]]` table in `manifest/userland.toml`:

```toml
[[member]]
name = "mine"
kind = "program"          # services boot-spawn; programs only run via `run`
elf = "user-mine.elf"     # the initramfs staging name — M-U-1a bound
package = "mine"          # the cargo package the runner builds
run = "mine"              # the pm-door operand: `run mine` → user-mine.elf
```

then `"user/mine"` joins the root workspace `members`,
`python3 tools/manifest.py check` validates the roster, and the next run
stages it — `run mine` resolves it door-side.

Before spending an image build on it, `tools/check-manifest-features.sh`
compiles **every** declared member in the configuration the image uses
(`cargo check` per member, the manifest's own `--features`, plus kernel,
`init` and the UEFI bootloader) and exits non-zero naming any member that
does not build:

```
tools/check-manifest-features.sh --offline
  ... ok vfs_server ...  members checked: 20
RESULT: PASS -- every declared member compiles in its declared configuration
```

It does not link and does not replace the runner — it exists so a broken
member is found in ~90 s instead of inside a 20-minute image build.

## One command before review

`tools/check-all.sh` is the local gate: offline by default, dependency-free
(bash + the pinned toolchain + `python3`), and it prints one summary.

```
$ tools/check-all.sh
[GATE] toolchain: nightly-2026-09-02
====================== gate summary ======================
  ok   crate crates/veridian-vfs-core  (1195 passed, 0 failed across 3 test target(s))
  ok   crate crates/tmpfs-core         (24 passed, 0 failed across 2 test target(s))
  ok   crate crates/vfs-server-core    (22 passed, 0 failed across 2 test target(s))
  ok   crate crates/virtio-blk-core    (12 passed, 0 failed across 2 test target(s))
  ok   crate crates/microtensor-core   (63 passed, 0 failed across 2 test target(s))
  ok   crate crates/microtensor-kv-cache (15 passed, 0 failed across 2 test target(s))
  ok   manifest-features
RESULT: PASS -- host invariants, host suites and the manifest-feature gate all green
```

Stages: the kernel host invariants (`kernel/tests/r01a-host --lib`, where the
INV-SYM pins live), every standalone host suite from a neutral cwd, then
`tools/check-manifest-features.sh`. `--skip-host-suite` shortens the edit
loop, `--with-abi-freeze` adds the provenance guard (it needs full git
history, so CI runs it as its own job), `--keep-going` reports every stage
instead of stopping at the first failure.

The r01a-host suite needs `std::os::unix` (`src/r42_3.rs`,
`src/r_e2e_shell_lifecycle.rs`), so on Windows it auto-skips with a loud
note rather than failing on a platform fact; `--require-host-suite` makes
that a hard failure, and CI (`.github/workflows/host.yml`, ubuntu) runs it.

CI mirrors the same set: `.github/workflows/host.yml` carries a
`manifest-features` job and lists the three `alpha/l2-vfs` cores in its
`crate-tests` matrix.

## The honest boundary

- **T-class evidence**: the boot is *scripted* — command bytes injected
  into COM1 by the runner, not a human typing. What is proven is that
  the whole declared userland answers real wire traffic end-to-end
  under QEMU TCG, in one session, marker-chained.
- **TCG only** — `-accel tcg -cpu max`, `-smp 1`, 256 MiB. No KVM, no
  hardware claims, no performance claims (`bench` prints TSC for
  information only).
- **The guest never halts** — `quit` parks the epoch; the outer
  `timeout` is the designed exit (status 124 is expected).
- **K-track items stay K** — console-over-vsock and the Linux parity
  client (U9) are parked behind their LDD prerequisites; nothing in
  this run exercises or claims them.
