# PLAN-PHASE11.md — Continuation: C2 priority-inheritance implementation (the ratified phase-11 contract), registry reply-failure hardening, R0.5/R2 documentation close-outs

Planner: architect-of-record (solo continuation) · Base: `16bbf77` (`hoplite/parion-f1e092d0`, phase10 10.7 closure)
Status: **RATIFIED by the architect-of-record, 2026-09-07** — implementation delegated to the implementing session per `WORKORDER-PHASE11.md` · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `16bbf77` (phase10 10.7 closure) | phase10-closure.cmd.txt; PLAN-PHASE10 verdict CLOSED |
| Phase 10 state | 10.1–10.7 all DONE (reply fastpath copyout-free by construction + slowpath reply-chain pairing at 7 sites + libveridian r15 discipline; ipc_copyout 3-thread reply-side fixture + SYS_SEND wake fix; C2 RATIFIED-AMENDED; ADR-0009 + D3a streaming + D3b vfs_server; closure) | PLAN-PHASE10.md sequencing |
| Gates at base | default + component-profile checks 0 errors; r01a-host 932/0/19; platform 1109/0; component 272+453/0; VFS 1186/0; shared 2/0; default TCG smoke PASS (registry alive at kill, 4487 lookups, zero forbidden; serial sha 56283d2f…) | kernel/logs/solo-integration/phase10-closure.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml — never change |
| Sandbox | provisioned (rustup pinned + QEMU 8.2.2 TCG + OVMF + mtools); `.hoplite/settings.json` — carried unchanged | 8.0 provisioning |
| Hypervisor in sandbox | QEMU/TCG ONLY. KVM gates stay HOST-GATED, no waiver | WORKORDER-PHASE7-5-6 landmines |

**Known-open ledger** (re-verified against `16bbf77` on 2026-09-07; none invented):

1. **The phase-11 PI contract** (C2 Ratification Record, checklist 7,
   `docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` — RATIFIED-AMENDED
   2026-09-07): (i) feature-gated `pi-inheritance` donation core
   (D1–D4, D6–D8) with bringup self-tests — donation established/removed,
   bounded chain depth, timeout purge, exit purge, migration carries the
   donation — and host facade tests for the pure recompute function only;
   (ii) the D5 delivery-order step under its own `pi-inheritance-order`
   gate with a dedicated ordering fixture (three waiters at distinct
   effective priorities: highest-effective-first proven, FIFO tie-break
   among equals proven), landing AFTER the core — under the donation-only
   gate every existing FIFO-order fixture must pass unchanged (the core
   is provably non-semantic for observable IPC ordering); (iii)
   default-profile enablement only after both, as its own ratified step;
   the default binary gains zero symbols until enablement.
2. **Registry server reply-failure fragility** (10.1 finding, recorded
   NOT fixed): the registry payload's server loop ENDS on a single failed
   REPLY_RECV (u64::MAX when the reply target is gone — a client
   exit/suspend mid-call). Pre-existing; the trigger is removed by the
   10.1 pairing + r15 fixes, but the fragility remains. The D3b provider
   thread tolerates failed receives from birth — the registry's own
   hardening is a userland step.
3. **D3 concurrency + bulk-data open question** (ADR-0009): the
   provider/vfs_server chunk protocol is single-client/single-requester
   by construction; multi-client service and zero-copy bulk data (the
   granted-frame pattern) are the recorded open question — a DESIGN item,
   not a defect.
4. **F-E3-3/4/5** (8.7 INFO findings): cross-backend entry-state
   harmonization and configure-time host-state capture — R0.5-doc items.
5. **R0.2B-I.3A-R2** — IMPLEMENTED, "formal close-out pending review"
   (RING0_ROADMAP; handoff
   `R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`).
6. **SYS_CALL/SYS_REPLY_RECV word-transfer parity** (R0.1B.3-recorded):
   their argument allocation does not provide the `SYS_SEND` extra-word
   pointer — a separate ABI-design gate, still without an ADR.
7. **I.3B multi-AP** — entry-gate review HOLD on the R2 baseline;
   multi-AP KVM runtime is host-gated.
8. **Host-gated (owner-side, no waiver)**: I.3B multi-AP KVM matrix,
   PS1 twin native run, multi-AMD-unit flush runtime, multi-AP exercise
   of the AUD-055 gate, VT-x launch runtime, D1/D2/D3a/D3b
   storage-profile runtime (the `[D2]`/`[D3]` markers; owner-side
   commands in the sidecars; cap-transfer copy-semantics inspection on
   the D3b run).

