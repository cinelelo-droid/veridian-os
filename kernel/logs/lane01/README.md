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
| `lane01-run5-serial.log` | canonical session: kick-gated LF, 162,602 bytes, 7 prompts, help/ls/cat/ps/tmpfs write+read/quit, `[SHELL] parked` |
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

## Known gaps observed (not fixed, reported)

* `[TLB] stale-sweep ring full: dropping armed sweep for 0x...` —
  1,585 lines in run1 (kernel-side; outside this lane).
* An untyped boot (no early LF) reaches the prompt only after the
  console's boot evidence client's READ leg exhausts its bound; the
  documented runner hides this by injecting the LF early. The driver
  now gates that LF on `[CONSOLE] irq4 armed`.
* run14 (Windows QEMU 10.2.0) hung in the kernel right after
  `[KERN] Breakpoint handler returned successfully` with QEMU spinning at
  100% CPU and no further serial bytes for >6 min; the same kernel binary
  boots in WSL (run13/run15). Not diagnosed here (kernel-side, outside this
  lane); the Windows leg was abandoned and verification moved to run15.
* `ls <ns>:` / `du -a <ns>:` print `+? more` after a complete listing
  (`entries=2`, all rows shown) — 11 occurrences in run13. Cosmetic, but it
  is the can't-know marker firing when the count is known.
* `[init] ERROR: unowned declared-window retype minted a cap!` in the boot
  self-tests (one line, init lane).
* `run hello` reported `[HELLO] done` yet the shell's verdict line was
  `wait pid=8 running`; `run fetch` reported `exited code=0` correctly.

## termios-raw on the POSIX host (WSL Ubuntu) — run13

The documented host contract says WSL for Windows, so the branch this host
cannot exercise natively was run there: Ubuntu 26.04, QEMU 10.2.1
(`/usr/bin/qemu-system-x86_64`), the same `tools/qemu-serial-drive.py`, the
same TCP chardev for COM1. The staged ESP and D1 disk were copied to
`/tmp/lane01/{esp,u7_d1.img}`.

    # MSYS -> wsl.exe, script FILE (see the launcher note), PTY for isatty
    wsl.exe -d Ubuntu -- bash /mnt/c/.../n1-shell/target/wsl-run13.sh
    # the script does: lock spin -> traps rmdir -> script -q -c "python3
    # tools/qemu-serial-drive.py --esp /tmp/lane01/esp --disk
    # /tmp/lane01/u7_d1.img --ovmf-* .../target/ovmf/*.fd --interactive"

Driver lines (the input path is the claim, not an assumption):

    [drive 19:24:56] qemu: /usr/bin/qemu-system-x86_64 -accel tcg -cpu max ...
    [drive 19:24:57] COM1 socket connected
    [drive 19:24:57] input path: termios-raw
    [drive 19:24:57] attached: type at the guest (detach: EOF / Ctrl-] / SIGINT)

**Launcher defect found and fixed (F-L1-WSLLOCK-1).** The first attempt passed
the remote script inline. The string went through an outer shell on the way to
`wsl.exe`, so `$LOCK` was expanded *before* the remote bash ran it and the
remote side executed `while ! mkdir "" 2>/dev/null; do sleep 1; done` — an
infinite wait that never queued for the lock (no lock was leaked, but the run
never started, which is why two earlier attempts produced nothing). Moving the
logic into `target/wsl-run13.sh` removes the interpolation. Evidence: the
remote process command line contained `mkdir ""`.

### Guest-side edit, typed here, decided in the guest (probe A)

    [drive 19:25:45] stdin burst (2B): b'pz'
    pz[CONSOLE] rx drained n=2
    [drive 19:25:45] stdin burst (3B): b'\x08s\r'
    \bs\r
    [CONSOLE] rx drained n=3
    \b \b[SHELL] cmd=ps

The host sent `pz`, then the DEL byte `0x08`, then `s`, then CR — it never
edited the line. The `\b \b` erase and the dispatch of `ps` are the guest's,
so the edit is the shell's line discipline, not the driver's.

