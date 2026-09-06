# PLAN-PHASE8.md — Continuation: switch-window integrity, IOMMU/DMA fail-closed, PI design, consolidation leftovers

Planner: architect-of-record (solo) · Base: `e34950b` (`solo-integration`, phase7 7.6 follow-up: work-order gaps closed)
Status: RATIFIED by author · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `e34950b1f9e46e9cc9881a60f7e3b4d07d63d423` | origin/solo-integration head; PLAN-PHASE7.md sequencing 7.0–7.6 all DONE |
| Phase 7 state | 7.0 A0, 7.1 Phase-6 S3–S7, 7.2 A1+A2, 7.3 A3, 7.4 C1+C3, 7.5 D1, 7.6 E1+E2+F4+F5 — all complete; E1 verdict HOLD (host-gated) | PLAN-PHASE7.md; kernel/logs/solo-integration/*.cmd.txt |
| Gates at base | reverify set: target builds, r01a-host 931/0/19, component 271+453/0, platform adapters 1109/0, TCG smoke, identity zero-delta | kernel/logs/solo-integration/reverify-*.cmd.txt, followup-component-platform.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` (+ `rust-src`, `llvm-tools-preview`) | rust-toolchain.toml — never change |
| Environment | fresh sandbox requires provisioning: rustup + pinned toolchain, `qemu-system-x86`, `ovmf`, `mtools` | this phase records them in `.hoplite/settings.json` setup |
| Sandbox hypervisor | QEMU/TCG ONLY (no KVM, no invtsc). KVM gates stay HOST-GATED: run-by-owner, no waiver, STOP-and-report | WORKORDER-PHASE7-5-6.md §0 landmines |

**Known-open ledger** (each re-verified against `e34950b` on 2026-09-06; none invented):

1. **AUD-055** — `kernel/src/sched/scheduler.rs`: `reschedule_current_inner` marks the OLD
   thread `Ready` and enqueues it before `execute_switch`/`switch_to` saves its register
   context. A racing cap'd `TCB_DELETE` on another CPU can free the slot mid-save
   (use-after-free of `switch_ctx`). The NEW side is protected (`Running` set under lock
   in `do_switch_inner`); only the old side is exposed.
2. **AUD-050** — `kernel/src/platform/broker/authority.rs`: `authorize` accepts an
   empty requested permission set (`DmaPermissions::PROHIBITED`): the empty set is a
   subset of every allowed range, so a zero-permission request authorizes. Canonical
   callers (D1) pass real R|W; the surface must still fail closed.
3. **AUD-047** — `kernel/src/iommu/amd_vi.rs`: `flush_domain` returns `Ok(())` from
   inside the per-unit completion poll, so only the FIRST AMD unit is invalidated;
   later AMD units keep a stale IOTLB. Single-unit in all current boots; not fixed.
4. **C2 priority inheritance** — design-only, not ratified, not implemented
   (`docs/ring0/THREAT_MODEL.md` known-open). PLAN-PHASE7 forbids implementation
   before ratification; the design doc does not exist yet.
5. **F1 slot-constants centralization** — the CPTR slot layout lives init-side
   (`init/src/runtime.rs` and peers), duplicated between producer and consumers;
   ADR-0005 follow-up is to centralize into `veridian-shared` with a policy note.
6. **F2 loader agent-kind parameter** — `init` spawn paths still gate agent
   provisioning on safetensors presence (implicit agent-kind test); replace with an
   explicit agent-kind parameter (PLAN-PHASE7 ledger #5).
7. **E3 hypervisor launch/configure descriptor-state audit** — the last low-priority
   pass over the VMX/SVM launch + guest-descriptor configure paths
   (PLAN-PHASE7 Track E listed E3; 7.6 delivered E1+E2 only).
8. **Host-gated (owner-side, no waiver)** — I.3B multi-AP KVM runtime matrix
   (WS4-CANON-1 23/23 + `[R01S] alloc storm` T1 verdict), PS1 twin native run.
   Listed in every step's report; never attempted in-sandbox.

## Principles (carried from Phase 7; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default; authority only by explicit, revocable grant (ADR-0005).
4. No ABI/wire change without a policy note in `shared` (pre-R0.12 discipline).
5. Lock order is law: CAP_SPACE→CDT; CAP_SPACE→THREADS; never hold THREADS/CORE_QUEUES across VMM edits; never CAP_SPACE under CORE_QUEUES (TLB-2 rule).
6. Reclaim strictly after acknowledged TLB shootdown (R0.1D).
7. Never weaken/skip/delete a test to make a gate pass. Fix causes.

## Track A — Scheduler integrity (AUD-055 + C2 design)

**A1 (8.3) — Close the old-side switch-out window (AUD-055).**
What: a thread must not be deletable between its Ready-enqueue and the completion
of its context save. Two candidate shapes, decided by in-step design review before
any edit: (a) defer the old thread's Ready-enqueue until after `switch_to` has
saved its context (queue-lock ordering must be preserved — the enqueue happens
today under the CORE_QUEUES lock in `reschedule_current_inner`), or (b) mark the
outgoing TCB with an explicit switch-out-pending state that `delete_thread`
preflight refuses (mirrors the `Running` protection already on the new side),
cleared after the save. The chosen shape is recorded as an ADR line.
Exit gate: `cargo check` default; r01a-host full suite green (new regression
covers the window); TCG boot smoke with full payload function (default profile);
default-identity sanity (fresh-vs-fresh, zero new symbols — this is core
scheduler, but no new public ABI).

**A2 (8.4) — C2 priority inheritance: DESIGN DOC ONLY.**
What: `docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` — interaction with
`SchedContext` budgets and the fixed 4-queue topology; donation/inheritance
rules for BlockedOnSend/BlockedOnReceive chains; interaction with IPC timeouts
(C1, 7.4); bounded bookkeeping; explicit ratification checklist; UNRATIFIED
marking. No scheduler code changes in this step.
Exit gate: doc review pass finds nothing; threat-model gap list updated to point
at the doc; no build or boot impact.

## Track B — IOMMU/DMA fail-closed (AUD-050, AUD-047)

**B1 (8.1) — Zero-permission authorization fails closed (AUD-050).**
What: `DmaDomainAuthority::authorize` rejects an empty requested permission set
(`DmaPermissions::PROHIBITED`) with `IntegrationError::PermissionDenied` before
the range walk. Audit every caller (`iommu/domain.rs::authorize_mapping`,
`virtio/handoff.rs::authorize_range`, broker glue) to confirm no canonical path
requests zero permissions.
Exit gate: `cargo check` default + `iommu-program` profile; r01a-host green with a
new regression (`authorize` with PROHIBITED → PermissionDenied, both buffer
kinds); platform-adapters and component suites unchanged-green; TCG default boot
smoke unchanged (D1 driver still passes R|W).

**B2 (8.2) — AMD multi-unit IOTLB flush (AUD-047).**
What: `flush_domain` invalidates EVERY AMD unit: the per-unit completion poll
`break`s on completion instead of returning, and the function returns `Ok(())`
only after all units; a per-unit timeout still fails with `HardwareTimeout`.
Exit gate: `cargo check` with `iommu-program`; r01a-host green (regression covers
multi-unit iteration if a host seam exists, else an exhaustive-loop code-review
note in the evidence sidecar); TCG smoke unchanged.

## Track C — Consolidation leftovers (F1, F2, E3)

**C1 (8.5) — Slot-constants → veridian-shared (F1, ADR-0005 follow-up).**
What: the CPTR slot layout constants move to `veridian-shared` (new module or
extend the ABI module) with a policy note; init/loader/agents consume the shared
constants. No numeric changes — the values are frozen as-is.
Exit gate: `cargo check` default; init payload builds; host suites green; TCG
default boot smoke unchanged; policy note present in `shared`.

**C2 (8.6) — Loader agent-kind parameter (F2).**
What: `spawn_agent`/loader provisioning takes an explicit `AgentKind`
(registry/llm/vision) parameter instead of inferring from safetensors presence;
the safetensors map stays a per-kind data input, not a kind test.
Exit gate: `cargo check` default; init build; TCG boot smoke with the agent
pipeline functioning as before; no implicit-kind behavior left behind.

**C3 (8.7) — Hypervisor launch/configure descriptor-state audit (E3).**
What: one bounded audit pass over VMX `launch`/configure and SVM
`launch_linux_guest_smoke`/configure paths for guest-descriptor state handling
(GPR/CR/segment/descriptor tables at entry and exit), findings recorded in
`docs/ring0/HYPERVISOR_STATE.md` (dated section) with severity and follow-ups.
Fixes land ONLY for verified fail-closed violations; anything else stays recorded.
Exit gate: audit doc section committed; if code changes, `vmx`/`svm` feature
builds + TCG smoke for the touched profile; host suites green.

## Track D — Closure

**D1 (8.8) — Phase-8 closure.**
What: threat-model refresh (move closed items into the verified-boundary table,
keep genuinely-open ones listed); PLAN-PHASE8.md sequencing ledger complete;
closing report lists landed steps, host-gated opens, deviations.
Exit gate: final `cargo check` set + full host suites + default TCG smoke;
`.cmd.txt` evidence for every step; ledger current.

## Sequencing

```
8.1  B1  AUD-050 zero-permission authorize fail-closed ← DONE 2026-09-06
         `DmaDomainAuthority::authorize` now rejects a zero-permission request
         (`DmaPermissions::PROHIBITED`) with `PermissionDenied` before the range
         walk. The empty set is a subset of every allowed range, so the previous
         code authorized no-access requests against any grant — reachable from
         ring 3 through the raw permission bits of the DMA-map syscall surface.
         `add_range` already rejected PROHIBITED; the symmetry is restored.
         Regression in r01a-host (production module by #[path]) covers both
         backing classes. Gates: default + `iommu-program` checks rc=0; r01a-host
         932/0/19 (+1 new regression); platform adapters 1109/0; component
         271+453/0; TCG default boot smoke unchanged (BootInfo/PMM/SCHED markers,
         agents + registry IPC alive at the external-timeout kill, zero forbidden
         markers); default identity fresh-vs-fresh 2782/2782 symbols, zero diff.
         Evidence: kernel/logs/solo-integration/b1-aud050-zeroperm.cmd.txt.
8.2  B2  AUD-047 AMD multi-unit IOTLB flush       ← DONE 2026-09-06
         `amd_vi::flush_domain` returned `Ok(())` from inside the per-unit
         completion poll, so only the FIRST AMD unit was invalidated (later
         units kept a stale IOTLB; never bit because all current boots are
         single-unit). Fix: the poll `break`s on completion, per-unit poll
         exhaustion fails closed with `HardwareTimeout`, and `Ok(())` returns
         only after EVERY AMD unit — the same loop shape as
         `intel_vtd::flush_domain`. No host seam exists for the hardware module
         (the plan-anticipated case): evidence is the full-function re-read, an
         in-loop early-return scan of amd_vi.rs (none besides the new fail-closed
         timeout), and the structure comparison. Gates: default + iommu-program
         checks rc=0; r01a-host 932/0/19 unchanged; TCG iommu-program smoke green
         on BOTH backends — intel (runner defaults) and amd (IVRS parse, unit
         discovery, table preparation, dry-run TE-gated program, domain
         authorization, broker provisioning, zero forbidden markers). Multi-unit
         runtime is host-gated by definition (QEMU exposes one IVHD unit).
         Evidence: kernel/logs/solo-integration/b2-aud047-amd-multiunit-flush.cmd.txt.
8.3  A1  AUD-055 old-side switch-out window   ← DONE 2026-09-06
         Chosen shape (ADR-0007): `Tcb::switch_out_pending: Option<u8>` set
         at the single choke point (do_switch_inner, same critical section
         that moves q.current), cleared only by the owning cpu strictly
         after its switch_to (migration stale-clear race closed by the cpu
         id in the flag). delete_thread fails closed on
         `switch_out_pending.is_some() || q.current == self` (preflight
         before the T2 dying mark; authoritative gate under both locks);
         a refused delete undoes the dying mark — also fixing the
         pre-existing Running-refusal poison. Rejected: deferred enqueue
         (breaks queue-lock discipline) and a cpu-less bool (stale-clear
         race). Deviation recorded: no host seam exists for the scheduler
         (r01a uses facades), so the regression is a deterministic
         bringup self-test, not an r01a-host test. Gates: default +
         bringup checks rc=0; r01a-host 932/0/19 unchanged; TCG smokes
         green on BOTH profiles — bringup-self-tests (`[A055] delete
         switch-out refusal: PASS refused unpoisoned cleaned`, A1/A2
         conservation intact, agents + registry alive) and default (full
         payload, every context switch exercises the change); identity
         fresh-vs-fresh 2782/2782 names, zero diff (addresses shifted
         with the Tcb growth, sizes +1112). Evidence:
         kernel/logs/solo-integration/a1-aud055-switchout-window.cmd.txt;
         design in docs/ring0/decisions/ADR-0007-SWITCH-OUT-DELETE-WINDOW.md.
8.4  A2  C2 PI design doc                    ← DONE 2026-09-06
         `docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` written as
         design-only, UNRATIFIED, source-anchored to the real structures
         (SchedContext budgets, 256-level queues, endpoint FIFO wait
         queues, reply_thread chains, C1 timeout purge, A3/AUD-055
         interplay). Design: effective-priority donation with a single
         bounded donor record (depth 4), recompute at a closed event set,
         priority-only transfer under MCS budget discipline (no budget
         borrowing), delivery-order change called out as the observable
         semantics item, and a 7-point ratification checklist. The
         threat-model gap list now points at the doc. No code, build, or
         boot impact (doc-only step, per the Forbidden list).
8.5  C1  F1 slot-constants → veridian-shared ← DONE 2026-09-06
         `shared/src/slot_layout.rs` is the single source of truth for the
         two CROSS-CRATE slot contracts, values frozen: the bootstrap root
         layout (kernel `ROOT_*` + init `CPTR_BOOTSTRAP_UNTYPED`/
         `CPTR_FRAME_UNTYPED`/`CPTR_POLICY_CAP` — including the two literal
         MMIO slot-20 inserts — now bound to `BOOTSTRAP_ROOT_*`) and the
         child CSpace layout (`CHILD_CSPACE_*` moved from
         libveridian/src/types.rs, re-exported by libveridian so all 8
         consumer crates keep their import paths; zero consumer edits).
         Policy note in-module (pre-R0.12). Scope recorded: init-private
         test/service slots stay in init — they are not cross-crate ABI.
         r01a-host includes the REAL module by path (no sync facade).
         Gates: kernel default + component-manifest checks 0 errors; all six
         payload crates check 0 errors; r01a-host 932/0/19, platform 1109/0,
         component 271+453/0; TCG default smoke with full payload unchanged
         (BootInfo/PMM/SCHED markers, all three agents spawned and
         validated, registry IPC alive at kill, zero forbidden markers);
         identity fresh-vs-fresh 2782/2782 names, zero diff (+16 bytes).
         Evidence: kernel/logs/solo-integration/c1-f1-slotlayout-shared.cmd.txt.
8.6  C2  F2 loader agent-kind parameter    ← DONE 2026-09-06
         `AgentKind { Registry, Llm, Vision }` is an explicit `spawn_agent`
         parameter; the three implicit kind tests are gone — `is_registry`
         (endpoint rights + heap-grant gate), `safetensors_data.is_some()`
         (the brittle worker-provisioning gate), and `agent_idx == 1` (heap
         size pick). Kind decides what is provisioned; the safetensors
         Option stays a per-kind data input (LLM without weights now still
         gets workers — the silent coupling is gone); agent_idx remains
         only for slot arithmetic. Audit: rg over init/src shows zero
         implicit-kind matches. Gates: init check rc=0 (kernel untouched);
         TCG default smoke with the agent pipeline identical to base —
         `[llm_agent] SMP workers online: 3`, f32 + SMP f32 validation OK,
         vision booted, registry IPC alive at kill, zero forbidden markers.
         Evidence: kernel/logs/solo-integration/c2-f2-agent-kind.cmd.txt.
8.7  C3  E3 hypervisor launch/configure descriptor audit ← DONE 2026-09-06
         Bounded audit over the VMX/SVM launch+configure+exit paths
         (guest/segment/descriptor/GPR/CR state at entry and exit).
         Verdict: ZERO fail-closed violations; five findings recorded in
         docs/ring0/HYPERVISOR_STATE.md (dated E3 section): F-E3-1 VMX
         host TR base hardcoded to CPU0 (latent, AP-only), F-E3-2 VM-exit
         preserves neither host RFLAGS nor IA32_KERNEL_GS_BASE (masked
         today — bringup-only launches; a binding requirement for the
         R0.5 ABI launch-from-running-system), F-E3-3/F-E3-4 cosmetic
         cross-backend entry-state divergences (R0.5 harmonization), F-E3-5
         VMX host state captured at configure time (revalidate at launch
         for R0.5). One suspected defect (real-mode VMX Linux entry) was
         DISPROVEN against the actual CR0 computation — recorded as
         verified-correct. Gates (no code change; hygiene): `hypervisor`
         and `hypervisor-linux-smoke` checks 0 errors. Evidence:
         kernel/logs/solo-integration/c3-e3-hypervisor-descriptor-audit.cmd.txt.
8.8  D1  closure: threat model + ledger + report ← DONE 2026-09-06
         Threat model: new "Phase 8 verified boundaries (2026-09-06)" table
         (B1, B2, A1, F1, F2, E3 with evidence pointers); known-open list
         refreshed — AUD-050/047/055 moved out (fixed+verified), C2 and
         I.3B remain, F-E3-1..F-E3-5 recorded. Final gates: kernel checks
         ×4 profiles 0 errors; r01a-host 932/0/19; platform adapters
         1109/0; component 271+453/0; final default TCG smoke PASS
         (full payload, agents + registry alive at kill, zero forbidden
         markers). Closing report in the evidence sidecar: landed steps,
         two recorded deviations (8.3 host-seam, 8.2 host-seam), four
         host-gated opens, and the two architect decision points (C2
         ratification; R0.5 E3 binding requirements). Evidence:
         kernel/logs/solo-integration/phase8-closure.cmd.txt.
```

## Phase 8 verdict

**PHASE 8 CLOSED at sandbox fidelity.** All eight steps landed with their
own commit, gates, and evidence; no test was weakened; both deviations
are recorded in-step; host-gated items are listed, never waived. The
remaining open surface is exactly: C2 PI ratification (architect decision),
I.3B multi-AP KVM (host-gated), the E3 R0.5 binding requirements, and the
sandbox-provisioning setup script now recorded in `.hoplite/settings.json`.

Order rationale: B1/B2 are the smallest fail-closed fixes (bank progress, zero
scheduler risk); A1 is the security-relevant scheduler frontier and gets a
design-first sub-review; A2 is pure design (unblocks the author's C2
ratification decision); consolidation follows; closure last. Host-gated items
are listed in every step report and never attempted in-sandbox.

## Forbidden before the corresponding exits

- No PI implementation before C2's design ratification (carried; A2 is doc-only).
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No ABI/wire change without a policy note in `shared`.
- No weakening of any existing test; regressions are added, never loosened.
- No I.3B start: the E1 verdict is HOLD pending owner-side multi-AP KVM evidence.
- Toolchain pin and `sha2` `force-soft` are never changed to clear a gate.

## Step protocol (every step, no exceptions)

Carried from WORKORDER-PHASE7-5-6.md §“evidence/commit protocol”: implement →
self-review → fix → re-review until a pass finds nothing; gates per
kernel-touching step (default `cargo check`, step profile check, r01a-host from
neutral CWD with `RUST_MIN_STACK=16777216 --test-threads=1`, component +
platform suites, TCG boot smoke with fresh OVMF vars, default-identity sanity
when default-reachable code changed); evidence sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt`; PLAN-PHASE8.md sequencing
ledger update in the same commit; publish to `solo-integration` only (PR #1
stays open; never touch `phase5-reconciled` or `main`).
