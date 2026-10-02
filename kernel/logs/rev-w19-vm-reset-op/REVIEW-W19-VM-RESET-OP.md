# REVIEW: w19-vm-reset-op (hostile independent review)

Lane: `rev-w19-vm-reset-op` (branch `rev/w19-vm-reset-op`)
Subject: `feat/w19-vm-reset-op`, PR #252, merged at
`54bb5e0fd89bc50fe04b01d607da3108b9805b05` with merge-bake
`50da743d9d5f8b470ba5aece93f03fe4f3093829` (lane commit
`13b421ac1d6cab0e22d7f8e0975e017632bc6e30` over base
`adb70063d75a4a8834f5c8a9b1de9f7a51da4069`)
Doc under review: `docs/tracku/W19_VM_RESET_OP.md`
Canonical log under review:
`kernel/logs/w19-vm-reset-op/carrier-release.host-smp1-m768.log`
(re-hashed sha256
`81346c809cb8a19bfeccd00bc311d5a3b523d097ba3e1a0899a15a664fcaab86`,
76,851 lines -- matches the sidecar's citation)
Scope: read-only on production files and lane files; every claim
re-derived independently from source and the committed artifacts.
Reviewed at merge-bake tip `50da743d9`. One integrator-window
bookkeeping heal landed in-lane (below) -- the tip did not
compile.

Verdict: **REVISE** -- 0 critical / 0 major / 2 minor / 1 note,
plus one integrator-window defect (healed in-lane).

The lane's substantive claims all re-derive SOUND. The door's
gate + all-parked guard + zero-mutation refusal shape, the
documented lock order, the extracted transaction core
(generation-first `checked_add`, all-or-nothing clears,
commit-last `boot_generation`), the VMX/SVM backend clears with
non-fatal residue, the dispatch out-convention (`RAX=0`,
`RDX=generation`), the ABI twins + manifest + boundary-doc census
cells + gated `--amend` record, the leg's op-gated commit path,
and the audit's source-bound re-aim (extracted production body,
NMI witness dead, quotient re-closed at 3518 states / 847,730
edges) all verify byte-for-byte. The committed carrier log is
honest: `reqs=0` -- the op is unexercised on real HW under the
standing trampoline bound, and the lane names the bound rather
than claiming coverage. The defects: the leg's defer arm cannot
distinguish the op's transient `VmBusy` from its permanent
refusals (both land on `SYS_ERR_VM_INVALID`), so a dying or
missing Vm wedges `w17r_pending` forever; and the doc's
lock-order clause asserts a hold discipline the implementation
does not implement (and which contradicts the clause's own
preceding sentence). The integrator-window defect: the merge
left two duplicate `pub mod` END decls in
`kernel/tests/r01a-host/src/lib.rs` -- the serial suite did not
compile at tip (E0428); healed in-lane as a bookkeeping admit.

## Verified claims (independent re-derivation)

### C-1 Door gate + all-parked guard + zero-mutation refusal -- SOUND

`kernel/src/cap/space.rs::vm_reset` (around :11479): gate order
verified line-by-line -- `slot_matches_handle(CapType::CNode,
root)` -> `lookup_slot_cap` -> `CapType::Vm` + `CapRights::WRITE`
-> `require_valid_cdt`. The per-slot loop then scans
`any_thread_active_vcpu_is(vcpu_id)` BEFORE touching
`vcpu.latch`, then under the latch checks `dying` /
`run_state != Parked` / `kick_pending` (Acquire); every refusal
returns before `reset_delivery_epoch` runs, so zero mutation on
the busy path. `latched`/`vcpu_ptrs` are `heapless::Vec`
capacity `MAX_VCPUS_PER_VM` -- the push-failure
`OutOfMemory` arm is defensive (the table's own capacity bounds
population) and returns before any mutation, with all acquired
guards dropped on unwind. The `active_vcpu` marker is bound
under `CAP_SPACE` in `vcpu_run_prepare`, and `vm_reset` holds
`CAP_SPACE` for the whole transaction (dispatch arm) -- the
scan is airtight: no marker can appear between scan and latch.

### C-2 Lock order -- SOUND (implementation); doc text wrong -- F-2