### A line completed only after a pause (probe B)

    [drive 19:26:15] stdin burst (2B): b'ec'
    ... 41 s, line left half-typed ...
    [drive 19:26:56] stdin burst (39B): b'ho l1p-1796412415 > tmp:l1p-1796412415\r'
    [SHELL] echo name=l1p-1796412415 op=write wrote 15 bytes to tmp:l1p-1796412415
     wrote=15

The filename carries an epoch read from the host clock at typing time, so it
cannot have been scripted ahead; and a line-buffered path would have had to
hold the first two bytes until the newline, which is not what the burst log
shows (two separate reads, 41 s apart).

## Input robustness (run13, one session, all four probes)

| probe | bytes sent (driver log) | observed | verdict |
|---|---|---|---|
| lone Enter | `(1B): b'\r'` | echo `\r\n`, fresh prompt, no dispatch (prompts 8->9) | clean no-op |
| control-byte line | `(9B): b'\x01\x02\x04\x05\x06\x07\x0b\x0e\r'` | echoed `^A^B^D^E^F^G^K^N`, empty line, prompt (9->10), dispatch count unchanged | clean no-op |
| over-long line | `(201B)` = 200 x `a` + CR | console echoed, shell erased back to `LINE_CAP` and printed `line too long`, fresh prompt (10->11), no dispatch | typed refusal |
| burst, no pause | `(50B)`: `help\r ls\r ps\r status 1\r mounts\r uname\r true\r false\r` | 8 dispatches, 8 prompts (11->19), every output present, no lost line | no wedge |

No probe hung; none needed a detach or a kill.

## Stability session (run13, one session, 20 commands)

Commands, in order: `echo abc > tmp:c1`, `cat tmp:c1`, `rm tmp:c1`,
`ls tmp:`, `write tmp:c2 hello2`, `cat tmp:c2`, `rm tmp:c2`, `ls tmp:`,
`run hello`, `run fetch`, `ps`, `domains`, `mounts`, `uname`, `help`,
`status 1`, `cat tmp:nosuch`, `echo hello`, `du -a tmp:`, `quit`.

    prompts       19 -> 38   (19 new prompts; `quit` parks, so no 20th)
    dispatches    35 total in the session (`[SHELL] cmd=` markers)
    parked        1   `[SHELL] parked` after `shell: console epoch released`
    exit          `[drive 19:47:58] Ctrl-] -- detaching`, WSL_DRIVER_EXIT=0

Every command produced its expected row: `run hello` -> `pid=8 state=live`,
`[HELLO] done`; `run fetch` -> `pid=9`, `bytes=56` off `vfs`, reaped band 1,
`wait pid=9 exited code=0`; `cat tmp:nosuch` -> `cat: err not-found` +
`[SHELL] cat err code=5 tag=not-found`; `status 1` -> `pid 1 live registry`.

### Anomalies counted (not smoothed)

1. **F-L1-CAT-PAD-1** (below) — `cat` emitted word-granularity NUL padding.
2. `ls tmp:` and `du -a tmp:` print `+? more` although the listing is
   complete (`entries=2`, both rows shown; `+? more` 11 times in run13).
3. The first command typed after the prompt can take minutes: `ps` typed at
   19:25:45 produced its header only after init's phase-7 block and returned
   ~19:30 (boot-time race, see below). Steady state: `ps` typed 19:33:29.876,
   `veridian> ` back 19:33:30.129 = **0.25 s**.
4. `run hello` printed `[HELLO] done` and then `wait pid=8 running` (the
   exited-verdict race; `run fetch` reported `exited code=0` correctly).
5. Boot prints `[init] ERROR: unowned declared-window retype minted a cap!`
   (init self-test, one line, outside this lane).
6. `[TLB] stale-sweep ring full ...` spam during boot (already in Known gaps).

## F-L1-CAT-PAD-1 — `cat` printed the pull's tail padding (found, fixed, verified)