## Principles (carried; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default (ADR-0005); no ABI/wire change without a policy note in `shared`.
4. Lock order is law; never hold THREADS/CORE_QUEUES across VMM edits.
5. Never weaken/skip/delete a test. Regressions are added, never loosened.

## Track A — C2 PI donation core (contracted item (i); feature `pi-inheritance`)

**A1 (11.1) — Donation core implementation.**
What: exactly the ratified D1–D4/D6–D8 surface, all under the
`pi-inheritance` cargo feature — with the feature OFF the default binary
is symbol-identical to base (fields and logic `cfg`-gated; zero default
symbols is the contract):

- `Tcb` gains `effective_priority: u8` and
  `donated_by: Option<(donor_idx: usize, donor_effective: u8)>`
  (D1/D2 — base `priority` is never mutated; single-donor record,
  head-waiter-only).
- Donation establish/release at exactly the publish/pop events (D3):
  `push_send`/`push_recv_already_locked` publish time, delivery pops,
  timeout wake and queue purge releasing in the same critical path; C1
  typed errors untouched.
- Recompute at the closed event set (D4): `push_ready_back_inner` /
  migrate `DEST_INSERT` place by `effective_priority`; the
  budget-replenish site unchanged (D6 — priority only, the SchedContext
  stays the sole CPU-time authority); lifecycle purge on
  `delete_thread`/A3 exit/T2 dying for every record referencing the
  slot.
- Transitive propagation bounded by `MAX_DONATION_DEPTH = 4`; each hop
  re-derives the next link from `reply_thread` / the endpoint wait-queue
  head; depth overflow stops propagation (bounded staleness, no panic).
- D7 lock law: donation writes touch only the donor's and peer's
  `THREADS` locks inside the existing publish critical sections; no
  `CAP_SPACE` under queue locks; no locks across VMM edits.
- D8: donation state lives on the TCB; mailbox transit carries it;
  stale donations corrected at the next D4 event.
- Host facade tests (r01a-host pattern) cover ONLY the pure recompute
  function (max(base, donated), single-donor replace/release, depth
  bound) — the 8.3 precedent: no host seam exists for the scheduler, so
  runtime coverage is the bringup self-test (11.2).
- STOP-and-report if any donation site cannot be reached without
  violating the lock law or the closed event set.

Exit gate: default check 0 errors AND
`--features pi-inheritance,bringup-self-tests` check 0 errors; r01a /
platform / component suites green (incl. the new facade tests); TCG
default smoke unchanged; **identity fresh-vs-fresh zero delta** (the
feature is off by default — the default ELF must be identical).

**A2 (11.2) — Donation-core bringup self-test evidence.**
What: deterministic bringup self-tests under
`pi-inheritance,bringup-self-tests`, exercising real TCBs/endpoints the
R0.1C.2 way: (a) donation established — a low-priority server blocked
with a high-priority waiter donates, `effective_priority` and the
`donated_by` record verified; (b) donation removed on delivery/wake;
(c) bounded chain depth — a constructed H→S→T→… chain stops propagating
at hop 4, no panic; (d) timeout purge — a timed-out donor stops donating
in the same path, `SYS_ERR_IPC_TIMEOUT` untouched; (e) exit purge — a
dying/exited donor leaves no stale record; (f) migration carries the
donation (`DEST_INSERT` places by effective priority on the destination
queue). Serial markers per sub-test; a TCG `-smp` boot emits all markers
with zero forbidden markers.
Exit gate: the feature-profile boot reaches every marker; the same boot
with the feature OFF is unchanged; host suites green; identity zero
delta.

## Track B — C2 PI ordering (contracted item (ii); feature `pi-inheritance-order`)

**B1 (11.3) — D5 delivery-order change + ordering fixture.**
What: under `pi-inheritance-order` (implies `pi-inheritance`), the
endpoint DELIVERY choice — which waiter a server's REPLY_RECV/fastpath
serves next, and which receiver a sender wakes — selects by
`effective_priority` (highest first, FIFO tie-break among equals). The
wait queues stay FIFO-linked; only the selection changes. The dedicated
ordering fixture (bringup self-test or pinned component — the shape the
code honestly supports, decided in-step and recorded): three waiters at
distinct effective priorities on one endpoint observe
highest-effective-first delivery; two equal-effective waiters observe
FIFO. Markers `[PIO] highest-effective-first: PASS` and
`[PIO] fifo tie-break: PASS`. **Binding regression:** with the feature
OFF (and under the donation-only `pi-inheritance` gate) EVERY existing
FIFO-order fixture/smoke passes unchanged — the phase-10 IPC fixtures
included.
Exit gate: ordering-fixture markers under the feature; the full
pre-existing IPC fixture set green WITHOUT it; checks ×{default,
pi-inheritance, pi-inheritance+pi-inheritance-order} 0 errors; host
suites green; TCG default smoke unchanged; identity zero delta.

