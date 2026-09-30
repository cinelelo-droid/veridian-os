# REVIEW — w10-guest-tick (hostile, read-only)

Lane under review: `impl/w10-guest-tick` @ `fb9641045` (PR #143 →
`wave1/integration`; merge `a74a63a72` fused the wave1 tip
`a7ca99ea6` in — `merge-base --is-ancestor` re-derived). Reviewed
read-only at the impl head; no production file and none of the
lane's own files were modified by this review.

**Verdict: REVISE — 0c/0M/7m/4n.**

The verdict *kind* stands: the named bound is verifiably dead
(`Calibrating delay loop (skipped)` … `lpj=24000000` at guest line
66,477), the LAPIC device model and CPUID leaves exist as built, the
boot streams to `Freeing unused kernel image (initmem) memory:
2636K` (line 154,048) and parks IF=1 at `rip=0xffffffff819d2a1f`
(line 154,066), `w4 run done: exits=29764 guest_bytes=13885
unsupported_msrs=3` verbatim, TRACK-U row at END, abi-freeze PASS,
the kernel/src recount (248 files / 160,170 LoC / 638 unsafe /
141 asm) re-derives exactly, and all 8 lane pins are green at the
impl head (suite 7,587 passed / 370 failed — the pre-existing
integrator-owned class — / 19 ignored). What does not stand is the
delivery narrative the lane doc prints on top of it, plus seven
concrete model/leg defects found on re-read.

## Re-derived evidence

Canonical log
`kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log`
(154,562 lines — the sidecar's "(154,562 lines)" is verbatim-true).
Ordered chain re-walked byte-for-byte: `[HYP] VMXON ok` →
`VM-entry vmlaunch` → `Linux version 6.6.14-0-virt` →
`console [ttyS0] enabled` → `x2apic: IRQ remapping doesn't support
X2APIC mode` → `Calibrating delay loop (skipped)` (161.39 s) →
`remote IPI:  ok` / `local IPI:TIMEOUT` (both at 161.41 s, lines
86,991/87,430) → `Freeing unused kernel image (initmem) memory:
2636K` (266.10 s) → `w4 guest halt after exits=29717` → `w9 halt:
rip=0xffffffff819d2a1f … if=1` → `w9 halt loop bound: 48` → `w4 run
done: exits=29764`. Zero `[FAIL]`/panic/`Attempted to kill init`
lines.

**Every `w10 inject` line in the canonical log, enumerated:**

```
81573:  w10 inject vec=0xec exits=15248 ok=1
87007:  w10 inject vec=0xec exits=16332 ok=1
87026:  w10 inject vec=0xec exits=16334 ok=1
136572: w10 inject vec=0xec exits=26225 ok=1
143015: w10 inject vec=0xec exits=27511 ok=1
148453: w10 inject vec=0xec exits=28597 ok=1
154064: w10 inject vec=0xec exits=29717 ok=1
```

Seven LAPIC-timer injects total, all `vec=0xec`, all `ok=1`. No
other `w10 inject` vector exists. Zero `w10 icr` lines, zero `w10
lapic`/`w10 pit`/`w10 pic` census lines — i.e. the v18 build ran a
*pre-commit* code state (single code commit `3ed3e3f1d` lands ~3 min
after the sidecar's recorded v18 timestamp; the ADR itself calls the
targeted-ICR decode "the v19+ fix (v18 predates it)"). Runs v19–v22
all wedged at the L1 driver-domain spawn (recorded honestly by the
lane), so **the committed tree was never run end-to-end**.

## Findings

- **F-W10GT-REV-1 (m)** — fabricated delivery census in the lane
  doc. `docs/tracku/W10_GUEST_TICK.md` §Evidence claims "**136k+
  lines** of `w10 inject vec=0xec` timer delivery". The log contains
  exactly **7** such lines (enumerated above — all ok=1, exits
  15,248–29,717, ≈22,000x fewer than claimed). "jiffies advance" is
  vacuously true (~7 jiffies over ~105 guest-seconds); the implied
  clock-source coverage the word "streams" sells is false. The
  sidecar's softer "entries stream into the guest's LAPIC-timer
  vector" carries the same misstatement. This is the class the lane
  pins exist to catch — a verbatim number nobody re-derived.
- **F-W10GT-REV-2 (m)** — "the send is recorded" is contradicted by
  the canonical log. Lane doc §6: "`local IPI` still TIMEOUTs — the
  send is recorded". Zero `w10 icr` census lines exist in v18; on
  the canonical run no ICR send is recorded anywhere (v18's build
  predates the print). Related self-contradiction: the sidecar
  claims "Byte-identical lane code to v18 (only the vmm_smoke ELF +
  initramfs bytes differ)" — byte-identical code cannot produce a
  different ELF, and the ADR's own "v18 predates the v19+ fix"
  proves the code moved. The ICR arm (incl. the targeted-send decode
  the ADR calls the v19+ fix) has **zero** run evidence at the
  committed tree; `local IPI:TIMEOUT` is the honest datum and it is
  correctly quoted — the "recorded" sentence is not.
