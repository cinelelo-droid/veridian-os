# WORKORDER-PHASE13.md — Hand-off for Phase 13 (R0.5 teardown-protocol design)

Audience: an implementing AI session with direct repo + build + QEMU access.
Author: architect-of-record (solo continuation line). Status: RATIFIED for hand-off.
Everything below is verified fact unless explicitly marked otherwise. When
you discover a contradiction with this document, STOP and re-verify before
acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE13.md` (ratified 2026-09-08) plus the
HOLD verdict in `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §7.2 and
the gap list in §8.4. **This phase is design-only** — it produces the
missing mechanisms on paper so the §1.5 ordering law becomes
expressible. The verdict re-review is the architect's, at/after 13.4.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` |
| Expected head at start | the 13.0 plan commit on top of `d6c3e0d` (ADR-0010 verdict) / `b342be9` (R0.5 verdict). If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | **Push pending commits**: the architect records `b342be9`, `d6c3e0d` and the 13.0 plan commit may be local-only. `git push origin hoplite/parion-f1e092d0` — verify the remote head. Then push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change it. |
| Sandbox | QEMU/TCG only (record the QEMU version in each sidecar — the phase-12 sandbox ran 10.2.1). KVM/VT-x/VT-d host-gated. |
| Gates at base | checks ×{default, pi-inheritance+bringup, pi-inheritance-order+bringup} 0 errors; r01a 944/0/19; platform 1109/0; component 272+453/0; VFS 1186/0(+1); shared 2/0; default TCG smoke PASS. |

### Environment landmines (carried — each cost a debugging cycle)

1. Host tests from a NEUTRAL CWD with `RUST_MIN_STACK=16777216
   --test-threads=1` (canonical form in WORKORDER-PHASE12 §0).
2. Identity checks fresh-vs-fresh only.
3. `cargo fmt` on the kernel crate reformats ~76 files — never broadly.
4. No interpreter heredocs — `printf` octal or script files.
5. sha2 keeps `force-soft`.
6. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
7. The arch fastpaths' copyout-free gates and reply-chain pairing are
   invariants (10.1); `in("r15") 0u64` on any new IPC wrapper.
8. `pi-inheritance`/`pi-inheritance-order` stay OFF the default profile.
9. ADR-0010 is RATIFIED-B: replies carry word0+label+caps only — do not
   "fix" the REPLY_RECV register allocation; it is the final contract.

### Evidence/commit protocol (every step, no exceptions)

