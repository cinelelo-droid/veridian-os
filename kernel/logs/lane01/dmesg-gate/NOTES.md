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