The door's order is `CAP_SPACE` (held for the whole syscall arm)
-> each vCPU `latch` in `vcpu_table` slot order, ALL held
simultaneously in the `latched` Vec through
`reset_delivery_epoch` + the backend clears -> `VMX_RUN_GATE`
inside `reset_entry_surface` (:1151). `vmxrun.rs` documents the
downstream order `vcpu.latch -> VMX_RUN_GATE ->
BSP_HOST/LAST_VMEXIT -> PMM/SERIAL` and the gate is never taken
in IRQ context (`handle_vmexit` does not touch it). Every
multi-latch sibling (inject door, teardown `park_preflight`)
acquires in the same slot order, so the hold set is consistent
and deadlock-free. The implementation is sound -- but the doc's
clause 3 literal "No latch is held across another latch's
acquire" is FALSE (see F-W19VMR-REV-2): the door holds every
latched guard across every subsequent acquire by construction.

### C-3 Transaction core -- generation-first, all-or-nothing -- SOUND

`kernel/src/vm.rs::reset_delivery_epoch` (~:1837): `boot_generation
.checked_add(1)` is the first fallible step, before any write;
then `pending_vector.take()` + the per-vCPU clears
(`staged_inject`/`_code` take, `staged_inject_tail.clear()`,
`staged_inject_age = 0`, `reported_exception`/`reported_pf_qual`
take, `last_exit_hlt = false`); `boot_generation = next` is the
last write. Every write between check and commit is infallible
-- all-or-nothing holds. Exhaustion maps
`VmGenerationExhausted -> SYS_ERR_VM_DENIED` with no mutation
(the impl lane's compiled slice runs this on the extracted body).

### C-4 Backend clears + non-fatal residue -- SOUND

`vmxrun::reset_entry_surface` (:1150): `VMX_RUN_GATE.lock()` ->
`init_bsp_vmxon` -> `ensure_vmx_stack` -> `ensure_current_vmcs`
-> vmread/vmwrite 0x4016=0, 0x4018=0, RMW 0x4002 clearing bit 2.
Each failure maps to `census.backend_errors` (non-fatal, printed
by name). Residue is provably dead: the entry arm rewrites
0x4016 (`intr_info`) and 0x4018 (`exc_code`) unconditionally at
:790-792 and recomputes the 0x4002 window bit from
`deferred_ext` every entry (:773-781) -- a stale clear failure
cannot survive the next `vmenter`. SVM clears `V_IRQ` via
`set_int_vector(0)`/`set_int_control(0)` after counting the
armed bit; ModelOnly is a no-op arm. The census print
(:11562-11580) names every cell verbatim:
`SYS_VM_RESET gen= total= pend= head= code= tail= age= exc=
pfq= hlt= backend= berr=` with `total` = the discard sum
excluding `berr` -- honest.

### C-5 Dispatch arm + out-convention -- SOUND

`kernel/src/syscall/mod.rs`: `CAP_SPACE.lock()` held for the
whole `space.vm_reset(...)`; `frame.rdx = generation` written
only on `Ok`; error path prints + `as_return_code()`. ABI twins
`SYS_VM_RESET: u64 = 93` (kernel + shared), `//!` register-map
row, `libveridian::vm_reset` wrapper, manifest arm + body
`sha256:44fdbcfe1d58597f`, census cells `arms = 92`,
`members = 94`, boundary doc `104 pub const SYS_* names over 92
rows` + `_` floor `>= 94` -- all cells re-derived at tip.

### C-6 Leg commit path rides the op -- SOUND mechanics; refusal
class defect -- F-1

`vmm_smoke/src/linux_leg.rs` (:5202): `w15_inj_in_flight` ->
defer; `w17r_commit >= W17R_MAX_RESETS` (2) -> drop pending;
`match vm_reset(vm_cptr)` -- `Err(e) if e == SYS_ERR_VM_INVALID`
-> `w17r_defer += 1` (pending stays latched); any other `Err`
-> `w17r_refused += 1` + print + `w17r_pending = false`;
`Ok(generation)` -> `w17r_commit += 1`, `w19_last_gen`, restage +
model rebuild + `author_vcpu_entry` -- commit strictly after the
kernel op succeeds. The census tail `w17r done: reqs=0 kbd=0
cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0 pending=0
script=0/90` (:76849) is verbatim in the committed log. The
mechanics are exactly the documented shape -- BUT the defer arm
keys on a wire class the op also emits for permanent refusals
(F-W19VMR-REV-1).

### C-7 Audit re-aim is source-bound -- SOUND (strengthened)

`r_deep_interrupt_audit.rs` engine(): `reset_delivery_epoch` is
extracted by the same `function()` brace-balanced extractor used
for the inject/consume/relatch bodies and emitted inside the
same `impl VmObject` block (:66-76) -- the production body
compiles verbatim as a method of the model's VmObject.
`System::reset` composes the extracted body + `vmx::
clear_surface()` mock exactly as `System::door` composes
extracted consume + hand-modeled prologue. `visit()`
canonicalizes `boot_generation = 0`, so every reset edge lands
on the already-seen all-clear state: `seen.len() = 3518`
unchanged, edges `844212 + 3518 = 847730`. The `reset_epoch`
scenario seeds every surface, asserts the census tuple
(1,1,1,1,1,1,1,1), runs the NMI witness dead post-reset, and
asserts exhaustion refusal with `(e.vm, e.cpus) == before`.
The re-aim is strictly stronger than the constant-check stub it
replaced.

### C-8 Committed-log honesty -- SOUND

sha256 `81346c809cb8a19b...` re-hashed on the committed file;
76,851 lines; terminal marker `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT` present; `w4 run done: exits=13399
guest_bytes=1577`; the lane names its own bound (`reqs=0` under
the standing `rip=0x9a03b` trampoline bound -- the guest never
emits a reset request) rather than claiming real-HW coverage.
ModelOnly + compiled extracted-core proof is the committed floor
and is honestly framed.

### C-9 Merge-pair file set -- SOUND

`git diff --name-only 54bb5e0fd^1 54bb5e0fd` = exactly the
lane's declared ownership: `.gitignore`, TRACK-U row, manifest +
boundary doc, `docs/tracku/W19_VM_RESET_OP.md`, both lane logs +
sidecar, `kernel/src/{vm,cap/space,arch/x86_64/vmxrun,syscall/
{abi,mod}}.rs`, `shared/src/syscall_abi.rs`,
`libveridian/src/syscalls.rs`, `vmm_smoke/src/linux_leg.rs`,
`r_deep_interrupt_audit.rs`, `r_w19_vm_reset_op.rs`, `lib.rs`.
Zero bytes outside the declared surface. (The merge-bake
`50da743d9` separately records the fused-dispatch `body
SYS_IRQ_CONTROL` drift with its own `merge-w19-vm-reset-op`
record row -- honest union-bake.)

## Hostile angles tried and closed

- **Mutation outside the op:** every writer of the named
  delivery surfaces runs under `CAP_SPACE` (inject door,
  teardown `park_preflight`/`free_vcpu`, dispatch arm) or under
  the vCPU's own `latch` (the run arm's consume/reflect/demote
  window) -- and `vm_reset` holds `CAP_SPACE` + every vCPU latch
  of the VM, so no concurrent writer exists during the
  transaction. `pending_vector` writers at vmxrun.rs:308/343,
  vm.rs:1469/3120 all covered.
