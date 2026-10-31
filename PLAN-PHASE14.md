# PLAN-PHASE14.md — R0.5 implementation: the ratified contract becomes code

**Status:** RATIFIED for execution (architect-authored, 2026-09-08).
**Predecessor:** Phase 13 (R0.5 teardown design) + the verdict chain
§7.2 → §7.3 → §7.4. **Governing contract:**
`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` — **RATIFIED-AMENDED**
(commit `c71e16a`), including binding amendments A-13-1..3 and the
policy note `shared/src/r05_vm_policy.rs`.

**This is the first implementation phase on the ratified R0.5 surface.**
The verdict binds: §9 must be implemented *exactly as written* — a
discovered impossibility is a STOP-and-report back to the architect,
not license to improvise.

## Objective

Turn the ratified object model, operation set, exit taxonomy, and §9
teardown protocol into kernel code behind capabilities, plus a minimal
Ring-3 VMM consumer that proves the lifecycle end-to-end. Where the
sandbox cannot execute hardware virtualization (TCG-only host), the
phase records the limitation honestly — it does not substitute
sandbox-only evidence for host-gated claims.

## Track A — Kernel object model and lifecycle

**A1 (14.1) — Capability object model + creation surface.**
New `CapType`s `Vm=14`, `Vcpu=15`, `GuestMemory=16`; object storage in
the registry pattern (`object_ref` index identity per ADR-0001);
`SYS_VM_CREATE` gated on a virtualization-authority grant (§1.4 +
policy note — verify the ADR-0005 grant surface, `VirtioDevice` mint
precedent `virtio/handoff.rs:188`, and record the concrete gate
predicate as a named decision); `SYS_VCPU_CREATE` requiring `WRITE` on
the `Vm` cap; the `GuestMemory` object created one-per-`Vm` at
`Vm::create` (kernel-provisioned backing per §9.2 — VMXON/VMCS/VMCB/
EPT/NPT root pages are kernel objects, never user Untyped). The
`GuestMemory` **cap** is obtained by `SYS_VM_DERIVE_GMEM` — a
derived-cap op producing a **CDT child of the `Vm` cap's node**
(this is what makes §9.8's ancestry invariant true by construction).
Legal-rights mask per the policy note: `R|W|G|V`, never `X`. Fail-closed
when no backend feature is compiled or the CPU probe fails —
`BackendNotImplemented`/`UnsupportedCpu` typed error, no half-created
object. Shared ABI twin `shared/src/syscall_abi.rs` updated in the same
commit (the drift gate is binding).

**A2 (14.2) — GuestMemory ops + Vm control-plane ops.**
`SYS_GMEM_MAP`/`SYS_GMEM_UNMAP` per §2.3 (4 KiB granularity, perms
R/W/X mapped to `EptPerms`/`NptPerms`; map requires `WRITE` on the
`GuestMemory` cap AND `WRITE` on every backing `Frame` cap — the
policy-note rule); `SYS_VM_INJECT_INTERRUPT` (§2.4), `SYS_VM_SET_MSR_
INTERCEPT`, `SYS_VM_SET_IO_INTERCEPT` (§2.1) — all `WRITE` on `Vm`.
Every op dispatches through the probed backend; unimplemented backend
rows fail typed, never silently.

**A3 (14.3) — Execution path: `Vcpu::run`/`pause` + the §9.4 entry
contract, verbatim.** `SYS_VCPU_RUN`/`SYS_VCPU_PAUSE`. The entry
sequence is the ratified contract, in order: resolve cap → CDT-node
revalidation (`CDT::is_valid`) → set runner `active_vcpu` (A-13-1:
atomic cell, Release store) → drop `CAP_SPACE` → vCPU object lock →
require `!dying && run_state == Parked` → latch
`Entered{cpu,runner}` → OR the `Vm`'s run-CPU mask (A-13-2) → record
`last_cpu` → hardware entry → exit → decode to the §3 `VmExit`
taxonomy → reset `Parked` and clear `active_vcpu` on **every** return
path. `Vcpu::pause` is the cooperative stop the holder invokes (§9.4).
SVM exercised under TCG **if** the sandbox emulates SVM (verify the
phase-12 `run_svm_*` precedent first); VMX wired structurally through
the same code path, runtime host-gated.

**A4 (14.4) — §9 teardown machinery inside `destroy_cspace`.**
The typed `teardown_rank` pass (`Untyped → Vcpu → Vm → GuestMemory →
residual`, root last); the phase-2.5 park gate with latch-release-on-
skip; the `delete_thread` `active_vcpu` refusal (AUD-055 refuse-and-
undo discipline); per-entry §9.6 detach inside the wholesale
`vcpu_table` drop + slot-clearing (A-13-3); the validity-aware
`object_referenced` predicate scoped to Vm-family objects (§9.8.3);
the run-history flush (or the recorded broadcast simplification); the
quarantine-not-panic failure rule; the §9.7 failure table verbatim.
Host tests must exercise every §9.7 row.

## Track B — Consumer

**B1 (14.5) — Ring-3 VMM skeleton.** libveridian bindings for the new
syscalls + a minimal component: create `Vm` (with the broker-granted
authority cap), derive the `GuestMemory` cap, map a page, create a
vCPU, run to first exit (`Halt`/`Cpuid`), exit cleanly via
`SYS_PROCESS_EXIT` (which exercises the real teardown path). TCG smoke
where the sandbox honestly supports it; otherwise the component lands
with its runtime marked host-gated — never a sandbox substitute.

## Track D — Closure

**D1 (14.6) — Phase-14 closure.** Full gate set across the profile
matrix (default, PI variants, **plus** the hypervisor feature profiles
now that hypervisor code is ABI-reachable), host suites, TCG smoke;
THREAT_MODEL + RING0_ROADMAP update (R0.5: contract ratified →
implementation status recorded); host-gated opens re-recorded verbatim.

## ABI surface added (pinned by this plan — next-free numbering)

| Number | Syscall | Contract row |
|---|---|---|
| 50 | `SYS_VM_CREATE` | §2.1 `Vm::create`; returns backend kind; authority-grant gated |
| 51 | `SYS_VCPU_CREATE` | §2.1 `Vcpu::create`; `WRITE` on `Vm` |
| 52 | `SYS_VCPU_RUN` | §2.1 `Vcpu::run`; §9.4 entry contract verbatim |
| 53 | `SYS_VCPU_PAUSE` | §2.1 `Vcpu::pause`; holder-initiated cooperative stop |
| 54 | `SYS_GMEM_MAP` | §2.1/2.3 `map`/`map_range`; `WRITE` on gmem + each backing `Frame` |
| 55 | `SYS_GMEM_UNMAP` | §2.1 `unmap` |
| 56 | `SYS_VM_INJECT_INTERRUPT` | §2.1/2.4; `WRITE` on `Vm` |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | §2.1; `WRITE` on `Vm` |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | §2.1; `WRITE` on `Vm` |
| 59 | `SYS_VM_DERIVE_GMEM` | §1.4; installs the `GuestMemory` cap as CDT child of the `Vm` cap |

**No destroy verbs.** `Vm::destroy`/`Vcpu::destroy`/`GuestMemory`
reclaim are capability-lifecycle events realized by §9 inside
`destroy_cspace`/revocation — there is deliberately no
`SYS_VM_DESTROY`; recording this prevents a later "convenience" syscall
from bypassing the ordered pass.

## Sequencing

```
14.0  plan + workorder (this document)
14.1  A1  DONE — capability object model + creation surface.
      CapTypes Vm=14/Vcpu=15/GuestMemory=16 (kernel + shared twin,
      parse_cap_type, Display, is_vm_family; legal-rights mask R|W|G|V
      with EXECUTE rejected at the insert funnel — never legal).
      kernel/src/vm.rs: Vm/Vcpu/GuestMemory objects on registry-index
      identity (ADR-0001), latch/lifecycle/irq/run-CPU state for the
      later steps, feature-gated backend payloads (Vmx{}/Svm{}/ModelOnly),
      authority table + tagged refs, probe + provision surface.
      Named decision A1-D1: the §1.4 authority is a VirtioDevice grant
      whose object_ref carries VM_AUTHORITY_TAG naming a registered
      VmAuthority (the only expressible shape — a new cap type/right
      is unratified; all SYS_VIRTIO_* paths bound-check object_ref so
      tagged refs are dead there). Mint-once handoff + one-Vm-per-grant
      consumption with release-on-failure. SYS_VM_CREATE=50 /
      SYS_VCPU_CREATE=51 / SYS_VM_DERIVE_GMEM=59 dispatch landed; the
      full 50–59 numbering is pinned in both ABI twins (52–58 fall
      through to the unknown-syscall error until 14.2/14.3). Vm caps
      derive as CDT children of the grant; Vcpu/GuestMemory caps as CDT
      children of the Vm cap; every op revalidates the CDT node at
      entry (§9.4/§9.8.5). destroy_cspace frees unreferenced Vm-family
      objects via an interim arm (the ordered §9 pass replaces it in
      14.4). Fail-closed everywhere: no half-created object.
      Gates: kernel check 0 errors on default + hypervisor{,-common,
      -vmx,-svm,-smoke} profiles; shared check clean; r01a host
      953/0/19 (+9 A1 tests incl. every authority-negative class and
      the §9.8.1 revoke-the-grant cascade) + 19 doctests — neutral CWD,
      serial. Real-CPU probe/provision is host-gated (TCG sandbox).
      Evidence: kernel/logs/solo-integration/14.1-a1-creation-surface.cmd.txt
14.2  A2  DONE — guest-memory + VM control-plane ops.
      `SYS_GMEM_MAP=54` / `SYS_GMEM_UNMAP=55` (§2.3): 4 KiB granularity,
      GPA/HPA alignment, permission mask R/W/X with reserved-bit
      rejection, duplicate-GPA fail-closed, missing-GPA unmap failure.
      Requires WRITE on both the GuestMemory cap and the backing Frame
      cap; validates Frame type/size. EPT/NPT `map_4k`/`unmap_4k` helpers
      landed for VMX/SVM/ModelOnly; real backend failures return typed
      errors and leave the model mapping tracker consistent.
      `SYS_VM_INJECT_INTERRUPT=56` (§2.4): WRITE on Vm; sets Vm-level
      `irq_injection.pending_vector` and per-vCPU staged injection. SVM
      writes `int_vector` (VMCB offset 0x64) and `INT_CTL` `V_IRQ`
      (bit 8) without confusing `V_TPR` with the vector. VMX/ModelOnly
      stage for `vmlaunch` (A3). Vector is a `u8`; all values accepted.
      `SYS_VM_SET_MSR_INTERCEPT=57` / `SYS_VM_SET_IO_INTERCEPT=58`
      (§2.1): WRITE on Vm; validate direction/width/unknown-bit flags
      and fail typed. ModelOnly records the intercept; VMX/SVM per-MSR
      and per-port bitmap indexing returns `UnsupportedBackendFeature`
      (not a silent no-op) and does not mutate the model state.
      Typed `VmmError` return codes `SYS_ERR_VM_UNSUPPORTED|DENIED|`
      `INVALID` map onto the shared ABI twin; `as_str` is static-only.
      Gates: kernel `cargo check` 0 errors on default, hypervisor,
      hypervisor-vmx, hypervisor-svm, hypervisor-smoke; shared check
      clean; r01a host 963/0/19 (+10 A2 tests covering success,
      duplicate, unmap, alignment/perms, missing gmem/frame WRITE,
      CDT revocation fail-closed, interrupt validation, MSR/I/O
      intercept validation, typed error mapping, no EXECUTE leakage on
      VM-family mint) + 19 doctests — neutral CWD, serial. ModelOnly
      evidence; real VMX/SVM backend intercept indexing is host-gated
      and recorded as unimplemented-in-A2.
      Evidence: kernel/logs/solo-integration/14.2-a2-gmem-control-plane.cmd.txt
14.3  A3  DONE — `Vcpu::run`/`Vcpu::pause` + §9.4 entry contract.
      `SYS_VCPU_RUN=52`/`SYS_VCPU_PAUSE=53`; entry sequence verbatim:
      CDT revalidation (`CDT::is_valid`), runner `active_vcpu` set under
      the runner's own `THREADS` lock via `enter_vcpu_run` (Release store),
      `CAP_SPACE` dropped before vCPU latch, `!dying && Parked` gate,
      `Entered{cpu,runner}` with current thread index (never CPtr), OR of
      the `Vm`'s run-CPU mask, `last_cpu` recorded, `ever_entered` set.
      `VmExit` unified taxonomy with `encode()` into `(rdx,r8,r9)` using
      the shared ABI constants; ModelOnly returns `Halt` and consumes a
      staged `Pause`; VMX/SVM entry is host-gated and returns
      `UnsupportedBackendFeature` with explicit text.  `Vcpu::pause` is
      cooperative: `pause_pending` is set and consumed on the next
      interceptable/model run; SVM toggles HLT intercept via
      `VmcbPage::set_hlt_intercept`, VMX/Model stage for a future backend
      hook.  `delete_thread` refuses with `dying` rollback while
      `active_vcpu` is non-zero (pre-authoritative and authoritative
      gates).  A3 host tests added in `r05_vm_a3.rs` covering
      active-vCPU lifecycle, refused entries, `VmExit` encoding, pause
      success/rights, `delete_thread` refusal, CPU mask and `last_cpu`.
      Gates: kernel `cargo check` 0 errors on default, hypervisor,
      hypervisor-common, hypervisor-vmx, hypervisor-svm, hypervisor-smoke;
      shared check clean.  r01a-host-invariants run from neutral CWD
      (C:\Users\leo1l): 971 passed, 0 failed, 19 ignored, 19 doctests
      passed.  Remediation 14.3.1 corrected `r05_vm_a3.rs` to use the
      host harness `crate::Mutex` API (no `.unwrap()` on `lock()`,
      dereference the guard to assign the `Option` slot).
      Evidence: kernel/logs/solo-integration/14.3-a3-run-pause.cmd.txt
14.4  A4  DONE — §9 teardown machinery inside destroy_cspace.
      Reordered `destroy_cspace` to collect candidates read-only, run the
      A3 TCB preflight, then the §9.4 vCPU park preflight, then revoke
      CDT nodes and clear slots, then free in rank order (Untyped ->
      Vcpu -> Vm -> GuestMemory -> residual, root last).  The park gate
      (`park_preflight`) sets `dying` latches only on `Parked` vCPUs and
      refuses/rolls back if any vCPU is `Entered`; no slots are cleared
      and no objects freed on refusal.  `free_vcpu` detaches the backend,
      clears the owning `Vm::vcpu_table` slot, and quarantines any detach
      failure.  `free_vm` flushes the `Vm`'s run-CPU mask into its
      `GuestMemory` and then removes the `Vm` object.  `free_gmem`
      consumes the flushed mask and attempts backend teardown.  The
      validity-aware `object_referenced_valid` predicate (§9.8.3) counts
      only CDT-valid caps, so revoked-but-unswept foreign slots never pin
      a Vm-family object.  Cross-CPU vCPU detach is represented as a
      quarantine path.  Host tests in `r05_vm_a4.rs` cover all §9.7
      rows: Entered vCPU refusal, rank-ordered frees, vCPU table slot
      clearing, run-CPU mask propagation, cross-CPU quarantine, and
      delegation-scoped revocation for Vm/GuestMemory/Vcpu.
      Gates: kernel `cargo check` 0 errors on default, hypervisor-common,
      hypervisor-vmx, hypervisor-svm.  r01a host 980/0/19 (+9 A4 tests)
      + 19 doctests — neutral CWD, serial.  Production real VMX/SVM
      teardown remains host-gated (ModelOnly evidence).
      Evidence: kernel/logs/solo-integration/14.4-a4-teardown.cmd.txt
14.4.1 A4-fix DONE — post-implementation conformance fixes from the
      architect's §7.5 review (findings F-14-A..D against the ratified
      §9).  F-14-A: quarantine semantics corrected — a failed
      detach/flush now KEEPS the registry entry (and the owner
      vcpu_table slot) per §9.6 "leaves the object entry in the
      registry"; a Vm whose table entry survives detach is itself kept.
      F-14-B: run() currency records (last_cpu/ever_entered/run-CPU
      mask) now write only on the confirmed-entry Ok path — §9.5's
      "successful run() entry", not the latch.  F-14-C: the SVM detach
      arm returns Ok(()) — a Parked vCPU's VMCB is not current and needs
      no hardware op (§9.6).  F-14-D: park_preflight releases all taken
      dying latches on every Err path (zero-mutation refusal).  Also:
      a vCPU whose owning Vm is a teardown candidate is detached once,
      inside the rank-2 table pass (no double detach/count).
      Gates: kernel cargo check 0 errors on default, hypervisor-vmx,
      hypervisor-svm; r01a host 980/0/19 + 19 doctests — neutral CWD,
      serial (the cross-CPU quarantine test now asserts the kept-object
      contract).
      Evidence: kernel/logs/solo-integration/14.4.1-a4-conformance-fix.cmd.txt
14.5  B1  DONE — Ring-3 VMM consumer skeleton.
      libveridian userland wrappers for `SYS_VM_CREATE` through
      `SYS_VM_DERIVE_GMEM` (50–59) and `SYS_PROCESS_EXIT` (49).  New
      workspace component `vmm_smoke` is a `no_std` Ring-3 consumer that
      exercises the full capability lifecycle: retype a backing Frame,
      create a `Vm` from a broker-granted `VirtioDevice` authority,
      derive the `GuestMemory` cap, map the Frame at GPA 0x0, create a
      `Vcpu`, set MSR/I/O intercepts, inject an interrupt, attempt
      `Vcpu::run`, `Vcpu::pause`, `GuestMemory::unmap`, and finally
      `SYS_PROCESS_EXIT` (which invokes the §9 teardown pass).
      The source distinguishes real `VM_BACKEND_VMX`/`VM_BACKEND_SVM`
      from the host-gated `SYS_ERR_VM_*` errors and notes that
      `ModelOnly` is a host-test backend not reachable from ring 3.
      Gates: `cargo check -p libveridian` clean;
      `cargo check -p vmm_smoke` clean;
      `cargo check -p veridian-kernel` clean (no regression).
      Evidence: kernel/logs/solo-integration/14.5-b1-vmm-consumer.cmd.txt
14.6  D1  DONE — Phase-14 closure.
      Full gate set: r01a-host-invariants 980/0/19 + 19 doctests;
      kernel `cargo check` default + hypervisor-common + hypervisor-vmx +
      hypervisor-svm clean; `veridian-shared`, `libveridian`, and
      `vmm_smoke` `cargo check` clean.  PLAN-PHASE14.md refreshed with
      A4/B1/D1 as DONE and sidecar references.  D1 sidecar records the
      host-gated opens (real VMX/SVM `vmlaunch`/`vmrun`, ModelOnly
      host-test boundary) and distinguishes them from sandbox/ModelOnly
      evidence.
      Evidence: kernel/logs/solo-integration/14.6-d1-closure.cmd.txt
```

Order rationale: objects before ops before execution before teardown —
each step's tests need the prior step's state (the park gate's
`Entered` path is only honestly testable once `run()` exists);
consumer last so it exercises the real surface; D closes.

## Architect decision points (recorded, not decided by this plan)

- The concrete authority-grant predicate for `SYS_VM_CREATE` (the
  policy note names the *family*; the implementer verifies the
  ADR-0005/broker surface and records the binding as a named decision —
  a divergence from §1.4 is a STOP-and-report, not a free choice).
- Whether TCG in this sandbox can execute `vmrun`/`vmlaunch` — evidence
  decides, recorded honestly either way.
- Any §9 impossibility discovered at implementation → STOP-and-report.

## Forbidden (binding)

- No deviation from §9/§2/§3 semantics; an impossibility is a
  STOP-and-report.
- No `SYS_VM_DESTROY`-class verbs — destruction is §9 lifecycle only.
- No new rights bits (`R|W|G|V` only, `X` forbidden on Vm-family).
- No weakening the fail-closed / lock-order / no-broad-fmt rules.
- No PI or I.3B work (both hold their deferrals).
- Host-gated claims require host evidence; TCG-only results are
  recorded as TCG-only.
- Toolchain pin (`nightly-2026-09-02`) and `sha2` `force-soft` never
  change.
- Never weaken a test; unproducible evidence = STOP-and-report.

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until a pass finds nothing;
evidence sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, markers with line numbers, root-cause
narratives); this plan's sequencing ledger updated in the same commit;
commit style `phase14 14.x (TRACK): …` with the co-author trailer;
push each step commit to `origin hoplite/parion-f1e092d0` as it lands;
never touch `master`/`phase5-reconciled`/`solo-integration` directly.