## Track C — userland hardening + documentation close-outs

**C1 (11.4) — Registry reply-failure hardening (userland).**
What: the registry payload's server loop stops ending on a single failed
REPLY_RECV — a `u64::MAX` / typed failure result from a vanished reply
target (client exit/suspend mid-call) is logged and the loop continues,
the D3b provider-thread discipline. Evidence: a scenario that honestly
produces a mid-call client death (an agent that CALLs the registry then
`SYS_PROCESS_EXIT`s before the reply — the A3 machinery already exists)
followed by a normal lookup still served; marker
`[REG] reply-failure tolerated: PASS`. STOP-and-report if the harness
cannot produce the mid-call exit honestly — no marker without evidence.
Exit gate: registry builds; the scenario boot shows the marker and the
registry alive afterwards; default TCG smoke PASS with the registry loop
intact at kill; host suites green; identity zero delta (payload change).

**C2 (11.5) — Doc close-outs (doc-only; no code, no gates change).**
(a) F-E3-3/4/5 dispositions written into HYPERVISOR_STATE.md (E3
section) and annotated in `R0_5_COMMON_VIRTUALIZATION_ABI.md` (document
stays UNRATIFIED) — which entry-state fields the common ABI harmonizes
vs. backend-private (§4 table), and the launch-time host-state
revalidation contract for `Vcpu::run`.
(b) R0.2B-I.3A-R2 formal close-out review: read the handoff against the
accepted evidence (host invariants 217/217, verifier 16/16, normative
boot matrix, fault matrix 8/8, r01c2 documented blocked) and write the
verdict into RING0_ROADMAP.md — CLOSED with review notes, or HOLD with
the specific missing evidence named. No status is left "pending review"
without a named reason.
Exit gate: doc diffs committed; no build/boot impact claimed.

## Track D — Closure

**D1 (11.6) — Phase-11 closure.**
Threat-model refresh (C2 moves to verified-boundaries with the
feature-gate state recorded — core + ordering landed under gates,
enablement still pending the architect's ratified step; the registry
hardening and the doc close-outs recorded); ledger complete; closing
report with landed steps, deviations, host-gated opens re-recorded
verbatim, and the enablement decision formally handed to the architect.
Exit gate: final check set (all three feature profiles) + full host
suites + default TCG smoke; evidence sidecar for every step.

## Sequencing

```
11.0  plan (this document; provisioning carried unchanged from 8.0)
11.1  A1  DONE — pi-inheritance donation core (kernel, feature-gated).
      kernel/src/sched/pi.rs holds the pure donation bookkeeping
      (single-donor record, MAX_DONATION_DEPTH=4, recompute/offer/release
      — host-facade-tested by 6 new r01a tests); Tcb carries
      effective_priority/donated_by/pi_donated_to/ready_pri under the
      feature; placement, lifecycle, endpoint publish/pop, slowpath
      pairing and both fastpaths hook donation at the closed D3 event
      set; budget model untouched (D6); lock law held (D7). Gates: both
      checks 0 errors; r01a 938/0/19, platform 1109/0, component
      272+453/0; default AND pi-inheritance TCG boots reach userspace
      with zero forbidden markers (the llm_agent SYS_RETYPE free=0 tail
      is pre-existing — identical tail in the 2026-09-05 reverify log);
      identity: symbol table + .text + .data byte-identical to base, the
      sole residual a 415-byte .rodata delta provably confined to
      panic::Location line constants — PASS at intent, deviation
      recorded. Evidence: kernel/logs/solo-integration/11.1-a1-pi-donation-core.cmd.txt
11.2  A2  DONE — donation-core bringup self-tests
      (kernel/src/sched/pi_selftest.rs, gated on
      pi-inheritance+bringup-self-tests): all six [PI] markers PASS in
      one TCG boot — donation established (real reply-wait publish),
      removed on delivery (real endpoint pop), chain bound at hop 4,
      timeout purge, exit purge, migration DEST_INSERT by effective
      priority; feature-OFF control boot unchanged, zero forbidden
      markers, identity unchanged from 11.1. Evidence:
      kernel/logs/solo-integration/11.2-a2-pi-bringup-tests.cmd.txt
11.3  B1  DONE — pi-inheritance-order delivery order: endpoint delivery
      selection picks the highest-effective-priority live waiter (FIFO
      tie-break), queues stay FIFO-linked; fastpath selection sites and
      all four pop paths honor ordering; donation edge keeps FIFO-head
      semantics. Ordering fixture: [PIO] highest-effective-first +
      fifo tie-break PASS in the order-profile TCG boot; donation-only
      and default profiles unchanged (host FIFO fixtures green, .text
      zero-delta). Evidence:
      kernel/logs/solo-integration/11.3-b1-pi-delivery-order.cmd.txt
11.4  C1  DONE — registry reply-failure hardening: the server loop now
      logs a failed REPLY_RECV (u64::MAX — reply target gone mid-call)
      and re-arms its receive instead of ending. Boot evidence: init's
      doomed-client fixture (managed thread + armed IPC deadline +
      priority-starved server) produced a real mid-call client death —
      [SYSCALL] SYS_REPLY_RECV reply-target failure, the registry's
      "reply-failure tolerated: re-arming receive" line, then a normal
      post-death lookup still served → [REG] reply-failure tolerated:
      PASS. Zero kernel diff. Evidence:
      kernel/logs/solo-integration/11.4-c1-registry-reply-failure.cmd.txt
11.5  C2  DONE — doc close-outs: F-E3-3/4/5 dispositions written into
      HYPERVISOR_STATE.md (E3) and R0_5_COMMON_VIRTUALIZATION_ABI.md §4
      (entry-state fields backend-private; launch-time host-state
      revalidation contract for Vcpu::run; doc stays UNRATIFIED);
      R0.2B-I.3A-R2 verdict written into RING0_ROADMAP.md + the handoff
      doc — CLOSED, all 13 criteria mapped in FINAL_AUDIT.txt, smp=1
      BspOnly and r01c2 documented-blocked named as residual openings.
      Evidence:
      kernel/logs/solo-integration/11.5-c2-doc-closeouts.cmd.txt
11.6  D1  DONE — closure: threat-model refresh (Phase 11 verified
      boundaries; C2 enablement recorded as pending the architect's
      ratified step), final gate set all-green (3 profiles check, host
      suites 938+1109+272+453+1186+2, default TCG smoke PASS with the
      hardened registry verified), closing report with deviations and
      host-gated opens re-recorded. Evidence:
      kernel/logs/solo-integration/phase11-closure.cmd.txt
```