- **F-W10GT-REV-3 (m)** — reflected exceptions drop the error code.
  `vmxrun.rs` builds `intr_info = vector | (ty << 8) | (1 << 31)` —
  bit 11 (deliver-error-code) is never set and
  `VM_ENTRY_EXCEPTION_ERROR_CODE` (0x4018) is never written;
  `staged_inject`/`pending_vector` are `Option<u8>` — the error code
  is not even carried to the inject path. A trapped #GP/#PF/#SS/#DF
  reflected by the EXCEPTION arm lands on the guest with a malformed
  frame (the CPU pushes no error code; the guest's handler reads
  stack garbage as one). The lane's own type map (vectors <32 →
  hardware-exception) is exactly where this bites.
- **F-W10GT-REV-4 (m)** — consume-before-inject edge loss in
  `linux_leg.rs`. `pit2.irq0_due()` is consulted and `take_irq0()`
  consumed *before* the `rf & 0x200` gate (~2177): a ch0 edge
  latched during an IF=0 exit is dropped permanently. Same shape one
  block up: `take_nmi()`/`take_due()`/`take_ipi()` are consumed into
  `want_vector`, then `vm_inject_interrupt` may fail — the leg
  prints `ok=` but the latched edge is already gone. The correct
  shape is peek-under-gate or re-latch-on-failure.
- **F-W10GT-REV-5 (m)** — `PIT2_TICKS_PER_EXIT = 11` starves the
  guest-armed channel 0 ~1,000x. The model's own convention (w9:
  ~10 ms per serviced exit; the comment at consumer.rs:719 says so)
  needs ~11,932 PIT ticks/exit for real-time cadence; 11 debits
  ~9 µs/exit. `pit2.irq0_due()` can essentially never fire, so the
  "guest-armed PIT ch0 is the real source" leg is dead code in
  practice — and because `pit2.state().0` stays 0, the w9 synthetic
  cadence remains the de-facto IRQ0 driver forever, contradicting
  the ADR §3 claim that the cadence "retires"/is "removed" once the
  guest arms ch0.
- **F-W10GT-REV-6 (m)** — TMCCT periodic-wrap underflow. The
  periodic arm reloads `tmcct = tmict - (elapse - tmcct)`; whenever
  `elapse > tmict` (LAPIC_TICKS_PER_EXIT = 2,500,000/divisor against
  a small TMICT — divisor 1 or a sub-2.5M program) the subtraction
  underflows u32, TMCCT reads back ~4e9, and the periodic timer
  never goes due. Real LAPIC semantics wrap the count, not the
  timestamp math.
- **F-W10GT-REV-7 (m)** — sorted-admits convention violated.
  `"r_w10_guest_tick"` is appended after `"r_w9_native_halt_console"`
  in MODS (its sorted slot is between `"r_w10_ddenv_effective_scope"`
  and `"r_w11_hpet_ioapic"`); `"| w10-guest-tick |"` is likewise
  appended at the end of the w-block in ROWS (sorted slot: between
  `"| w10-ddenv-effective-scope |"` and `"| w11-hpet-ioapic |"`).
  Same class as F-W11VB-REV-4 — the lookup still resolves, but the
  "admitted sorted" claim the lane/sidecar prints is false.

### Nits (n) — pinned

- **F-W10GT-REV-8 (n)**: `write_mode` misroutes `sel == 1` onto the
  channel-2 slot (`idx = if sel == 0 { 0 } else { 1 }`) — a guest
  channel-1 program clobbers channel 2's counter.
- **F-W10GT-REV-9 (n)**: `Pit2::count_down` treats armed-empty
  `count == 0` as an immediate hit every exit; silicon wraps 0 →
  65,536 (a one-shot at count 0 is the *maximum* period, not zero).
- **F-W10GT-REV-10 (n)**: modes 6/7 are not aliased to 2/3 per the
  8254 spec, and the read-back/count-latch command (access == 0) is
  a bare `return` — the latch is never modeled.
