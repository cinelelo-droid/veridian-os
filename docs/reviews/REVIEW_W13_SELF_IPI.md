# REVIEW - `w13-self-ipi` (PR #152 -> `wave1/integration`)

**Verdict: REVISE** - 0 critical / 0 major / 1 minor / 7 notes.

Reviewed at the fused head: lane `feat/w13-self-ipi` @ `06e1b4f11`
merged with `origin/wave1/integration` @ `e45c0ca15` (review merge
`623833c1e`; thirteen conflict files - linux_leg.rs carried both
latch APIs, resolved to a fused peek->inject->consume-on-ok block
keeping the impl's `pending_*`/`take_*` spellings live beside the
wave's `peek_*` ones - `pending_ipi == peek_ipi` proven by a
`debug_assert_eq!` at the site). Every claim below was re-derived
from the merged source; every behavioral defect and every green
re-derivation runs against the real `vmm_smoke::boot::consumer::Lapic`
mounted host-side (`crate::vmm_boot`). Nothing in the PR text, ADR,
lane doc, or sidecar was trusted - the w10 review lane fabricated
log lines, so every verbatim claim was checked against the committed
210,921-line carrier log.

## Scope of the claim

The lane rewrites `note_icr` in `vmm_smoke/src/boot/consumer.rs`
from the w10 census/two-mode latch to a full ICR write decode:
destination shorthands (Self/AllInc/AllExc) + targeted
physical/logical forms (APIC-id compare; LDR/DFR flat-mask decode,
cluster a named park, x2APIC cluster|mask form), the seven
delivery modes (Fixed/LowestPriority latch `ipi`, NMI latches
`nmi_pending`, SMI/INIT/SIPI/ExtINT counted parks, reserved +
vector<16 + trigger-level-non-INIT counted `illegal`), and a
per-disposition census `w13 icr fx= lo= nmi= smi= init= sipi= ext=
rem= ill=` riding the same print budget as `w10 icr v=`.
`mmio_sync` gains ID/LDR/DFR/LINT0/LINT1 folds. The leg moves to
F-4 peek -> `vm_inject_interrupt` -> consume-on-ok (the same door
the w10 tick rides - no second inject path). Two pre-existing
fused-tip drifts fixed in-lane and named: the W11 flat-window
`win_len` fenced `LAPIC_STUB_GPA` out (dead `mmio_sync` -> bound
max-extends over the stub), and `w9_scan_logbuf`'s ~7 KiB locals
overflowed the 16 KiB domain stack -> `.bss` statics. Evidence
claim: `local IPI:  ok`, guest streams past `kernel_init_freeable`,
new park `Kernel panic - not syncing: System is deadlocked on
memory` at ~248s guest-time. ADR `docs/adr/W13_SELF_IPI.md`, lane
doc `docs/tracku/W13_SELF_IPI.md`, pins
`kernel/tests/r01a-host/src/r_w13_self_ipi.rs` (12 `#[test]`).

## Re-derivation per axis

### 1. Merge + surface - clean

- Fused head carries lane head `06e1b4f11` + wave tip `e45c0ca15`
  (merge `623833c1e`); zero committed conflict markers in lane
  files (pinned).
- The lane's own commit touches only `vmm_smoke/`, `init/`,
  `docs/`, `kernel/logs/`, `kernel/tests/r01a-host/`, `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md` - **zero `kernel/src` + `shared/`
  bytes** (verified: `git diff dd9c21683..06e1b4f11 --stat`); the
  `vmxrun.rs` change visible against the wave tip is the merged
  w10-guest-tick base, not this lane. Lane doc's "kernel churn is
  zero" holds.
- `stage_span` honestly re-aimed: `init/src/loader.rs` holds
  `base: 3888, limit: 3969` (wave tip carried 3964) with the
  comment chain documenting "demand 81 (ICR decode legs + census
  `.bss` residency)" and Re-aim tags applied to the six sibling
  pin literals (r26_2/r26_8/r29_5/r36_2/r41_ev/r_w12_pit_rtc_rev1
  - all six verified carrying the 3969 literal + tag).
