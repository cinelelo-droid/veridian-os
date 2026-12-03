# lane01 — native shell & interactive UX (Windows/MSYS host)

Lane evidence for the boot-to-prompt shell surface on the integrated
baseline (`alpha/integration` @ `3ccab05b9`), run on this host
(Windows 11, MSYS bash, QEMU 10.2.0 at `C:/Program Files/qemu`,
OVMF from the QEMU share directory, TCG only, `-smp 1`, 256 MiB).

**Verdict: the shell surface is reached and answers commands on this
host.** `veridian>` prompt, `help`, `ls` (vfs + tmpfs), `cat hello.txt`
(verbatim D1 content), `ps` (pm door LIST, 7 live service rows), a tmpfs
write/read round-trip, and `quit` → `[SHELL] parked`. One real defect
was found and fixed on the way (F-L1-BUSY-1, below).

## Reproduction (exact commands, in order)

```bash
cd /c/Users/leo1l/Haze/repos/veridian-wt/n1-shell

# 0. shared-host locks (12 vCPU / 16 GB across lanes)
#    build: ../.lck-build   qemu: ../.lck-qemu   (mkdir spin, rmdir on exit)

# 1. OVMF pair, copied from the QEMU install (originals untouched)
mkdir -p target/ovmf
cp "/c/Program Files/qemu/share/edk2-x86_64-code.fd" target/ovmf/OVMF_CODE.fd
cp "/c/Program Files/qemu/share/edk2-i386-vars.fd"  target/ovmf/OVMF_VARS.fd

# 2. build + stage the image through the documented runner (its own
#    manifest-driven member loop), stopping before its FIFO/COM1 leg
bash tools/run-userland-tcg.sh \
     --log kernel/logs/lane01/stage.log --esp target/esp --stage-only

# 3. boot it and drive COM1 over a TCP chardev (the win32-QEMU
#    substitute for the runner's POSIX `-chardev pipe` pair)
python3 tools/qemu-serial-drive.py \
  --esp target/esp \
  --disk target/lane01/u7_d1.img \
  --ovmf-code target/ovmf/OVMF_CODE.fd \
  --ovmf-vars target/ovmf/OVMF_VARS.fd \
  --log kernel/logs/lane01/lane01-run5-serial.log \
  --funcs-log kernel/logs/lane01/lane01-run5-driver.txt \
  --qemu "/c/Program Files/qemu/qemu-system-x86_64.exe" \
  --commands $'help\nls\ncat hello.txt\nps\necho lane01-echo > tmp:l1\ncat tmp:l1\nquit' \
  --timeout 900
```

Equivalent one-command form (adds the toolchain `llvm-objcopy` to PATH
and takes the shared QEMU lock):

```bash
tools/run-userland-shell-win.sh --stage --tag run5 \
  --commands $'help\nls\ncat hello.txt\nps\necho lane01-echo > tmp:l1\ncat tmp:l1\nquit'
```

Budgets: each boot took ~4–6 min wall-clock under 9-lane contention on
this host; the driver's `--boot-timeout` defaults to 600 s and its
`--timeout` (whole session) to 900 s. The wrapper takes the shared
`../.lck-build` (staging) and `../.lck-qemu` (boot) locks itself.

Image digests of the staged run (D1 disk is reproducible):

```
image_d1_sha256=556012f2499e92a69cd3132e0f555932543fcbdac76d2a2e009498c06bd921ab
```

## Why not the bash runner's QEMU leg

`tools/run-userland-tcg.sh` pairs the guest UART to a POSIX FIFO pair
(`-chardev pipe,path=<base>` + `-serial chardev:com1`) and injects the
scripted session through `<base>.in`. MSYS `mkfifo` creates a POSIX
emulation node; native win32 QEMU cannot open it, so that leg cannot
complete on this host. The runner's build/stage half is unchanged and is
reused verbatim via `--stage-only`; only the transport is replaced
(TCP chardev + prompt-gated injector). All marker chains still hold for
the pre-claim spine — see the logs.

## Log index

| file | what it is |
|---|---|
| `lane01-run1-serial.log` | first boot, driver sent its arming LF too early (lost): **32,767** `[CONSOLE] ERR op=0x60 reason=busy` lines, 1.70 MB log, prompt after ~1.69 MB of diagnostics |
| `lane01-run4-serial.log` | after F-L1-BUSY-1 landed (same no-kick scenario as run1): **1** marker, 160,345 bytes, full session (help/ls/cat/ps/quit) |
| `lane01-run5-serial.log` | canonical session: kick-gated LF, 162,602 bytes, 7 prompts, help/ls/cat/ps/tmpfs write+read/quit, `[SHELL] parked` — **before** F-L1-RXTRACE-1 |
| `lane01-run6-serial.log` | same command list after F-L1-RXTRACE-1: 159,622 bytes, 7 prompts, `[CONSOLE] rx byte=` **0** (was 68), `rx drained n=` kept |
| `*.driver.txt` | driver transcript (prompt counts, bytes, commands sent, stop marker) |
| `*.qemu-side.txt` | QEMU's own stdout/stderr for the run |