- **Door firing between generation bump and clear:** impossible
  -- the inject door needs `CAP_SPACE`, which the op holds from
  gate through census print.
- **vCPU attached mid-op:** attach paths run under `CAP_SPACE`;
  serialized. `vcpu_run_prepare` binds `active_vcpu` under
  `CAP_SPACE` too, so the all-parked scan cannot be raced.
- **Second-VM isolation:** the transaction touches only the
  target Vm's `irq_injection` + its own `vcpu_table` slots;
  `CAP_SPACE` serializes the op globally, and no cross-VM
  surface exists.
- **Populated slot naming an unresolvable object:** unreachable
  -- `free_vcpu` clears the table entry and the registry entry
  together under `CAP_SPACE`, and the quarantine path keeps BOTH
  (:16497-16499), so a populated slot always resolves. The
  `else`-skip arm is defensive, not a defect.
- **`latched`/`vcpu_ptrs` push failure:** capacity =
  `MAX_VCPUS_PER_VM` = the table's own bound; unreachable, and
  on the defensive path all guards unwind (no leak).
- **Backend clear under a run-arm hold:** `vcpu_run` is
  BSP-only (`cpu != 0` refuses at :204); `handle_vmexit` never
  takes `VMX_RUN_GATE`; the gate's downstream order is
  documented and reset_entry_surface's inner acquires
  (BSP_HOST/PMM) are leafward of it.
