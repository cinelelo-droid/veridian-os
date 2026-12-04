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
| `lane01-run10-serial.log` | **operator-typed session** over the attach tool's operator socket (`input path` predates the raw path): help / ls / a name chosen at typing time / cat / ps / quit, 159,692 bytes, driver exit 0 on the operator's detach |
| `lane01-run11-serial.log` | first **raw-input** session (`input path: msvcrt-raw`): `pz`+DEL+`s` → `ps`; `ec`, a pause, then `ho l1-<epoch> …`; cat/quit; 154,742 bytes — this run predates per-burst timestamps, run12 is the timestamped twin |
| `lane01-run12-serial.log` | the same raw-input proof with **timestamped bursts** in the driver log (`stdin burst` lines): edit mid-line, 23 s pause, completion; 155,293 bytes |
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

## Typed-input session (operator over a socket)

`tools/run-userland-shell-win.sh --interactive` attaches the host side to
COM1: host stdin/stdout are forwarded verbatim (raw tty when stdin is a
tty) and an optional `--operator-port N` accepts an operator connection
that carries keystrokes. There is **no command list** in this mode: the
guest's own line discipline echoes each byte and the shell answers.

**Claim boundary — read exactly:** the session in
`lane01-run10-serial.log` was typed by an **operator over a local TCP
socket**, one line at a time, with the argument chosen at typing time —
it was **not** typed by a human at a physical keyboard. That run predates
F-L1-RAWINPUT-1: the operator channel was a socket because this harness
cannot feed a background process's fd 0 (`process.write` reaches the pty,
not the child), and raw tty mode was not yet implemented. Run10's input
path was `operator-socket`; run11/run12 are the raw-input pair (below).
Nothing in QEMU distinguishes operator bytes from keyboard bytes, but the
claim is not upgraded.

Commands typed (from `lane01-run10-serial.driver.txt`, verbatim):

```
[drive] operator typed: b'help\n'
[drive] operator typed: b'ls\n'
[drive] operator typed: b'echo l1-1796375302 > tmp:l1-1796375302\n'
[drive] operator typed: b'cat tmp:l1-1796375302\n'
[drive] operator typed: b'ps\n'
[drive] operator typed: b'quit\n'
[drive] operator connected: 127.0.0.1:55692
[drive] operator sent 0x1d -- detaching
```

Six separate operator connections, one per line typed (the driver records
each connect and each byte-level payload).

Typing was one connection per line, e.g.:

```bash
tools/run-userland-shell-win.sh --tag run10 --interactive \
        --operator-port 45902 --timeout 1800 < /dev/null
# then, at will (each line is typed when it is sent, not before):
python3 -c "import socket;s=socket.create_connection(('127.0.0.1',45902)); \
s.sendall(b'help' + bytes([10]));s.close()"
```

