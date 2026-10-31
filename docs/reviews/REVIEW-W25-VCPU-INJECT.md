# REVIEW: w25-vcpu-inject -- hostile independent re-derivation

Lane `rev-w25-vcpu-inject` (branch `rev/w25-vcpu-inject`).
Subject: `w25-vcpu-inject` merged on `wave1/integration` at
`79976ee71` (merge parents `ddb7d96d3`/`9f074b5d5`; the impl lane
branched off `848337d65`, lane tip `9f074b5d5`). Doc
`docs/tracku/W25_VCPU_INJECT.md`; evidence under
`kernel/logs/w25-vcpu-inject/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`de69b4bc97549784399b355bbbbd28ea4f9d1e26b746c35d74e282fad10df641`,
29,790 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`, `iter1_terminal_marker=observed`,
`exit_status=0`, `marker_misses=0`, `smp=1`,
`backend=nested-VMX-KVM-Intel`). Impl pin
`kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs` (9 tests). Impl
production delta (merge first-parent diff `ddb7d96d3..79976ee71`):
`vmm_smoke/src/boot/consumer.rs` (+20), `vmm_smoke/src/linux_leg.rs`
(+8), `vmm_smoke/src/linux_leg/smp_entry.rs` (+121) -- zero
`kernel/src`/`shared`/`libveridian`/`init` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke`/kernel/libveridian sources, and the ABI
row table. Every quoted line was extracted from the committed
log; every census field was re-parsed; the commit-door surface
was enumerated by reading the dispatch table and every
`vcpu_cptr`-taking door, not by trusting the doc's enumeration.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 1 note

The bound is genuine and byte-proven. `SYS_VM_INJECT_INTERRUPT`
(row 56) is the only door that stages a guest vector for later
delivery, its wire is `RDI=vm_cptr RSI=vector` with RDX/R10/R8
literal-0 (no selector slot exists in any arg position), and its
kernel impl is broadcast-by-definition: `vm_inject_interrupt`
(cap/space.rs:11314-11445) latches every populated non-dying
vCPU and calls `VmObject::inject_interrupt_vcpu` on each -- the
sole callsite in the tree (space.rs:11442). `reflection_targeted`
is the single scoped carve-out inside that loop -- keyed on
`vector < 32 && reported_exception == vector`, a reflection
rule not a selectable target -- and it demonstrably fired on
this carrier (5 `w23 inj src=refl` commits at vec=0x0e, all the
BSP's own exceptions reflecting back to the BSP). The route
half the lane built is real: the leg-issued teardown probe
writes `LAPIC_ICR` on the BSP's model lapic, the real decode
resolves dest=1 (the AP's APIC id, xAPIC top-byte encoding
`icrh=0x1000000`) to Remote onto the w24 outbound FIFO
(`remote_ipi`/`remote_ipi_q`), `xipi_to_ap` drains it onto the
AP's IRR-style `ipi` pending set (`w25inj xipi-to-ap dm=0
vec=0x0x42 n=236` :29746 -- the only drain of the run, so
`pend=1` :29748 names that exact entry), and non-delivery is
proven by absence: no consume call for the AP's pending set
exists anywhere in the model (verified: only `take_remote_ipi`
outbound, `latch_remote_ipi` inbound, and the raw `*_latched`
peeks touch `self.lapic`'s pending), and the AP parked at
`VCPU_RUN_EXIT_HALT` -> `bound=AP-HLT-frontier` (:29744) before
the probe ran. `delivered=0 bsp_staged=0` hold -- as values.

The findings are a false justification and an overbroad
enumeration, both in the narration layer: the doc (and the
sidecar, the impl pin's prologue, and the TRACK-U row) says the
counters are "zero BY CONSTRUCTION" because "the leg never calls
`SYS_VM_INJECT_INTERRUPT`, so no broadcast was committed" --
false: the carrier's own `w23` census records 21 commits through
that exact door (`ipi=1 due=11 wake=4 refl=5` at :29772, one
`w23 inj src=` trace line per commit), and every >=32 commit
broadcast-staged on every populated non-dying vCPU including the
AP (`src=ipi vec=0x0xfb` @exit=2931 re-staged the AP's own
call-function vector onto the AP -- the broadcast spill the
bound names, demonstrated live). And "the only vCPU-addressed
door on the surface" skips four other `vcpu_cptr` doors on the
surface the doc asks to enumerate (RUN 52, PAUSE 53, REGS 71,
SREGS 72; KICK is the only vCPU-addressed *event* door and is
vectorless -- the conclusion stands, the enumeration is wrong).

## Per-claim re-derivation

### (a) carrier identity + lane topology -- VERIFIED

- `.cmd.txt` `iter1_log_sha256=de69b4bc..df641` == the committed
  log's live sha256 (recomputed this review); `exit_status=0`,
  `marker_misses=0`, `iter1_terminal_marker=observed`; tail
  carries `exiting; teardown via SYS_PROCESS_EXIT`.
- `features=` records the runner's mode-derived kernel feature
  set (`r02b-i1-logical-topology,pci-program,iommu-program-confirm,
  hypervisor`) -- same record shape as every w24+ carrier; the
  `ext-smp`/`w25inj` census lines are on the wire, so the lane's
  `ext-smp-ipi` build feature was live. Waived as record shape.
- The `w25inj` landmarks sit in commit order: `ext-smp AP bound:
  AP-HLT-frontier` :29744, `w25inj probe vec=0x0x42
  icrh=0x0x1000000 xapic` :29745, `w25inj xipi-to-ap dm=0
  vec=0x0x42 n=236` :29746, `ext-smp done:` :29747, `w25inj
  done:` :29748, `w23 done:` :29772.

### (b) the staged entry exists verbatim -- VERIFIED at byte level

- `w25inj_probe` (smp_entry.rs:449-461) writes
  `bsp_lapic.write(con::LAPIC_ICR, icrh << 32 | 0x42)` with
  `icrh = x2 ? 1 : 1 << 24` -- `x2` false on this BSP (the
  print's `xapic` arm), so the committed value is
  `0x01000000_00000042`: physical shorthand-0, dest = APIC id 1
  in ICRH bits 63..56, vector 0x42 in ICRL -- byte-identical to
  what a guest's ICRH=0x01000000 + ICRL=0x42 MMIO pair decodes
  to. `Lapic::write` stores the reg, latches `icr_hi`, calls
  `note_icr`; `dest_targeted` resolves id 1 -> Remote ->
  `latch_remote_ipi` onto the BSP's `remote_ipi` outbound
  mailbox. The print `w25inj probe vec=0x0x42 icrh=0x0x1000000
  xapic` is on the wire at :29745.
- `xipi_to_ap` (smp_entry.rs:417-429) drains
  `bsp_lapic.take_remote_ipi()` and prints each entry verbatim:
  `w25inj xipi-to-ap dm=0 vec=0x0x42 n=236` at :29746 -- `n=` is
  the AP's own `entries` counter (236 = `ap-attempts=236`).
- The census's `to_ap=1` (:29748) counts total drains across the
  run: exactly one entry ever left the BSP's outbound mailbox,
  and it was the probe's. `pend=1` reads
  `self.lapic.ipi_latched().is_some()` -- the AP's `ipi` front
  occupied. Since `to_ap=1` and the drain print names the
  drained tuple verbatim, the occupied front can only be 0x42.
  The set's sole producer is that drain (`latch_remote_ipi` on
  `self.lapic` is called nowhere else; `latch_ipi_vec` never
  runs on the AP unit).

### (c) non-delivery is proven by absence -- VERIFIED

- No consume path for the AP's pending set exists: grepping
  `self.lapic.` on smp_entry.rs yields `take_remote_ipi`
  (outbound drain, the w24 forward bridge at :378),
  `latch_remote_ipi` (inbound stage, :419), `ipi_latched`,
  `nmi_latched`, `ipi_dropped`, `remote_ipi_dropped` -- never
  `take_ipi`/`take_ipi_kind`/`pending_ipi`/`pending_nmi`. The
  `take_ipi_kind`/`pending_ipi` callsites in linux_leg.rs
  (:12251-12326, :15009-15153) run on the BSP unit (`lapic`)
  and the park leg's unit (`park.lapic`), not the AP's.
- The AP parked before the probe: `ap-attempts=236
  ap-exits=236`, `bound=AP-HLT-frontier` printed at :29744 from
  the `VCPU_RUN_EXIT_HALT -> stop` arm; the probe fired at
  census time :29745. Even an un-parked AP in this model would
  not consume -- the call does not exist -- but the park makes
  the absence airtight for this carrier.
- `pend=1` at the final census (:29748) means the latched entry
  survived to teardown unconsumed. Nothing cleared it; nothing
  could.

### (d) commit-door surface enumerated -- VERIFIED

- Vector-staging doors: row 56 only. `inject_interrupt_vcpu`
  has exactly one callsite in the tree (space.rs:11442, inside
  the broadcast loop). The `staged_inject` writers at vm.rs
  :1666/:1802 sit inside `inject_interrupt_vcpu`'s own body;
  the vmxrun.rs `staged_inject` writes are run-arm deferral
  (consume-side re-staging), not doors.
- vCPU-cptr doors (the surface "addressed" could mean): rows
  52 RUN, 53 PAUSE, 71 REGS, 72 SREGS, 76 KICK -- five, not
  one. None of the non-56 doors carries a vector: KICK's wire
  is `syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0)`
  (syscalls.rs:809); RUN/PAUSE/REGS/SREGS move control state,
  not interrupt vectors.
- IRQ doors are physical-IRQ lifecycle (IRQ_CONTROL row 88
  mints IOAPIC line bindings; INTERRUPT_BIND/MSI_BIND/IRQ_ACK
  manage cap edges) -- none stage a guest vector.
  `SYS_VM_POLICY_INJECT` is scheduler policy, not injection.
  No `SYS_VCPU_INJECT*` row exists among the 130 `pub const
  SYS_*` rows (recounted).
- Row 56's wire: `pub fn vm_inject_interrupt(vm_cptr, vector)`
  -> `syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector as u64,
  0, 0, 0)` (syscalls.rs:1021). No arg position carries a
  selector -- the ABI has no field for it.
- `reflection_targeted` (space.rs) is the only scoped carve-out
  inside the broadcast: `vector < 32 && reported_exception ==
  vector` -- it can only reflect a vCPU's own reported exception
  back to it. On this carrier it fired 5 times (vec=0x0e at
  exits 25/122/124/2124/2125 -- the BSP's own page-fault
  reflections, landing on the BSP, the reporter). It is real,
  exercised, and not a selector.

### (e) no silent BSP landing -- VERIFIED

- The probe's send resolved Remote (dest=1 != BSP id 0) into
  the outbound mailbox; the mailbox path never calls
  `latch_ipi_vec` on the sending unit -- `take_remote_ipi` pops
  it off for the drain. `to_ap=1` proves the mailbox held
  exactly the probe's entry and emptied.
- The BSP model's only `ipi` latches in the run are the three
  `w24 xipi dm=0 vec=0x0xfb` lines at :29004/:29417/:29639
  (n=174/216/230) -- the guest's own AP->BSP call-function IPIs
  (tsc-sync) delivered by the pre-existing w24 forward bridge,
  all BEFORE the probe (:29745). The BSP's `ipi` pending is
  consumed by the leg (`take_ipi_kind` at :12326/:15153) and
  delivered to the kernel via row-56 broadcasts (`src=ipi`,
  `src=wake`) -- the forward direction, unrelated to the probe.
- `bsp_staged=0` as *defined* (nothing AP-bound staged into the
  BSP's consume-side pending/staged/tail) is honest -- the
  mailbox is the outbound side by construction; the doc's
  parenthetical scope is what saves it (see F-W25VI-REV-1 for
  the sentence that does not survive).

### (f) bound counters honest as VALUES -- VERIFIED, justification false

- `ap_delivered`/`bsp_staged` are struct fields (smp_entry.rs
  :80-81) initialized 0 (:114-115) and read only by the census
  print (:689/:691); no `self.ap_delivered =`/`+=` site exists
  anywhere in the tree (grep-verified). They are compile-time
  constants wearing a census field. The VALUES are correct --
  no scoped commit happened because no scoped door exists; no
  AP-bound vector reached the BSP's consume side. But they
  cannot observe a commit either way, and the doc's stated
  reason -- the leg never calls row 56, so no broadcast was
  committed -- is false on the lane's own log (21 commits; see
  (g)). F-W25VI-REV-1.
- `probe=1`/`to_ap=1`/`pend=1`/`nmi=0`/`ap_ipi_drop=0` all have
  real counters or real reads behind them (`probe_sends`,
  `xipi_to_ap`, `ipi_latched`, `nmi_latched`, `ipi_dropped` on
  the AP unit) -- audited, honest.

### (g) fabrication hunt -- clean where it matters; the census-adjacent
###    sentence is the defect

- Every `w25inj` field and landmark is verbatim in the
  committed log at the committed byte positions; the `w23`,
  `w24`, `ext-smp`, `w15` censuses on the same carrier are
  consistent with the lane's narrative (e.g. `w15 done:
  wake_deliveries=4` == the 4 `src=wake` commits; `icr=4` ==
  init 1 + deassert 1 + sipi 2, `drop=1` the one dropped
  startup send).
- The guest never issued a BSP->AP send: `icr=4` counts only
  INIT/SIPI through `observe()`; the three `w24 xipi` sends are
  AP->BSP direction. The probe is the run's only
  Remote-resolved BSP outbound send -- `to_ap=1`.
- THE DEFECT: `w23 done: vec30=0 io=0 pic=0 nmi=0 ipi=1 due=11
  wake=4 refl=5 ... fires=14` at :29772 records 21 successful
  `vm_inject_interrupt` commits (one `w23 inj src=` print per
  commit, counted: 21). The lane's own evidence disproves "the
  leg never calls `SYS_VM_INJECT_INTERRUPT`, so no broadcast
  was committed". `src=ipi vec=0x0xfb` @exit=2931 is the
  cleanest counterexample: the leg committed the AP's own
  call-function vector as a broadcast -- staging 0xfb on every
  populated non-dying vCPU, AP's kernel inject slot included.
  The bound is real; the justification is fabricated.
  F-W25VI-REV-1.

### (h) impl pins + bookkeeping -- VERIFIED

- `r_w25_vcpu_inject.rs` holds 9 `#[test]`s (counted); the
  `own-pins.log` tail records `test result: ok. 9 passed`.