- **`w17r` restage re-polluting the new epoch:** the
  `RESET_PRESERVES_DELIVERY` const in the audit asserts the
  extracted leg block and `author_vcpu_entry` contain no
  `staged_inject`/`staged_inject_tail`/`pending_vector` writes;
  the model rebuild is leg-side state.

## Findings

### F-W19VMR-REV-1 (m) -- the leg's defer arm cannot distinguish
transient `VmBusy` from the op's permanent refusals

`VmmError::VmBusy => syscall::SYS_ERR_VM_INVALID` (vm.rs:256)
shares its wire code with `VmNotFound`, `VcpuDying`,
`VcpuNotParked`, `InjectOccupied` and the rest of the INVALID
family (:243-255). The leg's defer arm is `Err(e) if e ==
SYS_ERR_VM_INVALID` -- so every refusal class the door can
return lands in the retry-forever arm. `VmBusy` is retryable by
design only for genuinely transient states (a vCPU entered, a
kick in flight). But the door also reaches `VmBusy` on
`latch.dying` -- and section-9.6 quarantine keeps `dying` set
FOREVER (`free_vcpu` :16491-16499 keeps the object + table slot
live for auditability): a Vm with one quarantined vCPU can never satisfy
the all-parked guard, so `SYS_ERR_VM_INVALID` there is a
permanent refusal the leg will defer on indefinitely --
`w17r_pending` never clears, `w17r_refused` never counts, and
`W17R_MAX_RESETS` bounds only commits, not defers. Same wedge on
`VmNotFound` (cap valid, object gone). This contradicts the
lane's own contract text -- "any other typed refusal drops the
request uncommitted" -- which is unimplementable while the wire
class conflates busy with permanent. Corrected state: the
transient class is wire-distinguishable (e.g. `VmBusy` maps to
its own refusal code -- it is produced only by `vm_reset`, so a
new code is clean), or the leg bounds defers.

### F-W19VMR-REV-2 (m) -- doc clause 3 asserts a hold discipline
the implementation does not implement

`docs/tracku/W19_VM_RESET_OP.md` :56 says "No latch is held
across another latch's acquire." False: `vm_reset` pushes every
vCPU's `MutexGuard` into the `latched` Vec and holds ALL of them
through `reset_delivery_epoch` + the backend clears -- that
hold-across-acquire IS the transaction (the source comment at
space.rs gets it right: "the guard and the clear are the same
hold"). The sentence also contradicts the doc's own parenthesis
two lines earlier ("a latch is taken, checked, and held through
the transaction"). Corrected state: the clause describes the
actual discipline -- latches accumulate in `vcpu_table` slot
order and all are held through the transaction, consistent with
every sibling multi-latch path.

### F-W19VMR-REV-3 (n) -- the non-BSP caller shape is un-named

`reset_entry_surface` runs `init_bsp_vmxon`, which refuses
`NonBootstrapCpu` on any non-BSP caller -- so a `SYS_VM_RESET`
dispatched on an AP commits the transaction with every backend
clear failed (`berr = N`): the cells clear, the generation
bumps, and the hardware surfaces keep old residue. The residue
is provably dead (the run arm is BSP-only and rewrites all three
fields unconditionally each entry), and the census is honest --
but neither the doc nor the door names the AP-caller shape (no
cpu guard, no doc sentence). Corrected state: the doc names the
non-BSP `berr` shape, or the door/gate refuses non-BSP callers.

### F-W19VMR-REV-4 (m, integrator-window -- healed in-lane) --
the merge tip did not compile

`kernel/tests/r01a-host/src/lib.rs` at `50da743d9` carried two
duplicate `pub mod` END decls (E0428 x2 -- the whole serial
suite fails to build): `pub mod r_w18_syscall_census;` twice
(the audit-merge-19 heal at `435b32a2d` re-added a marked decl
after the surviving bare one) and `pub mod
r_rev_w17_userspace_bind;` twice (the `54bb5e0fd` union kept the
audit-side heal-marked decl AND the w19-branch-side bare decl at
END). Not lane-authored content -- union/heal bookkeeping drift
in the subject merge window -- but every subsequent lane's gates
were un-runnable until it healed. Healed in-lane as a
bookkeeping admit: the surplus decl lines removed, the dropped
comment pair rejoined, `heal (rev-w19-vm-reset-op)` marks left
on the survivors. The pin asserting END-decl uniqueness is GREEN
at head.

## Expected-red classification

`defect_*_w19vmr_rev*` x3 (F-1/F-2/F-3) stay expected-red until
their corrective lane; the F-4 pin is green at head because the
heal landed in-lane. Sibling census-literal drift
(TRACK-U row counts, dispatch/member census literals, SAFETY
marker census, door-alphabet literals) is integrator-owned
expected-red -- classified, not chased. The lane's own named
expected-red set (`r_ext_reset_correctness` x2 flips,
`defect_da1..da5` sibling reds, the `r_corr_w1` single-gate pin
superseded by design, the linux_leg commit-block needle pins
superseded by the op) re-derives as classified in the impl
sidecar.

## Corrective addendum (corr-w19-vm-reset-op)

All four findings are addressed on `corr/w19-vm-reset-op`
(branched off the `wave1/integration` tip carrying this
review's merge). Finding text above is unchanged; each row
names where the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W19VMR-REV-1 | CLOSED | the leg's INVALID defer is now bounded -- `Err(e) if e == SYS_ERR_VM_INVALID && w17r_defer < W17R_MAX_RESET_DEFERS` (64 passes) in `vmm_smoke/src/linux_leg.rs`: the wire class still conflates transient `VmBusy` with the op's permanent refusals (distinguishing them at the wire would take a new `SYS_ERR_*` word or a second output channel -- DECISAO-grade ABI, not taken per the narrowest-fix preference), so past the bound the latched request falls into the shared refusal arm, counts `w17r_refused`, and drops uncommitted instead of wedging `w17r_pending` forever. The conflation is named in the arm comment, the bound const's comment, and the impl doc (clause 2 + the leg-wiring paragraph). |
| F-W19VMR-REV-2 | CLOSED | clause 3 of `docs/tracku/W19_VM_RESET_OP.md` now states the true partial order and hold sets: `CAP_SPACE` held for the whole op -> each vCPU `latch` acquired in `vcpu_table` slot order while every earlier latch is held in `latched`, all held through `reset_delivery_epoch` and the backend clears -> `VMX_RUN_GATE` inside `reset_entry_surface` under `CAP_SPACE` plus every held latch (downstream `BSP_HOST`/`LAST_VMEXIT` -> PMM/SERIAL per vmxrun.rs). The false "No latch is held across another latch's acquire" sentence is gone. |
| F-W19VMR-REV-3 | CLOSED | the doc's new clause 7 names the non-BSP caller shape: a `SYS_VM_RESET` dispatched on an AP commits the transaction with every VMX backend clear refused `NonBootstrapCpu` (`berr=N`), and the residue is provably dead because the run arm is BSP-only (`cpu != 0` refuses in `vmxrun::vcpu_run`) and the entry path rewrites 0x4016/0x4018 and recomputes the 0x4002 window bit at every entry. |
| F-W19VMR-REV-4 | CLOSED | verified at the merged tip: `kernel/tests/r01a-host/src/lib.rs` carries exactly one `pub mod` per name (the in-lane heal holds); the corr pin re-asserts the singleton counts on the healed pairs plus this lane's own decl. |

Defect pins: `defect_m_w19vmr_rev1_busy_conflates_permanent_refusal`,
`defect_m_w19vmr_rev2_lock_order_doc_false`, and
`defect_n_w19vmr_rev3_ap_caller_shape_unnamed` assert the
corrected state and flip green on this branch with zero edits to
`r_rev_w19_vm_reset_op.rs`; `defect_m_w19vmr_rev4_end_decl_uniqueness`
stays green (the heal predates this lane). The impl lane's own
frozen needles stay green: every leg/door/doc literal the impl
and review green pins assert survives verbatim. Sibling
census/TRACK-U literal drift stays integrator-owned
expected-red, classified in the corr sidecar.
