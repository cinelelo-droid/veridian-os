# Lane-01 r4: kernel log ring + `dmesg` verb

Branch: `lane/01-shell-ux` (worktree `lane01`)
Gate: `tools/ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -LogDir kernel\logs\lane01\dmesg-gate -ExtraShellSteps 'dmesg=>dmesg: last','dmesg -c=>dmesg: cleared','dmesg=>cleared'`
Verdict: **PASS** — 13/13 ordered markers, **36/36** shell steps.

## What changed

### Kernel: 64 KiB COM1 mirror ring (`kernel/src/serial.rs`)

`KLOG: KlogRing` — static `[u8; 65536]` (power-of-two, mask indexing),
monotonic write/read cursors + `dropped` counter, no allocation.
`SerialPort::write_byte` pushes into the ring **before** the UART
busy-wait, so every byte that ever left COM1 — `serial_print!`,
`kprintln!`, `SYS_PRINT`, syscall diagnostics — is retained for ring-3
inspection (wedge investigations no longer blind). Overwrite-oldest:
when the writer laps the read cursor, `clamp_read` discards the unread
span and accumulates it in `dropped`. Writer is serialized by the
existing `SERIAL` mutex; readers serialize on `read_lock`.

### Syscall `SYS_KLOG_READ = 72` (ABI twins + dispatch + wrapper)

- `kernel/src/syscall/abi.rs` / `shared/src/syscall_abi.rs`: identical
  declarations — `SYS_VSPACE_DESTROY=70`, `SYS_TCB_STATE=71`
  (integration-owned placeholders keeping numbering dense), then
  `SYS_KLOG_READ=72`, `KLOG_READ_F_CLEAR=1`.
- `kernel/src/syscall/mod.rs`: RDI=user dst, RSI=len (clamped to
  KLOG_SIZE), RDX=flags. Read path bounces through a 512 B kernel
  buffer + `copy_to_user`; CLEAR advances the read cursor to the write
  head without copying. Returns `(dropped_total << 32) | bytes_moved`;
  `u64::MAX` on a bad user range.
- `libveridian::klog_read(buf, len, flags)` wrapper added.

### Shell `dmesg` / `dmesg -c` (`init/src/main.rs`, `.shell.text`)

`shell_dmesg` drains the ring in 512 B chunks through SYS_KLOG_READ,
keeps a rolling 768 B tail (`SHELL_DMESG_TAIL`), prints tail +
`dmesg: last N of M new bytes[, D lost to ring overrun]` trailer. The
kernel owns the read cursor: first call dumps everything retained,
later calls see only the delta. `dmesg -c` drains without rendering —
a bookmark. `help`/`help dmesg` updated; `dmesg <junk>` prints usage.

### Console COM1 mirror fix (real bug found this round)

`console_server_main`'s serial staging was 128 B **per drain pass**,
but one pass pops until the c2p queue is momentarily empty — while the
shell bursts, the producer refills as fast as the consumer pops, so a
pass can consume far more than 128 B. Every mirrored byte past the
first stage was silently dropped from COM1 (framebuffer still got it).
That is the mechanism behind the "c2p decimation" observed in r3 —
a 123-byte burst lost ~85% of bytes, and `dmesg`'s ~800 B tail
vanished entirely (gate run 1: zero output bytes on the wire, only the
prompt survived — the prompt rides a later pass). Fix: flush the stage
when it fills (`ser_len == 128` → SYS_PRINT + reset) — same
one-print-per-128 B batching, no byte lost.

## Scripted-gate steps (#34–36)

| sent | expected | proves |
|---|---|---|
| `dmesg` | `dmesg: last` + prompt | ring retained 44,968 B; 768 B tail + stats trailer rendered |
| `dmesg -c` | `dmesg: cleared` + prompt | CLEAR drains (`cleared 2621 bytes` of fresh delta) |
| `dmesg` | `cleared` + prompt | post-clear dump contains ONLY post-clear delta — incl. the `dmesg: cleared` line itself, proving byte-exact ring capture of SYS_PRINT console output |

## Wire evidence (serial log)