- The merge's first-parent production diff is exactly
  `{consumer.rs, linux_leg.rs, smp_entry.rs}` under
  `vmm_smoke/` -- test domain; zero kernel/src, shared,
  libveridian, init, tools bytes. The committed `.gitignore`
  negations, TRACK-U row, and lib.rs admits are all present.

## Refutation pass -- the bound survives

1. **Could the staged entry be a different vector than the
   probe's?** No: `to_ap=1` counts total drains; the single
   drain line prints `dm=0 vec=0x0x42` verbatim; the AP pending
   set has no other producer.
2. **Could the vector have been consumed silently?** No: no
   consume call exists for the AP unit's pending set at all
   (absence is structural, not temporal), and `pend=1` at the
   FINAL census proves the entry was still latched at teardown.
3. **Could `pend=1` be an icr_enabled illusion?** No: the
   census reads the RAW `ipi_latched`/`nmi_latched` peeks, not
   the gated `pending_ipi`/`pending_nmi` -- the latch question,
   not the delivery question. That is the correct choice for
   this bound.
4. **Could a scoped commit hide inside row 56?** No: the wire
   is vm+vector with three literal-0 args; the impl's only
   carve-out is `reflection_targeted`, which cannot address an
   arbitrary vCPU.
5. **Could the kernel have silently staged on the BSP?** The
   probe's send never touched row 56 -- it is a model-side ICR
   decode, not a syscall. And the row-56 commits that did run
   (21x) staged on every populated non-dying vCPU symmetrically
   -- BSP included, honestly, which is what broadcast means.