Order rationale: A1/A2 land the ratified donation core first — it is the
contracted phase-11 item and the longest-lead kernel work; B1 follows
because the amendment binds the ordering change to land AFTER the core
under its own gate; C1 is independent userland and verifies against the
final kernel state in the same default smoke; C2 clears the two stale
documentation gates before closure; D closes.

## Architect decision points (recorded, not decided by this plan)

- **PI default-profile enablement** — contracted item (iii): its own
  ratified step, requested at 11.6 closure once (i) and (ii) carry boot
  evidence. NOT in this phase's scope.
- **R0.5 ABI ratification** — `R0_5_COMMON_VIRTUALIZATION_ABI.md`
  checklist; 11.5 only removes its stale doc items.
- **SYS_CALL/SYS_REPLY_RECV word-parity** — still without an ADR;
  candidate for a phase-12 design step (would be ADR-0010).
- **D3 multi-client / zero-copy bulk data** — ADR-0009 open question;
  candidate for a phase-12 design step.
- **I.3B entry** — remains HOLD; only fresh multi-AP KVM evidence moves it.

## Forbidden before the corresponding exits

- No `pi-inheritance`/`pi-inheritance-order` code reachable in the default
  profile — zero default symbols until enablement is ratified.
- No delivery-order change outside the `pi-inheritance-order` gate; under
  the donation-only gate every existing FIFO-order fixture passes
  unchanged.
- No budget donation/borrowing — the SchedContext stays the sole CPU-time
  authority (D6); depth beyond 4 stops propagation, never panics (D2/TLB-1).
- No donation write outside the donor/peer THREADS locks or the closed
  event set (D4/D7).
- No ABI/wire change without a policy note in `shared`; `effective_priority`
  stays kernel-internal (D9).
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No I.3B start (E1 verdict HOLD, host-gated).
- Toolchain pin and `sha2` `force-soft` are never changed to clear a gate.
- Never weaken a test; a fixture that cannot be built honestly is a
  STOP-and-report, not a marker without evidence.
- No sandbox substitute for host-gated runtime markers (WS4-CANON-1
  precedent).

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until a pass finds nothing;
gates per kernel-touching step (default `cargo check`, step profile
check, r01a-host from neutral CWD with
`RUST_MIN_STACK=16777216 --test-threads=1`, component + platform suites,
TCG boot smoke with fresh OVMF vars, default-identity sanity when
default-reachable code changed); evidence sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt`; PLAN-PHASE11.md
sequencing ledger updated in the same commit; publish to the
solo-integration line only (PR discipline unchanged; never touch
`phase5-reconciled` or `main`).
