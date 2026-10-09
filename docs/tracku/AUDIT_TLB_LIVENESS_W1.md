# AUDIT: TLB liveness bookkeeping state machine (w25-audit-tlb-liveness)

- **Lane:** `w25-audit-tlb-liveness`
- **Base:** `wave1/integration` @ `57d6da8c9cbc` (pin SHA `57d6da8c9`)
- **Scope:** the acknowledged-shootdown coordinator and its liveness records --
  `kernel/src/mm/tlb.rs` (986 lines), `kernel/src/mm/tlb_protocol.rs` (194),
  `kernel/src/mm/tlb_targets.rs` (70) -- the `ShootdownState` machine
  (Idle/Preparing/Published/IpisSent/WaitingForAcks/Completed/TimedOut/Faulted),
  the `ACTIVE_VSPACES`/`PENDING_VSPACES` per-CPU CR3 records,
  `ONLINE_TLB_CPUS`, `ACKNOWLEDGED_MASK`/`ACK_FOR_ID` epoch accounting, the
  per-TCB `tlb_stale` mark-and-sweep, and every consumer of that bookkeeping:
  IDT vector 251 (`arch/x86_64/idt.rs:229-237`), syscall-entry re-sync +
  fastpath pending publishes (`arch/x86_64/syscall.rs:477,752,1052,1305`),
  scheduler install + stale consume + migration gate
  (`sched/scheduler.rs:2231,5911-5919,1108,1161,3443,3877,4126`), all eight
  `mm/vmm.rs` flush callers + the destroy consult (`vmm.rs:2515`), AP
  registration (`arch/x86_64/smp.rs:1749,1933,2287`), BSP registration
  (`mm/mod.rs:44,52`), the ECAM shared-half flush (`pci/ecam.rs:345`), and the
  contract doc `docs/ring0/R0_1D_TLB_SHOOTDOWN_CONTRACT.md`.
- **Method:** static read-only line-by-line audit; mechanism chains only, no
  hypothesis-as-bug; `kernel/src/**` untouched.
- **Verdict:** `0C / 0M / 1m / 7n` -- the single-request protocol is sound:
  completion can never be forged (strict mask equality + `ACK_FOR_ID` +
  per-request id check in `acknowledge_local`), stale/duplicate acks are
  contained, and every defect found is fail-closed (availability loss, never a
  stale translation kept live). The live defect class is the non-atomic epoch
  handoff around `REQUEST_STATE`.

## Severity legend

| Code | Meaning |
| ---- | ------- |
| C | Critical: directly exploitable or corrupts security invariants on realistic input |
| M | Major: exploitable under plausible conditions, or a security gate that does not gate |
| m | Minor: latent defect, wrong-direction default, or reachable-on-valid-input misbehavior |
| n | Nit/record: dead code, drift surface, diagnostic honesty, or disclosed-by-design gaps |

---

## F-TLB-1 -- m: the post-release `Completed` store can clobber a successor request's live state

**Site:** `kernel/src/mm/tlb.rs:382-383` (vspace arm) and `:431-432` (shared
kernel arm) -- `drop(_serial);` immediately followed by
`REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);`.

**Mechanism chain:**

1. `TLB_COORDINATOR` serializes initiators only; the success arm releases the
   mutex *before* the `Completed` store so the per-TCB `tlb_stale` sweep
   (`mark_inactive_threads_stale`, :385) cannot close a THREADS ->
   TLB_COORDINATOR AB-BA cycle (documented at :378-381).
2. Because the store sits *outside* the critical section, it is unordered
   against the next initiator's entire prepare->publish sequence on another
   CPU: acquire of the mutex synchronizes with the unlock, not with a store
   that follows it.
3. If the previous initiator is preempted (any interrupt lands between
   `drop(_serial)` and the `Completed` store) the store can arrive
   arbitrarily late -- after a successor has already stored
   `Published`/`IpisSent`/`WaitingForAcks` for a *new* request id.