## F-L1-BUSY-1 — the defect found and fixed

`console/src/main.rs` printed one `[CONSOLE] ERR op=<hex> reason=<why>`
line per refused request. The console is single-requester: its own boot
evidence client holds the epoch through its READ poll leg (bound
`1<<22` polls when no byte is staged), and the shell's `con_hello`
spins on `CONSOLE_ERR_BUSY` (bound `HELLO_RETRIES = 1<<22`). Every spin
iteration produced a wire line — 32,767 of them, 1.6 MB of COM1
traffic in one TCG boot, all before the first prompt, i.e. the
interactive surface waited behind its own diagnostics.

An intermediate attempt (per-*request*-streak reset on any served reply,
run3, log discarded: 32,771 markers) proved the reset scope: the boot
evidence client's served READ/NONE replies restarted the shell's streak
on every iteration. Fix: the refusal marker is a *transition* marker, not a
per-request echo — one line per (sender, op) refusal streak, a deferred
`[CONSOLE] ERR streak suppressed=<n>` summary flushed at the next
dispatch entry (never inside a reply path), and a sender's streak ends
only when *that* sender is served (a foreign requester's served replies
must not restart it — that was the first, insufficient attempt).
Semantics are untouched: the reply is still
`CONSOLE_ERR_BUSY`, gates are untouched, and `[CONSOLE] refusal-gate
F-L1-BUSY-1` is the image-version marker at boot.

## F-L1-RXTRACE-1 — per-byte RX diagnostics are opt-in

`uart_drain_rx` printed `[CONSOLE] rx byte=0x…` per received byte. That
path is a SYS_PRINT (`print_domain` → always-wire, F-E2E-SH-2), so every
keystroke's line spliced into whatever the session was printing:

```
run5 (before):  veridian> p[CONSOLE] rx byte=0x0000000000000070
                s[CONSOLE] rx byte=0x0000000000000073
run6 (after):   veridian> ps
```

It is now behind the `console-rx-trace` cargo feature (default off;
`cargo check -p console --features console-rx-trace` was run to prove the
opt-in configuration still builds). The terminal echo (`rx_echo`), the
`[CONSOLE] rx drained n=` marker and `[CONSOLE] irq4 fired` are
unaffected — those are wire traffic and evidence, not diagnostics.

Same command list, same image otherwise:

| metric | run5 (before) | run6 (after) |
|---|---|---|
| `[CONSOLE] rx byte=` lines | 68 | **0** |
| `[CONSOLE]` lines total | 102 | 32 |
| serial log bytes / lines | 162,602 / 2,582 | 159,622 / 2,503 |
| prompts, completed session | 7, `[SHELL] parked` | 7, `[SHELL] parked` |

## Human-input session (operator over stdin)

`tools/run-userland-shell-win.sh --interactive` attaches the host's
stdin/stdout to COM1 (raw tty mode when stdin is a tty, pipe otherwise)
and writes the guest's TX verbatim to `--log`. There is no command list:
the operator types, the guest's own line discipline echoes and answers.

**Claim boundary:** the session produced below was typed by an *operator
feeding the process's stdin* (an agent writing bytes to the attach
tool's stdin from the host), **not by a human at a physical keyboard**.
Nothing in QEMU distinguishes the two — the bytes reach COM1 the same
way — but the claim must not be upgraded. A real keyboard session needs
the same tool on a machine where a person sits at a tty: no further
software change, only `--interactive` with `stdin` being the terminal.

Transcript: `lane01-run7-serial.log` (+ `.driver.txt` host-side byte
record). The command whose argument could not be anticipated is
`lane01-<epoch>` — chosen at typing time, after the image was built.

## Known gaps observed (not fixed, reported)

* `[TLB] stale-sweep ring full: dropping armed sweep for 0x...` —
  1,585 lines in run1 (kernel-side; outside this lane).
* An untyped boot (no early LF) reaches the prompt only after the
  console's boot evidence client's READ leg exhausts its bound; the
  documented runner hides this by injecting the LF early. The driver
  now gates that LF on `[CONSOLE] irq4 armed`.
