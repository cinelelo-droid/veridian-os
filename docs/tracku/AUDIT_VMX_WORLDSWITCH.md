# AUDIT_VMX_WORLDSWITCH -- w25-audit-vmx-worldswitch

Record-only deep static audit of the VMX/SVM guest world-switch integrity
boundary -- the entire guest<->host transition: `kernel/src/vm.rs` (the
`SYS_VCPU_RUN`/`SYS_VM_VCPU_INIT`/`SYS_VM_RESET` door arms, `Vcpu`/`Vm`/
`GuestMemory` objects, both exit decoders), `kernel/src/vm/` (the
guest-APIC runtime), `kernel/src/arch/x86_64/{vmx,vmxrun,svm}.rs`
(VMCS authoring, entry/exit stubs, VMCB authoring, the `vmrun`/`vmlaunch`/
`vmresume`/`vmexit` asm, EPT/NPT tables and invalidation), plus the
cap-space teardown sweeps and the run-door exit encodings -- at
`wave1/integration` tip `db82be8c4de7ea585aa685e893f82519d22093cf`.

Lane: `w25-audit-vmx-worldswitch` -- branch `audit/w25-vmx-worldswitch`.
Pin module: `kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs`.
Method: static source review only -- no hypothesis-as-bug; every finding
names file:line, a concrete failure sequence, an honestly conditioned
impact, a proposed correction, and a confidence.

**VERDICT: 0c / 3M / 3m / 4n -- ten findings F-VWS-1..F-VWS-10, all OPEN.**

Census: 7 files, 30,659 lines. Deep-walked end-to-end (5 files, 11,279):
arch/x86_64/vmx.rs 2,993, arch/x86_64/vmxrun.rs 1,545,
arch/x86_64/svm.rs 1,979, vm.rs 4,399 (run arm, doors, detach,
teardown, both decoders), vm/guest_apic_runtime.rs 363. Targeted
interiors (2 files, 19,380): cap/space.rs 17,720 (VCPU_INIT phase
arms ~12,280--12,340, gmem free/teardown ~17,400--17,490),
syscall/abi.rs 1,660 (VCPU_RUN exit encodings ~733--767).