4. Every remote IPI handler then reads `Completed` -- not in the accepted set
   {Published, IpisSent, WaitingForAcks} (:541-549) -- and returns without
   invalidating or acknowledging. The successor's `target_mask` can never be
   satisfied: `acknowledged == target_mask && ACK_FOR_ID == id` (:506) fails
   forever and the coordinator returns `TimedOut` after `TLB_ACK_SPIN_LIMIT`.
5. The error is fail-closed: every `vmm.rs` caller rolls back
   (map_page/huge/gigantic journal restore, unmap `ShootdownFailed`), so a
   remote CPU can never keep a stale translation -- but real syscalls
   spuriously fail under back-to-back shootdown load.

**Failure sequence:** initiator A finishes request N, releases the lock, takes
a timer interrupt before the `Completed` store -> initiator B (another CPU)
acquires the coordinator, publishes request N+1, sends IPIs -> A's delayed
`Completed` lands, overwriting N+1's `Published` -> all remote handlers
early-return -> N+1 times out -> B's VMM op reports failure and rolls back.

**Fix direction:** gate the terminal store on the request still being current
(compare-exchange on `REQUEST_STATE` that skips the store when `REQUEST_ID`
has moved on), or move the `Completed` store back inside the critical section
and restructure the sweep so the THREADS pass runs after release but keyed on
a locally captured `pml4`/`id` (the sweep itself never touches REQUEST_*).

## F-TLB-2 -- n: torn (state, id, mask) reads let a stale handler poison a successor's ack mask

**Sites:** `handle_tlb_shootdown_ipi` `tlb.rs:541-576`,
`acknowledge_local` `:596-609`.

**Mechanism chain:**

1. The handler gates once on `REQUEST_STATE` (:541) -- say it reads
   `WaitingForAcks` belonging to request N -- then is preempted (an IPI
   handler can still be preempted by NMI/other interrupts, or simply delayed
   on entry).
2. Request N terminates, the coordinator is released, and a successor
   publishes request N+1: `REQUEST_ID` (:453), then `REQUEST_TARGET_MASK`
   (:459), then `Published` (:470).
3. The delayed handler resumes and reads `REQUEST_ID` -> N+1, but its
   `REQUEST_TARGET_MASK` read can still observe N's mask -- the field stores
   are Relaxed and individually atomic, so the (id, mask) pair it assembles
   can straddle the republish window.
4. If the stale mask contains this CPU but N+1's real mask does not,
   `acknowledge_local` still passes both of its checks (`REQUEST_ID == id`
   matches N+1; `target_mask & bit` matches the *stale* argument) and sets
   this CPU's bit in N+1's `ACKNOWLEDGED_MASK`.
5. The completion test is strict equality -- the extra bit is a permanent
   superset, so N+1 can never complete and times out. Fail-closed again:
   stray bits can only *break* equality, never forge it (every real target
   bit still requires that CPU to run the handler).

The same interleaving with a consistent (id=N+1, mask=N+1) pair is the
desired behavior -- a late handler that actually reloads CR3 legitimately
acks. The defect is only the unguarded multi-load assembly across an epoch
boundary; note `acknowledge_local` re-checks `REQUEST_ID` but does not
re-check `REQUEST_TARGET_MASK`, so a handler that read a *stale* mask is not
filtered by the authoritative one.

**Fix direction:** snapshot `(REQUEST_ID, REQUEST_TARGET_MASK)` under one
consistent epoch -- e.g. read `REQUEST_ID` last and re-verify the state gate
after the mask read, or pack id+mask so the handler can re-derive that both
belong to the same publish.

## F-TLB-3 -- n: a mid-loop IPI send failure aborts with `REQUEST_STATE` left non-terminal

**Site:** `tlb.rs:483` -- `unsafe { send_tlb_shootdown_ipi(logical) }?;`
returns `Err` out of `drive_shootdown` with `REQUEST_STATE` still `Published`
and `ACKNOWLEDGED_MASK` partially populated.