- Consequence, not a lane defect: `r_rev_w13_pic_8259`'s green
  `stage_span 3888..3964` pin postdates the impl lane and is now
  stale on the fused head (integrator-owned re-aim; classified in
  the sidecar, not chased - same convention as prior waves).

### 2. Carrier log - every verbatim claim re-derived true

Against `kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`
(210,921 lines - the claimed count is exact):

- `local IPI:  ok` verbatim at L95026 (`|    local IPI:  ok  |`,
  t=164.857 guest), inside `| NMI testsuite:` with `remote IPI:
  ok` beside it - both selftest rows pass.
- `w10 icr v=0x100000000000c00 n=2` at L94636 -> `w13 icr ... nmi=1`
  at L94637 -> `w10 inject vec=0x2 exits=17846 ok=1` at L94638 ->
  `local IPI:  ok` at L95026. The send->latch->inject->verdict
  causal chain is literally contiguous in the log. The decoded
  value is a targeted logical NMI (dest8=0x01 = the BSP flat bit,
  DM=4, shorthand 0) - matching the doc's `__apic_send_IPI_mask`
  account exactly.
- `w10 icr v=0x88500 n=1` at L65419 -> `w13 icr ... init=1` -
  INIT parked-counted exactly as claimed (but see F-5: the doc's
  field description of that send is wrong on two counts).
- `w10 inject vec=0xec` timer stream present (L89202, L142098,
  L148541, L152139) under the w10 16-print budget.
- Post-`kernel_init_freeable` stream is real: `Unpacking
  initramfs`, `Freeing initrd memory: 800K`, driver initcalls
  through t=236, `IPI shorthand broadcast: enabled` and
  `sched_clock: Marking stable` at 248.121, then the OOM trace -
  `kworker/u2:1 invoked oom-killer` -> `call_usermodehelper_
  exec_async` -> `kernel_execve` -> `get_arg_page` -> `__alloc_
  pages_slowpath` -> `out_of_memory` - i.e. the guest is inside
  `Run /init`-territory usermode-helper work, well past the old
  park.
- `Kernel panic - not syncing: System is deadlocked on memory`
  verbatim at L191220 (t=248.121705) + `---[ end ... ]---` at
  L203294. The lane doc's "~245 s / ~578 s" spread vs the
  committed 248.1 s is inside the tolerance it claims ("~",
  nondeterministic).
- Panic-idle two-rip alternation verified: post-panic exits
  alternate `rip=0xffffffff819ca1c2` / `0xffffffff819ca1dd` (with
  occasional `0x819ca1c9`/`0x819ca1db` inside the same loop), and
  `w4 run done` appears **zero** times - the lane's "the streak
  bound is defeated; `w4 run done` is not the honest tail" claim
  is verified by absence, not just asserted.
- `w9 timer park census`, `w9 halt:`, `w9 stack:`, `w9 idt[]`,
  `w9 g[]`, `w9 logbuf` dumps all print (L203850 onward) - the
  census no longer #PFs; the run ends mid timer-exit stream
  (externally bounded), consistent with the doc's account.