6. **Is `bsp_staged=0` vacuous?** The counter can never move
   (no writer), but the semantic it names is independently
   proven: the only AP-bound vector (0x42) went through the
   outbound mailbox and the drain printed it; nothing AP-bound
   reached the BSP's consume side.

## Checked and waived (not findings)

- `.cmd.txt` `features=` is the runner's mode-derived kernel
  feature list, not `VMM_SMOKE_FEATURES` -- same record shape on
  every w24+ carrier; the w25inj census is on the wire. Waived.
- `timestamp_start == timestamp_end` in the `.cmd.txt` -- the
  runner writes both at exit; pre-existing record shape.
  Waived.
- The impl sidecar's "an enabled AP would consume it as an
  ext-int vector on its next step" describes hardware intent;
  the model carries no AP-side consume call (`take_ipi` on
  `self.lapic` exists but is never invoked). Read as silicon
  semantics it is true; read as model behavior it asserts an
  unbuilt path. Borderline; waived -- the consume machinery
  (`take_ipi`/`take_ipi_kind`) exists and is proven on the BSP
  side, only the callsite is absent.
- `w25inj xipi-to-ap n=236` counts `self.entries` (AP
  attempts), not a queue depth -- the doc never claims
  otherwise; the field name reads naturally once checked.
  Waived.