The aborted request remains handler-acceptable until the next `prepare`
overwrites the fields: any remote handler that fires late sees `Published`,
reads the dead request's id/mask, invalidates, and acks into a mask nobody
will ever consume (the coordinator already returned `Err`, skipping both the
`TimedOut` store at :513 and the `Completed` store). No trace, no terminal
state, and -- combined with F-TLB-1's window -- one more racing store shape.
Bounded entirely: the next prepare zeroes the mask and republishes; and
`send` failure requires a target that cannot be resolved, i.e. it is
reachable today only via a wedged AP (see F-TLB-5).

**Fix direction:** store `TimedOut` (or a `Faulted` -- the variant exists
unused at `tlb_protocol.rs:20`) before returning the send error, so the
bookkeeping always terminates a published request.

## F-TLB-4 -- n: the 8-slot registry / 4-CPU mask bound mismatch

**Sites:** `tlb_targets.rs:4` `MAX_TRACKED_CPUS = 8` vs `tlb.rs:21`
`MAX_ONLINE_TLB_CPUS = 4`; `cpu_bit` rejects `cpu >= 4` (:622-624) and so does
registration (:207-208), while `publish_pending_vspace`/`publish_active_vspace`
bound their writes at `cpu < MAX_TRACKED_CPUS` (8) (:235,:242) and
`vspace_recorded_live` scans all 8 slots (:273).

Two consequences, both latent today: (a) slots 4..7 of the ACTIVE/PENDING
arrays can be stamped by `publish_*` but can never be registered online, never
targeted by a shootdown (`for cpu in 0..MAX_ONLINE_TLB_CPUS`, :357), and never
acked -- a stamped PENDING in the dead range makes `vspace_recorded_live`
answer `true` forever for that root (destroy permanently refused); (b) under
`not(r02b-i1-logical-topology)` `current_cpu_index()` is the *raw* APIC id
(:202-204) and the send loop IPIs `cpu as u8` (:488), so a platform with
non-dense APIC ids >= 4 either refuses registration (`UnsupportedCpu`) or
silently parks liveness records in the dead slots. `try_fastpath_lookup`
already carries the same defensive `cpu >= 4` fallback (`syscall.rs:473-476`)
-- the bound asymmetry is documented nowhere.

**Fix direction:** bound `publish_*` and the live-scan at `MAX_ONLINE_TLB_CPUS`
(the authoritative online set), or make the tracker width derive from the same
constant so the write/read/ack bounds cannot drift.

## F-TLB-5 -- n: the online mask is set-only, and the timeout is a spin count, not a clock

**Sites:** `ONLINE_TLB_CPUS` `tlb.rs:78`; only writer
`register_online_cpu_index` :211 (`fetch_or`) -- no clear exists anywhere.
`TLB_ACK_SPIN_LIMIT = 2_000_000` :24.

The liveness set can only grow: a CPU that wedges, is hot-removed, or is
otherwise lost keeps its bit forever, and every later shootdown (it remains in
`cr3_shootdown_targets`/`shared_kernel_shootdown_targets` via `online_mask`)
times out against it -- first unmap after an AP loss fails, and so does every
subsequent one, fail-closed but permanent. Secondarily, the timeout is a
fixed iteration count: a *slow but alive* target (paused mid-IPI-entry, or on
a host with coalesced delivery) reads as wedged at a machine-dependent wall
time that shrinks as cores get faster -- the timeout contract is calibrated to
no clock at all.

**Fix direction:** record (or wire) a CPU-loss transition that clears the bit
and removes the CPU from future target masks; convert the spin bound to a
TSC/deadline-based timeout so "wedged" means a duration, not a count.

## F-TLB-6 -- n: the protocol model is a spec mirror, not a checkable twin of production

**Sites:** `tlb_protocol.rs` `ShootdownModel` vs `tlb.rs` handler/coordinator.

The module doc (:3-5) presents the model as the deterministic state machine
the kernel "mirrors ... with atomics", but the two semantics already disagree:

- model `acknowledge` accepts only `WaitingForAcks` (:136); the real handler
  deliberately acks during `Published` and `IpisSent` too (:542-544) --
  required for liveness (an IPI can arrive before the send loop finishes);
- model rejects `DuplicateAck` (:146-148); production silently ORs
  duplicates (:601) -- correct there, because a handler may be invoked more
  than once per request (the r01d fixture verifies containment, not absence);
