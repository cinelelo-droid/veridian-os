# AUDIT_VM_RUNLOOP -- VMM run-loop / instruction-emulation interior + SYS_VM_*/SYS_VCPU_* door arms

- **Lane:** `w25-audit-vm-runloop` (record-only; zero `kernel/src` production bytes)
- **Base:** `d298fd2956fd2bb12763ed02c943ca9441116636` (`d298fd295`, wave1/integration tip -- merge of rev-w25-fix-cap-lifecycle PR #802)
- **Scope:** `kernel/src/vm.rs` + `kernel/src/vm/**` (`guest_apic_runtime`), `kernel/src/arch/x86_64/{vmxrun,vmx,svm}.rs` run + emulation interiors (exit folds, CR/EFER/MSR emulation, interrupt-window + inject paths), `kernel/src/guest_apic.rs`, and the `SYS_VM_*`/`SYS_VCPU_*` door arms in `kernel/src/syscall/mod.rs` + `kernel/src/syscall/helpers.rs` + their `cap/space.rs` helpers.
- **Method:** static deep-walk of the run-loop spine + enumerated read-at-site audit of the emulation bodies, door arms, and lifecycle paths named in the dispatch. No dynamic runs -- the VMX arm is K-pending (nested-KVM box only; TCG cannot expose nested VMX) and the SVM arm is BSP-only on the same box.
- **Verdict:** `0c / 1M / 2m / 4n` -- 7 findings F-VR-1..F-VR-7, all seated OPEN in `docs/tracku/AUDIT_FINDINGS.md`.

## Severity legend

| Tag | Meaning |
| --- | --- |
| C | Critical -- confinement or integrity breach reachable on a live path. |
| M | Major -- correctness loss on a shipped path (livelock, wrong state committed), honestly conditioned. |
| m | Minor -- a real defect whose trigger needs a narrower interleave or an error path. |
| n | Nit -- latent, diagnostic, or reachable only through a kernel-bug/error edge. |

## Prior-lane boundaries honored

- `audit-vmm-1`, `audit-vmx-worldswitch` (F-VWS-1..10, F-VWS-REV-1..3, F-VWS-CORR-REV-2..4): the host<->guest state boundary is healed/recorded; adjacent run-loop interior defects are reported here only where the boundary is named.
- `audit-vmexit-dispatch` (F-VXD-1..8): the dispatch-table surface. F-VR-1 is a *new* regression the F-VXD-6 heal introduced -- reported with the boundary named, not a re-report (F-VXD-6's own defect -- the post-advance partial commit -- stays healed).
- F-VMX-01/02, F-PU-6/F-MG2-1, F-ISWR-2, F-PE-2..6: not re-reported.
- F-CLR-REV-1: the five named space.rs sites (5792/5911/8067/8139/8492) are excluded; F-VR-7 is an adjacent cousin inside `vm.rs`'s provision body, named as such.

## F-VR-1 -- M: `sync_regs_from_vmcs` runs before `advance_guest_rip`, so the parked `regs.rip` latches the fault RIP and the next entry rewinds the guest -- every arm-advanced instruction re-executes forever

**Sites:** `kernel/src/arch/x86_64/vmxrun.rs:1364` (`vmx::sync_regs_from_vmcs(regs, &frame)` -- reads `VMCS_GUEST_RIP` before the retire), `vmxrun.rs:1500-1503` (`vmx::advance_guest_rip()` -- writes the VMCS field only), `vmxrun.rs:294` (`apply_regs_to_vmcs(regs)` on the resume path); `kernel/src/arch/x86_64/vmx.rs:3157-3165` (apply writes `VMCS_GUEST_RIP := regs.rip` unconditionally), `vmx.rs:3166-3184` (`sync_regs_from_vmcs` + its own contract comment); `kernel/src/vm.rs:3950-3953` + `:4035-4038` (`VcpuReg::Nrip` answers `regs.rip`).

**Mechanism chain:**

1. On any basic reason in `exit_advances_rip` (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS -- the healed F-VXD-1 table at `vmxrun.rs:1616-1627`), the exit fold first runs `sync_regs_from_vmcs` at `:1364`, which reads the *pre-advance* `VMCS_GUEST_RIP` into `regs.rip` (`vmx.rs:3179`: `regs.rip = vmread(VMCS_GUEST_RIP)`).
2. The retire then runs `advance_guest_rip()` at `:1501`, bumping only the VMCS guest-RIP field by `VM_EXIT_INSTRUCTION_LEN`.
3. On the next `SYS_VCPU_RUN` the resume arm calls `apply_regs_to_vmcs(regs)` at `vmxrun.rs:294`, which writes `VMCS_GUEST_RIP := regs.rip` (`vmx.rs:3160`) -- the *stale* fault RIP -- rewinding the guest back onto the instruction it just exited on.
4. The instruction re-executes, produces the identical exit, and the cycle repeats with no bound. A leg that simply re-issues `VCPU_RUN` without a door-side `SET_RIP` wedges the vCPU permanently; the `vmm_smoke` run loop (`vmm_smoke/src/main.rs:614+`) re-issues `vcpu_run` verbatim and never programs RIP between exits, so this is the default consumer posture, not an edge case.
5. Door-visible lie: `VcpuReg::Nrip` reads answer `regs.rip` (`vm.rs:4037`), which is now the fault RIP -- contradicting the written contract at `vmx.rs:3167-3171` ("run AFTER `advance_guest_rip` so the parked `rip` is the next instruction (`VcpuReg::Nrip` reads answer it)") and `vm.rs:3951` ("the arm's `advance_guest_rip` already folded the consumed instruction in"). A leg emulating via READ_NRIP answers the exited instruction's RIP.

**Boundary:** introduced by heal `3e6469b75` (F-VXD-6, `w25-fix-vmexit-dispatch`, PR #765). That heal moved the regs sync *ahead* of the retire to close a partial-commit window (a `?` between advance and sync could strand a half-updated image) -- correct fix for its own defect, but it regressed the `Nrip`/resume contract the sync was written against. TCG lanes never exercise the VMX arm (nested VMX is not exposed on this box; `--cpu host` required), so the livelock is invisible to every gate that ran the heal's suite.

**Impact:** honestly conditioned -- the arm is K-pending (executes only on the nested-KVM box), but when it runs, guest forward progress ends at the first emulated instruction: CPUID exits loop forever; every CR access loops; a guest `hlt` loops (each re-entry re-halts and re-reports `Halt`/`Pause`).

**Failure sequence:** guest `cpuid` -> exit reason 10 -> `sync_regs_from_vmcs` latches `regs.rip = fault RIP` -> `advance_guest_rip` writes `GUEST_RIP += len` -> `VmExit::Cpuid` reported -> leg re-issues `SYS_VCPU_RUN` -> `apply_regs_to_vmcs` restores the fault RIP into `GUEST_RIP` -> same `cpuid` executes again -> same exit -> never retires.

**Fix direction:** restore the post-advance truth into the image: run the trio sync (or a `vmread(VMCS_GUEST_RIP)` into `regs.rip`) after the retire, keeping F-VXD-6's Err-arm ordering intact (the `?`s between the record build and the sync must still not strand a half-synced trio -- the simple healed shape is: record build -> advance -> sync, since `advance_guest_rip` is the only fallible step between them).

**Confidence:** high -- mechanism verified end-to-end in source (sync site, apply site, contract comment, re-issue consumer); no other writer of `regs.rip` exists in the arm (grepped: only `sync_regs_from_vmcs` writes it post-exit; `cr_access_set_gpr`/`cr_access_source_gpr` touch GPR slots, never `rip`).

## F-VR-2 -- n: the SVM `VINTR` bookkeeping swallows `Vmcb` write errors -- a delivered `V_IRQ` can stay armed and be re-injected next entry

**Site:** `kernel/src/vm.rs:3754-3755` -- `let _ = vmcb.set_int_vector(0); let _ = vmcb.set_int_control(0);`

**Mechanism chain:**

1. On `VM_SVM_EXIT_VINTR` the pending virtual interrupt was delivered by hardware, so the arm clears the `V_IRQ` arm in the VMCB before the kick consume -- deliberately ahead of the fold (F-VXD-3: a delivered `V_IRQ` must not be re-armed by an early `Kick` return).
2. Both clears discard their `Result` via `let _ =`. A failed `set_int_vector`/`set_int_control` leaves `V_IRQ` armed with the delivered vector.
3. The next entry's consume then finds an armed `V_IRQ` that does not correspond to any live `pending_vector`/staged shadow and re-delivers the already-consumed vector to the guest.

**Failure sequence:** `VINTR` exit (delivered ext-int) -> VMCB write transiently refused -> `let _ =` swallows -> next `vmrun` re-enters with `V_IRQ` still armed -> the guest receives the same vector twice.

**Fix direction:** map the clears through `svm_err_to_vmm` like every neighboring write (the arm already refuses on VMCB read/write errors elsewhere), or fold both into one checked helper.

**Confidence:** high (the swallowed-Err shape is literal); impact honestly n -- needs a VMCB write failure, which is a kernel-bug-only path in practice. Adjacent cousin of the healed F-VXD-6 swallowed-Err class (boundary named).

## F-VR-3 -- n: the SVM arm consumes `init_pending`/`pause_pending` before entry and never relatches them on a refused entry -- the VMX arm was healed to (F-VWS-8)

**Sites:** `kernel/src/vm.rs:3542-3548` (`init_pending` consumed + cleared via `vmcb.reset_init_delivery()`), `vm.rs:3631-3633` (`pause_pending` read + cleared before `vmrun`); contrast `vmxrun.rs:1179-1191` (VMX arm's F-VWS-8 relatch on entry failure).

**Mechanism chain:**

1. `svm_vcpu_run` consumes `init_pending` (re-arming INIT delivery into the VMCB) and `pause_pending` before the single `svm_vmrun_stub` call.
2. Every `?` propagation *after* those consumes -- `set_guest_rax`, the guest-APIC `claim` writes (`write_u64(0xa8, ..)`), `read_int_control`, `read_guest_rax`, the record reads -- returns `Err` with the pendings dropped: a retried run has lost the INIT delivery the door committed and the pause fold the door staged.
3. `VM_SVM_EXIT_INVALID` (the hardware consistency-check refusal -- a refused entry by definition) falls through to `svm_exitcode_to_vmexit` as `Unknown{raw}` -- again with both pendings already consumed.
4. The VMX arm's F-VWS-8 heal relatches exactly these two pendings on its entry-fail path (`vmxrun.rs:1179-1191`); the SVM arm has no equivalent.

**Failure sequence:** `SYS_VM_VCPU_INIT` (INIT latch) -> `SYS_VCPU_RUN` -> `init_pending` consumed, `reset_init_delivery` committed -> a later `?` fails (e.g. a VMCB read in the claim block) -> `Err` -> retry -> the vCPU enters without its INIT image or pause marker.

**Fix direction:** relatch `init_pending`/`pause_pending` on the post-consume `Err`/`VMEXIT_INVALID` legs, mirroring the VMX arm's F-VWS-8 shape (or consume them only after the last fallible pre-entry step).

**Confidence:** high (consume sites and the missing relatch verified verbatim); impact honestly n -- every trigger path is a VMCB read/write error or an invalid-entry kernel bug, not a guest-reachable refusal.

## F-VR-4 -- n: the ModelOnly arm consumes the staged inject/pending/intercept machinery and discards it uncounted

**Sites:** `kernel/src/vm.rs:2365-2371` (`staged_inject` read + `None` written), `:2374-2395` (`staged_msr_intercepts`/`staged_io_intercepts` taken), `:2406-2447` (`pending_vector`/`pending_dest` consumed under the staged-or-reported partition), `:2450` (`let _ = (staged_inject, staged_msr, staged_io, pending_vector);`), `:2451` (`Ok(VmExit::Halt)`).

**Mechanism chain:**

1. A `SYS_VM_INJECT_INTERRUPT`/`SYS_VCPU_KICK` commit that lands a staged vector on a ModelOnly vCPU is consumed at the next run entry -- the fields are cleared and the values bound.
2. The arm then discards them into `let _ = (...)` and reports `Halt`: the committed vector is neither delivered nor reported, and -- unlike the W17 contract's census paths on the hardware arms -- no counter records the drop.
3. `staged_inject_tail` is not consumed at all: a demoted ext-int parked in the tail survives the head's consume and parks on the vCPU indefinitely (inconsistent consume shape vs the hardware arms, which drain the tail through the defer/age machinery).

**Failure sequence:** `SYS_VM_INJECT_INTERRUPT` (vector 33) commits onto a ModelOnly vCPU -> next `SYS_VCPU_RUN` consumes the stage -> `let _ =` drops it -> `VmExit::Halt` -- a successful door commit silently vanishes from every accounting surface.

**Fix direction:** keep the consume honest -- either drop the staged machinery on a model arm with a census write (the W17 `*_DROP` counters exist), or leave the stage parked and report `Halt` without consuming.

**Confidence:** high (literals verified); impact n -- ModelOnly is the test-persona backend and the drop is silent, not divergent into hardware.

## F-VR-5 -- m: `table_slot` reuse carries a stale `inject_dest`/`pending_dest` across destroy+create, and a dead-slot `pending_dest` wedges the shared pending latch

**Sites:** `kernel/src/cap/space.rs:17519-17530` (vCPU teardown clears `vcpu_table[slot]` + the guest-APIC `populated`/`reset_target`, and nothing else); `kernel/src/vm.rs:1596` (`pending_dest = take_inject_dest()` rides each commit), `vm.rs:1611-1633` (the designation latch), `vm.rs:3597-3602` (the run arm's `pending_own` matches `table_slot`).

**Mechanism chain:**

1. `SYS_VCPU_KICK`'s designate records `irq_injection.inject_dest = table_slot`; the next `SYS_VM_INJECT_INTERRUPT` commit moves it into `pending_dest`. Both cells key on the *slot index*, not the `(slot, vcpu_id/generation)` identity.
2. Teardown frees the slot (`vcpu_table[table_slot] = None`, `bus.populated` cleared, `reset_target`) but never touches `irq_injection`.
3. **Generation drop (class 4):** designate -> vCPU destroyed -> a new vCPU is created on the same slot -> the next inject commit takes `dest = Some(slot)` -> `pending_own` matches the *new* vCPU's `table_slot` -> a vector designated for a dead vCPU is delivered to an unrelated fresh vCPU.
4. **Sticky latch (classes 4+5):** a `pending_vector` already committed with `pending_dest = dead slot` makes `pending_own` false on every live vCPU (`Some(d) if d != table_slot` filters all of them), so the pending can never be consumed -- and `inject_interrupt`'s `pending_vector.is_some()` gate (`vm.rs:1589-1591`) then refuses every subsequent commit `InjectOccupied`. The wedge clears only at `SYS_VM_RESET` (`reset_delivery_epoch` clears `pending_vector`/`pending_dest`/`inject_dest` -- the one surface that does scrub them, verified at `vm.rs:2004-2010`) or, for the designate half, if slot reuse happens to re-open the destination.

**Failure sequence (dead-slot wedge):** designate-kick on vCPU slot 1 -> `SYS_VM_INJECT_INTERRUPT` 33 commits (`pending_dest = 1`) -> vCPU 1 torn down before it ever runs -> `SYS_VM_INJECT_INTERRUPT` 34 -> `InjectOccupied` forever until `SYS_VM_RESET` -- and if a *new* vCPU lands on slot 1 first, the stale pending is delivered to it on its first run.

**Fix direction:** at vCPU detach/free, scrub `inject_dest`/`pending_dest` (and refuse or drain a `pending_vector` designated to the dying slot); better, key the designation on `(table_slot, vcpu id or boot_generation)` so a slot reuse cannot inherit it.

**Confidence:** high (all four state cells and the teardown's silence verified verbatim); impact m -- a live mis-delivery to the wrong vCPU plus a door-visible wedge, conditional on a designate/die/reuse interleave.

## F-VR-6 -- m: `guest_apic_runtime::observe` commits the shadow's side-effects before the RIP write that completes the emulation -- an `Err` propagates with IPIs delivered / ISR retired, and the retry delivers them again

**Sites:** `kernel/src/vm/guest_apic_runtime.rs:279` (`bus.local[target].eoi()` -- ISR retire inside the lock), `:325` (`bus.send(target, icr, x2, populated)` -- IPI delivery into recipients' IRRs), `:343` (`drop(bus)`), `:345-347` (`v.reg_write(VcpuReg::Rip, next)?` -- the only fallible step after the commits); call site `vm.rs:2491` (`result.and_then(|exit| observe(..))`).

**Mechanism chain:**

1. For a `complete` LAPIC-window store (EPT-violation/NPF arm only -- the MSR arms carry `next = None`), `observe` performs the shadow side-effect (EOI retires the top ISR bit; ICR `send` sets IRR bits on every recipient; ICR-high/LVT/deadline config lands) while still holding the bus lock.
2. It then drops the lock and calls `reg_write(VcpuReg::Rip, next)?` to retire the emulated store.
3. On the SVM backend `reg_write` goes through `vmcb.set_guest_rip`, which is fallible; a failure propagates `Err` out of `run` *with the side-effects already committed* -- the run reports failure while the IPIs are sitting in recipients' IRRs and the ISR bit is gone.
4. The next run re-faults on the same LAPIC store (the RIP was never advanced), `store()` re-decodes, `send()`/`eoi()` fire a second time: the sibling LAPICs see a double IPI, or `eoi()` retires the *next* vector in the ISR -- a virtual-interrupt accounting divergence (class 7): shadow committed while the real write was refused.

**Failure sequence:** guest `mov [0xfee00000+0x300], icr` -> NPF/EPT exit -> `send` arms IRR on targets -> `set_guest_rip` fails transiently -> `Err` -> re-run -> `store` re-decodes -> `send` arms IRR again -> each recipient's LAPIC sees the IPI twice.

**Fix direction:** write the advancing `Rip` inside the bus-lock critical section *before* the side-effect arms run, or stage the side-effects and commit them only after the last fallible step (the same all-or-nothing shape the reset transaction uses).

**Confidence:** high (ordering + the propagating `?` verified in source); impact honestly m -- the window needs a VMCB write failure on the SVM arm; VMX/ModelOnly `reg_write` is infallible, so exposure is SVM-side.

## F-VR-7 -- n: `provision_vcpu_state` bumps `next_asid` before the VMCB allocation that can fail -- a refused `SYS_VCPU_CREATE` leaks an ASID with no object to retire it (F-CLR-REV-1-adjacent cousin)

**Sites:** `kernel/src/vm.rs:2950-2956` (`*next_asid += 1` at `:2954` before `VmcbPage::new_zeroed()` at `:2955-2956`); `kernel/src/cap/space.rs:8113-8116` (the `insert_cap_slot` rollback frees the registry slot but likewise cannot return the consumed ASID).

**Mechanism chain:**

1. The door's F-CLR-REV-1 hardening moved the *registry-capacity* check ahead of provisioning with the comment "a failed alloc after provisioning would consume an ASID with no object to retire it" (`space.rs:8066-8068`) -- honored at the registry layer.
2. Inside `provision_vcpu_state` the same shape survives one level down: `next_asid` is incremented before the VMCB page allocation, so an OOM at `new_zeroed` consumes an ASID permanently (the pool is monotonic; ASIDs are never recycled).
3. The `insert_cap_slot` failure rollback (`space.rs:8115`) frees the registry object but the ASID is already committed to the Vm's counter -- same leak on the second refusal arm.
4. Repeated refused `SYS_VCPU_CREATE`s drain `next_asid` to `asid_count`, after which every create refuses `VcpuTableFull` -- a bounded but real exhaustion surface keyed to a resource the guest provably never used.

**Fix direction:** bump `next_asid` only after every fallible step in the provision has succeeded (or carry the allocated ASID in a guard that returns it on drop).

**Confidence:** high (ordering verified verbatim); impact honestly n -- requires PMM exhaustion or repeated cap-insert failures, and the pool is finite-but-large. Named boundary: this is the `vm.rs`-resident counter half of the F-CLR-REV-1 class, not one of the five named space.rs sites.

## Honest negatives (verified clean)

- **Both arms consume the mid-flight/entry kick before the RIP fold** (VMX `vmxrun.rs` kick consume ahead of `advance_guest_rip`; SVM `vm.rs:3767-3774` before the NRIP fold at `:3791-3805`) -- the F-VXD-3 lost-decode class stays closed.
- **The EFER-`wrmsr` legality folds exist on both arms and are fail-closed**: VMX `w21_efer_gp` (`vmxrun.rs:1343-1356`) and the SVM twin (`vm.rs:3785-3818`) both skip the retire, report `Exception{0x0d}`, and default-to-illegal on a backend read error (`unwrap_or(true)`).
- **`exit_advances_rip`/`svm_exit_advances_rip` name only emulated, instruction-caused reasons** (the healed F-VXD-1 allowlist); a never-emulated instruction re-faults in a bounded leg-visible loop instead of a silent retire.
- **The `SYS_VCPU_RUN` arm refuses `cpu_index >= 64` before the u8 cast** (`mod.rs:8097-8103`), takes `enter_vcpu_run` before `CAP_SPACE`, and runs the vCPU under its own latch after `CAP_SPACE` drops -- the F-VMM-1-4 mask-truncation class stays closed.
- **`vm_inject_interrupt` holds every populated vCPU latch in slot order** for the whole mutation, checks occupancy (including the W17 demotable exception-priority rule) before any write, and reads `inject_dest` before the commit (`space.rs:12071-12131`).
- **`vcpu_create` runs every fallible check before the first registry mutation**, preflights registry capacity ahead of `provision_vcpu_state`, and rolls back the registry slot on `insert_cap_slot` failure (`space.rs:8057-8117`).
- **`vm_reset`/`reset_delivery_epoch` is all-or-nothing by construction** (`checked_add` first, every later write infallible) and does scrub `pending_vector`/`pending_dest`/`inject_dest` (`vm.rs:2004-2010`) -- the epoch boundary the F-VR-5 wedge defers to.
- **`vm_vcpu_init` gates dying/non-Parked/kick under the target latch** and authors `wait_sipi`/`init_pending` inside `init_vcpu_delivery` (`space.rs:12369-12448`, `vm.rs:2048+`).
- **`reset_entry_surface` clears the VM-entry intr-info/err-code/interrupt-window arm** and names its refusal in the census -- a residue is provably dead because the entry arm rewrites all three unconditionally (`vmxrun.rs:1551-1591`).
- **`map_range_typed`/`unmap_4k` are failure-atomic at the tracker layer**: validation + overlap refusal + tracker-capacity preflight before the backend walk, unwind through `unmap_range_reverse` with stranded-leaf census, coalesce commits only after the walk succeeds, interior-on-full refuses before the walk (`vm.rs:999-1157`, `:1407-1432`).
- **The `Claim` lifecycle restores its event on every early-`Err` path** via `Drop` (`guest_apic_runtime.rs:41-48`) and `complete(interrupted)` re-queues an entry-injected event that never landed.
- **`kick` never spins on the vCPU latch** (`try_lock` + `dying_mirror` fallback, `vm.rs:2647-2675`) and the resident IPI is gated on a published logical CPU.
- **The `pending_own` staged-or-reported partition holds on both arms**: a `<32` commit targeted at a reporting sibling is not consumed onto the wrong instruction stream (the F-DA-4 guard, `vm.rs:2413-2429` and `:3586-3613`).
- **`helpers.rs` carries no VM-specific helpers** -- the door arms' generic cap/thread machinery (`current_cspace_root`, cptr lookups) is shared, well-trodden code.

## Coverage / limitations

**Deep-walk spine (every line read):** `kernel/src/vm/guest_apic_runtime.rs` (363), `kernel/src/guest_apic.rs` (315), `kernel/src/arch/x86_64/vmxrun.rs` (1,627) -- 3 files, 2,305 lines.

**Enumerated read-at-site (the run/inject/door/provision interiors):** `kernel/src/vm.rs` (~3,900 of 4,601 lines: object/latch scaffolding, encode, gmem map/unmap/consult doors, inject machinery, `run` incl. ModelOnly + both dispatches + `observe` wrap, `pause`/`kick`/`detach`, provision paths, `reset_delivery_epoch`/`init_vcpu_delivery`, SVM arm + NRIP fold + exit table, reg/sreg doors; the remaining ~700 lines -- early struct/field boilerplate -- sweep-audited for the dispatch's defect-class signatures), `kernel/src/arch/x86_64/vmx.rs` (~1,000 of 3,234: `advance_guest_rip`, `apply`/`sync` regs+sregs, `emulate_cr0_write`/`emulate_cr4_write`, `efer_wrmsr_illegal`, `sreg_effective`, `configure_vmcs_guest_state`, `adjust_control`), `kernel/src/arch/x86_64/svm.rs` (~900 of 2,349: `svm_vmrun_stub` asm + invariant, `ensure_bsp_host_svm`/`populate_hsave`, `VmcbPage` doors incl. `efer_wrmsr_illegal`/`set_guest_rip`/`set_hlt_intercept`, `lapic_exit_vector`, maps/`SvmDebugRegs`), `kernel/src/syscall/mod.rs` (every VM door arm: 7837-8159, 8229-8274, 8918-8949), `kernel/src/cap/space.rs` (`vcpu_create`/`vm_derive_gmem` 8028-8183, `vm_inject_interrupt` 12039-12138, `vm_reset`/`vm_vcpu_init` 12232-12462, teardown `free_vcpu` 17495-17543), `kernel/src/syscall/helpers.rs` (structure verified -- no VM helpers), `vmm_smoke/src/main.rs` (the `vcpu_run` re-issue callsite).

**Not covered:** live nested-KVM runtime behavior (the VMX arm has never run on this box -- F-VR-1's livelock is statically proven, not observed), real IPI/interrupt-window timing races (static reachability proven where claimed; frequency unbounded), the ring-3 VMM leg's own emulation correctness (a separate surface -- the `vmm_smoke` re-issue posture was read only as the consumer that makes F-VR-1 a livelock rather than a nit), and `vmm_smoke/src/boot/insn.rs` beyond the `Op`/decode contract the kernel mounts verbatim.

## Recommended fix order

1. **F-VR-1** (M) -- re-sync `regs.rip` to the post-advance VMCS truth so the parked image carries the next instruction; the only defect that wedges a whole backend.
2. **F-VR-5** (m) -- scrub/key `inject_dest`/`pending_dest` on teardown so a slot reuse can neither mis-deliver nor wedge the pending latch.
3. **F-VR-6** (m) -- make `observe`'s complete arms all-or-nothing: advance RIP before (or atomically with) the shadow side-effects.
4. **F-VR-2** (n) -- propagate the V_INTR bookkeeping errors instead of `let _ =`.
5. **F-VR-3** (n) -- relatch `init_pending`/`pause_pending` on the SVM arm's refused-entry legs (F-VWS-8 parity).
6. **F-VR-7** (n) -- commit `next_asid` only after provisioning succeeds.
7. **F-VR-4** (n) -- count or park the ModelOnly arm's consumed inject machinery instead of `let _ =` discard.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib r_audit_vm_runloop` (records pins green; `defect_vr*` pins expected-red until a fix lane lands)
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021` on the authored pin module
- US-ASCII on authored files
- verbatim tails in `kernel/logs/solo-integration/audit-vm-runloop.cmd.txt`

## Corrective addendum (corr-w25-vcpu-pending-relatch)

Lane `corr-w25-vcpu-pending-relatch` (branch
`feat/corr-w25-vcpu-pending-relatch`, fork `48e7b79ac`) healed the
consumed-pending/not-relatched family below in `kernel/src/vm.rs`;
corr doc `docs/tracku/CORR_W25_VCPU_PENDING_RELATCH.md`, pin
`r_corr_w25_vcpu_pending_relatch`. Rows here close the findings;
the review text above stays verbatim.

| id | status | closure |
|----|--------|---------|
| F-VR-2 | CLOSED | the VINTR bookkeeping's `let _ =` swallow is gone file-wide -- `vmcb.set_int_vector(0)`/`set_int_control(0)` map through `svm_err_to_vmm` inside the VINTR leg ahead of the kick consume; defect `defect_vr2_svm_vintr_bookkeeping_checked` flips green on the real literals |
| F-VR-3 | CLOSED | `SvmEntryRelatch` (Drop guard armed at the first consume) relatches `init_pending`/`pause_pending` on every post-consume `?` Err leg and on `VM_SVM_EXIT_INVALID`; any other exit code disarms it -- the F-VWS-8 shape the VMX arm writes verbatim; defect `defect_vr3_svm_relatches_entry_pendings` flips green on `init_pending = true`/`pause_pending = true` inside `fn svm_vcpu_run` |
| F-VR-4 | CLOSED | the ModelOnly arm's `let _ = (...)` discard is gone file-wide -- the staged slots (incl. `staged_inject_tail` + `staged_inject_code`/`staged_inject_age`, previously never consumed) drain into the new `W17_MODEL_DROP` census; defect `defect_vr4_model_arm_accounts_consumed_inject` flips green on the real literal |

## Corrective addendum (corr-w25-vmx-rip-order)

| id | status | closure |
|----|--------|---------|
| F-VR-1 | CLOSED | `regs.rip` re-folds from the post-retire `VMCS_GUEST_RIP` via new `vmx::read_guest_rip()`, landed immediately after the advance and before the HLT/`Pause` early return (`vmxrun.rs:1519-1520`, helper `vmx.rs:2109-2112`); the trio sync keeps its pre-retire position (F-VXD-6 ordering intact -- `rsp`/`rflags` are never written by the retire) so the parked image now answers the next instruction on `VcpuReg::Nrip` reads and the next entry's unconditional `apply_regs_to_vmcs` restores it instead of rewinding the guest onto the exited instruction. Defect pin `defect_vr1_parked_rip_is_post_advance` flips green via `run[adv..].contains("regs.rip")`. SVM arm boundary checked: `svm_vcpu_run` commits `vmcb.set_guest_rip(next)` (NRIP/EXITINFO2-sourced) inside its own exit fold and the VMCB persists between runs -- no parked-image reapply exists on that arm, so the ordering defect is VMX-arm-specific (named, not healed). |

## Corrective addendum (corr-w25-vcpu-lifecycle-order)

Lane `corr-w25-vcpu-lifecycle-order`, branch
`feat/corr-w25-vcpu-lifecycle-order`, branched off the
`wave1-integration` tip `48e7b79ac` (which already carries this
audit merge -- PR #812). Heals F-VR-5, F-VR-6, F-VR-7 -- the
lifecycle/commit-order family -- with real literals inside
`kernel/src`; F-VR-1..4 remain OPEN to their own sibling lanes.
Defect pins: `defect_vr5_teardown_scrubs_inject_designation`,
`defect_vr6_observe_commits_after_last_fallible`,
`defect_vr7_asid_commits_after_provision` in
`kernel/tests/r01a-host/src/r_audit_vm_runloop.rs` -- all three
flip green on the healed literals, never edited asserts. The
frozen pins that record the defective pin-point state
(`lexical_recount`, `defective_sites_verbatim_at_pin`,
`census_re_derived_at_pin_point`) go red at this lane's head --
the standard frozen-collateral class the integrator re-derives at
merge, verbatim-red disclosed in the sidecar.

| id | status | closure |
| --- | --- | --- |
| F-VR-5 | CLOSED | `free_vcpu` (kernel/src/cap/space.rs) now scrubs the dying slot's designation: `inject_dest` compare-exchanged back to `INJECT_DEST_NONE` when it names `table_slot`, and a `pending_dest == Some(table_slot)` latch drains `pending_vector` + `pending_dest` together (the `reset_delivery_epoch` scrub narrowed to the dying slot) -- a slot-reused vCPU inherits nothing and a dead-slot pending can no longer wedge the shared latch `InjectOccupied`. Pin `defect_vr5_teardown_scrubs_inject_designation` green: `fn free_vcpu(` body carries `inject_dest`/`pending_dest`/`irq_injection`. |
| F-VR-6 | CLOSED | `guest_apic_runtime::observe` (kernel/src/vm/guest_apic_runtime.rs) now runs the complete arms' only fallible step -- `v.reg_write(VcpuReg::Rip, next)?` -- inside the bus-lock critical section BEFORE the shadow side-effects commit: a `retires` match computes completion without mutating (EOI always; ICR-low exactly when `send` would Deliver, decided on the read-only `targets` surface plus the legality predicate), so a refused `set_guest_rip` propagates with every LAPIC state untouched -- the F-VD-2 effect-before-retire ordering the fix direction named. Pin `defect_vr6_observe_commits_after_last_fallible` green: the banned `drop(bus); if complete { if let Some(next) = next { v.reg_write(...) }` ordering is gone. |
| F-VR-7 | CLOSED | `provision_vcpu_state` (kernel/src/vm.rs) now bumps `*next_asid` only after `VmcbPage::new_zeroed()`, `set_asid`, and `set_guest_boot_real_mode` have all succeeded -- a refused `SYS_VCPU_CREATE` leaves the bounded ASID pool untouched (the F-CLR-REV-1 registry-preflight shape, one level down). Pin `defect_vr7_asid_commits_after_provision` green: `VmcbPage::new_zeroed()` precedes `*next_asid += 1`. |

Corr doc `docs/tracku/CORR_W25_VCPU_LIFECYCLE_ORDER.md`; corr pin
`kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs`;
sidecar `kernel/logs/solo-integration/corr-w25-vcpu-lifecycle-order.cmd.txt`;
gate logs `kernel/logs/corr-w25-vcpu-lifecycle-order/`.