- The probe rides the x2APIC-shaped `write(LAPIC_ICR, v)` door
  while the BSP is in xAPIC mode (`xapic` printed); the decode
  (`note_icr` -> dest resolve -> Remote) is the shared real
  path a guest MMIO ICRH/ICRL pair would hit, and the byte
  content is identical. Waived.
- `kicks=0`: `SYS_VCPU_KICK` exits observed on the AP run door
  is zero because the leg only ever kicks the BSP (w15 watchdog
  twin) -- consistent with the no-op arm claim. Waived.
- impl `paired-suite.log` BASE 642/HEAD 651 predates this rev
  lane's pins; not re-checked here (this lane re-measures the
  pair at the merge tip). Waived.
- `src=wake vec=0x0xfb` commits at :29255/:29459 staged the
  w24 latched AP->BSP vectors back through the broadcast door
  alongside `src=ipi`'s :29690 commit -- normal delivery
  machinery, not scoped sends. Waived.

## Findings census

**0 critical / 0 major / 1 minor / 1 note.**

- **F-W25VI-REV-1 (m)**: the bound counters' "BY CONSTRUCTION"
  justification is false on the lane's own evidence. The doc
  (W25_VCPU_INJECT.md:88-90) says "the leg never calls
  `SYS_VM_INJECT_INTERRUPT`, so no broadcast was committed and
  nothing spurious landed on the BSP's pending/staged/tail";
  the impl sidecar repeats it as "no broadcast path was
  exercised"; the impl pin prologue and TRACK-U row carry "no
  broadcast was/ever committed"; two `smp_entry.rs` comments
  carry "The leg never calls `SYS_VM_INJECT_INTERRUPT`" (:75)
  and "the leg never commits it" (:676). The carrier's own
  `w23` census records 21 commits through row 56 (`ipi=1
  due=11 wake=4 refl=5`, one `w23 inj src=` print per commit),
  and `src=ipi vec=0x0xfb` staged the AP's own vector back onto
  it via broadcast. The bound stands -- no scoped commit was
  ever attempted, and `ap_delivered`/`bsp_staged` are
  declared-0 fields nothing can move -- but the stated reason
  is contradicted by committed bytes, and it teaches the
  reader that the broadcast door was unexercised on this very
  carrier. FIXED: the sentences name the real reason (the
  w25inj machinery never commits a scoped send; the counters
  never observe row 56; broadcasts that ran were BSP-bound
  deliveries, none for AP-bound sends) or drop the
  never-called/no-broadcast claim.