- model `ipis_sent` collapses `IpisSent -> WaitingForAcks` in one step
  (:129-130), so `IpisSent` is externally unreachable in the model;
- `complete` lacks the `WaitingForAcks` gate `timeout` has (:153-161);
- `Faulted` (:20) is never stored anywhere.

The model cannot simulate a production trace (every real run takes a path the
model rejects), so it documents intent rather than checking the live machine.

## F-TLB-7 -- n: `mark_inactive_threads_stale` sweeps 256 TCBs under per-entry locks while the PTE edit lock is held

**Site:** `tlb.rs:611-620` -- called at :385 after every successful vspace
shootdown; the caller's `PAGE_TABLE_EDIT_LOCK` (e.g. `vmm.rs:1128`) is still
held.

`MAX_THREADS` is 256 (`scheduler.rs:27`): every acknowledged vspace shootdown
takes up to 256 sequential `THREADS[idx]` lock acquisitions on the initiator,
inside the caller's page-table edit hold -- so a burst of unmaps serializes
the sweep behind whatever else holds the edit lock, and the sweep itself can
wait on an entry held elsewhere. The mark is conservative in both directions:
it skips `Running` entries (their CPU was a shootdown target or installs a
fresh CR3) and marks any non-Running thread whose `vspace_root` matches, even
one that never ran -- costing at most one extra CR3 write on next dispatch
(`tlb_stale.swap` -> `force_tlb_flush`, scheduler.rs:2231 + :5914). Latency
amplification, not a correctness defect.

## F-TLB-8 -- n: non-topology mode indexes the tracker by raw APIC id

**Sites:** `tlb.rs:202-204` (`current_cpu_index` = `current_apic_id()`),
the send loop's `send_tlb_shootdown_ipi(cpu as u8)` (:488),
`register_online_cpu` (:228).

With `r02b-i1-logical-topology` off, fixed array indices *are* raw APIC ids:
the liveness bookkeeping silently assumes APIC ids are the dense range 0..3.
Hardware that enumerates 0/1/2/4 or remaps the BSP either fails registration
(`cpu_bit`/`cpu >= 4` -> `UnsupportedCpu`, fail-closed) or -- for ids in
4..7 via `publish_*` -- parks records in the dead slots of F-TLB-4.
Conditional on the feature-off build; the topology path resolves ids through
`apic_to_logical` and is unaffected.

---

## Honest negatives (verified clean)

| # | Check | Result |
| - | ----- | ------ |
| HN-1 | Can a stale ack *forge* completion? | No -- completion is `acknowledged == target_mask` (strict equality, :506) + `ACK_FOR_ID == id`; `acknowledge_local` requires `REQUEST_ID == id` and a bit in the passed mask. Only real targets that ran the CR3 reload can set bits; stray bits only ever produce timeout (fail-closed). |
| HN-2 | Stale IPI containment | `handle_tlb_shootdown_ipi` early-returns on any state outside {Published, IpisSent, WaitingForAcks}; a pre-timeout handler re-reading ids sees the current request only. The r01d fixture asserts `R01D_TEST_STALE_IPIS != 0` after an out-of-band send (:822-825). |
| HN-3 | Duplicate acks | Idempotent `fetch_or` of the same bit; the fixture drives a duplicate and asserts containment (:797-803). |
| HN-4 | Pending/active publish coverage of the CR3-switch window | Every install path stamps PENDING before the write and ACTIVE after -- fastpath arms `syscall.rs:752,1052,1305`, scheduler `:5911/:5919`; any residual skew is re-synced from the real CR3 at every syscall entry (`synchronize_current_vspace`, :477). The union can never read a vspace as absent while a CPU is between install and record. |
| HN-5 | Same-root fastpath resume bypassing `tlb_stale` | The fastpath writes CR3 unconditionally (`syscall.rs:231-232`, `mov cr3, rax`) -- no same-root skip exists, so no resume path can keep stale entries. PCID is not used (only referenced in VMX tables, never enabled). |
| HN-6 | Destroy consult | `vspace_recorded_live` reads ACTIVE|PENDING across all tracked slots; a stale PENDING answers `true` -- fail-closed for destroy (documented F-MM-1-1, `vmm.rs:2510-2518`). |
| HN-7 | Ids | `next_nonzero_id` loops on `u64` wrap so ids are unique and nonzero; `REQUEST_GENERATION` duplicates the id (observability only). |
| HN-8 | Lock discipline | `TLB_COORDINATOR` serializes initiators only; IPI handlers take no lock; the THREADS sweep runs *after* coordinator release, closing the AB-BA the comment describes; EOI follows the handler (`idt.rs:229-237`). |
| HN-9 | `pages.is_empty()` fast path | Returns `Ok` before touching bookkeeping on both public entry points (:335-337,:406-408). |
| HN-10 | Timeout fixture | `run_r01d_timeout_smoke` proves a withheld ack yields `TimedOut` with the target/ack masks intact and halts rather than resuming with unproven revocation (:938-961). |
| HN-11 | Kernel-half sweep | `flush_kernel_mappings_batched` targets all online CPUs (shared upper-half) and needs no `tlb_stale` sweep because direct-map entries are non-global and flush on every CR3 switch (:392-401 comment verified against the flag set -- no Global bit is set on kernel-half PTEs). |
| HN-12 | `pages` bound | `REQUEST_PAGE_COUNT` records `pages.len()` and the handler ignores the list (full CR3 reload) -- an over-long batch is observability loss only, no bounds hazard. |