```
dmesg
<768B tail of the 44968-byte retained ring>
dmesg: la[registry] Received IPC! op=OP_LOOKUP
st 768 of 44968 new bytes            <- trailer split mid-token by live
                                        spam; gate's tag-strip heals it
dmesg -c
dmesg: cleared 2621 bytes
dmesg
KUP                                  <- post-clear delta only
dmesg -c
dmesg: cleared 2621 bytes            <- the -c line itself, echoed back
                                        through serial->ring->dmesg
veridian> [registry] Received IPC! op=O[registry] ...
```

(The second dump's own trailer + prompt were still draining through
console->SYS_PRINT when the gate matched `cleared` + prompt and stopped
QEMU — the delta tail is fully on the wire; nothing product-side was
lost, the match simply raced teardown.)

## Audits

`cargo check -p veridian-kernel` / `-p init --target x86_64-unknown-none`:
clean (pre-existing warnings only).

`llvm-objdump -h`: `.shell.text` = **31,446 B** (0x7ad6, ~7.68 pages;
cap 10). Was 28,838 B (7.04p) — `shell_dmesg` + dispatch + help cost
+2,608 B. `.console_srv.text` = 8,705 B (2.13p).

`llvm-objdump -d` call audit: `.shell.text` 520 call sites, 209
out-of-section, **0 non-panic** (all `panic_const_*`/bounds helpers).
`.console_srv.text` 84 calls, 62 out-of-section, **0 non-panic** — the
new mid-pass `console_srv_print` stayed in-section.

## Bugs found this round

1. Console COM1 mirror dropped every byte past 128 B per c2p drain pass
   (`ser_len < 128` cap while the loop kept popping) — root cause of the
   "console-drain wedge" noted in r3 gate notes. Fixed in-place; long
   shell bursts now reach COM1 byte-exact.
2. Gate scripting (not product): first run's third step expected
   `dmesg: cleared` from a plain `dmesg` — that string is only emitted
   by `-c`; corrected expectations to `dmesg: last` / `cleared`.

## Files

- `profile-default/` — full child-gate logs (serial, commands, stdout).

---

# Post-merge continuation (r5 → final): `dmesg <n>`, shell-stack fix

Merge `146a5d78` folded `fc3b4b3` (lane04 irqsave `IrqMutex`) into the
lane; resolution lifted the ring out of `serial.rs` into
`kernel/src/klog.rs` so `kernel/tests/r01a-host` mounts the production
type verbatim (`#[path]` in lib.rs — no copy, no port I/O). The
`read_lock` serializes readers on `IrqMutex` like every other kernel
global post-merge.

## Added this round

- `dmesg <n>` tail-N-lines: an all-digit argument renders the last n
  lines of the retained window; `-c` unchanged, anything else is the
  usage error `usage: dmesg [-c|n]`. Backward '\n' scan over the
  window's logical order; a window holding fewer than n lines renders
  whole. Wired into `help`/`help dmesg`.
- Gate step 4 of the lane block: `dmesg 2` expecting the same
  `dmesg: last` trailer anchor.

## Bugs found this round

1. **Shell stack overflow on `dmesg`** (gate `dmesg-gate-final`, step
   43/76): the shell runs on ONE auto-provisioned 4 KiB stack page +
   guard (SYS_TCB_CONFIGURE). `shell_dmesg`'s 512 B chunk + 768 B tail
   MaybeUninit pair plus the `execute_command` chain overflowed the
   page by 0x28 B — serial shows
   `addr=0x7ffefffd2fd8 RIP=0x50da74 err=0x6 RSP=0x7ffefffd2fd8`,
   `thread 14 parked (Faulted)` mid-step, gate then BOOT_TIMEOUTs.
   Fix: single-array cyclic window — reads land directly in `tail`
   (`want = TAIL - wpos`, overwrite-oldest via `start`); no chunk
   array. `shell_dmesg` frame `subq $0x528` (1,320 B, was ~1.9 KB).
2. **Out-of-section calls from `core::cmp::min`/`.min()`** (found in
   the post-fix disasm audit, before they could fault): the helpers
   lower to out-of-line calls into `.text`, unmapped in the shell
   VSpace. Replaced with manual min/clamp — audit back to 0 non-panic
   out-of-section calls.

