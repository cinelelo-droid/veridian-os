# w25-audit-vm-lifecycle2 -- record-only deep audit of the VM lifecycle boundary

Lane: `devin/1791666093-w25-audit-vm-lifecycle2` (second-architect SWE-2 lane, parent-dispatched).
Frozen base: `bed02437b5272121e0bd2ccb6c01b7ca654ed47a` (`origin/wave1/integration` tip at branch time, both aliases verified equal).
Lane head (records commit): `f6c0be431f43a5f9d002481e75ef733e601303a1` -- frozen literally in `r_w25_audit_vm_lifecycle2.rs`.

Record-only: zero `kernel/src`, `bootloader`, `shared`, `libveridian`, `.github` bytes in the
audit window. All findings cite the frozen base verbatim; tip drift is disclosure, never a rebase.

## Scope

Deep-walk census (every line read at site):

| File | LoC | Role |
|------|-----|------|
| `kernel/src/vm.rs` | 4,711 | VmObject / VcpuObject / GuestMemoryObject state machines, inject machinery, run arm, provision, teardown census |
| `kernel/src/vm/guest_apic_runtime.rs` | 389 | guest-APIC bus claim/complete/observe/store legs, `sleeping` deliverability |
| `kernel/src/arch/x86_64/vmx.rs` | 3,245 | VMCS authoring, entry controls, host state, EPT |
| `kernel/src/arch/x86_64/vmxrun.rs` | 1,644 | vcpu_run orchestration, exit fold, entry surfaces |
| `kernel/src/arch/x86_64/svm.rs` | 2,349 | VMCB doors, svm_vmrun_stub, SvmMaps, hsave |

Enumerated consumers read at site (not re-walked wholesale):
`kernel/src/cap/space.rs` (18,717) -- every `pub(crate) fn {vm,vcpu,gmem}_*` door +
`free_vm`/`free_vcpu`/`park_preflight`/`destroy_cspace_with` teardown machinery;
`kernel/src/syscall/mod.rs` SYS_VM_*/SYS_VCPU_* dispatch arms.

Deep-walk census: 5 files, 12,338 lines.

Out of scope by lane assignment: loader/BootInfo/LD2 seats (first architect), IRQ_ACK/bound
registry/MSI routes (sibling lane), scheduler/IOMMU interiors (read only as seams).

## Prior-audit dedup (verified against base code, not ledger text)

