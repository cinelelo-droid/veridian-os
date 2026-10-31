# LANE-09 r4 — `mem` verb + user-#PF reason decode — live QEMU evidence

Driver: `python tools/lane09-pf-evidence.py`
(QEMU `-m 256M -cpu qemu64,+nx -smp 4`, OVMF, serial over socket
chardev with `logfile=`; the script types the shell session and greps
the `[FAULT] ... reason=` lines out of the COM1 stream).
Result: **PASS** — 16/16 scripted steps, 5/5 decoded `[FAULT]` lines.
Serial excerpt: `kernel/logs/lane09/pf-decode-mem.serial.txt`
(full capture `target/ci/lane09-pf.serial.log`).

## What is under test

1. **`mem` shell verb** — three data planes, no new syscall needed:
   * PMM buddy counters ride the shared telemetry page
     (`TelemetryData::pmm_*`, append-only tail in
     `shared/src/syscall_abi.rs`), republished under the PMM lock at the
     end of every allocate/free (`BuddyAllocator::publish_telemetry` →
     `syscall::record_pmm_snapshot`), so a ring-3 reader always sees a
     whole post-op snapshot.
   * Untyped watermarks are init-shadowed by `frameut` (every RAM
     `SYS_RETYPE` feeds the same align+bump math the kernel runs — a
     strict equality between resets, not an estimate).
   * Per-row residency comes back over the spawn-srv wire
     (`SPAWN_OP_MEM` = 16): each LIVE row's `mapped_pages` recorded at
     spawn commit.
2. **#PF diagnostics** — `park_unhandled_user_thread` runs
   `decode_user_pf_cause`: the error-code bits (P/W/U/RSVD/I-D/PK/SGX)
   plus a folded leaf-permission walk of the *faulting* CR3
   (`PageTableManager::effective_perms`, read-only through the direct
   map) and the page-above probe feed the pure classifier in
   `kernel/src/mm/pf_decode.rs`. The park line prints
   `reason=<cause>` plus the parked thread's name/tid. No auto-restart
   — the thread parks `ThreadState::Faulted` and `tasks` renders
   `faulted vec=14 rip=...` (observational only).
3. **`fault_probe` initramfs payload** — `run fault_probe <mode>`
   drives a real ring-3 fault with no fault handler configured; modes:
   `unmapped` (default), `ro`, `nx`, `fetch`, `guard`.

## Observed decode table (verbatim)

```
[FAULT] unhandled ring-3 #PF rip=0x400137 fault_addr=0x400000000000 rsp=0x7ffffffefff8 err=0x6  reason=write to unmapped VA — thread "tcb-child" tid=28 (idx=13) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x400069 fault_addr=0x400000 rsp=0x7ffffffefff8 err=0x7  reason=write to read-only page — thread "tcb-child" tid=30 (idx=14) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x7ffffffeffff fault_addr=0x7ffffffeffff rsp=0x7ffffffefff0 err=0x15 reason=exec-NX violation (fetch from non-exec page) — thread "tcb-child" tid=32 (idx=15) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x400137 fault_addr=0x7ffffffebfff rsp=0x7ffffffefff8 err=0x6  reason=guard-page hit (unmapped access directly below a live mapping) — thread "tcb-child" tid=34 (idx=16) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x400000000000 fault_addr=0x400000000000 rsp=0x7ffffffefff0 err=0x14 reason=instruction fetch from unmapped VA — thread "tcb-child" tid=36 (idx=13) parked (Faulted)
```

Each row is a distinct hardware signature the classifier separates:

| mode | err | P W U I/D | cause |
|---|---|---|---|
| `unmapped` | 0x6 | 0 1 1 0 | write to unmapped VA |
| `ro` | 0x7 | 1 1 1 0 | write to read-only page (leaf fold: user+!W) |
| `nx` | 0x15 | 1 0 1 1 | exec-NX violation (P=1 fetch on user NX stack) |
| `guard` | 0x6 | 0 1 1 0 | guard-page hit — unmapped page directly below the live stack floor (0x7FFF_FFFE_BFFF under [0x7FFF_FFFE_C000, …F000)) |
| `fetch` | 0x14 | 0 0 1 1 | instruction fetch from unmapped VA (CR2 == RIP) |

Note the `nx` line's `rip=fault_addr=0x7ffffffeffff`: the faulting
instruction IS the wild fetch target, and the `guard` row's `rsp` sits
inside the live stack while `fault_addr` is one page below the floor —
exactly the `BelowMappingGuard` signature (page above the fault is a
live user mapping).

## `mem` before vs after (4 rows of fault_probe parked)

```
# before
  Page Faults:      0
  frames: free=12678 total=24409  (49 MiB free of 95 MiB)
  spawn pool  (slot-19, resettable): free=4194304 of 4194304 (watermark=0)
  rows (mapped pages at spawn):
  (none live - 'run <name>' spawns one)

# after 4 spawns
  Page Faults:      4
  frames: free=12631 total=24409
  spawn pool  (slot-19, resettable): free=2985984 of 4194304 (watermark=1208320)
  rows (mapped pages at spawn):
  [0] fault_probe  mapped=70 pages (286720 B)
  [1] fault_probe  mapped=71 pages (290816 B)
  [2] fault_probe  mapped=71 pages (290816 B)
  [3] fault_probe  mapped=71 pages (290816 B)
```

The parked rows stay LIVE (a `Faulted` thread is not dead), the kill
sweep reaps all four, and the spawn-pool `SYS_UNTYPED_RESET` fires at
the reap edge — `[MM] pool reset free=4MiB bytes=4194304` — after
which row 0 reuses idx=13 and the pool reports `free=3891200` (one
fresh generation's carve).

## Host-test coverage

* `kernel/tests/r01a-host/src/lane09_pf_decode.rs` — 13 tests driving
  the production classifier across the full error-bits × leaf-perms ×
  stack-geometry truth table, including the honest residue classes
  (`PresentProtection`, `ProtectionUnwalked`).
* `kernel/tests/r01a-host/src/lane09_mem_telemetry.rs` — 8 tests: the
  append-only telemetry ABI pin, the publish path driven through a
  thread-local capture of `record_pmm_snapshot`, per-order counter
  coverage at every list-mutation site, and source pins for the park
  call site / `SPAWN_OP_MEM` / fault_probe staging.
* `init/tests/exec-loader-host` — `frameut` multi-pool watermark model
  + per-row `mapped_pages` accounting (72 tests total in that crate).
