# Hostile review -- w25-fix-vmx-worldswitch (F-VWS-1..10)

Independent re-verification of the merged fix-w25-vmx-worldswitch
heals. Every claim below was re-derived from the merged tree at
`wave1/integration` tip `170961d5c` (PR #792 merge; parents
`886bf0321` integration-side, `0a8c8731d` lane-side; merge-base /
lane base `b0c7baadd`), not from the lane's own docs. Pin module:
`kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs`. Evidence:
`kernel/logs/rev-w25-fix-vmx-worldswitch/`; sidecar
`kernel/logs/solo-integration/rev-w25-fix-vmx-worldswitch.cmd.txt`;
TRACK-U row `| rev-w25-fix-vmx-worldswitch |`.
Naming: the dispatch spelled the short stem `rev-fix-vmx-worldswitch`
/ `AUDIT_FIX_VMX_WORLDSWITCH_REV`; authored artifacts follow the
on-disk convention used by every sibling rev lane -- the full lane
name on log dirs/sidecars/rows and `docs/tracku/reviews/<fix-lane>.md`
for the verdict doc -- while the pin module keeps the dispatch's
exact name `r_rev_fix_vmx_worldswitch.rs` (the gate filter names it).
The pin asserts the paths as committed.

VERDICT: REVISE -- 0c/0M/2m/1n. All ten heals verify REAL (each
one lands in the merged tree and does what the fix doc asserts).
Three conditioned residuals below -- a stale host-CR3 window on
both backends, live XCR0/PKRU still crossing the switch with a
real host consumer, and an SVM exit-side RFLAGS snapshot that can
unmask interrupts mid-window.

## Merge identity

- tip = `170961d5c` = merge of PR #792 into wave1/integration.
- Lane commits on top of base: `902186326` (F-VWS-1..10 heals),
  `0a8c8731d` (records leg: fix doc, pin, ledger, evidence).
