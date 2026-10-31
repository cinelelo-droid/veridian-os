# WORKORDER-PHASE16.md — Hand-off for Phase 16 (R0.6 design: resolve DQ-1..5)

Audience: an implementing AI session with direct repo + build access.
Author: architect-of-record (solo continuation line). Status: DRAFT for
hand-off. Everything below is verified fact unless explicitly marked
otherwise. When you discover a contradiction with this document, STOP and
re-verify before acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE16.md` plus
`docs/ring0/R0_6_AMDV_I_AUDIT.md` (the `F-15-x` gap list and the DQ-1..5
question set — read section 5 fully before writing anything),
`shared/src/r06_iommu_policy.rs` (UNRATIFIED vocabulary skeleton — your
resolutions must sync it, not contradict it),
`docs/ring0/IOMMU_STATE.md` (audited dispositions), and — as the
compositional reference — `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`
§9 (RATIFIED-AMENDED; implementation CONFORMANT-AS-FIXED, commits
`118710b`/`8664c45`) plus ADR-0001/0002/0005/0010. **This is a
design-only phase** — the Phase-13 analogue for R0.6. Deliverables are
documents precise enough that a later implementation phase cannot invent
semantics. No code.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` |
| Expected head at start | `827758d` (Phase 15.4 closure) or the Phase-16.0 plan commit on top of it. If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | `git fetch origin`; confirm branch/head; push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change it. |
| Sandbox | QEMU/TCG only. KVM/VT-x/VT-d/AMD-Vi host-gated, no waiver. |
| Gates at base | kernel check 0 errors (default + `iommu` + `iommu-program`); `veridian-shared` clean; r01a host 980/0/19 + 19 doctests (neutral CWD, serial). |

### Environment landmines (carried — each cost a debugging cycle)

1. Host tests from a NEUTRAL CWD (e.g. `C:\Users\leo1l`) with
   `RUST_MIN_STACK=16777216` and `-- --test-threads=1`. Cargo config
   discovery is **cwd-based**: running `cargo test` from anywhere inside
   the repo tree inherits the root `.cargo/config.toml` `build-std` and
   hits E0152 — environment noise, not a regression. (The 14.3 incident
   recorded the wrong diagnosis; the 14.3.1 sidecar has the corrected
   account — read it.)
2. `cargo fmt` on the kernel crate reformats ~76 files — never broadly.
3. No interpreter heredocs — `printf` octal or script files.
4. sha2 keeps `force-soft`; the toolchain pin never changes.
5. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
6. `pi-inheritance`/`pi-inheritance-order` stay OFF the default profile.
7. ADR-0010 is RATIFIED-B — replies carry word0+label+caps only.
8. Kernel `default = []`: `iommu`, `iommu-smoke`, `iommu-program`,
   `iommu-program-confirm`, `virtio`, `hypervisor-*` are all OFF the
   default profile. Nothing in this phase changes that.

### Evidence/commit protocol (every step, no exceptions)

Sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, markers with line numbers, root-cause
narratives); `PLAN-PHASE16.md` sequencing ledger updated in the same
commit; message style `phase16 16.x (TRACK): …` with the
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>` trailer; push each
commit to `origin/hoplite/parion-f1e092d0`. Reporting to the
coordinator is **once at phase end** (commit list, sidecar paths, push
confirmations, and exactly which DQ resolved how + which `F-15-x` are
design-closed vs. still implementation/host-gated) — the per-step audit
trail lives in the commits and sidecars, not in chat. Exception: a
STOP-and-report condition interrupts immediately — never batched to the
end.

---

## 1. Step-by-step instructions

Read `PLAN-PHASE16.md` fully first — it pins the step structure, the
resolution requirements per DQ, the gap-to-DQ mapping, and the forbidden
list. Read `R0_6_AMDV_I_AUDIT.md` §5 before writing — each DQ already
carries its evidence, invariants, and options; your job is to pick and
justify, not to re-audit.

### 16.1 (A1) — Object model + lifecycle: DQ-1, DQ-2

Create `docs/ring0/R0_6_IOMMU_DESIGN.md` (status header: **UNRATIFIED —
design draft for architect verdict**; include a verdict-record section
stub for the architect). Resolve DQ-1 and DQ-2 per the plan: pick the
object model among the audit's four options (or a justified hybrid),
specify identity (`object_ref`/CDT per ADR-0001), rights (existing
vocabulary only; `EXECUTE` rejection analogue), `Frame`-cap authorization
for mappings, the authority-grant creation gate, and — if new
caps/syscalls are proposed — write them as PROPOSED with numbers left
unallocated. For DQ-2, specify the teardown-rank placement, the
quiescence gate that replaces the §9.4 park latch for in-flight DMA, the
§9.6-analogue hardware-teardown ordering with quarantine-on-failure, and
§9.8 delegation-scoped ordering. Every resolution names the `F-15-x` it
design-closes and records rejected alternatives with reasons.

### 16.2 (A2) — Fault/recovery + interrupt-remapping boundary: DQ-3, DQ-4

Same document, new sections. DQ-3: pick the fail-closed default; draw the
domain/device state transitions on fault; specify fault-storm budget,
ack/clear ordering, owner-notification semantics (notification never
grants authority), and the recovery path (or the ratified
no-return-from-quarantine). DQ-4: pick the IR precondition position and
specify what the VirtIO MSI/MSI-X path may assume meanwhile; record the
bypass consequence if translation-without-IR is allowed. Resolve the
`F-15-7` scope position (per-domain invalidation requirement vs.
global-flush-with-consequence).

### 16.3 (A3) — Track-A prerequisites + consistency: DQ-5

DQ-5: the assignment preconditions contract — firmware coverage, BDF
identity, ACS/peer-group evaluation, broker authority (who owns
may-be-assigned: `DeviceBroker` lifecycle vs. `DmaDomainAuthority`).
Name concretely what Track A must still land before any R0.6
implementation phase. Consistency pass: sync `r06_iommu_policy.rs` to the
picked answers (still UNRATIFIED, still doc-only); cite
ADR-0001/0002/0005/0010 where they bind; update `THREAT_MODEL.md` only if
a boundary actually changed; allocate `A16-D-x` identifiers for
ABI-facing decisions.

### 16.4 (D1) — Closure + architect hand-off

`IOMMU_STATE.md` per-gate rows get design-resolution pointers (audited
dispositions are NOT rewritten — nothing was implemented);
`RING0_ROADMAP.md` R0.6 row → "design drafted, architect verdict
pending"; audit doc DQs get one-line resolution pointers; ledger
complete; final verification run (the doc-only compile gate, honestly
recorded); host-gated opens re-recorded verbatim. **You do not ratify.**

## 2. Forbidden list (binding)

- No `iommu-program*` enablement, path change, or IOMMU runtime
  programming of any kind.
- No map/unmap/translation implementation; no device assignment; no
  passthrough.
- No new syscalls, capability types, rights bits, or constants landing in
  code — proposals live in the design doc, marked PROPOSED, numbers
  unallocated.
- No changes to the ratified R0.5 contract text or its implementation.
- No self-ratification — the design stays UNRATIFIED; no verdict language.
- No hardware claims the sandbox cannot produce; `F-15-2` and `F-15-12`
  stay implementation/host-gated.
- No DQ left open without an explicit deferral naming mechanism + reason;
  "implementation will decide" without a mechanism = failed step.

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence — everything
   IOMMU in this phase is doc-level.
5. `F-15-2` (AMD per-device DTE programming) and `F-15-12` (real AMD-Vi
   hardware test) — implementation/hardware gaps this phase specifies
   contracts for but cannot close.

---

## 4. Step 16.5 — review amendments R-16-1..4 (opened by the architect's verdict)

The architect's design verdict (recorded in `R0_6_IOMMU_DESIGN.md`
"Verdict record / Verdict detail", dated 2026-09-09) is **UNRATIFIED —
HOLD (narrowed)**. Step 16.5 lands the four required clauses plus the two
advisories into `R0_6_IOMMU_DESIGN.md` and syncs
`shared/src/r06_iommu_policy.rs` accordingly (still UNRATIFIED, still
doc-only). Doc-only step; the re-verdict is the architect's.

**R-16-1 — fix the §3.2 destroy-preflight contradiction.** Pick exactly
one of: (a) refuse-with-zero-mutation — `destroy` on a non-`Quiesced`
domain returns `Err` and mutates nothing; `quiesce` is the separate
required verb (recommended, mirrors R0.5 §9.4); or (b) `destroy`
initiates quiescence — then specify the in-flight `Quiescing` semantics,
bounded-wait/retry rule, and failure transition, and delete the
"zero mutation" / "caller must quiesce first" wording. Whichever is
picked, the §3.2/§4.2 state machine must show `Quiescing` entry, exit,
and the meaning of an abandoned `Quiescing`.

**R-16-2 — resolve the `SYS_DMA_DOMAIN_DESTROY` deviation.** Either drop
the verb from §2.6 (specify `CNode::revoke` → CDT subtree revocation →
the §9-composed teardown pass as the destroy path; `SYS_DMA_DOMAIN_QUIESCE`
remains the explicit cooperative pre-verb — the `SYS_VCPU_PAUSE`
analogue), or write an explicit justified deviation explaining why
`DmaDomain` needs an explicit destroy and how it composes with
CDT-scoped reclamation. A silent divergence from the ratified
no-destroy-verb model is not acceptable.

**R-16-3 — make the quiescence gate kernel-enforced.** Amend §3.2 so
`quiesce` first re-points the device's DTE/context to the blocked table
(the §6.6 detach mechanism), then issues the domain-scoped IOTLB
invalidation, then polls the bounded completion. The caller's bus-master
stop may remain a cooperating precondition but is not the gate. Specify
the interaction between a fault raised while `Quiescing` and the §4
storm-budget/quarantine contract (e.g., `Quiescing` + fault →
`Quarantined`; it must not deadlock teardown).

**R-16-4 — make A16-D-5 perms-aware.** Amend §2.5 and the §7 row:
device-readable mapping requires `READ` on the backing `Frame`;
device-writable requires `WRITE`; `GRANT` alone authorizes delegation of
mapping rights, never the mapping itself.

**Advisories (fold into the same step):**

- §2.3: state explicitly that creation is not mint-once — bounded by
  registry capacity (`CapacityFull` fail-closed); revocation of the
  source cap revokes every child `DmaDomain` cap via CDT.
- §4.2/§4.5: name the device-quarantine action (DTE/context re-point to
  the blocked table) as an explicit step of fault processing.

Exit gate: the four clauses + two advisories landed in the design doc;
`r06_iommu_policy.rs` synced; ledger row 16.5 done; sidecar
`kernel/logs/solo-integration/16.5-*.cmd.txt`; commit style
`phase16 16.5 (A4): …`. **R0.6 stays UNRATIFIED — the re-verdict is the
architect's.**
