# QUICKSTART — boot the OS in one command (Track U.10)

VeridianOS is an x86_64 capability-based microkernel (`no_std` Rust) with a
native service-domain userland: registry, a virtio-blk driver, a vfs server,
a tmpfs write provider, a serial console, a shell, and an assistant service
all run as separate ring-3 domains behind the pm spawn door. One scripted
TCG boot takes the image from the bootloader banner to a live `veridian>`
prompt on COM1 — `tools/run-userland-tcg.sh` is that boot, and it is the
core of this document.

## Prerequisites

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

## Native graphical terminal (U53)

For a local QEMU window with native keyboard input:

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-graphical \
    --no-assistant --interactive --show-display
```

F1 opens graphical help, F3 the real process monitor and F4 returns to Terminal.
F6 opens appearance preferences and system information; see the
[native workspace guide](tracku/U59_DESKTOP_WORKSPACE.md). Application models and the
terminal draft survive switching views. R refreshes cached file/process lists.
F5 switches between light and dark while retaining input/output.
F2 opens the [native file browser](tracku/U57_NATIVE_FILES.md): choose Disco or RAM,
refresh and select files. Enter or Ler opens the [file reader](tracku/U58_NATIVE_FILE_READER.md);
Esc returns to the list, then to the terminal. Arrow/Page keys navigate. F4 retains the terminal draft;
Ctrl+L clears explicitly. The mouse can also activate dock items and the theme label; see the
[native pointer guide](tracku/U56_NATIVE_POINTER.md).
The [extension guide](tracku/U55_DESKTOP_EXTENSIONS.md) explains themes and
new actions. The [U54 desktop guide](tracku/U54_DESKTOP_DESIGN.md) shows the
refined native interface and its keyboard dock. Backspace, Ctrl-U
and Ctrl-L use the shell's existing editing. Serial remains available in
the host terminal; Ctrl-] there ends the session. This initial graphics
backend supports Bochs/QEMU800x600 and US/ASCII keyboard input. The
[U53 guide](tracku/U53_GRAPHICAL_CONSOLE.md) documents native screenshots,
the headless verification command and the current limits.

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
