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
| F-VWS-1..10 + F-VWS-REV-1..3 + F-VWS-CORR-REV-1..4 | MERGED-verified (hsave populate, DR7/xstate/EFER/PAT/CR2/SYSENTER/VMSA.RFLAGS/CR3 per-entry writes); F-VWS-6 INIT image healed via `author_init_image`/`set_guest_init_state` | world-switch boundaries -- see C-VL2-1 for the one unhardened Err arm inside the F-VWS-6 heal (latent, unreachable) |
| F-VXD-1..7 | MERGED-verified (exit_advances_rip decode table, WRMSR legality, NMI conflation) | dispatch table -- not re-audited for mints |
| F-VR-1..7 (`0e082167d`, PR #822) | MERGED-verified: F-VR-5 slot-scoped designation scrub inside `free_vcpu`; F-VR-6 retires-before-write ordering; F-VR-7 provisioning order | vcpu lifecycle-order seam -- this lane's primary seam; heals confirmed live |
| F-VR-2 (VINTR `let _ =` swallow) | MERGED-verified at :3754 class sites | same CLASS pattern on a different site => C-VL2-1 (dead-Err as-written, so hardening gap not defect) |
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
| `vm_reset` :12985 | all-parked guard (active_vcpu scan, dying, kick, Parked), gen checked_add first, census | CLEAN + C-VL2-3 (candidate) |
| `vm_vcpu_init` :13122 | latch+dying+Parked+kick gates, wait_sipi phase, apic bus reset under latch | C-VL2-1 (SVM arm `let _ =` Err discard inside `init_vcpu_delivery` -- unreachable as-written) |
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
| `reset_delivery_epoch` :1998 | candidate C-VL2-3 (pause_pending persistence -- contract-ambiguity, see below) |
| `init_vcpu_delivery` :2054 | C-VL2-1 (SVM `let _ = set_guest_init_state` -- latent hardening gap) |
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

Verdict: **0c / 0M / 0m / 1n proven + 2 candidates** (+ 0 duplicates re-minted; all prior-family mechanisms re-verified live).

| ID | Sev | Site | Mechanism |
|----|-----|------|-----------|
| F-VL2-2 | n | `kernel/src/vm.rs:1594-1603` (`Vm::inject_interrupt`), consume `vm.rs:2416-2446` | **Proven, reachable via real door+helper source.** `SYS_VCPU_KICK` designates a slot in `inject_dest`; the contract names it the *next >=32* commit's destination (`vm.rs:1613-1615`, F-IRQ-7). `inject_interrupt` accepts ANY vector class on an empty latch (occupancy is `pending_vector`-only, :1595) and runs `pending_dest = self.take_inject_dest()` unconditionally (:1602) -- a <32 (exception-class) commit legally transfers the designation. In the ModelOnly run arm, `pending_own` for `pv < 32` is decided by staged/reported match alone (:2419-2427) -- `pending_dest` is not consulted; the `if pending_own` block clears BOTH `pending_vector` and `pending_dest` (:2440-2446), eating the designation silently. The next >=32 commit sees `pending_dest == None` and the `pending_own` fallback `!matches!(pending_dest, Some(d) if d != table_slot)` holds for every vCPU -> the directed vector broadcasts VM-wide instead of targeting. Source-linked end-to-end trace (all door/state/helper sites verified in base code; not a runtime execution): designate -> empty-latch <32 commit -> own-consume clears pending_dest -> >=32 broadcast. The VMX arm's `_` arm also clears `pending_dest` inside its take (vmxrun.rs:374-375) -- same exposure; the tail-full restore (:414-415) only covers the tail branch. Minimal heal: gate `take_inject_dest()` on `vector >= 32` in `inject_interrupt` -- skipping the `pending_dest` clear for the <32 consume arm ALONE does NOT heal (the next >=32 commit overwrites `pending_dest = take_inject_dest() -> None` anyway). |

### Candidates -- latent hardening gap / contract-ambiguity (NOT minted as defects)

| ID | Disposition | Site | Evidence |
|----|-------------|------|----------|
| C-VL2-1 | latent hardening gap (unreachable Err as-written) | `kernel/src/vm.rs:2090` `let _ = vmcb.set_guest_init_state();` | Whole call chain uses compile-time-constant VMCB offsets (`VMCB_SAVE_CS`, segment blocks, CR fields). Only Err producers are `check_offset` (end > PAGE_SIZE, svm.rs:1412-1421) and `field_ptr` (virt+offset overflow, svm.rs:1068-1073) -- both unreachable for the constant set, so the discarded `Result` cannot carry a real error today. The `let _ =` pattern still masks any FUTURE setter that gains a dynamic offset or a second fallible step, inconsistent with the file-wide propagate-or-census discipline (SVM reset leg folds failures into `backend_errors`; F-VR-2's class was a REACHABLE swallow). Heal = propagate via `svm_err_to_vmm` for uniformity -- hardening, not a current defect: no "INIT image half-authored" claim holds because the Err path is dead code. |
| C-VL2-3 | contract-ambiguity candidate (needs normative decision) | `kernel/src/vm.rs:1998-2045` (`reset_delivery_epoch`), consume `vm.rs:2336-2338`, `vmxrun.rs:300-309` | W19 contract clause 5 (`docs/tracku/W19_VM_RESET_OP.md:78-88`) enumerates delivery surfaces only: pending_vector, staged_inject/code/tail/age, reported_exception, pf_qual, last_exit_hlt + backend armed surfaces. `pause_pending` is a HOST control flag staged by `SYS_VCPU_PAUSE` (`vm.rs:2658`), not a delivery occupant -- persistence across the epoch boundary is provable (a `Pause` on the first post-reset run, ModelOnly + VMX consume sites), but no normative text says RESET must cancel a pending pause; the omission may be deliberate cross-epoch state. Declared candidate: if the contract intends pause-cancel-on-reset, heal = clear `pause_pending` in the latched loop; else document the preservation. Not a demonstrated contract violation -- not minted. |

Explicit non-findings (checked, not minted): `inject_dest` stickiness across refused commits is
the documented designate->wake->commit contract (F-INJ-4); `free_vm` copying `run_cpu_mask` before
the quarantine verdict over-flushes idempotently only; `vcpu_run_prepare`'s missing dying gate is
covered by `run`'s under-latch refusal (B-4 window discipline); `vm_inject_interrupt` skipping
`dying` vcpus is teardown-owned by contract; `vm_vcpu_init` phase=1 carrying no SIPI vector is the
disclosed F-VWS-6 ABI gap (dup, not re-minted); host-side SYSENTER=0/VPID=1/lapic-serial exits are
F-VWS-9/7/10 covered.

## Limitations

- All 13 pins are source/lexical classifiers -- the F-VL2-2 trace is static source-linked (door+helper sites verified in code), NOT a ModelOnly/door runtime execution; VMX/SVM/SMP dynamic behavior is hardware-unproven (host-gated
  legs honestly disclosed; nothing here claims silicon verification).
- All defect pins are lexical source-order classifiers over stripped comments, not dynamic proofs.
- `sleeping()`'s deliverability predicate and the bus `peek` are single-CPU-model; cross-CPU ICR
  liveness is cfg `guest-apic-bus` gated and only statically traced.
- CI on the PR: observed red with BlobNotFound logs -- cause UNKNOWN, not attributed.

## Records

- Ledger rows: `docs/tracku/AUDIT_FINDINGS.md` `### audit-w25-vm-lifecycle2 findings` (F-VL2-2 OPEN / fix lane pending; C-VL2-1 + C-VL2-3 documented here as latent-hardening / contract-ambiguity candidates, not minted).
- Pin: `kernel/tests/r01a-host/src/r_w25_audit_vm_lifecycle2.rs` (green records pins + 1 expected-red `defect_vl2_2` healed-shape classifier + 2 `candidate_vl2_*` site witnesses).
- TRACK-U END row `| audit-w25-vm-lifecycle2 |`; lib.rs x3 admits; `.gitignore` negations;
  evidence `kernel/logs/w25-audit-vm-lifecycle2/`; sidecar `kernel/logs/solo-integration/w25-audit-vm-lifecycle2.cmd.txt`.
- Frozen audit window: BASE `bed02437b` -> LANE_HEAD `f6c0be431` (records) --
  historical, unchanged. Pre-merge paired-full gates run frozen base
  `bed02437b` vs head `8b24dfb78` (historical pair, default threads --
  no `--test-threads` override; R05-vm harness noise in that pair is an
  ordering inference, not isolated proof).
- Post-review merge: `origin/wave1/integration` `7926c02b4` (rev-audit-sched
  lane) merged into this branch union records-only -- new frozen target base
  for the current window is `7926c02b4`; no rebase, and no zero-production
  claim is made against the historical BASE (the base..LANE_HEAD window is
  verified records-only by `frozen_window_is_records_only`; the merged tree
  adds only the foreign lane's own records files).