| Prior family | Status at base | Coverage overlap |
|---|---|---|
| F-VMX-01/02 (`6e33e93c5`) | MERGED-verified: `unmap_4k` runs `live_mutation_invept_gate` BEFORE the write; `emulate_cr0_write` reconciles fixed bits | EPT/NPT unmap + CR0 emulation -- re-verified, not re-minted |
| F-VWS-1..10 + F-VWS-REV-1..3 + F-VWS-CORR-REV-1..4 | MERGED-verified (hsave populate, DR7/xstate/EFER/PAT/CR2/SYSENTER/VMSA.RFLAGS/CR3 per-entry writes); F-VWS-6 INIT image healed via `author_init_image`/`set_guest_init_state` | world-switch boundaries -- see F-VL2-1 for the one unhealed Err arm inside the F-VWS-6 heal |
| F-VXD-1..7 | MERGED-verified (exit_advances_rip decode table, WRMSR legality, NMI conflation) | dispatch table -- not re-audited for mints |
| F-VR-1..7 (`0e082167d`, PR #822) | MERGED-verified: F-VR-5 slot-scoped designation scrub inside `free_vcpu`; F-VR-6 retires-before-write ordering; F-VR-7 provisioning order | vcpu lifecycle-order seam -- this lane's primary seam; heals confirmed live |
| F-VR-2 (VINTR `let _ =` swallow) | MERGED-verified at :3754 class sites | same CLASS on a different site => F-VL2-1 |
| F-SD-1..6 | MERGED-verified (`vcpu_create` derive-last + CDT revoke + slot rollback; `vm_derive_gmem` CDT-only unwind) | pre/post-insert unwinds |
| F-VMM-1-1/1-2/1-4 | verified live (gpa canonical bounds, all-latch inject, usize cpu compare) | door gates |
| F-DA-2/4/6, F-IRQ-7, F-INJ-4, F-W16NB-REV-1, W17, W19 | verified live (demote ordinals, reflection targeting, reset epoch transaction, designate channel, occupancy atomics, tail-dup census) | delivery machinery |
| F-CL-3/R-19-1 tripwire | verified live (`insert_cap_slot` gen check before policy arms) | authority/gen seam (fixtures repaired by PR #844, sibling task) |

## Per-function coverage matrix (door arms + state methods; audited / invariant / disposition)

`cap/space.rs` door arms -- every arm audited for: root liveness, cap type+rights, CDT validity,
live-gen stamping, mutation ordering, rollback residue:

| Function | Audited | Disposition |
|---|---|---|
| `vm_create` :5862 | authority_ref consume-once, derive-after-alloc, alloc rollback on insert Err | CLEAN |
| `vcpu_create` :8208 | F-SD-1 healed shape verified (derive LAST, dual rollback) | CLEAN (healed) |
| `vm_derive_gmem` :8329 | CDT-only unwind correct (gmem object is Vm's own) | CLEAN (healed) |
| `gmem_map` :8396 | WRITE+CDT both caps, REVOKE share rule, 4K/2M arms, gpa canonical bound | CLEAN |
| `gmem_map_iomem` :8500 | +live-object tripwire, owner==root, P32-R7 exclusivity, leaf {12,21,30} | CLEAN |
| `gmem_map_range` :12582 | head-leaf arm select A-D1-9, contiguous-prefix commit, per-slot gates verbatim | CLEAN |
| `gmem_unmap` :12763 | leaf-granule removal, interior-split preflight, INVEPT gate-before-write | CLEAN (F-VMX-01 healed) |
| `vm_inject_interrupt` :12792 | all-latch atomic occupancy, demote/broadcast/designate/reflection partition | CLEAN + F-VL2-2 |
| `vm_reset` :12985 | all-parked guard (active_vcpu scan, dying, kick, Parked), gen checked_add first, census | CLEAN + F-VL2-3 |
| `vm_vcpu_init` :13122 | latch+dying+Parked+kick gates, wait_sipi phase, apic bus reset under latch | F-VL2-1 (SVM arm Err swallow inside `init_vcpu_delivery`) |
| `vm_set_msr_intercept` :13218 | flags band, fail-closed backend probe before model mutation | CLEAN |
| `vm_set_io_intercept` :13244 | same shape | CLEAN |
| `vcpu_run_prepare` :13272 | resolves objects + `active.set` -- NO dying/run_state gate here by design; `VcpuObject::run` :2260-2270 refuses dying+non-Parked under the latch | CLEAN (deferred gate verified) |
| `vcpu_pause` :13309 | latch -> dying -> `VcpuObject::pause` | CLEAN |
| `vcpu_kick` :13355 | try_lock/dying_mirror fallback, resident IPI cfg-gated, designation store after success | CLEAN |
| `vcpu_regs` :13404 / `vcpu_sregs` :13453 | latch -> dying -> Parked -> unsafe callee | CLEAN |
| `park_preflight` :18144 | Vm-family + standalone passes, active_vcpu-before-latch, release_preflight_latches rollback | CLEAN |
| `free_vcpu` :18261 | gen-authoritative, dying+detach quarantine (stays in registry on Err), vcpu_table scrub, F-VR-5 designation scrub | CLEAN (healed) |
| `free_vm` :18351 | per-entry free_vcpu via live_handle, run_cpu_mask copied to gmem before all_detached verdict (idempotent over-flush only), quarantine keeps Vm | CLEAN |
| `destroy_cspace_with` :16397 | Phase-1 live-cap traversal gates (foreign-root boundary + cap_usable), Phase-2 fail-closed preflights (TCB, dma quiesce, park gate LAST), ranked free Vcpu->Vm->DmaDomain->GuestMemory, retained-work unlatch on revoke | CLEAN |

`kernel/src/vm.rs` state methods:

| Function | Disposition |
|---|---|
| `gpa_within_limit`/`gpa_range_within_limit` :91/:102 | CLEAN (canonical bound) |
| `map_4k`/`map_iomem`/`map_range`/`map_leaf`/`map_range_typed` :901-1209 | CLEAN (leaf granule + perms + UC/iomem) |
| `unmap_4k` :1407 | CLEAN (split preflight + INVEPT gate) |
| `unmap_range_reverse` :1316 | CLEAN |
| `teardown` :1519 | CLEAN (flush mask + fail-closed VMX; SVM host-gated honest) |
| `inject_interrupt` :1594 | F-VL2-2 (unconditional `take_inject_dest` on every commit class) |
| `inject_pending`/`inject_dest`/`take_inject_dest` :1609/:1617/:1629 | CLEAN as contract (F-VL2-2 is the cross-class edge) |
| `inject_pending_demotable`/`inject_occupied`/`inject_demotable` :1651/:1660/:1690 | CLEAN (W17) |
| `inject_interrupt_vcpu` :1718 | CLEAN (F-W16NB-REV-1 occupancy + demote ordinals) |
| `reset_delivery_epoch` :1998 | F-VL2-3 (pause_pending survives the epoch boundary) |
| `init_vcpu_delivery` :2054 | F-VL2-1 (SVM `let _ = set_guest_init_state`) |
| `set_msr_intercept`/`set_io_intercept` :2113/:2159 | CLEAN (fail-closed before mutation) |
| `take_staged_controls` :2219 | CLEAN |
| `run` :2240 | CLEAN (dying/Parked/wait_sipi gates; kick consume honors staged delivery; A-36-1 currency only on entered_backend) |
| `pause` :2656 | CLEAN |
| `kick` :2700 | CLEAN (atomic mirrors, cfg-gated IPI) |
| `detach` :2737 | CLEAN (dying+Parked preconditions, quarantine on remote last_cpu) |
| `probe_backend` :2822 | CLEAN |
| `provision_vm_state`/`provision_gmem_state`/`provision_vcpu_state` :2928/:2964/:2993 | CLEAN (alloc-failure residue retires via Drop; F-VR-7 order verified) |
| `record_run_cpu`/`run_cpu_history` :3054/:3070 | CLEAN (mask accumulate for teardown flush) |
| `svm_vcpu_run` :3560 + `SvmEntryRelatch` | CLEAN (relatch restores init/pause flags on armed early-exit) |
| `svm_exitcode_to_vmexit`/`vmx_exit_reason_to_vmexit`/`svm_err_to_vmm`/`svm_exit_advances_rip` | CLEAN (dispatch table, F-VXD-covered) |
| `VcpuReg/VcpuSreg` image accessors :3954-4711 | CLEAN (door-shadow contract; parked-only door gates verified) |
| `Drop` impls | CLEAN (backend pages retire on free) |

`arch/x86_64/{vmx,vmxrun,svm}.rs` -- host-state authoring, entry/exit folds, VMCB doors:
F-VWS-*/F-VXD-*/F-VR-1 heal chain verified site-by-site (VMCS host CR3 per-entry write
:1758-1766 shadows the first_entry seed; relatch arms; per-entry intercept rewrites; TLB_CONTROL=0x3
ASID flush; staged/tail queue; exit fold ordering). No new defects minted there -- the backends are
the most-healed seam in the tree. SVM hardware legs remain host-gated (honest disclosure, not a defect).

`vm/guest_apic_runtime.rs` -- claim/complete/Drop refuse legs, `sleeping` deliverability predicate
(staged+tail+pending+dest-filtered legacy arms, SVM V_IRQ arm, deliverable-window flags/shadow),
`store`/`linear` page-walk guest-space reads (bounds via `covers_gpa`, phys_to_virt provenance),
ICR/EOI observe path. CLEAN.

## Findings

Verdict: **0c / 0M / 0m / 3n** (+ 0 duplicates re-minted; all prior-family mechanisms re-verified live).

| ID | Sev | Site | Mechanism |
|----|-----|------|-----------|
| F-VL2-1 | n | `kernel/src/vm.rs:2090` (`init_vcpu_delivery` SVM arm) | `let _ = vmcb.set_guest_init_state();` swallows a refused VMCB write: `SYS_VM_VCPU_INIT` phase=0 returns `Ok` while the architectural INIT image is only partially authored (frame/xstate/debug_regs still re-seeded; the VMCB save area keeps whatever posture the guest left). Same F-VR-2 swallowed-`Vmcb`-Err class on the INIT site (F-VR-2 covered the VINTR bookkeeping sites at :3754-3755 and merged); the F-VWS-6 heal introduced this author call and kept the `let _ =` arm. Unproven trigger (host VMCB writes do not fail in the model; on silicon a refused write leaves a stale INIT posture). Minimal heal: propagate through `svm_err_to_vmm` like every neighboring VMCB write, or fold into the reset census `backend_errors`. |
| F-VL2-2 | n | `kernel/src/vm.rs:1601-1602` (`Vm::inject_interrupt`) | `pending_dest = self.take_inject_dest()` runs unconditionally on EVERY commit class. A kick-designation meant for a >=32 commit is consumed by an intervening <32 (exception/reflection) commit that never applies `pending_dest` -- the designation is silently eaten and the following >=32 inject broadcasts to every latched vCPU instead of the intended target. The F-IRQ-7 contract says "the NEXT commit's destination", so this is the documented edge -- but the eat is silent (no census, no log). Minimal heal: gate `take_inject_dest` on `vector >= 32` so a sub-threshold commit cannot consume a designation it cannot honor. |
| F-VL2-3 | n | `kernel/src/vm.rs:1998-2045` (`reset_delivery_epoch`) | The epoch scrub clears every delivery occupant (pending_vector/dest, staged head/code/tail/age, reported exception, pf_qual, last_exit_hlt) but leaves `pause_pending` -- a `SYS_VCPU_PAUSE` issued pre-reset survives the generation boundary; the reset vCPU passes the all-parked guard (run_state stays `Parked`), and its first post-reset entry consumes the stale pause at `vm.rs:2336`/`vmxrun.rs:307` -> immediate pause-shaped exit on a VM the VMM just rebuilt. INIT/SIPI surfaces (`wait_sipi`/`init_pending`) are epoch-orthogonal by contract; `pause_pending` is a delivery-side flag the contract's "every prior-epoch delivery occupant" enumeration misses. Minimal heal: clear `pause_pending` inside the latched loop (or document it as deliberate cross-epoch state). |

Explicit non-findings (checked, not minted): `inject_dest` stickiness across refused commits is
the documented designate->wake->commit contract (F-INJ-4); `free_vm` copying `run_cpu_mask` before
the quarantine verdict over-flushes idempotently only; `vcpu_run_prepare`'s missing dying gate is
covered by `run`'s under-latch refusal (B-4 window discipline); `vm_inject_interrupt` skipping
`dying` vcpus is teardown-owned by contract; `vm_vcpu_init` phase=1 carrying no SIPI vector is the
disclosed F-VWS-6 ABI gap (dup, not re-minted); host-side SYSENTER=0/VPID=1/lapic-serial exits are
F-VWS-9/7/10 covered.

## Limitations

- ModelOnly seam proven on host; VMX/SVM/SMP dynamic behavior is hardware-unproven (host-gated
  legs honestly disclosed; nothing here claims silicon verification).
- All defect pins are lexical source-order classifiers over stripped comments, not dynamic proofs.
- `sleeping()`'s deliverability predicate and the bus `peek` are single-CPU-model; cross-CPU ICR
  liveness is cfg `guest-apic-bus` gated and only statically traced.
- CI on the PR: observed red with BlobNotFound logs -- cause UNKNOWN, not attributed.

## Records

- Ledger rows: `docs/tracku/AUDIT_FINDINGS.md` `### audit-w25-vm-lifecycle2 findings` (F-VL2-1..3, all OPEN / fix lane pending).
- Pin: `kernel/tests/r01a-host/src/r_w25_audit_vm_lifecycle2.rs` (green records pins + 3 expected-red `defect_vl2_*` healed-shape classifiers).
- TRACK-U END row `| audit-w25-vm-lifecycle2 |`; lib.rs x3 admits; `.gitignore` negations;
  evidence `kernel/logs/w25-audit-vm-lifecycle2/`; sidecar `kernel/logs/solo-integration/w25-audit-vm-lifecycle2.cmd.txt`.