- The "two probe runs stalled at `[loader] staging demand 81
  exceeds declared span 3888..3967; denied`" claim is a narrative
  about uncommitted probe logs - unverifiable, but internally
  consistent with the demand-81 re-aim and plausible. No
  fabrication signature.

### 3. ICR decode vs SDM - the field decode is correct

- Field map verified: vector 7:0, DM 10:8, dest-mode 11,
  trigger 15, shorthand 19:18, ICRH dest field 31:24 (xAPIC) /
  full 32 (x2APIC). Shorthand table: 1|2 self, 3 all-exc, 0
  targeted - correct.
- Half-write / send-commit pairing: the MMIO path pairs the
  poll-time page `ICRH` with a changed-nonzero `ICRL` - under the
  conformant hi->lo write order the pair equals the send-commit
  pair, and the ADR names the detection predicate verbatim
  (`icrl != 0 && icrl != mmio_icrl_last`, same-value dedup). The
  lo-then-hi ordering sub-case rides the same named poll bound.
  Green.
- Targeted decode verified by driving the model: physical dest8 ==
  `local_apic_id()` (APIC0 = real target; the w10 `dest8 & 1 ||
  icrh == 0` over-acceptance is verifiably corrected - a physical
  dest of 1 now counts `remote`); logical flat `dest8 & ldr8`
  with the LDR=0 fallback to the bit-0 convention named; DFR
  cluster = park (see F-3 for the census label); x2APIC physical
  `icrh == id` and logical `cluster16|mask16` both correct.
- DM table: 0/1 latch `ipi` (vector<16 -> `illegal`, not
  latched), 2 SMI park, 3 reserved illegal, 4 NMI latch, 5 INIT
  park, 6 SIPI park, 7 ExtINT park - verified against the SDM
  table by driving each arm.
- Level/trigger: trigger=1 on non-INIT counted `illegal` and
  delivered as spec-edge; INIT-assert (level+trigger) is the only
  legal level send and parks unpenalized. Correct.
- ICR.12 (delivery status) is stored verbatim, not RO-idle - see
  F-4.

### 4. Delivery path - same door, F-4 ordering holds

- One `vm_inject_interrupt` call site carries the LAPIC chain
  (linux_leg.rs:2565); ioapic/pic drains at :2603/:2619 ride the
  same door. No second inject path exists (verified by grep).
- F-4 ordering verified on both the impl commit and the fused
  head: `pending_nmi`/`peek_due`/`pending_ipi` pick the vector,
  `vm_inject_interrupt(vm_cptr, vector).is_ok()` commits, and
  `take_nmi`/`take_due`/`take_ipi` run only inside the `ok` leg.
  A refused inject leaves every latch set.
- NMI self-delivery: `pending_nmi()` is checked BEFORE the
  `rf & 0x200` IF gate - unmaskable per SDM. The door's ty map
  (`vmxrun.rs:272`: 2 -> NMI, <32 -> HW-exception, >=32 ->
  external) injects vec 2 as a real NMI, so NMI-blocking-until-
  IRET is carried by the VMX hardware on the real vCPU - nothing
  to model; honest.
- The `ipi`/`nmi` latches are a single slot/bool per class - the
  collapse bound is explicitly named in ADR section 2 ("single
  pending latch per class").
- BUT: the ICR latches bypass the APIC enable gates `due()`
  enforces on the timer latch - F-1 (m).
- And vectors 16..31 the decode admits ride the door's ty=3
  encoding - F-8 (n).

### 5. The two named drift fixes - real, minimal, documented

- W11 flat-window fix verified: `GpaMap::read` fences on
  `gpa >= win_len`; `ram_size` (0x2000_0000) << `LAPIC_STUB_GPA`
  (0xFEE0_0000) so `mmio_sync` was dead before the fix. Both
  `set_window` sites now take `.max(con::LAPIC_STUB_GPA +
  0x1000)`; `GuestMem`'s own bound untouched; unrecorded GPAs
  still stop at the first hole (the stretched bound only admits
  recorded pages). Real and minimal.
- w9 census stack fix verified: `page`/`text` scan buffers moved
  to `static mut W9_LOGBUF_PAGE`/`W9_LOGBUF_TEXT` `.bss` (the
  `w9 timer park census`/`w9 halt:`/`w9 logbuf` dumps print in
  the committed log - the fix demonstrably works).
- Scope honesty: both fixes touch w9/w11 leg code inside the
  shared `linux_leg.rs` - outside the lane's own mechanism but
  inside the shared file every leg lane edits; the lane doc
  names both openly as "pre-existing fused-tip drift fixed
  in-lane, named". `DOMAIN_STACK_PAGES` untouched, as claimed.
- Coverage nit: neither fix carries a pin anchor - F-7 (n).

### 6. Pin vacuity - 12/12 assert real behavior

All 12 `#[test]` in `r_w13_self_ipi.rs` count and none is
vacuous: 7 drive the model behaviorally (decode surface,
both-interface write, shorthand resolution, targeted decode,
delivery modes, level/trigger, illegal shapes, F-4 peek/commit);
5 anchor text surfaces (leg needles + ordering, doc needles, log
verbatim, bookkeeping). No fabrication. The bookkeeping pin's
last-row/last-mod asserts are END-position asserts that go
integrator-owned expected-red when successor rows/decls land
(covered by `successor_admits` hatches) - the convention, not a
defect.

