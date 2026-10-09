# rev-w25-fix-tlb-liveness -- hostile re-verification of the F-TLB fix chain

Lane `rev-w25-fix-tlb-liveness`, branch `rev/w25-fix-tlb-liveness`,
cut from `wave1/integration` at merge `3e5ba6917` (tip includes the
merge under review).

## Chain under review

- Audit: `w25-audit-tlb-liveness`, pinned base `57d6da8c9`. Findings
  F-TLB-1..8, ledger `docs/tracku/AUDIT_FINDINGS.md` rows :389-396,
  pin `r_audit_tlb_liveness.rs`.
- Fix: `w25-fix-tlb-liveness`, lane tip `0cb99e9cd` (freeze), lane
  head `cc8c928bc`, merged PR #763 at
  `3e5ba6917` (first parent `88370ea46`). Fix doc
  `docs/tracku/FIX_W25_TLB_LIVENESS.md`, pin `r_fix_w25_tlb_liveness.rs`
  (13 tests).
- Disclosed integrator heals in the merge: audit defect-site asserts
  rewritten to healed literals, census cells re-aimed
  (rows 1,178 / decls 1,390 / `fn defect_` sites 1,214 / kernel/src
  loc 168,711), lane_records `successor_admits` hatches, ledger
  F-TLB-1..8 OPEN -> MERGED (PR #763).

## VERDICT: REVISE -- 0c / 0M / 0m / 3n

Every claimed healed shape verifies at the merged tip and the merge
itself is byte-honest. Three residual findings, all n class, queued
for `corr-w25-fix-tlb-liveness-rev`: a quarantine-bypass re-add leg
(F-FTLB-REV-1, production), an over-tightened handler re-verify that
converts the request's own phase advances into spurious evictions
(F-FTLB-REV-2, production + spec-mirror divergence), and a broken
ledger row cell (F-FTLB-REV-3, records). The ambient `| OPEN |`
tripwire red in `r_audit_tlb_liveness::findings_rows_present` is
program convention, not a defect (see Residuals).

## Merge identity

The 11 lane-touched production/evidence surfaces are byte-identical
between lane tip `0cb99e9cd` and the merge's second-parent content:
`kernel/src/mm/tlb.rs`, `kernel/src/mm/tlb_protocol.rs`,
`kernel/src/mm/tlb_targets.rs`, `kernel/src/sched/scheduler.rs`,
`kernel/src/mm/mod.rs`, `kernel/src/arch/x86_64/smp.rs`,
`docs/tracku/FIX_W25_TLB_LIVENESS.md`,
`kernel/tests/r01a-host/src/r_fix_w25_tlb_liveness.rs`,
`kernel/logs/fix-tlb-liveness/*`. Every remaining delta is a
disclosed records union: `.gitignore` chronological union,
TRACK-U chronological union, `AUDIT_FINDINGS.md` OPEN->MERGED flips
+ sibling sections, `lib.rs` MODS/ROWS/END unions, and the
`r_audit_tlb_liveness` integrator re-aim (healed literals + census).
No undisclosed graft found.

## Per-finding healed-shape verification (at merged tip)

- **F-TLB-1 (m): VERIFIED.** Both `Completed` terminal stores sit
  inside the coordinator hold -- tlb.rs :541-542 (kill-switch arm)
  and :590-591 (normal arm), `REQUEST_STATE.store(Completed)`
  preceding `drop(_serial)` in the caller frame. Every error leg
  between the `:503` lock and `:620` (Faulted :654-656, TimedOut
  :701-711) also stores before the guard drops; `cpu_bit` bail at
  :502 precedes the lock entirely. No path exists where the drop
  precedes the terminal store.
- **F-TLB-2: VERIFIED (seqlock core) + REV-2 residual.** Ordering
  is correct: `PUBLISH_SEQ.fetch_add(1, AcqRel)` at :615 lands odd
  BEFORE any field store (:616-625), and the even seal at :637 lands
  AFTER the `Published` Release store (:633) -- the AcqRel RMW plus
  Release fields give a handler that reads an even seq with Acquire
  a consistent (state, id, mask) triple. Handler ordering: odd bail
  :745, accept-set :749-756, field reads :757-759, seq recheck
  :760-762, state re-verify :765, target check :768 -- every early
  return precedes both the invalidate (:780-785) and the ack (:791);
  only diagnostic stage stores (:737, :773) run early and they are
  telemetry-only. The stale-bit-into-successor leg is closed twice:
  the seq recheck catches a republish before :762, and
  `acknowledge_local` re-verifies `REQUEST_ID == id` at :813 so a
  post-snapshot republish cannot accept this handler's bit.
- **F-TLB-3: VERIFIED.** Faulted coverage is complete over the
  error paths that exist: the topology send arm (:653-657) stores
  `ShootdownState::Faulted` + `TLB_FAULT` trace before propagating
  `Err`; the non-topology arm (:664-666) resolves
  `TLB_INDEX_TO_APIC[cpu]` and its `send_tlb_shootdown_ipi(u8)`
  returns `()` -- it cannot fail synchronously (LAPIC ICR is
  fire-and-forget; a lost IPI degrades to the F-TLB-5 timeout path,
  not a dangling Published). `Faulted` is terminal for waiters:
  it is outside the handler accept-set and the wait loop's
  completion test only reads `ACKNOWLEDGED_MASK`.
- **F-TLB-4: VERIFIED.** Live-PENDING semantics bounded at
  `MAX_ONLINE_TLB_CPUS=4` at every publish/scan surface
  (publish_pending :316-332, vspace_recorded_live :357-369,
  `synchronize_current_vspace`). Every `MAX_TRACKED_CPUS` use in
  tlb_targets.rs enumerated (:4 width, :7 mask, :16 mask filter,
  :17/:35/:49 `local_cpu < MAX_TRACKED_CPUS` admits): all are
  storage-width or mask filters. The `1u64 << local_cpu` admit for
  `local_cpu` in 4..7 is a dead leg -- the initiator is always a
  dense index 0..3 (unregistered CPUs return `usize::MAX` ->
  `cpu_bit` None -> early return), and bits >=4 in `target_mask`
  would be un-ackable but are unreachable.
- **F-TLB-5: VERIFIED (deadline) + REV-1 residual (re-add).**
  `read_ordered_tsc` (bootstrap_deadline.rs :314-330) is
  LFENCE-serialized RDTSC -- monotonic under NMI/SMI in the
  architectural sense; the spin backstop `spins >
  TLB_ACK_SPIN_LIMIT * 64` (:694) stays reachable on a frozen TSC
  since `spins` still increments. Quarantine store/clear at
  :383-384 verified. The re-add leg is NOT quarantined -- see
  F-FTLB-REV-1.
- **F-TLB-6: VERIFIED + divergence folded into REV-2.** All nine
  `ShootdownModel` methods mirror production: `acknowledge`
  accepts Published|IpisSent|WaitingForAcks (:156-161) with
  idempotent OR (:169), `complete` carries mask-equality then the
  live-state gate (:177-191), `fault` stores Faulted Published-only
  (:195-202), `timeout` only from WaitingForAcks (:206-213). The one
  production behavior the model does NOT mirror is the :765
  strict-equality re-verify -- which is exactly the defect in
  F-FTLB-REV-2.
- **F-TLB-7: VERIFIED.** `arm_stale_sweep` runs at :536 inside the
  completion path (records, no sweep); `drain_stale_sweeps` is the
  first line of both publish paths (:316-332) which are only ever
  invoked outside `PAGE_TABLE_EDIT_LOCK`/`TLB_COORDINATOR` (verified:
  scheduler.rs execute_switch calls publish after the THREADS locks
  drop; syscall-entry re-sync holds neither). `tlb_stale` consumers
  enumerated: the dispatch consult at scheduler.rs :2231-2235
  (`tlb_stale.swap || stale_sweep_pending_for(root)`) is the only
  reader plus the drain writer. A destroy_vspace in the arm..drain
  window leaves an armed slot pointing at a dead root -- the consult
  can only force an extra flush on a vspace whose threads are gone;
  benign over-flush, not a missed mark.
- **F-TLB-8: VERIFIED.** Dense-index machinery present:
  `APIC_TO_TLB_INDEX` (256-entry, unclaimed = `u8::MAX`),
  `TLB_INDEX_TO_APIC`, `NEXT_TLB_CPU_INDEX`; non-topology
  registration claims slots in boot order (:293-308) and the send
  loop resolves `TLB_INDEX_TO_APIC[cpu]` (:665). The `apic_id & 0xFF`
  mask at :302 silently aliases ids >255 (0x1FF -> 0xFF's slot) --
  theoretical-only: xAPIC ids are <=255 architecturally, and the
  non-topology x2APIC configuration is the legacy shape the audit
  itself bounded. Honest negative, not a finding.

## Hostile probes

- **Quarantine re-add leg (surface 6):** `mark_tlb_cpu_offline`
  clears the ONLINE bit (:384) and records QUARANTINED (:383), but
  `register_online_cpu_index` re-adds `ONLINE_TLB_CPUS.fetch_or(bit)`
  at :274 with NO quarantine consult -- and `QUARANTINED_TLB_CPUS`
  has zero readers anywhere in kernel/src (write-only record). The
  re-registration leg is not hypothetical: smp.rs :2274-2291
  certifies `publish_tlb` (closure -> `register_online_cpu` ->
  `register_online_cpu_index`) idempotent for duplicate concurrent
  execution via `help_commit_chain`, so a retry/duplicate run of the
  AP commit chain re-ORs the ONLINE bit and the wedged CPU rejoins
  every later `target_mask`. F-TLB-5's heal stops new sends; it does
  not stop resurrection. -> **F-FTLB-REV-1**.
- **Strict-equality re-verify (surfaces 3+7):** :765
  `REQUEST_STATE.load(Acquire) != state` demands PHASE equality, not
  request identity. Between the :748 accept-set snapshot and :765,
  the request's own monotonic transitions -- Published->IpisSent at
  :670 (after the send loop) and IpisSent->WaitingForAcks at :679 --
  make the check fail on a HEALTHY same-request sample: the handler
  returns without invalidating or acking, the coordinator hits the
  deadline and quarantines a live CPU. The window is real but
  narrow: handlers that enter mid-send-loop must straddle the
  remaining sends + the ~30-60-cycle IpisSent tail (r01d_trace is a
  no-op in production builds), i.e. an SMI/NMI/nested-IRQ stall in
  the wrong ~50-400 cycles. The correct re-verify is `REQUEST_ID ==
  id` (identity), which `acknowledge_local` already performs at
  :813 -- so :765's only semantic effect is dropping valid acks.
  The `ShootdownModel` twin has no :765 analog: its `acknowledge`
  accepts the whole accept-set, so the spec mirror diverges from
  production exactly here. -> **F-FTLB-REV-2**.
- **Merge-identity graft scan:** all production bytes identical;
  no graft.
- **Amendment drift (surface 11):** `bash tools/check-abi-freeze.sh`
  PASS at merged tip -- "all 79 manifest-touching transition(s)
  since latest gated manifest commit 3bb2feb4a4e3 are
  amendment-covered"; 14 sections / 132 drifted rows each
  marker-covered (the scope oracle names drifted rows per marker;
  uncovered drift FAILs the gate). Honest.
- **Integrator heal honesty (surface 10):** all eight healed
  literals verified verbatim at tip (Completed-in-hold on both
  arms, PUBLISH_SEQ odd/seal placement, Faulted leg, unified bounds,
  deadline+quarantine stores, model twin accept-set/idempotent-OR/
  complete-gate/fault, deferred sweep arm/drain/consult, dense-index
  tables). The audit pin's census re-aims match live recounts
  (below). Honest.
- **`findings_rows_present` red at merged tip:** the audit module's
  ledger pin asserts `row.ends_with("| OPEN |")` (:122) and now
  fails on the required OPEN->MERGED flips. Checked the program
  convention: the merged `r_corr_w25_virtio_dev_rev` carries the
  IDENTICAL red pin at merged tip ("F-VR-1 status not OPEN") --
  `| OPEN |` status asserts are self-tripping tripwires left red by
  design until the corr leg re-aims them. Ambient convention, not
  charged.

## Census recounts (live at merged tip, integrator literals verified)

- TRACK-U rows: **1,178** (recount matches).
- `pub mod` decls in lib.rs: **1,390** (recount matches).
- `fn defect_` text sites under kernel/tests/r01a-host/src:
  **1,214** (recount matches).
- kernel/src loc under the pin's wc metric: **168,711**
  (the trailing unterminated line is counted; `wc -l` prints
  168,710 -- metric-verified, not drift).
- Audit SCOPE deep-walk: tlb.rs 1201 + tlb_protocol.rs 237 +
  tlb_targets.rs 70 = **1,508** (recount matches).

## Findings

- **F-FTLB-REV-1 (n)** -- quarantine is advisory: a quarantined CPU
  resurrects into `ONLINE_TLB_CPUS` through any re-registration leg
  because `register_online_cpu_index` (`ONLINE_TLB_CPUS.fetch_or`,
  kernel/src/mm/tlb.rs:274) never consults `QUARANTINED_TLB_CPUS`
  (written :383, zero readers), and the certified duplicate-execution
  leg `publish_tlb` (kernel/src/arch/x86_64/smp.rs:2289-2291,
  `help_commit_chain` retries/duplicates) supplies the re-add.
  A wedged AP that took a timeout evicts, then rejoins target masks
  on the next commit-chain replay -- F-TLB-5's poison mode deferred
  one registration, not closed. FIXED shape asserted by
  `defect_n_ftlb_rev1_quarantine_readd_leg`: the re-add leg consults
  `QUARANTINED_TLB_CPUS` (refuse or record the resurrection).
- **F-FTLB-REV-2 (n)** -- handler re-verify tests phase equality
  instead of request identity: `REQUEST_STATE != state` at
  kernel/src/mm/tlb.rs:765 false-bails on the request's own
  Published->IpisSent / IpisSent->WaitingForAcks advances (stores at
  :670/:679), dropping a targeted ack and manufacturing a spurious
  TimedOut that quarantines a healthy CPU (:701-711). Narrow timing
  window (handler stall across a same-request transition; the
  IpisSent->WaitingForAcks gap is ~30-60 cycles in production since
  r01d_trace is stubbed off) but the eviction is permanent -- and
  composes with F-FTLB-REV-1 (resurrect the wedged, evict the
  healthy). The identity check the code actually needs already exists
  at `acknowledge_local` :813 (`REQUEST_ID != id`). The
  ShootdownModel mirror has no :765 analog, so the spec diverges
  from production exactly at the over-tightened check.
  FIXED shape asserted by `defect_n_ftlb_rev2_state_reverify_bail`.
- **F-FTLB-REV-3 (n)** -- `AUDIT_FINDINGS.md` :392 (F-TLB-4 row)
  carries `||` between "destroy_vspace" and the site cell -- a
  seven-cell row under the six-cell header: the site text lands
  under Fix lane, the lane under Status, and `MERGED (PR #763)`
  overflows past the table. F-CPFX-REV-1 / F-VR-2 class records
  drift, emitted by the merge's ledger flip. FIXED shape asserted by
  `defect_n_ftlb_rev3_ledger_row_cell_split`.

## Residuals

- `r_audit_tlb_liveness::findings_rows_present` stays red at merged
  tip on the `| OPEN |` tripwire -- program convention (identical
  red carried by the merged `r_corr_w25_virtio_dev_rev`); the corr
  leg owns the re-aim.
- The `local_cpu < MAX_TRACKED_CPUS` admit legs at tlb_targets.rs
  :17/:35/:49 can OR bits 4..7 into a computed mask for an
  out-of-range initiator -- dead code path (initiators are dense
  0..3); recorded as honest negative, not a finding.
- The `apic_id & 0xFF` mask at tlb.rs:302 aliases APIC ids >255 --
  unreachable in the shipped xAPIC/non-topology configurations;
  honest negative.
- No observed runtime repro: both production findings are
  reachability-by-construction (certified duplicate-execution leg;
  same-request phase-advance race), consistent with the program's
  record-only grading.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs` -- green
re-derivation pins (merge identity, healed-shape literals, seqlock
ordering, Faulted coverage, bounds unification, deadline+quarantine
presence, model mirror parity, deferred-sweep consumers,
integrator-heal honesty, live census cells, abi-freeze PASS shape)
+ three expected-red `defect_n_ftlb_rev*` pins asserting the FIXED
states (red until `corr-w25-fix-tlb-liveness-rev` heals them).
Gates, verbatim tails, and evidence pointers live in
`kernel/logs/solo-integration/rev-w25-fix-tlb-liveness.cmd.txt` +
`kernel/logs/rev-w25-fix-tlb-liveness/`.

## Corrective addendum (corr-w25-fix-tlb-rev)

Lane `corr-w25-fix-tlb-rev` (branch `corr/w25-fix-tlb-rev`, forked at
the `wave1/integration` tip `562c23202` carrying this review's merge)
closes the two open production findings. F-FTLB-REV-3 was already
healed in the merge's union window (the F-TLB-4 row is clean at the
merged tip; `defect_n_ftlb_rev3_ledger_row_cell_split` is green at
base) -- nothing left for this lane there.

| id | status | closure |
| -- | ------ | ------- |
| F-FTLB-REV-1 | CLOSED | `register_online_cpu_index` (kernel/src/mm/tlb.rs) now consults `QUARANTINED_TLB_CPUS` before re-adding the ONLINE bit: a quarantined CPU's re-registration leg (the certified duplicate-execution `publish_tlb` chain, smp.rs:2289-2291) is refused -- the ONLINE bit stays clear and the eviction stays terminal for the boot. The refusal returns `Ok(())` because `publish_tlb` is an infallible `Fn()` commit-chain effect that `.expect()`s success; an `Err` would panic the helper chain. The vspace records still publish (fail-closed destroy evidence stays accurate for a still-executing quarantined CPU), and a post-`fetch_or` recheck undoes our own bit when a quarantine lands in the check..OR gap, so the race cannot silently resurrect either. |
| F-FTLB-REV-2 | CLOSED | the post-snapshot re-verify inside `handle_tlb_shootdown_ipi` now gates on request identity (`REQUEST_ID.load(Ordering::Acquire) != id`) instead of `REQUEST_STATE` phase equality -- the request's own Published->IpisSent / IpisSent->WaitingForAcks advances no longer drop a targeted ack, so no spurious TimedOut and no healthy-CPU quarantine. This matches the identity check `acknowledge_local` already performs, and converges the ShootdownModel spec mirror (which never had a phase-equality analog). A terminated-without-republish request keeps its id -- the arm can then only waste one redundant CR3 reload, never ack wrongly (the ack itself re-verifies the same id). |
| F-FTLB-REV-3 | CLOSED at merge | integrator-healed in the union window -- the F-TLB-4 ledger row is clean at the merged tip; verified green at this lane's base. |

Defect pins: `defect_n_ftlb_rev1_quarantine_readd_leg` and
`defect_n_ftlb_rev2_state_reverify_bail` in
`kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs` assert the
healed literals verbatim and flip green on the healed production
shape; `defect_n_ftlb_rev3_ledger_row_cell_split` was already green at
base. Zero edits to the review pin. Frozen census/bookkeeping cells
that enumerate lane files (row/decl/loc counts, END-decl identity)
drift red by the successor-admit convention and are the integrator's
post-merge re-aims, disclosed in
`kernel/logs/solo-integration/corr-w25-fix-tlb-rev.cmd.txt`.
