# CORR-W3-LINUX-GUEST-R2 — close rev/w3-linux-guest-r2's REVISE findings (Track U, corr/w3-linux-guest-r2)

Closes the REVISE verdict of `docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md`
(0c/0M/2m/3n) on lane `w3-linux-guest-r2` @`c36cde67`. Scope: evidence
and doc files only — `kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt`
(new committed gdb transcript), `docs/tracku/W3_LINUX_GUEST_R2.md`,
`kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt`. Zero
production bytes; the KV-U-1 defect itself lives in
`kernel/src/sched/` — outside this lane's allowed range (named, not
fixed).

## F-W3-LINUX-GUEST-R2-1 (m) — uncommitted gdb attach trail

### Finding (verbatim)

> the KV-U-1 gdb attach trail (queue state `ready_count=3`/
> `local_ticks=0`/`last_programmed_delay=1`, ~100%-in-timer_tick
> residency, hlt-loop breakpoint negative) is asserted with no
> committed transcript — the same class as F-W1-LGK-1 the lane itself
> cites.

### Fix

Reproduced the attach trail on this lane's kernel image
(`target/x86_64-unknown-none/debug/veridian-kernel`, QEMU 6.2.0 `-s`
stub, `-accel kvm -cpu Icelake-Server-v5,+invtsc,+vmx -m 512 -smp 1`)
and committed it verbatim at
`kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt`: 11 residency samples
(every attach inside the timer IRQ — the `try_lock` else-branch
re-arm path or the unconditional 256-slot `rollback_expired_migrations`
`THREADS[i].lock()` scan), the full `CORE_QUEUES[0]` field dump read
off raw memory (spin-0.9 Mutex layout: lock byte @ +0, data @ +8),
the in-flight `InterruptFrame` decode, the base-context stack chain,
and the hlt-loop breakpoint negative (10 s `continue`, never hit).
TICKS climbed 141 k → ~9.6 M across the capture window.

## F-W3-LINUX-GUEST-R2-2 (m) — "leaked guard on a dead context" over-named

### Finding (verbatim)

> the observables establish a continuously-held `CORE_QUEUES[0]`, not
> which holder state; a live wedge on a documented nested blocking
> lock produces identical observables — bound the mechanism or commit
> the discriminator (holder backtrace / RIP at attach).

### Fix

The review offered "bound the claim or commit the discriminator" —
this lane committed the discriminator, and it names the leg.

The base of the IRQ stack (below the deepest InterruptFrame at
`0xffff80001cb73740`) decodes to:

```
_start + 17075  →  kernel_main
  → sched::scheduler::start + 595
  → MutexGuard<CoreQueue>::deref_mut + 10     (the live guard)
  → schedule_next_timer + 694
  → X86Timer::set_oneshot → lapic_set_oneshot → lapic_write
```

i.e. `kernel_main` itself is the holder: preempted mid-hold inside
`start()`'s queue-critical section (`try_lock` succeeded at
scheduler.rs:3091, `schedule_next_timer(&mut q)` at :3094 armed the
first `delay=1` tick — which then fired into the still-held queue).
The stack literally retains `&CORE_QUEUES[0]` (`0xffffffff80560030`)
and `&CORE_QUEUES[0].data` (`0xffffffff80560038`) pointer values.

Wedge sustain is also named: `timer_tick_inner` → `execute_switch`
(the only path that could reschedule the frozen frame) is gated by
the same `try_lock` — so the preempted holder never runs again and
`local_ticks` stays 0. Handlers run with IF=1 and the 256-slot
rollback scan outlasts the 10 µs re-arm window, so ticks preempt
ticks — the in-flight IRQ's saved frame reads `vector=0x20`,
`rip=lapic_write+195`, `rflags=0x296`: a previous IRQ interrupted
mid-re-arm.

The doc's KV-U-1 section is reworded accordingly: "a live, preempted
context — not a leaked guard on a dead context" with the stack
decode, the storm rate (~13–22 kHz), and the sustain argument.

## F-W3-LINUX-GUEST-R2-3 (n) — bzImage-consumer overclaim

### Fix

The honest-bounds clause now reads: "**No bzImage consumer is wired
on this carrier leg.**" — naming `vmm_smoke::boot` as the compiled-in,
exercised-by-host-pin-but-unwired parser (`mod boot;` at
`vmm_smoke/src/main.rs:40`, zero `boot::` call sites on this leg's
runtime flow). The over-absolute "no domain-side bzImage consumer
exists" phrasing is gone.

## F-W3-LINUX-GUEST-R2-4 (n) — sideband temporal bound over-asserted

### Fix

The capture bullet is bounded to file content: exact composition
(50,010 lines = 50,004 `Invalid read` + 2 `Invalid write` at the
TPM-TIS base `0xFED40000` + 4 `Invalid read` at `+0x14`/`+0x30`),
classed as an early-boot burst carrying no timestamps, zero `int`
records, and no phase markers — the stall window is explicitly not
locatable in-file.

## F-W3-LINUX-GUEST-R2-5 (n) — stale suite tail

### Fix

The sidecar's gate-1 verbatim tail now cites the identical-tip
reproduction recorded by the review lane at `c36cde67`
(**6999 passed; 38 failed; 19 ignored** — all 38 reds the batched
lane-head census-drift class) and annotates the earlier
`6998 passed; 39 failed` record as a stale mid-development paste.

## Gates

- Host r01a suite: green modulo the batched lane-head census-drift
  class — all five `defect_*_w3lgr2_*` pins now pass on this head;
  own pin `r_corr_w3_linux_guest_r2` 7/7 ok.
- `bash tools/check-abi-freeze.sh` → PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` →
  clean.

Sidecar: `kernel/logs/solo-integration/corr-w3-linux-guest-r2.cmd.txt`.