### 7. Census / literals - counted

- TRACK-U: impl row is the END row on its branch; row count
  560->561 verified on `feat/w13-self-ipi`. "12 tests" accurate.
- lib.rs admits: MODS/ROWS sorted inserts + END decl all present
  and sorted on the lane head; the fused head's union admits are
  sorted after resolution.
- `w13 icr` census print rides the `w10 icr` print arm and shows
  cumulative dispositions (the doc's "deltas" wording is loose -
  the values are snapshots, delta-readable; not a finding).
- Census accounting has two real mislabels - F-2, F-3 (n each).

### 8. ADR bounds - honestly named except as found

Named bounds verified: ICRL dedup predicate quoted verbatim
(`icrl != 0 && icrl != mmio_icrl_last`), TPR arbitration parked,
EOI/IRR/ISR reg-file only, delivery-status always-idle (see F-4
for the storage caveat), INIT/SIPI/SMI/ExtINT parks, cluster-
model park (see F-3), x2APIC-guest-declines observation (the
`x2apic: IRQ remapping doesn't support X2APIC mode` line is in
the log at the claimed position). Rejected alternatives are
genuinely rejected and reasoned.

## Findings

| id | sev | summary | defect pin |
| --- | --- | --- | --- |
| F-W13SIPI-REV-1 | m | ICR-latched sends bypass the APIC enable gates: `pending_nmi`/`take_nmi`/`pending_ipi`/`take_ipi` (and the corr `peek_nmi`/`peek_ipi` twins on the fused head) report and deliver latched sends regardless of `IA32_APIC_BASE` bit 11 (global enable) and `SVR` bit 8 (software enable), while `due()` gates the LVTT timer latch on both. A self-send latched while enabled still injects after software-disable; a send arriving while disabled latches and delivers. Silicon: a software-disabled LAPIC does not respond to IPIs. Correct state: the ICR peek/take surface applies the same enable gates. | `defect_m_w13sipi_rev1_icr_latches_bypass_enable_gate` |
| F-W13SIPI-REV-2 | n | `icr_illegal` double-counts multi-violation sends (trigger=1 + vector<16 or + reserved DM increments it twice; a trigger-level remote send counts `ill` AND `rem`), so the per-disposition tally is not a partition - `sum(dispositions)` can exceed `seen` while the census doc reads "each send's disposition". Correct state: one send, one disposition bucket (a defined precedence), or an honestly-named per-condition count. | `defect_n_w13sipi_rev2_census_double_count` |
| F-W13SIPI-REV-3 | n | Cluster-model logical sends (DFR[31:28] != 0xF) return `false` from `icr_self_targeted` and land in `icr_remote` - a bucket documented as "resolved to a destination set not containing the BSP". The send is UNRESOLVED (it may well contain the BSP); the ADR calls it "counted as parked" but no park counter exists for it. Correct state: a named park/undecoded disposition, not `remote`. | `defect_n_w13sipi_rev3_cluster_send_is_undecoded` |
| F-W13SIPI-REV-4 | n | ICR read-back fidelity: `write(LAPIC_ICR, v)` stores only `v as u32` - the ICRH half is dropped from the register file, so an x2APIC read of 0x830 loses the destination half wholesale; and the delivery-status bit (ICR.12) echoes guest writes verbatim, so the ADR's "always reads idle" bound holds only because the boot guest never sets DS. Correct state: the 64-bit value stored and DS masked on read (or the bound named). | `defect_n_w13sipi_rev4_icr_readback` |
| F-W13SIPI-REV-5 | n | The lane doc describes the observed INIT send `v=0x88500` as "(INIT-assert, shorthand self - SMP machinery, named parked)". The decode: shorthand field = 2 (all-including-self, not self), level bit = 0 (the broadcast-deassert shape, not assert), trigger = 1. The parked disposition is right; the field description is wrong on both counts - the same class of loose doc claim the w10 review was written to catch. | `defect_n_w13sipi_rev5_init_send_doc_desc` |
| F-W13SIPI-REV-6 | n | Timer-fire latch delivers the DRAIN-time LVTT vector, not the fire-time vector: `due()`/`take_due()`/`due_vector()`/`peek_due()` all reread `lvtt & 0xff` at consume, so a guest reprogramming LVTT between fire and drain injects the new vector (silicon: the IRR bit IS the latched vector at fire; a later LVTT write cannot move it). w10-inherited, but the lane rewrote the peek surface and still left the bound unnamed. | `defect_n_w13sipi_rev6_timer_vector_at_drain` |
| F-W13SIPI-REV-7 | n | The two named drift fixes carry no pin anchor: `LAPIC_STUB_GPA + 0x1000` and `W9_LOGBUF_*` appear in zero lane pins. A revert of either mechanism ships silently (the committed-log needles cover the census outcome, not the code path). Correct state: an anchor exists. | `defect_n_w13sipi_rev7_drift_fixes_unpinned` |
| F-W13SIPI-REV-8 | n | Fixed/LowestPriority IPI vectors 16..31 the decode admits (vector<16 refused, 16..31 legal per SDM) ride the door's `vector < 32` -> ty=3 (hardware-exception) encoding in `vmxrun.rs:272` - silicon delivers them as normal interrupts. w10 designed the map around "no OS sources an external interrupt in 0-31"; the ICR decode is the first lane that can actually source one there, and the bound intersection is named nowhere. | `defect_n_w13sipi_rev8_door_ty16_31_unnamed` |