- **F-W25VI-REV-2 (n)**: "`SYS_VCPU_KICK` (row 76) is the only
  vCPU-addressed door on the surface" (doc :43, impl pin
  prologue :18 and test comment :115, TRACK-U row) skips four
  other `vcpu_cptr` doors: `SYS_VCPU_RUN` (52),
  `SYS_VCPU_PAUSE` (53), `SYS_VCPU_REGS` (71),
  `SYS_VCPU_SREGS` (72). KICK is the only vCPU-addressed
  *event* door and it is vectorless -- the conclusion (no
  vector-bearing scoped door exists) is untouched; the
  enumeration is wrong on the surface the doc asks to
  enumerate. FIXED: scope the claim to event doors or list the
  full five-door set.

## Defect pins (expected-red until corr-w25-vcpu-inject)

- `defect_m_w25vi_rev1_never_calls_row56_false`
- `defect_n_w25vi_rev2_kick_only_door_overbroad`

## Corrective addendum (corr-w25-vcpu-inject)

Both findings are addressed on `corr/w25-vcpu-inject`
(branched off the `wave1/integration` tip carrying this
review's merge, `4743cfa20`). Finding text above is
unchanged; the rows name where each correction landed. Both
are narration-layer corrections -- the bound, the carriers,
the probe, and every census value are untouched; zero
`kernel/src`/`shared`/`init`/`libveridian` bytes; the
`vmm_smoke` delta is exactly the two `smp_entry.rs` comment
blocks the findings named, so no corrective carrier re-run
is owed and the committed carrier stays the runtime
evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25VI-REV-1 | CLOSED | The never-called/no-broadcast justification is replaced by the real reason on every carrying surface: `docs/tracku/W25_VCPU_INJECT.md` ("no scoped commit was ever attempted ... no AP-bound send ever rode the broadcast door"; the counters never observe row 56's commits -- the 21 broadcasts that ran were BSP-bound deliveries and exception reflections, none an AP-bound send), `kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt` ("no scoped commit was ever attempted -- the row-56 broadcasts that ran were BSP-bound deliveries, none an AP-bound send"), the TRACK-U `| w25-vcpu-inject |` impl row ("no AP-bound send ever rode the broadcast door"), `kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs` (prologue + the `bsp_staged=0` test comment), and the two `vmm_smoke/src/linux_leg/smp_entry.rs` comment blocks (:75 field docs, :676 census comment). Re-derived in `corr_rev1_real_reason_named` (the 21 `w23 inj src=` commits re-counted on the carrier, the leg's six row-56 callsites re-grepped, every surface re-read false-literal-free and naming the real reason). |
| F-W25VI-REV-2 | CLOSED | The overbroad enumeration is scoped to event doors on every carrying surface: `docs/tracku/W25_VCPU_INJECT.md` ("the only vCPU-addressed *event* door", with the full RUN 52/PAUSE 53/REGS 71/SREGS 72/KICK 76 vCPU-cptr set now stated), the TRACK-U `| w25-vcpu-inject |` impl row, and `kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs` (prologue + the `kick_scoped_but_vectorless` comment). KICK stays the only vCPU-addressed *event* door and stays vectorless -- the conclusion is untouched. Re-derived in `corr_rev2_enumeration_scoped` (the five-row vCPU-cptr door set re-enumerated from the ABI and the libveridian wires, every surface re-read overclaim-free). |

Defect pins: `defect_m_w25vi_rev1_never_calls_row56_false`
and `defect_n_w25vi_rev2_kick_only_door_overbroad` assert
the corrected states and flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs`.