Prior-lane boundaries honored: F-VMX-01/02 (EPT/VPID capability gating,
MERGED @6e33e93c5), F-VXD-1..8 (exit-dispatch fold ordering -- kick
consume position, regs sync before retire, CR emulation legality --
MERGED PR #765; per-reason decode is that lane's ledger, this audit only
audits the boundary machinery feeding it), F-INJ-* (inject staging,
MERGED), F-W10GT-REV-3 (exception error-code pairing, MERGED),
F-W25EF-* (INVEPT capability gates + retired-root flush typing, MERGED),
F-FE-10 (MERGED PR #780), F-PU-6/F-MG2-1 (CONDITIONAL-BENIGN),
F-ISWR-2 (OPEN elsewhere), F-VD-2/F-VR-5 (MERGED), F-PE-2..6 (OPEN,
unrelated surface).

Severity legend (per sibling audits): `c` critical / `M` major /
`m` minor / `n` nit-record. Confidence: `high` = mechanism verified in
source on this tip; `med` = conditioned on hardware behavior or a
config path this static pass cannot execute.

---

## F-VWS-1 -- M: the SVM host-save area (VMSA) is allocated zeroed and never populated -- the first #VMEXIT on silicon restores a zeroed host machine state

**Sites:** `kernel/src/arch/x86_64/svm.rs:322-326`
(`ensure_hsave` -> `SvmPage::new_zeroed("svm-hsave")`),
`svm.rs:1793-1795` (`write_vm_hsave_pa` -- the page's only
provisioning), `svm.rs:1665-1760` (`svm_vmrun_stub`: the
`vmsave` at ~1689-1694 covers only the VMLOAD/VMSAVE subset).

**Mechanism.** AMD SVM does not save host state at `vmrun` -- the host
state is *restored from the VMSA page* (pointed to by `VM_HSAVE_PA`) on
every #VMEXIT. The VMM must author that page. Here the page is allocated
zeroed and the only writes it ever receives are the stub's `vmsave`
covering the VMLOAD/VMSAVE subset (FS/GS/TR/LDTR + STAR/LSTAR/CSTAR/
SFMASK/SYSENTER/KERNEL_GS_BASE). Everything else -- host RIP, RSP, RAX,
RFLAGS, CR0, CR3, CR4, EFER, GDTR/IDTR base+limit, ES/CS/SS/DS
selector/base/limit/attr, DR6, DR7, PAT, DEBUGCTL, XCR0 -- stays 0.

**Failure sequence.** BSP enters `svm_vmrun_stub`; `clgi` + `vmsave`
fill the subset; `vmload` + `vmrun` enter the guest; the first #VMEXIT
restores host RIP=0, CR0=0 (paging/protection off), EFER=0, GDTR.base=0,
IDTR.base=0 from the zeroed VMSA -> the processor continues at physical
address 0 in real mode with a null IDT -> immediate triple fault /
platform reset. Every later door (SIPIS, injection, teardown) is moot:
the arm is dead on first exit.

**Conditioned impact.** Fatal on real AMD silicon and QEMU/SVM whenever
the `hypervisor-svm` BSP run arm executes a real `vmrun`; inert only
where the backend never runs. The VMX arm does not share this shape
(VMX host state is field-authored per VMCS).

**Proposed correction.** Populate the VMSA at `ensure_bsp_host_svm`
with the full host-state template (segments, GDTR/IDTR, CR0/CR3/CR4,
EFER, RIP = post-`vmrun` continuation, RSP, RFLAGS, DR6/DR7, PAT,
DEBUGCTL, XCR0), re-validated per arm like the VMX host-state write;
the stub's `vmsave` then only refreshes the subset it already covers.

**Confidence:** high (source-verified; the VMSA has no other writer).

## F-VWS-2 -- M: guest-written DR7/DR0-3/DR6 and CR8 land on live registers and persist into host context -- no intercept, no save/restore around the world switch

**Sites:** `kernel/src/arch/x86_64/vmx.rs:1579-1593` (primary
processor-based mask omits MOV-DR and CR8 exiting: only
HLT|CPUID|UNCOND_IO|MSR_BITMAP|SECONDARY), `vmxrun.rs:1031-1049`
(the `without_interrupts` entry calls `vmlaunch_entry`/`vmresume_entry`
with no debug-register or CR8 save/restore), stubs at
`vmx.rs:1838-1903, 1907-1948, 2955-2992` (only SysV callee-saved GPRs).

**Mechanism.** Guest `mov drN`/`mov cr8` execute natively (no exit) and
write the *live* registers. The VMCS host-state area has no DR7 slot
architecturally, so on VM-exit the live DR7/DR0-3/DR6 keep the guest's
last values, and the code never restores a host image. `mov cr8` lands
on the host LAPIC TPR.

**Failure sequence.** Guest programs DR7/DR0-3 with a data/write
breakpoint on a kernel address range (e.g. a PMM freelist head it can
predict); exit; the breakpoint stays armed in host context -> the next
host access matching it delivers #DB to the host IDT with
guest-selected semantics (DR6 also carries the guest's status bits).
Independently, a guest `mov cr8, 0xf` leaves host LAPIC TPR=15 after
the exit -> all host maskable IRQs below priority 15 are deferred until
someone rewrites CR8 (nothing does) -> interrupt starvation. Host
debug-register state (e.g. a debugger's own breakpoints) is destroyed
wholesale.

**Conditioned impact.** Host integrity (guest-controlled #DB in ring 0)
and availability (TPR masking) whenever the VMX arm runs on silicon;
the SVM arm has DR-read/write intercept fields authored 0
(`svm.rs:1064-1067`) but its guest DR7 is VMCB-switched and host DR7 is
covered -- incorrectly -- by the zeroed VMSA (F-VWS-1 composes).

**Proposed correction.** Arm MOV-DR + CR8-load/store exiting (or
save/restore host DR0-3/DR6/DR7 and CR8 across `vmlaunch_entry`/
`vmresume_entry` inside the `without_interrupts` window).

**Confidence:** high.

## F-VWS-3 -- M: no guest/host xstate switching at all -- guest runs on the host's FPU/SSE/AVX/XCR0/PKRU, and the host resumes on the guest's

**Sites:** no `fxsave`/`xsave`/`xrstor`/`xsetbv`/`xcr0`/`pkru` handling
anywhere in `kernel/src/vm*`, `vmx.rs`, `vmxrun.rs`, `svm.rs`
(grep-verified); entry asm (`vmx.rs:1907-1948`, `svm.rs:1665-1760`)
switches GPRs only.

**Mechanism.** xstate is not a VMCS/VMCB-switched resource: at every
VM-entry the guest inherits whatever XMM/AVX/xstate the last host
execution left; at every exit the host inherits the guest's registers.
`xsetbv`/`wrpkru`/`xrstor` are unintercepted and land on live
XCR0/PKRU/xstate. The VcpuObject carries no FPU image field, so guest
vector state is never persisted.

**Failure sequence.** (a) Guest executes `movdqa xmm0` on entry -- it
reads the last host-thread's FPU residue (a userland process's, since
lazy-FPU means live regs belong to whatever ran last) -> host xstate
leaks into ring-3-controlled VM. (b) Guest SSE work across exits: the
exit->door-dispatch->entry path runs kernel code (compiler SSE memset
etc.) that clobbers the live registers -> the guest's xstate is
corrupted on every round trip. (c) Guest `xsetbv` shrinks/grows live
XCR0 -> the host's next XSAVE/XRSTOR uses the guest-shaped mask ->
host FPU context corruption (or #GP) at the next switch; guest
`wrpkru` rewrites host PKRU -> any host PKS-protected pages lose
protection.

**Conditioned impact.** Confidentiality (host->guest xstate leak) +
integrity (guest xstate loss, host XCR0/PKRU clobber) on both backends
on any part with SSE-capable guests. The ModelOnly arm is unaffected.

**Proposed correction.** Carry a per-vCPU xstate image (XSAVE area) on
`VcpuObject`; save/restore in the `without_interrupts` window around
entry/exit; intercept `xsetbv`/`wrpkru` (or clamp XCR0/PKRU to the
host's mask at restore).

**Confidence:** high (absence is total; mechanisms are the documented
hardware contract).

## F-VWS-4 -- m: VMX guest EFER/PAT/DEBUGCTL are door-authored shadows the hardware never commits -- the entry/exit load controls are absent

**Sites:** `vmx.rs:1603-1607` (entry controls desired = `0`; no
LOAD_IA32_EFER bit15 / LOAD_IA32_PAT bit14 / load-debug-controls bit2),
`vmx.rs:1598-1602` (exit controls desired =
`VM_EXIT_HOST_ADDRESS_SPACE_SIZE` only; no SAVE_EFER bit20 /
LOAD_EFER bit21, no PAT save/load bits18/19),
`vmx.rs:2760-2790` (`VMCS_GUEST_EFER`/`VMCS_GUEST_PAT`/
`VMCS_GUEST_DEBUGCTL` authored from the door image),
`vmx.rs:2576-2589` (`sync_ia32e_entry_bit` reads the *field*),
`vmxrun.rs:941-946` (W20 PAE predicate reads `VMCS_GUEST_EFER`),
`vmxrun.rs:1245-1270` (W21 EFER-wrmsr #GP gate composes over the
door value).

**Mechanism.** Without the entry/exit load bits, the VMCS guest EFER,
PAT and DEBUGCTL fields are write-shadows: hardware never loads them on
entry and never stores them on exit. The live EFER is always the host's
(LME+LMA set on a 64-bit host); the guest's authored EFER (real-mode 0
at create) exists only as a field value that door reads return and that
all three predicate paths (IA32e entry bit, W20 PDPTR reload decision,
W21 legality gate) compose over -- consistent bookkeeping over a value
hardware ignores.

**Failure sequence.** A guest door-authors EFER=0 (32-bit protected
mode intent) -> `sync_ia32e_entry_bit` clears the IA32e entry bit while
live EFER keeps LME=1 -> guest sets CR0.PG and lands in IA-32e long
mode anyway (LMA=LME&PG recomputes live) -> descriptor/L-bit semantics
diverge from the guest's model -> the 32-bit-only guest mis-executes
with no fault naming the cause. Guest NXE/LME/SCE writes are equally
inert (silently ignored rather than applied).

**Conditioned impact.** Guest-semantic divergence on real hardware --
functional, not exploitable (host EFER itself is safe: it is never
switched, so it stays host-authored). Cross-backend contract split: the
SVM arm's VMCB EFER *is* hardware-loaded on `vmrun`, so identical door
sequences produce different guest-visible EFER across backends.

**Proposed correction.** Arm `VM_ENTRY_LOAD_IA32_EFER` +
`VM_EXIT_SAVE_IA32_EFER` + `VM_EXIT_LOAD_IA32_EFER` (and the PAT and
debugctl twins) and write a host EFER/PAT image; or drop the field
authoring and document EFER as host-inherited.

**Confidence:** high.

## F-VWS-5 -- m: the guest CR2 shadow restores pre-entry but the lifecycle is incomplete -- host CR2 is never saved/restored and a guest's own `mov cr2` is silently clobbered

**Sites:** `vmxrun.rs:1034,1046` (`vmx::write_cr2(cr2)` inside the
IRQ-off window restores `reported_pf_qual` before entry),
`vmxrun.rs:1462-1465` (the shadow is written only on #PF exits),
`vmx.rs:2185` (`write_cr2`; no `read_cr2` consumer and no host-CR2
stash anywhere).

**Mechanism.** CR2 has no VMCS field: the register is host-owned for
the whole exit->entry span, so the arm restores the guest's stashed
fault address before each entry. But (a) the host's own CR2 is never
saved before the write nor restored after the exit -- post-exit CR2
carries the guest's fault address, and any host consumer of CR2
(e.g. a #PF handler's back-trace, or `read_cr2` diagnostics) reads a
guest value; (b) a guest `mov cr2` is unintercepted (CR2 is not in the
CR-load mask surface) -- it writes live CR2, and the *next* entry
overwrites it with the stale shadow.

**Failure sequence.** Guest self-programs CR2 (a legal ring-0 op, e.g.
a guest trap shim) -> next `SYS_VCPU_RUN` restores `reported_pf_qual`
over it -> the guest's write is lost with no exit record. And a host
#PF diagnostics path between exit and re-entry observes the guest's
qualification as if it were the host's last fault.

**Conditioned impact.** Guest-visible correctness (silent CR2 write
loss) plus host diagnosability corruption; no host crash (hardware
rewrites CR2 at each real host fault).

**Proposed correction.** Save host CR2 before the guest write and
restore it post-exit inside the same IRQ-off window; intercept
`mov cr2` (CR-access mask) so the shadow tracks guest writes.

**Confidence:** high.

## F-VWS-6 -- m: INIT/SIPI re-entry applies no INIT architectural state -- a SIPI'd vCPU resumes with the pre-INIT door image, not the SIPI vector target

**Sites:** `vm.rs:2037-2053` (`init_vcpu_delivery`: clears staged
state + sets `wait_sipi` + `init_pending`; never touches the sreg
image), `vm.rs:3957-3963` (`reset_init_delivery` clears only
`evolved.interruptibility/activity/pending_debug`),
`cap/space.rs:12300-12311` (SIPI phase clears `wait_sipi` only),
`vmxrun.rs:243-248,297-300` (`init_pending` -> `reset_init_delivery` +
`first_entry` -> `configure_vmcs_guest_state` re-applies the *door
image*), `svm.rs:1118-1124` (VMCB twin: clears int-control/eventinj
fields only).

**Mechanism.** Architectural INIT leaves a CPU at the INIT state
(CS.base=0xffff0000, RIP=0xfff0, CR0=0x60000010, EFER=0, segments
reset) and SIPI lands it at `vector<<12` in real mode. Here the INIT
door clears bookkeeping and `wait_sipi` parks the vCPU; the SIPI door
clears `wait_sipi` -- and *no door or arm authors INIT/SIPI register
state anywhere*. The next entry re-applies the pre-INIT door image
(the last `SYS_VCPU_SREGS` write, or create-time zeros): a vCPU that
was running long-mode code when INIT arrived re-enters at its old
long-mode RIP; an SIPI target enters wherever the stale image points
instead of at the delivered vector page.

**Failure sequence.** VCPU_INIT(phase=0) -> INIT consumed ->
VCPU_INIT(phase=1, vector=v) -> `wait_sipi` clears -> next
`SYS_VCPU_RUN` enters at the pre-INIT sregs/rip -> the guest AP never
executes the SIPI trampoline; it silently resumes the dead BSP-context
image (or faults at a stale RIP) -> guest SMP bootstrap broken.

**Conditioned impact.** Guest-visible correctness; multi-vCPU guest
bring-up cannot produce architected INIT/SIPI behavior. Harmless only
for single-vCPU guests that never take the doors.

**Proposed correction.** Author the INIT sreg image
(`set_guest_boot_real_mode`-equivalent + INIT constants) at
`init_vcpu_delivery`, and take the SIPI vector into CS/RIP at the
SIPI phase -- the doors carry the semantics the arm then applies.

**Confidence:** high.

## F-VWS-7 -- n: VPID is hard-coded 1 for every VMCS and INVVPID is never issued

**Sites:** `vmx.rs:1684` (`vmwrite_checked(VMCS_VPID, 1, "vpid")`),
grep-verified: no `invvpid` anywhere in `kernel/src`.

**Mechanism.** Every vCPU of every VM shares VPID 1. Linear/combined
TLB mappings are tagged {VPID, PCID, EPTP-context}, so correctness
rides on the EPTP being part of the tag and on the retired-root
single-context INVEPT (`vmx.rs:1137-1172`, called fail-closed from the
gmem free sweep at `cap/space.rs:17462`). No INVVPID exists in the
tree.

**Conditioned impact.** Not a demonstrated defect: same-gmem sibling
vCPUs legitimately share translations, and EPTP distinction + the
fail-closed retired-root flush cover the reuse hazard. The residual is
tag-space co-tenancy (every VM's guest entries collide on VPID 1 ->
higher TLB pressure, and a future path that reuses an EPTP without the
INVEPT would alias a retired VM's combined mappings -- the guard that
prevents it is implicit, never pinned).

**Proposed correction.** Allocate a per-vCPU VPID (bounded by the
probed count) or issue INVVPID at VMCS teardown alongside the EPTP
flush; pin the EPTP-tag assumption in a comment.

**Confidence:** med -- the aliasing hazard is conditional on EPTP reuse
without INVEPT, which the current fail-closed path prevents; recorded
for the invariant, not the exploit.

## F-VWS-8 -- n: `pause_pending`/`init_pending` are consumed before the entry outcome is known -- a flagged vmlaunch silently drops the pause

**Sites:** `vmxrun.rs:297-300` (`init_pending = false` unconditionally
before entry), `vmxrun.rs:306-310` (`pause_pending` read + cleared
before entry), `vmxrun.rs:1051-1111` (entry-fail path re-latches the
inject fields but not the pause/init consumption).

**Mechanism.** Both latch bits are consumed at arm time, before
`vmlaunch_entry`/`vmresume_entry` runs. On a flagged entry
(status != 0 -> `VmmError::ProbeFailed`), `init_pending` re-covers
for free (the failed launch leaves `vmcs_launched == false`, so the
next arm is `first_entry` again), but `pause_pending` is gone: the
`Vcpu::pause` contract ("consumed at entry") is silently violated --
the caller believes the vCPU paused while the next run enters it
unarmed.

**Failure sequence.** door: `pause()` sets `pause_pending` -> run arm
consumes it -> vmlaunch flags (e.g. stale injected event) -> ProbeFailed
-> next run enters the guest with no pause anywhere -> the pause
request vanished.

**Conditioned impact.** Door-contract leak only on the entry-failure
edge; `init_pending` self-heals through `first_entry`.

**Proposed correction.** Re-latch `pause_pending` on the status != 0
path the same way the W17 relatch restores `staged_inject`.

**Confidence:** high.

## F-VWS-9 -- n: host SYSENTER_CS/ESP/EIP are authored as 0 on every host-state write

**Sites:** `vmx.rs:1548-1550` (`vmwrite_checked(VMCS_HOST_SYSENTER_*,
0, ...)` inside `configure_vmcs_host_state`).

**Mechanism.** The host-state block writes real values for every field
except SYSENTER, which it zeroes. After each VM-exit the host's
SYSENTER triple is 0. The kernel's syscall entry uses
SYSCALL (STAR/LSTAR/SFMASK -- covered by the W15 swap list), so nothing
currently consumes SYSENTER host-side; the door-visible divergence is
that a future host SYSENTER path would exit to RIP=0/CS=0.

**Conditioned impact.** Latent only -- any future `sysenter` consumer in
host context breaks after the first guest run.

**Proposed correction.** Author the real `IA32_SYSENTER_*` values
(read live, as the W15 host image already does) or document the
deliberate zero + a gate refusing sysenter use in host context.

**Confidence:** high (the literal is verbatim; impact conditioned on a
consumer that does not yet exist).

## F-VWS-10 -- n: every VM-exit takes a locked `serial_println!` on the 4 KiB launch stack

**Sites:** `vmx.rs:1807-1813` (unconditional
`"[HYP] VM-exit reason=... qual=... rip=... -> stop"` inside
`handle_vmexit`), `vmx.rs:2450-2459` (the vmx stack is one page).

**Mechanism.** `handle_vmexit` runs on the dedicated 4 KiB vmx stack in
the IRQ-masked post-exit window and unconditionally prints through the
global serial lock. A guest producing dense exits (e.g. a CPUID loop)
serializes every CPU's diagnostic stream on the same lock and spends
the hot path's whole exit latency in `fmt` -- on a stack with no
headroom for deep call paths.

**Conditioned impact.** Throughput/latency amplification plus
diagnostic serialization; the stack itself survives because the fmt
depth is bounded, but the margin is thin and unmeasured.

**Proposed correction.** Rate-limit or gate the per-exit print (as the
bounded `W17_*`/`W20` census logs already do); keep the entry-fail dump.

**Confidence:** high.

## Coverage / limitations

| Covered end-to-end | Covered partially | Not covered |
| ---- | ---- | ---- |
| `arch/x86_64/vmx.rs` (2,993) -- caps probe, VMXON, host/guest state authoring, MSR swap, stubs, INVEPT gates | `cap/space.rs` (17,720) -- VCPU_INIT phase arms + gmem/vcpu teardown sweeps only | Per-reason VmExit decode bodies (exit-dispatch lane's ledger: F-VXD) |
| `arch/x86_64/vmxrun.rs` (1,545) -- the whole run arm incl. inject machinery, PDPTR refresh, CR0/CR4 emulation, entry-fail dump | `syscall/abi.rs` (1,660) -- run-door exit encodings only | Guest-APIC bus internals beyond `claim`/`complete`/`sleeping`/`peek` signatures |
| `arch/x86_64/svm.rs` (1,979) -- VMCB authoring, intercepts, hsave, vmrun stub, NPT, host enablement | | AP-side world-switch (run arm is BSP-only by construction) |
| `vm.rs` (4,399) -- doors, latch discipline, currency records, detach, teardown, both decoders, INIT delivery | | IOMMU VT-d guest-physical DMA (adjacent surface, F-IOMMU lanes) |
| `vm/guest_apic_runtime.rs` (363) | | |

Limitations: static review only -- no dynamic repro. SVM-path findings
are conditioned on real AMD silicon (the arm is feature-gated and the
host-side pins are what CI exercises); VMX-path findings are verified
against the source on this tip and the documented Intel/AMD world-switch
contracts. Where hardware behavior could not be observed (TLB tagging
composition under shared VPID, XCR0 persistence under unintercepted
xsetbv), the finding states that conditioning explicitly.

## Recommended fix order

1. **F-VWS-1** -- populate the VMSA (or stop claiming the SVM arm runs):
   dead-on-first-exit on silicon.
2. **F-VWS-3** -- xstate switch (per-vCPU XSAVE image + intercept/clamp):
   the leak + clobber compose with every other fix.
3. **F-VWS-2** -- DR/CR8 containment: intercept or save/restore.
4. **F-VWS-4** -- EFER/PAT/DEBUGCTL load controls or an honest
   host-inherited contract.
5. **F-VWS-6** -- INIT/SIPI state authoring in the doors.
6. F-VWS-5 (CR2 lifecycle), F-VWS-8 (pause relatch), F-VWS-7 (VPID),
   F-VWS-9 (SYSENTER), F-VWS-10 (per-exit print).

## Honest negatives (verified good)

- **`VMX_RUN_GATE` + `ensure_current_vmcs` serialization**
  (`vmxrun.rs:130,226-232`, `vmx.rs:2474-2494`): one arm owns the BSP
  session for the whole load->entry->retire span; a displaced VMCS is
  `vmclear`+`vmptrld` (never `vmresume`'d while clear); cross-vCPU
  LAST_VMEXIT confusion is impossible because the stash is read only by
  the arm that just exited.
- **Entry-fail relatch machinery** (`vmxrun.rs:1051-1240`): W17
  relatches armed events on instruction-fail and invalid-guest-state
  (reason bit 31) paths; IDT-vectoring relatch covers the in-flight
  delivery; nothing is silently dropped.
- **EPT/NPT invalidation discipline**: live-mutation INVEPT gate +
  flush on map/unmap (`vm.rs:1244-1265, 1441-1452`), retired-root
  single-context INVEPT fail-closed on undeliverable-remote and on
  INVEPT-less parts (`vmx.rs:1137-1172`,
  `cap/space.rs:17430-17480` keeps a quarantined root out of reuse),
  SVM `TLB_CONTROL=0x3` per entry (`vm.rs:3497`) with per-vCPU ASIDs
  (`vm.rs:2888-2894`).
- **Cross-CPU containment**: `cpu != 0` refused up front
  (`vmxrun.rs:221-223`); `Vcpu::detach` quarantines a remote
  `last_cpu` rather than running `vmclear` on the wrong core
  (`vm.rs:2644-2650`); `last_cpu`/`ever_entered` are written only on a
  completed entry (`vm.rs:2460-2498`).
- **Latch discipline**: the run door latches `Entered` across the
  whole in-flight span and returns `Parked` on every return path
  (`vm.rs:2222-2226, 2525-2530`); `resident_cpu` is released with
  `VCPU_RESIDENT_NONE` at retire.
- **MSR swap coverage**: the W15 host image re-reads the live MSRs
  every arm (`vmx.rs:1739-1757`), so host STAR/LSTAR/SFMASK/
  KERNEL_GS_BASE always track `init_core`'s own programming.
- **VmExitFrame/asm lock-step**: push order in `vmexit_stub` and the
  reload order in `vmlaunch_entry`/`vmresume_entry` are field-consistent
  (r15@+0 .. rax@+112); the Stop path restores `VMX_RETURN_RSP` and
  unwinds exactly the callee-saved set the entry pushed.
- **Kick consume placement** (F-VXD-3 verified live): the consume runs
  before the RIP advance on both arms, so a mid-flight kick re-takes the
  exit cleanly.

## Gates (record-only lane)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_vmx_worldswitch`
  (green bookkeeping pins + red-by-design `defect_*` pins per lane
  contract)
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021` on `r_audit_vmx_worldswitch.rs`
- US-ASCII on all added files
- verbatim tails in
  `kernel/logs/solo-integration/audit-vmx-worldswitch.cmd.txt`