## Verdict

**REVISE** - 0c/0M/1m/7n. The lane's core claims all re-derived
true: `local IPI:  ok` is verbatim in the committed log, the
send->latch->inject chain is contiguous, the decode table matches
the SDM, delivery rides the single door under F-4 ordering, both
drift fixes are real and honestly named, and the panic-bound
honesty ("`w4 run done` is not the honest tail") checks out by
absence. The findings are real but minor: one reachable model
divergence (enable-gate bypass on the ICR latches) and seven
notes on census accounting, read-back fidelity, doc wording, an
inherited vector-latch bound, missing pin anchors, and an
unnamed door-type intersection. A corr lane closes each by
production fix or named bound - the defect pins flip green only
on the correct state, zero downstream edits.

Expected-red at this head: the eight `defect_*_w13sipi_rev*` pins
above, plus two inherited sibling-drift fails classified in the
sidecar (`r_rev_w13_pic_8259`'s `stage_span 3888..3964` literal -
the impl's honest 3969 re-aim postdates it - and
`r_w13_self_ipi`'s END-row/END-mod asserts once this lane's row
and decl land).

## Corrective addendum (corr-w13-self-ipi)

Appended by the corrective lane `corr/w13-self-ipi` (branched off
the review head `5246ed0e9`, fused with `wave1/integration`). The
findings above stand byte-verbatim; each is closed by a production
or documentation fix and re-derived by the corr pin file
(`kernel/tests/r01a-host/src/r_corr_w13_self_ipi.rs`). Lane doc:
`docs/tracku/W13_SELF_IPI_CORR.md`.