`vfs_cat_body` wrote every pulled **word** (`w.to_le_bytes()`, 8 bytes) even
when the request asked for fewer bytes, so the console received the wire's
tail padding as NULs.

Before (run13, `abc` = 4 bytes; `l1w-...` = 15 bytes):

    1-l1w-1796412356\n^@[SHELL] cat bulk_reads=1 ... approx-bytes=16
    abc^@^@^@^@[SHELL] cat bulk_reads=1 ... approx-bytes=8

Fix (`shell/src/main.rs`, `vfs_cat_body`): clamp each word to the bytes the
request armed —

    let off = (i as u64) * 8;
    let take = if off >= req { 0 } else { core::mem::min(8, req - off) as usize };
    let _ = con_write(con, &b[..take]);   // never the tail pad
    emitted += take as u64;               // the byte count, not got*8

After (run15, same build path, `termios-raw`, fresh stage):

    abcd[SHELL] cat bulk_reads=1 chunked_equiv=1 ... approx-bytes=4
    abcdefghijklmn\n[SHELL] cat bulk_reads=1 ... approx-bytes=15

`od -c` of both regions shows the content immediately followed by the next
`[SHELL]` marker — no `\0` anywhere. Logs: `lane01-run15-serial.log`
(prompts at lines 2393 and the z2 region), driver `lane01-run15-driver.txt`.

Not fixed, same class, different binary: `run fetch` printed its 49-byte
`hello.txt` payload as `bytes=56` with 7 trailing NULs (user-fetch.elf's own
print path; outside the shell).

### Boot-time race (why the first command can take minutes)

The prompt is up while init is still in its phase-7 suite, and once the
console domain claims COM1 the kernel's own prints go to `UART_HELD`, so the
guest looks silent. A command typed in that window is queued and answered
when init yields: measured run13 `ps` 19:25:45 -> ~19:30; measured run15
`write` 20:09:43 -> 20:14:0x, then `cat` immediately. Nothing is lost, but
"prompt up" is not "system idle".

## Integration merge (a87a1028a) and the SEC-02 line — correction

My branch was based on 3ccab05b9 and did not contain Lane 7's SEC-02 fix, so
the `[init] ERROR: unowned declared-window retype minted a cap!` line I
reported as an anomaly was **pre-fix behaviour, not a live defect**. The
branch is now fast-forwarded onto the integration tip (`a87a1028a`, fetched
from the main clone over the local path — nothing pushed, nothing rebased):

    git fetch <main-clone> alpha/integration && git merge --ff-only FETCH_HEAD
    -> a87a1028a

The tree now carries the gate (`git grep F-L7-SEC02-1`):
`[CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000` and the
refusal path `[SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem
retype over a declared device window refused`.