`l1-1796375302` is `date +%s` read **at the moment of typing**, after the
image was built: the shell cannot have anticipated it. Guest transcript (verbatim, `cat -v` rendering — `^@` is a NUL byte
from the shell's bulk-read tail, `...` elides unchanged output):

```
[CONSOLE] irq4 fired
help
[CONSOLE] rx drained n=5
[CONSOLE] irq4 fired
[SHELL] cmd=help
commands: help echo ls cat stat tail write append rm cp mv grep sort uniq du find df ask tool toolrep toolseq run kill status ps domains mounts hello quit mkdir touch chmod rmdir head wc diff cmp cut tr file true false : basename dirname sed set export env unset edit test [ if for while break continue source history od hexdump xxd strings case expr let eval shift read printf tee xargs trap getopts nl tac rev fold comm join paste split fmt seq yes mktemp time uname
  ls / ls tmp: / ls blk: - enumerate (D3_VFS v2)
...
ls
[CONSOLE] rx drained n=3
[CONSOLE] irq4 fired
[SHELL] cmd=ls
...
  +? more
[SHELL] ls ns=tmpfs entries=0
veridian> [SHELL] cmd=echo
[registry] Received IPC! op=OP_LOOKUP
[SHELL] echo name=l1-1796375302 op=writewrote 14 bytes to tmp:l1-1796375302
 wrote=14
[SHELL] vfs epoch released
...
[CONSOLE] rx drained n=8
[CONSOLE] irq4 fired
[SHELL] cmd=cat
[registry] Received IPC! op=OP_LOOKUP
[SHELL] tmpfs epoch bound
l1-1796375302
^@^@[SHELL] cat bulk_reads=1 chunked_equiv=1
...
[SHELL] cmd=ps
[registry] Received IPC! op=OP_LOOKUP
processes (pm door LIST):
  pid 1 live registry
  pid 2 live virtio_blk_driver
  pid 3 live vfs_server
  pid 4 live console
  pid 5 live tmpfs
  pid 6 live shell
...
[SHELL] cmd=quit
shell: console epoch released, parking (not a shutdown)
[SHELL] parked
```


## F-L1-RAWINPUT-1 — raw (character-at-a-time) input on Windows

`--interactive` now selects an input path and logs it:

| path | when | reader |
|---|---|---|
| `termios-raw` | POSIX/MSYS tty | `tty.setraw` + `os.read(0, 1)` |
| `msvcrt-raw` | Windows console (no `termios`) | `msvcrt.getwch()` per character |
| `line-buffered` | stdin is a pipe | `os.read(0, 1)` on the pipe |
| `operator-socket` | `--operator-port` | TCP operator connection |

Why `msvcrt`: on this host `os.read(0, 1)` on the child's fd 0 received
**nothing** from injected keystrokes while `msvcrt.getwch()` (CONIN$)
received every one — measured with a two-line probe before the change.
Backspace and line editing stay the guest's call: the tool forwards the
byte, `rx_echo` echoes it, and the shell's line discipline erases
(`shell/src/main.rs:383` accepts both `0x08` and `0x7f`). The Windows
console delivers DEL for the injected backspace byte, which is why the
transcript shows `^H ^H` for a `0x7f` input.

**Evidence (run12, `lane01-run12-serial.driver.txt`) — the pause and the
mid-line edit are both in the driver log:**

```
[drive 10:26:20] input path: msvcrt-raw
[drive 10:35:25] stdin burst (2B): b'pz'
                          # <- 33 s pause before the next burst
[drive 10:35:58] stdin burst (2B): b'\x7fs'
[drive 10:35:58] stdin burst (1B): b'\r'
                          # <- 19 s pause before the next burst
[drive 10:36:17] stdin burst (2B): b'ec'
                          # <- 23 s pause before the next burst
[drive 10:36:40] stdin burst (37B): b'ho l1-1796380600 > tmp:l1-1796380600\r'
                          # <- 43 s pause before the next burst
[drive 10:37:23] stdin burst (21B): b'cat tmp:l1-1796380600'
[drive 10:37:23] stdin burst (1B): b'\r'
                          # <- 36 s pause before the next burst
[drive 10:37:59] stdin burst (5B): b'quit\r'
```

Guest side (same run): after the edit the line dispatched as `ps`

```
2403: ^H ^H[SHELL] cmd=ps
```

and the paused command completed only when its tail arrived:

```
2428: [SHELL] cmd=echo
2430: [SHELL] echo name=l1-1796380600 op=write / wrote 14 bytes to tmp:l1-1796380600
2439: [SHELL] cmd=cat     2442: l1-1796380600
2451: [SHELL] cmd=quit    2453: [SHELL] parked     10:38:15 Ctrl-] -- detaching
```

**Plain statement of the input path:** run11 and run12 used **raw
(`msvcrt-raw`)**, character-at-a-time input — **not line-buffered**. Each
read returned one character (the per-byte `b'x'` records), so a line can
be edited mid-flight and completed arbitrarily later; the two gaps above
are real, and the guest never saw a complete line before its Enter.
One host-side translation did occur: the Windows console delivered the
injected backspace as DEL `0x7f` (the driver logged `b'\x7fs'`), which the
guest's line discipline accepts as erase — that is the console's input
path touching the byte, and it is recorded rather than smoothed over.
**It is still not a human at a physical keyboard**: no person and no
physical key event were involved, the console path is proven only
against injected console input (`process.write` → CONIN$), and nothing
here exercises a keyboard matrix, key auto-repeat or a terminal's own
window handling.

### What a real keyboard session still needs

1. ~~Raw tty input~~ — **done** (F-L1-RAWINPUT-1): `msvcrt-raw` on this
   host, `termios-raw` on POSIX. What remains is a **person** at the
   console: the path is proven with injected console input only.
2. **A host launcher that can feed stdin** (or simply a real terminal):
   here the harness cannot write to a background process's stdin, which
   is why the socket channel exists. A person at a tty needs nothing
   but `--interactive` with stdin being the terminal. First attempt on
   this host was a launcher-held FIFO (`mkfifo`, `exec 9<>fifo`, driver
   `<&9`): the FIFO write returned but **no bytes reached the driver**
   (empty byte record, no guest echo), i.e. MSYS FIFO emulation does not
   carry a second writer's bytes to the child's stdin — hence the
   operator socket, which works.
3. Nothing changes in the guest: echo, backspace, line editing and every
   command already work — the guest received those same bytes over COM1.

## Known gaps observed (not fixed, reported)

* `[TLB] stale-sweep ring full: dropping armed sweep for 0x...` —
  1,585 lines in run1 (kernel-side; outside this lane).
* An untyped boot (no early LF) reaches the prompt only after the
  console's boot evidence client's READ leg exhausts its bound; the
  documented runner hides this by injecting the LF early. The driver
  now gates that LF on `[CONSOLE] irq4 armed`.