| id | status | closure |
| --- | --- | --- |
| F-W13SIPI-REV-1 | CLOSED | `vmm_smoke/src/boot/consumer.rs`: `pending_nmi`/`pending_ipi`/`peek_nmi`/`peek_ipi`/`take_nmi`/`take_ipi` now gate on `icr_enabled()` = (`IA32_APIC_BASE` bit 11 or the x2APIC bit the guest paired it with) AND the guest's programmed `SVR` bit 8. A disabled unit offers nothing on the peek/take surface; the latch stays latent (never cleared) and delivers on re-enable. The SVR leg keys on a *programmed* SVR -- `svr_programmed` set by an explicit MSR write or a provable nonzero stub-page value; the never-programmed fixture window reads live, matching how every pinned `Lapic::new()` drive treats the unit. `due()` keeps its stricter raw-SVR read (silicon reset shape), pin-locked by `rev_lapic_model_verified_legs`. |
| F-W13SIPI-REV-2 | CLOSED | `note_icr` counts by defined precedence -- malformed (`illegal`) preempts every other bucket; then undecoded destination; then remote; then the DM dispatch. One send, one bucket: the per-disposition tally is a partition (`sum == seen`). The `illegal` count does not gate delivery -- a trigger-level non-INIT send still latches per spec-edge; vector<16 / reserved DM remain unlatchable. |
| F-W13SIPI-REV-3 | CLOSED | `icr_self_targeted` now returns `IcrDest { Bsp, Remote, Undecoded }`: a DFR-cluster logical send (`dfr >> 28 != 0xf`) resolves `Undecoded` and counts the new `icr_undecoded` bucket (leg print `und=`), never `remote`. The ADR's "counted as parked" is re-aimed to the named counter. |
| F-W13SIPI-REV-4 | CLOSED | `write(LAPIC_ICR)` stores the destination half in `icr_hi` (the MMIO ICRH fold stores it likewise); `read(LAPIC_ICR)` restores `icr_hi << 32 | (lo & !(1 << 12))` -- the pair round-trips and delivery-status bit 12 is masked RO-idle, never echoed. |
| F-W13SIPI-REV-5 | CLOSED | `docs/tracku/W13_SELF_IPI.md` re-aimed: `v=0x88500` is described as an INIT send (DM=5) with shorthand all-including-self (2), level=0 deassert shape, trigger=1. The parked disposition was right; the field description now matches the decode. |
| F-W13SIPI-REV-6 | CLOSED | `tick()` latches `due_vec` at fire time on both legs (TSC-deadline comparator and TMCCT debit); `due_vector`/`peek_due`/`take_due` return the latched vector. A post-fire LVTT reprogram no longer moves a pending fire. |
| F-W13SIPI-REV-7 | CLOSED | The lane pin (`r_w13_self_ipi.rs`, `self_delivery_reaches_inject_door`) now anchors both drift fixes verbatim: `leg.contains("LAPIC_STUB_GPA + 0x1000")` and `leg.contains("W9_LOGBUF_PAGE")`. A revert trips the pin. |
| F-W13SIPI-REV-8 | CLOSED | `docs/adr/W13_SELF_IPI.md` gains a named bound: vectors 16..31 admitted on Fixed/LowestPriority sends ride the door's `vector < 32` -> ty=3 (hardware-exception) encoding; silicon would deliver them as normal interrupts; the guest's real IPI traffic sits >= 32. |

Defect pins: all eight `defect_*_w13sipi_rev*` flip green with
zero edits to `kernel/tests/r01a-host/src/r_rev_w13_self_ipi.rs`
and zero edits to the findings table above. Sibling drift newly
expected-red at this head, classified in the sidecar and not
chased: `r_rev_w10_guest_tick::rev_bookkeeping_end_and_census`
(its `rows == 565` literal predates this row), `r_w13_self_ipi`'s
END-row/END-mod asserts (successor append -- the
`successor_admits` hatch convention covers it).