- **F-W10GT-REV-11 (n)**: `Lapic::due()` gates on SVR bit 8 only and
  ignores APIC_BASE bit 11 (global enable) — a guest that disables
  the APIC via IA32_APIC_BASE keeps getting interrupts.

### Nits (n) — unpinned observations

- `note_icr`'s `icrh == 0` shortcut conflates flat-0-dest sends
  with the logical-mode self case (acceptable on UP, unnamed in
  the ADR).
- Sidecar census text is stale relative to the committed tree
  ("536→537" rows vs 554 pinned-and-actual; "recount arm
  158_728→159_638" vs the committed `160_170` arm; "stage_span
  3954→3956" is the lane-delta — the fused file carries `limit:
  3960` from the merged w11 legs). Doc drift only; the pins assert
  the right cells.
- TSCD write anchor `tsc_accum = max(accum, deadline)` collapses
  every guest-programmed delay to next-exit — documented as the
  model mechanism, but it belongs in the ADR's bounds list next to
  the others (TPR unarbitrated, EOI swallowed, IRR/TMR/ISR = 0,
  SELF_IPI swallowed).
- i8259 PIC is log-only (ports 0x20/0x21/0xa0/0xa1) while ACPI
  `PCAT_COMPAT = 1` advertises it — the guest reads garbage on the
  poll path; named bound, acceptable but worth one ADR line.

## Verified non-findings (checked, stand)

- Ordered serial chain, park shape, and run totals — verbatim-true
  (re-walked; line numbers above).
- kernel/src census at impl head: 248 files / 160,170 LoC /
  638 unsafe / 141 asm — the lane's `recount:kernel_loc => 160_170`
  arm re-derives exactly (+17 = vmxrun net).
- CPUID work: leaves 0x15 = (1, 96, 25_000_000, 0) and 0x16 =
  (2400, 2400, 0, 0) present; leaf 0x8000_0001 drops EDX bit27
  (RDTSCP) — matches the #UD-in-L2 story the ADR records.
- xAPIC MMIO fold `off/0x10 + 0x800`, SVR/LVTT/DCR/ICRL/ICRH/
  TMICT/TMCCT shadow, TMCCT writeback to `+0x390` — present as
  described; `note_icr` shorthand/targeted decode is real code
  (unverifiable at run — F-2).
- EXCEPTION arm reflects via `vm_inject_interrupt(vm_cptr, vector)`
  — present; the defect is in what vmxrun encodes, not the arm.
- TRACK-U: 554 `| `-rows, last row `| w10-guest-tick |` at END;
  manifest §12 sha + §13 row only (zero wire drift); abi-freeze
  PASS (58 amendment-covered transitions); suite 7,587/370/19 and
  the lane's 8 pins green; `.gitignore` lane-block carve-out for
  `kernel/logs/w10-guest-tick/` present.
- "remote IPI: ok" is honestly footnoted (empty mask on UP);
  "local IPI:TIMEOUT" is honestly quoted — the overclaim is only
  the "recorded" sentence (F-2).
- Park attribution (`kernel_init_freeable`, rip 0x…819d2a1f IF=1)
  is presented as inference and the supporting halt dump is in the
  log — accepted as labeled inference, not evidence.

## Parked legs

Legitimate. The v19–v22 spawn-wedge cluster is named verbatim with
counters (`KVM_RUN` at 100%, ~90k exits/s, flat io/mmio/pf,
`nested_run=0`, guest-line 222) and classified as flake, not
chased — the correct call. The gitignored trail `kernel/logs/
w10-guest-tick/` v1..v21 exists and is consistent with the claim.
The self-IPI park is named as the open bound, not silently claimed.

## Host pins

`kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs` — re-derived
census/log-verbatim pins (green) plus expected-red `defect_*_w10gt_rev*`
pins asserting the *correct* state for each finding; they flip
green on the corr leg with zero pin edits. lib.rs carries the
sorted MODS/ROWS admits and the `pub mod` at END.

## CORRECTIVE ADDENDUM -- corr-w10-guest-tick (append-only)

Every finding below is CLOSED by the corrective lane at
`corr/w10-guest-tick` (fused with wave1/integration). The defect
pins flip green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs`; closure pins
live in `kernel/tests/r01a-host/src/r_corr_w10_guest_tick.rs` and
the per-finding evidence table is `docs/tracku/W10_GUEST_TICK_CORR.md`.

- F-W10GT-REV-1 (m) -- CLOSED. `docs/tracku/W10_GUEST_TICK.md`
  sec Evidence now quotes the real census verbatim: exactly 7
  `w10 inject vec=0xec` lines (all `ok=1`, exits 15,248..29,717).
  The v18 log was already committed by the impl lane (19938bd54) --
  no re-run needed; the fabricate-then-claim is gone.
- F-W10GT-REV-2 (m) -- CLOSED. "the send is recorded" and the
  sidecar's "Byte-identical lane code" are re-aimed: v18 predates
  the committed tree, the `w10 icr` census arm holds zero run
  evidence, and the arm is parked verbatim as run-unproven (named,
  not re-claimed).
- F-W10GT-REV-3 (m) -- CLOSED. The error code rides end-to-end:
  `VcpuObject::reported_exception: Option<(u8, Option<u32>)>` stashes
  the exit's `(vector, error_code)` when run() returns
  `VmExit::Exception`; vmxrun pairs the code when the staged vector
  matches the reported exception's, sets intr-info bit 11
  (error-code delivery) for hardware-exception delivery, and writes
  VMCS 0x4016 + 0x4018 on every entry. The leg's
  `vm_inject_interrupt(vm_cptr, (p0 & 0xFF) as u8)` inline truncation
  is gone (the vector is a named local; the kernel-side p0 packing
  stays authoritative for the code). Zero ABI change -- the 0x4018
  write is internal to the VMX entry path.
- F-W10GT-REV-4 (m) -- CLOSED. Consume-on-commit: the leg peeks
  (`peek_nmi`/`peek_due`/`peek_ipi`) to select the vector behind
  `rf & 0x200`, then `take_*`s only after `vm_inject_interrupt`
  returns ok; `pit2.take_irq0()` now runs inside the committed-inject
  arms (ioapic Inject/DeliverNow or direct-inject-ok) past the IF
  gate -- an IF=0 or refused inject leaves every latch armed.
- F-W10GT-REV-5 (m) -- CLOSED. `PIT2_TICKS_PER_EXIT = 11_932` (the
  raw 8254 input quantum at 1.19318 MHz x ~10 ms/exit, matching
  `pit::PIT_TICKS_PER_EXIT`); Pit2 count registers debit ~11 service
  grains/exit via `PIT2_TICKS_PER_GRAIN = 1_084` /
  `PIT2_GRAINS_PER_EXIT = 11`, so a guest-armed ch0 fires on a real
  cadence (verified-leg tick-3 shape preserved) and the ADR's false
  "cadence retired/removed" claim is re-aimed to the pre-arm
  fallback the leg actually runs.
- F-W10GT-REV-6 (m) -- CLOSED. Periodic wrap is modular:
  `rem = (elapse - tmcct) % tmict; tmcct = tmict - rem` -- a debit
  spanning several periods keeps the residue; no u64 underflow.
  Pinned behaviorally (`corr_rev6_tmcct_wrap_is_modular`).
- F-W10GT-REV-7 (m) -- CLOSED. `"r_w10_guest_tick"` and
  `"| w10-guest-tick |"` resorted between the w10-ddenv and
  w11-hpet entries; this lane's admits follow the same rule.
- F-W10GT-REV-8 (n) -- CLOSED. `Pit2::data_sel` routes `0x40`/`0x42`
  data bytes to the channel the last control word selected; sel==1
  drops instead of clobbering ch2.
- F-W10GT-REV-9 (n) -- CLOSED. Armed-before-count runs the silicon's
  0 -> 65,536 epoch (count==0 treated as 0x10000 in `count_down`) --
  no phantom terminal on tick 1; the epoch still reaches terminal
  (~5,958 ticks at 11 grains/exit).
- F-W10GT-REV-10 (n) -- CLOSED. Modes 6/7 alias 2/3 via
  `(mode >> 1) & 1 == 1`; access==0 is a real count-latch -- two
  `in` bytes serve the frozen image, then live counting resumes.
- F-W10GT-REV-11 (n) -- CLOSED. `due()` gates on `apic_base` bit 11
  (APIC global enable) ahead of the SVR bit-8 check; clearing bit 11
  holds delivery without losing the latch.

Drift this lane classifies rather than chases (expected-red
sibling pins at the fused tip -- pre-existing at the rev head or
caused by honest signature/const changes): r_w8_sparse_init_null
`leg_pit2_wiring_present` (no-arg `write_mode()` literals),
r_corr_w8_sparse_init_null `pit_debits_full_ticks_per_exit`
(`PIT2_TICKS_PER_EXIT` literal forms), sibling census literals
(pin-file counts), and the standard integrator-owned classes.