Re-check status: **pending a boot of the merged image** (run18 is queued
behind another lane's QEMU lock at the time of this commit). The check is
two greps, both on the same serial log:

    grep -ac 'F-L7-SEC02-1'                     <log>   # >0: gate armed/refused
    grep -ac 'unowned declared-window retype minted a cap' <log>  # must be 0

If the second grep is non-zero on the merged tip, that is a P0 and it is
reported to the architect immediately, not written up.

## Merge regression: `--interactive` was dropped from the driver (found, restored)

The integration tip's `tools/qemu-serial-drive.py` does not have the raw-input
path: my commit `455601e50` has five `interactive` occurrences, `a87a1028a`
has **zero**, and merge `e786b5888` ("merge(alpha): L1 raw msvcrt input path")
is the commit that dropped them. The diff between the two versions is 232
deleted lines and **zero modified lines**, i.e. the integration file is a
strict subset of mine — no other lane's content would be lost by restoring.

Restored with `git checkout 455601e50 -- tools/qemu-serial-drive.py`; the
additive check is the diff's non-addition line count:

    git diff a87a1028a 455601e50 -- tools/qemu-serial-drive.py | grep -c '^-[^-]'
    -> 0

That the *guest* is unaffected is why run15 still passed on the pre-merge
driver copy; but anyone on the integration tip running the Windows or WSL
helper finds `--interactive` missing (`error: unrecognized arguments:
--interactive`). Flagged to the architect — the merge should keep the file.

## F-L1-LSMORE-1 — `+? more` on every clean listing (fixed, runtime check pending)

`ls` and `du` both drained LS with `want = usize::MAX` ("the bare
`D3_OP_CHUNK` carries no length"), so the provider's own `D3_OP_DONE`
terminator always landed in `PullDrain::Ambiguous` and the boundary arm
printed `  +? more` **even when the listing was complete** — 11 false markers
in run13 (`ls tmp:` with two entries, all rows shown, `entries=2`).

The case is decidable without a wire change: the D3 contract makes an idle
`D3_OP_NEXT` always answer `D3_OP_DONE`, so one probe NEXT separates the two
readings. Boundary sentinel is `D3_OP_DONE` and the probe is also
`D3_OP_DONE` -> the listing really ended (no marker). Any other reply -> a
real row we could not decode (a file whose first name word is exactly `0x35`,
i.e. a file named `5`) and the marker stays, so the documented collision case
is not folded away.

Fixed in both drains (`fs_ls`, `ls_drain` — the latter also serves `du`,
`find`, `grep`). Status: **BUILT** (staged, `cargo check -p shell` clean).
Runtime check to run on the next free lock:

    write tmp:5 x          # the collision case: first name word == D3_OP_DONE
    ls tmp:                # entry count 3 -> exactly one `+? more` (the `5` row)
    rm tmp:5
    ls tmp:                # 2 entries -> zero `+? more`
    du -a tmp:             # no marker

## Correction: the "run/wait verdict race" was my misreading, not a defect

`user/hello/src/main.rs` ends with

    print("[HELLO] done\n");
    park()

so `wait pid=8 running` was the honest verdict: the child is alive and
parked, and saying `exited` would be the lie. The complementary case is real
and already right — `run fetch` (which does exit) reported
`wait pid=9 exited code=0` in run13. No code change; the anomaly entry in the
stability section above stands corrected by this note.

## run18/run19 — what the merged image actually shows

run18 (`a87a1028a` + the two fixes, staged 20:31, WSL/QEMU 10.2.1):

* **SEC-02 re-check: PASS, not a P0.**
  `grep -ac 'F-L7-SEC02-1' lane01-run18-serial.log` -> **1**:
  `[CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000`.
  `grep -ac 'unowned declared-window retype minted a cap'` -> **0**.
  The line I reported from the pre-merge baseline is gone on the tip.
* **F-L1-LSMORE-1, empty-namespace case: PASS.** `ls tmp:` on a fresh
  tmpfs printed the listing header and `[SHELL] ls ns=tmpfs entries=0`
  with **zero** `  +? more` lines. Before the fix that same empty listing
  printed the marker (a boundary `D3_OP_DONE` with `got=0`).
* **F-L1-LSMORE-1, non-empty case: NOT VERIFIED.** The image on the tip
  spawns bootcheck's AI daemon, which loops forever and floods COM1; the
  session could not get a non-empty listing or a `write` through. See
  `AI-DAEMON-STARVATION.md` for the measurements and the exact commands
  needed to finish the check on an image where that loop is bounded.

run19 was the retry for exactly that non-empty check (`ls blk:` typed 2 s
after the prompt): the command dispatched at 11:06:44 and had still not
returned at 11:18:24, by which time the daemon had emitted 1,585 lines and
the log had grown 150 KB -> 260 KB. Same conclusion, independent boot.

Both runs were closed with `Ctrl-] -- detaching` and `WSL_DRIVER_EXIT=0`.

### Operational note: one orphaned QEMU lock

The harness restarted twice during this work; the killed run left
`.lck-qemu` behind (empty directory, mtime 09:22:24) with **no** QEMU
process on Windows or in WSL and no WSL holder process. It was removed
after that check so the shared pool was not blocked for the rest of the
day. Recorded here because clearing a lock is normally not mine to do.
