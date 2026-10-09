# FIX: w25-fix-tlb-liveness (fix/kernel-src)

Lane `w25-fix-tlb-liveness`, branch `lane/w25-fix-tlb-liveness` off
`origin/wave1/integration` tip `53d07ad01` (the merge of the
rev-w25-fix-component-parser record, PR #759). Heals F-TLB-1..8 of
`w25-audit-tlb-liveness` (`docs/tracku/AUDIT_TLB_LIVENESS_W1.md`;
findings rows under `### audit-tlb-liveness` in
`docs/tracku/AUDIT_FINDINGS.md`), in the audit's recommended order.
The audit verdict was 0C/0M/1m/7n -- every defect is availability-only
and fail-closed (never stale translations), and the single-request
protocol's correctness core (strict mask equality + ACK_FOR_ID +
REQUEST_ID re-check) is preserved verbatim. Grant: `kernel/src/mm/`
{tlb.rs, tlb_protocol.rs, mod.rs}, `kernel/src/sched/scheduler.rs`,
`kernel/src/arch/x86_64/smp.rs`. `AUDIT_FINDINGS.md` and the
`r_audit_tlb_liveness` module are untouched -- the integrator re-aims
them post-merge; the flips are expected-red by design.

## F-TLB-1 (m) -- post-release `Completed` store

**Before:** both flush arms ran `drop(_serial)` then
`REQUEST_STATE.store(Completed, Release)`. A preempted initiator's
store was unordered against the next initiator's publish: it could
land after the successor had already stored Published/IpisSent/
WaitingForAcks, turning a healthy request into a guaranteed spurious
TimedOut (fail-closed -- the caller rolls back -- but wrong).

**After:** the terminal store rides the coordinator hold on both
arms: `Completed` is stored inside the `TLB_COORDINATOR` critical
section, then `drop(_serial)` releases. A terminal store can never
race a successor's publish again.

## F-TLB-2 -- torn (state, id, mask) handler reads across republish

**Before:** `handle_tlb_shootdown_ipi` read `REQUEST_STATE`,
`REQUEST_ID`, `REQUEST_TARGET_MASK` with no epoch guard. An IPI that
fired during a republish could assemble a torn pair -- new REQUEST_ID
with the predecessor's target mask -- and OR its own bit into a
successor's strict-equality ACKNOWLEDGED_MASK (poisoning completion
until timeout).

**After:** `PUBLISH_SEQ` is a publication seqlock. `drive_shootdown`
bumps it odd before writing the request fields and even once the
`Published` store lands. The handler snapshots the sequence, bails on
odd, re-reads it after sampling (state, id, mask), and re-verifies
the live-state gate before invalidating. A torn read now always
terminates in a bail -- never an ack.

## F-TLB-3 -- mid-loop send failure left the request Published

**Before:** the topology send arm ended in `?`: an IPI-send failure
propagated the error with `REQUEST_STATE` still `Published` -- a dead
request that every subsequent handler still treated as live.

**After:** the send arm catches the failure, stores
`ShootdownState::Faulted`, traces `TLB_FAULT`, then propagates the
error. Published never leaks on a dead request; `ShootdownState::
Faulted` (declared since the enum existed) is now produced.

## F-TLB-4 -- tracked/online bound mismatch

**Before:** `publish_pending_vspace`, `publish_active_vspace`,
`synchronize_current_vspace`, and `vspace_recorded_live` were bounded
by `MAX_TRACKED_CPUS` (=8) while the online send mask is
`MAX_ONLINE_TLB_CPUS` (=4). Slots 4..7 could record a PENDING that
was never targetable and pinned a root against `destroy_vspace`
forever.

**After:** all four paths are bounded at `MAX_ONLINE_TLB_CPUS`.
`MAX_TRACKED_CPUS` survives only as the array width (harmless slack,
fail-closed), matching the audit's narrower-heal option.

## F-TLB-5 -- set-only online mask + spin-count timeout

**Before:** `ONLINE_TLB_CPUS` was set-only (`fetch_or`, no clear) and
the remote-ack wait was a bare `for _ in 0..TLB_ACK_SPIN_LIMIT` loop:
a wedged AP poisoned every later unmap permanently, and "wedged" was
defined as a machine-speed iteration count, not a duration.

**After:** the wait is a TSC deadline (`TLB_ACK_DEADLINE_TSC` cycles
via `read_ordered_tsc`, ~150-250 ms; the spin count survives only as
a pathological-timekeeping backstop). On timeout every unacked target
is quarantined: `mark_tlb_cpu_offline` clears its bit in
`ONLINE_TLB_CPUS` (`fetch_and` -- the clear path the audit asked for)
and records it in `QUARANTINED_TLB_CPUS`. Its ACTIVE/PENDING records
deliberately stay -- a wedged CPU may still execute the root, so the
records remain the fail-closed evidence the destroy consult reads.
This is the CPU-loss transition a future hot-unplug path also calls.