Same as WORKORDER-PHASE12 §"evidence/commit protocol": sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt` (timestamp, runner,
commands, markers with line numbers, root-cause narratives); ledger
update in the same commit; message style `phase13 13.x (TRACK): …`;
push each commit. For this design-heavy phase, a step's "gate" is the
doc diff + a stated "no build/boot impact"; if you touch code anyway,
the full kernel-step gate set applies.

---

## 1. Step-by-step instructions

### 13.1 (A1) — Teardown protocol, part 1: in-CSpace lifecycle mechanics

Deliverable: a new **§9 "Teardown protocol"** in
`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` plus the needed §1.5
amendment. The mechanisms must be specified to implementation depth —
a later phase must code them without inventing semantics. Source anchors
(the existing machinery you compose with):

- `destroy_cspace` — `kernel/src/cap/space.rs` ~1492: CDT revocation,
  slot clearing, the "TCB still inside" preflight ~1550, the
  unreferenced-only-free rule ~1577/1601, the untypeds-first ordering
  precedent.
- `SYS_PROCESS_EXIT` — `kernel/src/syscall/mod.rs` ~1044: sibling-thread
  deletion with the Running-refusal ~1062-1090 (fail-closed, zero
  mutation), pending-exit recorded BEFORE destruction.
- The reaper — `kernel/src/sched/scheduler.rs` ~3205/3238
  (`PENDING_EXIT_VSPACES`), CR3 activity test ~3255-3262, retry
  discipline.
- VMX teardown today: `vmclear`/`vmxoff` at vmx.rs ~2456/3470 —
  BSP-global bringup machinery, not per-Vm.
- SVM: `EFER_SVME` const svm.rs ~48; set at init, **never restored**;
  no `svm_disable` path exists (F-12-1); `SvmPage`/`VmcbPage` `Drop`
  frees pages only (svm.rs ~410/673).

Resolutions required (each gets a named mechanism, a state transition,
and a failure rule):

- **G-B3-1**: the ordered per-type free pass inside `destroy_cspace`'s
  candidate loop — second pass vs. typed sort key; behavior when the
  order can't complete in one sweep (reaper-retry precedent).
- **G-B3-2**: the vCPU-active check / stop handshake — vCPU parked vs.
  runnable-on-pCPU states; who initiates stop; bounded wait vs.
  fail-closed refusal; what the caller observes.
- **G-B3-3**: the guest-root liveness gate — "no live vCPU references
  this EPT/NPT root"; where liveness is tracked (the Vm's vCPU table,
  §1.1); evaluated at preflight or reaper sweep.
- **G-B3-4**: per-Vm hardware teardown — per-VMCS `vmclear` required;
  and the SVME policy decision: either a `svm_disable` path restoring
  `EFER.SVME`, or SVME-set-for-lifetime ratified with the consequence
  written down. **Pick one and justify.**

STOP-and-report if any resolution requires a new syscall/cap type —
those are post-ratification by definition; the design must express the
mechanism within the existing object model or explicitly defer the
primitive to the implementation phase with the reason named.

### 13.2 (A2) — Teardown protocol, part 2: delegation-scoped ordering (G-B3-5)

The cross-CSpace half: what happens when a `GuestMemory` frame (or any
Vm-family object) is minted into a sub-component's CSpace — does the
delegated frame pin the parent `Vm`, or is it revoked-in-scope at parent
teardown? Update `shared/src/r05_vm_policy.rs` (doc-level) with the
lifecycle rules and add the delegation-scoped ordering section to §9.
Check consistency against ADR-0001 (cptr identity/slot reuse) and
ADR-0002 (SharedFrame lifecycle) and cite both.

### 13.3 (B1) — RING0_ROADMAP currency refresh

`docs/ring0/RING0_ROADMAP.md`: the "Próxima fase recomendada" section
still reads R0.1A-era; bring the status tail current — I.3A-R2 CLOSED
(11.5), I.3B HOLD (host-gated), R0.5 the active gate (HOLD → teardown
design), phases 9–12 one-liners. Preserve accreted evidence sections;
refresh, don't rewrite.

### 13.4 (D1) — Closure + re-review disposition

Threat-model refresh; ledger; closing report; host-gated opens
re-recorded verbatim; **update the §7.1 teardown row** to "resolution
DESIGNED — evidence §9 + §1.5 amendment" and hand the re-verdict to the
architect. Do not mark R0.5 ratified.

---

## 2. Forbidden (binding)

- No `Vm`/`Vcpu`/`GuestMemory` code; no new cap types/syscalls/gates.
- No PI code in the default profile.
- No ABI/wire change without a `shared` policy note.
- No passthrough/active-IOMMU expansion (R0.6/R0.7).
- No I.3B (HOLD, host-gated).
- Toolchain pin and sha2 `force-soft` never change.
- Never weaken a test; unproducible evidence = STOP-and-report.
- A G-B3 item left "implementation will decide" without a specified
  mechanism is a FAILED step — resolve it or STOP-and-report.

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. PS1 twin native PowerShell 5.1 execution + cmp vs bash.
4. Multi-AMD-unit flush runtime.
5. Multi-AP runtime exercise of the AUD-055 gate.
6. VMX launch runtime on real VT-x hardware.
7. D1/D2/D3a/D3b storage-profile runtime markers (commands in the
   D2/D3a/D3b sidecars; cap-transfer copy-semantics on the D3b run).
8. SVM-side runtime verification (F-12-5).
9. r01c2 documented-blocked; smp=1 BspOnly external classification.