- Tip->merge kernel/src delta is integration-side content only
  (PMM-CDT + corr merges): interrupts.rs, syscall.rs, cap/space.rs,
  ipc/endpoint.rs, loader/mod.rs, mm/{pmm,usercopy,vmm}.rs,
  sched/scheduler.rs, syscall/{helpers,mod}.rs. Every declared
  heal surface (svm.rs, vmx.rs, vmxrun.rs, vm.rs, context.rs,
  hypervisor/**) is byte-identical tip->merge. The merge is
  byte-honest: nothing under review was touched by the integrator.

## Per-finding healed-shape verification

- F-VWS-1 (M, VMSA zeroed): VERIFIED REAL. `populate_hsave`
  (svm.rs:2083-2150) runs once inside `ensure_bsp_host_svm`
  (:1844-1866) before the first `write_vm_hsave_pa`: segments
  decoded from the live GDT with full attrib/limit/base decoding,
  GDTR/IDTR, TR via `tss_ptr_core`, live CR0/CR3/CR4/EFER/RFLAGS,
  DR6/DR7 reset values, G_PAT and all G_* MSRs from live reads.
  Per-entry dynamic writes in `svm_vmrun_stub` (:1711-1830):
  `mov rax, {dm}; add rax, rdx; mov [rax + 0x5d8], rsp;
  lea rcx, [rip + 4f]; mov [rax + 0x578], rcx` execute EVERY entry
  before `vmsave`/`vmload`/`vmrun`. The RSP field written is the
  pushed-`rdx` slot `[rsp]` -- the same slot the post-exit code at
  label 4 reads as `[rsp]` (host_save_pa) and `[rsp+16]` (vmcb_pa),
  and the same stack position the `add rsp, 24` unwind then the 9
  GPR pops consume. A stale RIP/RSP pair is impossible: both are
  rewritten on each arm, in order, before hardware entry. The
  audit's zeroed-VMSA fatal-exit mechanism is dead.
- F-VWS-2 (M, DR/CR8 bleed): VERIFIED REAL. Both entry arms
  (vmlaunch :1030-1050, vmresume :1055-1080 in vmxrun.rs) run
  `vmx::save_debug_regs` (host DR0-3/DR6/CR8 snapshot) then
  `vmx::restore_debug_regs(&regs.guest_debug_regs)` pre-entry and
  the mirror-image save/restore post-exit, all inside
  `interrupts::without_interrupts`. SVM twin: `SvmDebugRegs` pair
  inside `svm_vcpu_run`'s IRQ-off window (vm.rs:3669-3696). The
  audit's proposed correction admitted MOV-DR + CR8 exiting OR
  save/restore; the heal chose save/restore -- no new intercept
  bits are armed, but a guest-planted breakpoint cannot survive
  into host context because the guest image is swapped out and the
  host's restored before the window lifts. DR7 rides the VMCS
  GUEST_DR7 field and hardware resets it to 0x400 on each exit
  (honest negative, below).
- F-VWS-3 (M, no xstate switch): VERIFIED REAL for the claimed
  footprint, with a live residual (F-VWS-REV-2). `fxsave_vcpu` /
  `fxrstor_vcpu` (vmx.rs:2405-2418) swap `VcpuXstateImage` mirrors
  around both VMX entries; SVM runs `_fxsave64`/`_fxrstor64` on
  `guest_xstate`/`host_xstate` inside the same window
  (vm.rs:3684-3695). Legacy x87+SSE state now crosses the switch
  correctly both directions. XCR0/PKRU and AVX+ upper state do
  not -- see F-VWS-REV-2.
- F-VWS-4 (m, EFER/PAT/DEBUGCTL door-shadows): VERIFIED REAL.
  Exit desired arms SAVE/LOAD_IA32_EFER + SAVE/LOAD_IA32_PAT
  (vmx.rs:1663-1670), entry desired arms LOAD_IA32_EFER +
  LOAD_IA32_PAT + LOAD_IA32_DEBUGCTL (:1672-1677), all folded
  through `adjust_control` capability masks so unsupported bits
  refuse loudly rather than silently misarming. Host PAT/EFER VMCS
  fields authored live (:1607-1608).
- F-VWS-5 (m, CR2 lifecycle): VERIFIED REAL. Both entry arms do
  `let host_cr2 = vmx::read_cr2()` before the entry and
  `vmx::write_cr2(host_cr2)` after the mirror, with
  `reported_pf_qual = Some(vmx::read_cr2())` capturing the guest
  fault address post-exit (vmxrun.rs:1030-1080). No shadow-split
  state survives either direction. (SVM needs no twin: CR2 is a
  VMCB-resident field, hardware-switched.)
- F-VWS-6 (m, no INIT/SIPI state): VERIFIED REAL.
  `init_vcpu_delivery` (vm.rs:2048-2100) now authors the SDM INIT
  image per backend: `VcpuSregImage::author_init_image` (CS
  sel=0xf000 base=0xffff0000 limit=0xffff, real-mode data segs,
  GDTR/IDTR base=0 limit=0xffff, CR0=0x60000010, CR3/CR4/EFER=0,
  evolved dr7=0x400 sysenter=0 pat/debugctl reset, interruptibility
  /activity/pending_debug cleared), `VmxRegsImage::author_init_image`
  (RIP=0xfff0, zeroed frame, reserved RFLAGS, reset debug/xstate
  mirrors), SVM `set_guest_init_state` (svm.rs:1387-1409: CR0
  0x60000010, EFER=EFER_SVME, CS at the reset vector, RIP=0xfff0,
  DR6/DR7 reset, RFLAGS=0x2), ModelOnly reset. The parked guest
  boots a real INIT posture. LDTR takes unusable rather than SDM's
  0x0082 -- correct equivalent (a present null-selector LDT fails
  VM-entry checks; KVM makes the same choice).
- F-VWS-7 (n, VPID=1): VERIFIED REAL. `NEXT_VPID` AtomicU64 +
  `vpid_alloc()` (vmx.rs:445-448) allocates per-Vmcs at :706;
  `VMCS_VPID` written from `vmcs.vpid()` in
  `configure_vmcs_execution_controls` (:1757) every entry. No two
  live VMCSes share a VPID inside the allocator envelope.
- F-VWS-8 (n, pendings consumed early): VERIFIED REAL. The
  `status != 0` fold (vmxrun.rs:1082-1156) re-latches
  `init_pending` (:1144) and `pause_pending` (:1150) before
  returning `Err(ProbeFailed)`; a failed arm no longer drops the
  door's delivery contract.
- F-VWS-9 (n, SYSENTER=0): VERIFIED REAL.
  `configure_vmcs_host_state` authors HOST_SYSENTER_CS/ESP/EIP
  from the live MSRs (vmx.rs:1589-1603) instead of literal 0.
- F-VWS-10 (n, per-exit print): VERIFIED REAL.
  `handle_vmexit` consults `VMX_EXIT_TRACE.load(Relaxed)`
  (vmx.rs:1890) and only then calls `vmexit_trace` (:2183); the
  flag is an AtomicBool defaulting false with no in-tree armer --
  the unconditional locked println on every exit is gone. The
  reason-33 entry-failure dump stays unconditional by design
  (names the rejected field).

## Hostile probes beyond the checklist

- Merge byte-honesty: diffed tip->merge on every declared surface;
  all deltas are integration-side content from the PMM-CDT/corr
  merges, none touch the heal set. The integrator is honest.
- Second save/restore path hunt: grepped all callers of
  `vmlaunch_entry`/`vmresume_entry`/`svm_vmrun_stub` -- the only
  sites are the windowed arms (vmxrun.rs:1047/1071, vm.rs:3688).
  No bypass path leaves guest DRs/xstate live.
- Exit-path skip hunt: the mirror order in both backends is
  straight-line inside one `without_interrupts` closure -- no
  early return between the guest-save and host-restore halves; a
  failed vmlaunch (status != 0) runs the same mirror with the
  never-entered guest image (idempotent) before the re-latch.
- Door arm reaching a stale VMCS: `vmcs_clear` + full control
  re-authoring happen every entry (:200-240); only
  `configure_vmcs_host_state` is first_entry-gated, and its fields
  are what the host set at launch -- except CR3, which is the
  F-VWS-REV-1 defect.
- Cross-build-feature drift: SVM arms `default-deny` IOPM/MSRPM
  unconditionally (SvmInterceptBitmaps::new :2228-2259); the VMX
  intercept posture (HLT|CPUID|UNCOND_IO|MSR_BITMAP|SECONDARY and
  secondary EPT|UNRESTRICTED|VPID) differs per backend as the
  audit ledger already scoped. ModelOnly keeps the authored door
  image verbatim.

## Findings

- F-VWS-REV-1 (m): host CR3 is snapshotted once per backend and
  never refreshed. SVM: `populate_hsave` writes VMSA.CR3 from live
  CR3 at BSP enable (svm.rs:2127 region); the stub's per-entry
  dynamic writes cover only RIP (:2116-2121 equiv / 0x578) and
  RSP (0x5d8) -- VMSAVE does not cover CR3. VMX:
  `VMCS_HOST_CR3` is written inside `configure_vmcs_host_state`
  (:1578) which runs only on `first_entry`. The scheduler's
  per-thread `mov cr3, pending.new_vspace` (scheduler.rs:6312)
  means caller CR3 varies; a SYS_VCPU_RUN issued from a different
  vspace on an already-armed backend exits onto the first-captured
  page tables. Failure sequence: cap-holder's thread under vspace B
  calls run on a backend enabled under vspace A -> #VMEXIT lands on
  A's CR3 -> host code (exit record, mirror, ISR deferral) runs on
  the wrong user half until the next context switch -- a read of a
  user-window address aliases into A's map or #PFs. Impact: latent
  address-space confusion on the host side; kernel-half is
  canonical so kernel state survives, but the door has no vspace
  check so nothing refuses the divergent caller. Confidence:
  medium -- mechanism is source-verified (snapshot once, no
  refresh, per-thread CR3 real); the trigger needs a second-vspace
  caller which nothing prevents but no in-tree caller exercises.
  Fix direction: refresh host CR3 each entry (stub-side write next
  to the RIP/RSP pair on SVM; VMCS_HOST_CR3 write moved out of the
  first_entry gate on VMX) or pin the backend to the captured CR3
  and refuse divergent callers.
- F-VWS-REV-2 (m): live XCR0/PKRU still cross the switch -- the
  F-VWS-3(c) leg survives with a real host consumer. The fxsave
  mirror covers the FXSAVE register footprint only; XCR0 and PKRU
  ride the live registers through both directions (no intercept is
  armed for guest `xsetbv`/`wrpkru`, matching the fix doc's
  disclosed residual). A guest `xsetbv` shrinks live XCR0; on exit
  nothing restores the host mask; the next host `fpu_save` /
  `fpu_restore` in the thread switch (context.rs:443/462) runs
  `xsave64`/`xrstor64` under `xsave_enabled_mask()` = live
  XCR0 -- host FPU context is under-saved or restored partial
  under the guest-shaped mask. Impact: host thread FPU corruption
  gated on a guest that executes xsetbv/wrpkru and a host with
  OSXSAVE armed (context.rs:401-408 arms it when CPUID says so).
  Confidence: medium -- mechanism verified end-to-end; the fix doc
  discloses the intercept gap so this is a residual, not a hidden
  defect. Fix direction: intercept xsetbv/wrpkru (VMX secondary
  bit / SVM VMCB intercepts) or save+restore XCR0/PKRU in the
  window mirror.
- F-VWS-REV-3 (n): SVM VMSA.RFLAGS is an enable-time snapshot --
  `populate_hsave` writes `svm_read_rflags()` once (svm.rs:2127)
  and nothing refreshes it (VMSAVE does not cover RFLAGS; the stub
  rewrites RIP/RSP only). #VMEXIT restores host RFLAGS from that
  snapshot; the capture sits in normal syscall posture (IF=1).
  GIF does fence the stub's own exit path (CLGI before the switch,
  STGI in the tail), but post-STGI the closure still runs the
  fxsave/fxrstor/DR mirror and `lapic_exit_vector` -- that second
  half of `svm_vcpu_run`'s `without_interrupts` window runs at the
  snapshot IF, i.e. interruptible. An IRQ landing mid-mirror runs
  host code on guest/in-flight register values (fpu_save on a
  preemptive switch would capture the guest image). VMX has no
  twin: VM-exit forces host RFLAGS := 0x2. Confidence: medium --
  the snapshot semantics and the window are source-verified; the
  teeth need an IRQ inside a ~dozen-instruction window
  (preemptible for the FPU leg). Fix direction: clamp VMSA.RFLAGS.IF
  clear, or write RFLAGS dynamically in the stub alongside RIP/RSP
  so the post-exit flags match the armed window.

## Honest negatives

- Host DR7 image is destroyed on every VMX exit: hardware resets
  DR7 to 0x400; the `DebugRegs` mirror omits DR7 deliberately
  (vmx.rs:2298-2301 comment) and no host DR7 consumer exists --
  guest-side DR7 is fully covered by the VMCS GUEST_DR7 field.
- In-window narrow exposure: guest DR/xstate images sit on live
  host registers for roughly a dozen instructions inside each
  IRQ-off window (load before fxsave, saved after the exit mirror).
  A guest breakpoint would have to predict a host linear address
  touched inside the window -- conditioned, same class the fix doc
  scopes.
- FXSAVE-only footprint: AVX/AVX-512 upper state and XFEATURE
  components beyond the legacy 512-byte image are out of scope --
  disclosed in the fix doc; the live-register leg that remains
  exploitable is filed as F-VWS-REV-2.
- SIPI vector: the door's phase=1 ABI carries no vector, so the
  INIT image doubles as the SIPI base state -- disclosed door-ABI
  gap, not a world-switch defect.
- VPID allocator saturates at 0xffff and then shares the last
  value -- monotonic-never-reuse inside a page-bounded envelope;
  disclosed, no collision possible below the cap.
- `let _ = vmcb.set_guest_init_state()` drops a Result -- every
  write inside is a constant in-range VMCB offset provably passing
  `check_offset`; the drop cannot fire. Recorded, not filed.
- VMSA.RAX/CPL/XCR0 slots stay zeroed by disclosure in
  `populate_hsave`'s own comment (:2142-2148) -- RIP/RSP are the
  dynamic pair that mattered, and they are covered.

## Corrective addendum (corr-w25-fix-vmx-worldswitch-rev)

Closure lane corr-w25-fix-vmx-worldswitch-rev (branch
`corr/w25-fix-vmx-worldswitch-rev`, forked at the merge tip
`5c06a0f99`) heals all three findings; the defect pins turn green
at its tip.

| id | status | closure |
| --- | --- | --- |
| F-VWS-REV-1 | CLOSED | Host CR3 refreshed per entry on both backends: `vmx::configure_vmcs_execution_controls` (already called on every entry, pre-gate) now vmwrites `VMCS_HOST_CR3 = read_cr3()` per run, and `svm_vmrun_stub` writes VMSA.CR3 (0x550) from live `cr3` alongside the RIP/RSP pair. The door-check alternative was rejected: host CR3 must track the entering thread's vspace -- the same tables the door ran under -- so a divergent-vspace caller is a legitimate posture to serve, not refuse. |
| F-VWS-REV-2 | CLOSED | Host XCR0/PKRU pinned around the guest window on both backends (pin, not intercept): `context.rs` gains gated `xcr0`/`xcr0_write`/`pkru`/`pkru_write` helpers (xsave CPUID+CR4.OSXSAVE gate for XCR0; CPUID.7:ECX[3] PKU + CR4.PKE gate for PKRU; `None` round-trips to a no-op on hosts without either). Both vmxrun.rs entry closures (vmlaunch + vmresume) and `svm_vcpu_run`'s `without_interrupts` window capture the host pair pre-entry, run the guest under the host-provisioned bound (the only mask the switch can lawfully produce), and restore the host pair first post-exit -- before the fxsave/fxrstor mirror and ahead of every `fpu_save`/`fpu_restore` consumer. No XSS model; guest-side xcr0/pkru programs are per-slice (bounded residual, disclosed). |
| F-VWS-REV-3 | CLOSED | `svm_vmrun_stub` writes VMSA.RFLAGS (0x570) per entry from live flags with IF masked (`pushfq`/`pop rcx`/`and ecx, 0xfffffdff`), so the #VMEXIT host-RFLAGS restore always lands IF=0 and the post-STGI closure tail stays uninterruptible regardless of capture posture. The populate-time `svm_read_rflags()` write stays as the enable seed. |

Defect pins: `defect_m_vws_rev1_host_cr3_snapshot_once`,
`defect_m_vws_rev2_xcr0_pkru_crosses`,
`defect_n_vws_rev3_vmsa_rflags_snapshot` -- all green at the corr
tip. Ledger rows F-VWS-REV-1..3 stay OPEN for the integrator's
MERGED flip. Evidence: `kernel/logs/corr-w25-fix-vmx-worldswitch-rev/`;
sidecar `kernel/logs/solo-integration/corr-w25-fix-vmx-worldswitch-rev.cmd.txt`.