## F-TLB-6 -- `ShootdownModel` diverged from production

**Before:** `acknowledge` gated on `WaitingForAcks` only (production
accepts Published|IpisSent|WaitingForAcks), rejected a re-fired ack
with `DuplicateAck` (production ORs idempotently), `ipis_sent`
collapsed the two real stores (IpisSent then WaitingForAcks),
`complete` carried no live-state gate, and `Faulted` was never
produced.

**After:** the model is a production twin. `ipis_sent` /
`waiting_for_acks` mirror the two stores; `acknowledge` accepts the
whole live window and re-fired acks OR idempotently; `complete` first
checks strict mask equality then requires the request still be live
(the coordinator hold makes that ordering atomic in production);
`fault` mirrors the send-failure store (Published only); `timeout`
stays gated on `WaitingForAcks` (only the wait loop can time out).
The four `r01d_tlb_*` host tests were re-aimed to drive the explicit
`waiting_for_acks` step and the idempotent duplicate (`Ok(())`).

## F-TLB-7 -- 256-entry `tlb_stale` sweep under the caller's PTE lock

**Before:** the completed vspace arm ran `mark_inactive_threads_stale`
-- a 256-entry `THREADS[i]` lock sweep -- while the caller's
`PAGE_TABLE_EDIT_LOCK` was held (the sweep itself already drops
`TLB_COORDINATOR` first for the THREADS -> coordinator AB-BA reason,
but the PTE hold still spanned it).

**After:** the sweep is deferred. `arm_stale_sweep` records
`pml4 | 1` into the 8-slot `PENDING_STALE_SWEEPS` ring; the publish
paths (`publish_pending_vspace`, `publish_active_vspace` -- every CR3
install and every syscall-entry re-sync, always outside both locks)
call `drain_stale_sweeps`, which sweeps-then-CAS-claims each armed
slot. The dispatch consult closes the arm..drain window: a thread is
force-flushed when `tlb_stale || stale_sweep_pending_for(root)` --
any dispatch of a not-yet-swept thread sees the armed slot and
reloads CR3 anyway, so the window is correctness-closed, not merely
narrowed. Ring bound: drains happen on every publish; a wrap can
drop a mark only after 8 back-to-back flushes with no intervening
publish anywhere -- unreachable under normal scheduling (documented
in the ring's comment).

## F-TLB-8 -- non-topology build indexed by raw APIC id

**Before:** with `r02b-i1-logical-topology` off, `current_cpu_index`
returned `current_apic_id() as usize` and the send loop did
`send_tlb_shootdown_ipi(cpu as u8)` -- a dense 0..3 APIC-id
assumption: a sparse-id platform indexed the 4-wide arrays out of
bounds or skipped targets entirely.

**After:** the non-topology build claims dense slots.
`APIC_TO_TLB_INDEX` (256-entry claim table) + `NEXT_TLB_CPU_INDEX`
allocate a slot at `register_online_cpu` (which now takes the raw
APIC id -- BSP claims slot 0, APs claim slots 1.. in boot order);
`apic_to_tlb_index` resolves it per call; `current_cpu_index` fails
closed on `usize::MAX` for an unregistered CPU; `TLB_INDEX_TO_APIC`
gives the send loop the real APIC id back. The topology build is
unchanged (logical ids were already dense). Callers updated:
`mm/mod.rs` (BSP passes `current_apic_id()`), `arch/x86_64/smp.rs`
(AP passes `current_apic_id()` -- the value the reconcile note always
saw).

## Gates

- `cargo test --lib r_fix_w25_tlb_liveness` -- 13/13 green.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean (both default and `--features pci-program`, the latter
  exercising the topology send arm + `LogicalCpuId` registration).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo test --lib r_audit_tlb_liveness` -- defect + verbatim +
  census/bookkeeping pins flip as expected-red (13 pass, 4 expected
  red: `defective_sites_verbatim_at_pin`, `census_re_derived_at_pin_point`,
  `lexical_recount`, `lane_records_admitted` -- the last two were
  already red at the integration tip from the component-parser rows).
- `rustfmt --edition 2021` on authored files; all lane files US-ASCII.

Verbatim tails: `kernel/logs/fix-tlb-liveness/` + sidecar
`kernel/logs/solo-integration/fix-tlb-liveness.cmd.txt`.