## Coverage / limitations

Deep walk (every line read): `kernel/src/mm/tlb.rs` (986), `tlb_protocol.rs`
(194), `tlb_targets.rs` (70) -- 3 files, 1,250 lines; contract doc
`docs/ring0/R0_1D_TLB_SHOOTDOWN_CONTRACT.md` (103). Consumer sites enumerated
and read at site: `mm/vmm.rs` (8 flush callers + destroy consult +
retry path), `arch/x86_64/syscall.rs` (sync + 3 pending publishes + fastpath
CR3 asm), `arch/x86_64/idt.rs` (vector 251 arm + EOI), `sched/scheduler.rs`
(`tlb_stale` consume, install publish pair, `online_cpus_mask` gates),
`arch/x86_64/smp.rs` (3 registrations + PULL_TASK wake), `mm/mod.rs` (BSP
registration), `pci/ecam.rs` (shared-half flush), `cap/space.rs` (destroy
comment), `syscall/telemetry.rs` (mask read), `main.rs` (status reads).

Not covered: the `r01d-*`/`r01e-*` feature-gated fixture bodies beyond their
containment semantics (they are test-only and were audited for what they
assert, not fuzzed), the VMX/SVM guest-side TLB invalidations (INVPCID /
guest address spaces are a separate surface), and hardware behavior of the
LAPIC under load (static audit cannot bound real IPI delivery latency --
see F-TLB-5).

## Recommended fix order

1. **F-TLB-1** (m) -- make the terminal store epoch-guarded (or re-enter the
   coordinator): the clobber is the only reachable mechanism that turns a
   healthy shootdown into a failure without a stuck CPU.
2. **F-TLB-2** (n) -- consistent epoch snapshot in the handler so a straddling
   IPI can never set a bit outside the current mask.
3. **F-TLB-3** (n) -- terminate the request on send failure (`Faulted` exists
   unused).
4. **F-TLB-4** (n) -- unify the tracker/online bounds so the write, scan, and
   ack sides share one constant.
5. **F-TLB-5** (n) -- offline/quarantine transition + clock-based timeout.
6. **F-TLB-6** (n) -- either tighten the model to production semantics or mark
   it as documentation.
7. **F-TLB-7** (n) -- hoist the sweep out of the caller's PTE edit hold or
   bound the per-entry cost.
8. **F-TLB-8** (n) -- conditional record; resolve only if a non-topology build
   is revived on non-dense hardware.

## Gates

- `rustfmt --edition 2021` on authored files: clean.
- Pin module: `r_audit_tlb_liveness` -- see `kernel/tests/r01a-host/src/`.
- `kernel/src/**`: untouched (audit-only contract honored).