## Gate evidence (post-merge tip + this round)

- `kernel/logs/lane01/dmesg-gate-final/` — FAIL step 43 'dmesg':
  the stack-overflow above (bug 1), evidence capture.
- `kernel/logs/lane01/dmesg-gate-final2/` — **4/4 dmesg steps PASS**
  on the wire, then BOOT_TIMEOUT at step 49 'echo settle-a': the
  lane04-documented ~117 s c2p-starvation residual (`fc3b4b3` —
  APs offline, llm_agent workers flood cpu0), pre-existing on the
  merge-in tip, not a lane regression.
- `kernel/logs/lane01/dmesg-gate-300s/` — `-QemuTimeoutSec 300`:
  rode out the starvation (step 49 recovered @230 s), then died to
  a **gate-matcher bug** at step 56 'run hello': the serial mux
  glued `[spawn-srv] spawned row 3` mid-line onto a `[hello]` tag
  (`tid=45[spawn-srv] spawned row 3`), and `ConvertTo-ShellReplyView`'s
  `[^\n]*\n` strip erased the whole line incl. the expected text —
  the response was fully on the wire (7 live prompts after). Same
  mechanism as r6's eaten `spawned row 0`.
- `kernel/logs/lane01/dmesg-gate-300s-b/` — matcher fix below applied;
  step 56's glued `spawned row 3` matched correctly, chain advanced
  to **75/76**, then the 300 s bound expired mid-spawn-srv-drain
  (expected `last: spawn_exit exited` needed the timed reaper).
  Product-side all responses were emitted; pure bound exhaustion.
- `kernel/logs/lane01/dmesg-gate-480s/` — **FULL PASS**:
  `RESULT: PASS — all 13 ordered markers observed; all 76 shell
  responses and fresh prompts observed` (13/13 markers, **76/76**
  shell steps, boot 375.5 s). The timed-reap drain at step 75
  took ~136 s inside the starvation window and still completed.
- `kernel/logs/lane01/gate-default-final/` — default gate
  (markers-only row): **PASS 11/11** (pre-`dmesg <n>` tree).
- `kernel/logs/lane01/gate-default-final2/` — default gate re-run
  on the final tree: **PASS 11/11 ordered markers**.

### Gate-matcher fix (this round, `ci-boot-smoke.ps1`)

`ConvertTo-ShellReplyView`'s tag-strip `[^\n]*\n` and
annotation-strip could erase a significant record glued onto the
tail of a strippable one (observed twice: r6 `spawned row 0`,
300s `spawned row 3`). Both runs now terminate at the next `[` —
a record not reaching `\n` is preserved, strictly fail-closed:
substring matching can never fabricate expected text from leftover
noise. Verified against the r6/300s log lines before the 480 s run.

Wire transcript (final2 serial, steps 43–46):

Wire transcript (final2 serial, steps 43–46):

```
veridian> dmesg
dmesg: last 768 of 20484 new bytes
veridian> dmesg -c
dmesg: cleared 823 bytes
veridian> dmesg
dmesg -c
dmesg: cleared 823 bytes
veridian> 
dmesg: last 46 of 46 new bytes
veridian> dmesg 2
dmesg: last 46 of 46 new bytes
veridian> 
dmesg: last 42 of 97 new bytes
```

`dmesg 2` rendered exactly the last 2 lines of the 97 B post-bookmark
delta (the `dmesg: last 46...` trailer line + the unterminated
`veridian> ` prompt line — 42 B), proving the tail-N-lines scan and
the byte-exact COM1 mirror in one shot.

## Audits (this round)

`cargo check -p init --target x86_64-unknown-none`: clean (pre-existing
warnings only).

`llvm-objdump -h`: `.shell.text` = **32,966 B** (0x80c6, ~8.05 pages;
cap 10). `llvm-objdump -d` call audit: **0 non-panic** out-of-section
calls (panic_const_*/panic_bounds_check only).

r01a-host (`RUST_MIN_STACK=16777216`, neutral cwd `_neutral`,
`--manifest-path`): klog module 15/15; full suite **1928 pass /
0 fail / 19 ignored** (+19 compile-fail doctests, 1 doc ignored).
