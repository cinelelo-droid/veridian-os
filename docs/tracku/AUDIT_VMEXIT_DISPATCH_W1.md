# AUDIT: VM-exit dispatch + guest-instruction emulation (w25-audit-vmexit-dispatch)

- **Lane:** `w25-audit-vmexit-dispatch`
- **Base:** `wave1/integration` @ `53d07ad01` (pin SHA `53d07ad01`)
- **Scope:** the confinement boundary's dispatch half -- every
  guest-controlled byte that reaches the host through a #VMEXIT. Deep
  walk (every line read): `kernel/src/vm.rs` (4,329 lines), the
  `Vm`/`Vcpu`/`GuestMemory` object model + both exit-code decoders +
  `svm_vcpu_run` + inject/reset machinery; `kernel/src/vm/
  guest_apic_runtime.rs` (363), the in-kernel APIC-write emulation
  (claim/sleeping/observe + the `store`/`linear`/`byte` guest-fetch
  helpers + the `vmm_smoke` instruction decoder it mounts);
  `kernel/src/arch/x86_64/vmxrun.rs` (1,562), the VMX arm's
  entry/inject/exit fold -- the real dispatcher. 3 files, 6,254 lines.
  Emulation/arming consumers enumerated and read at site:
  `kernel/src/arch/x86_64/vmx.rs` (`configure_vmcs_execution_controls`,
  `configure_vmcs_msr_swap`, `handle_vmexit`/`vmexit_stub`/`LAST_VMEXIT`
  stash, `VmExitContext::read`, `advance_guest_rip`, `emulate_cr0_write`
  /`emulate_cr4_write`/`efer_wrmsr_illegal`/`sync_ia32e_entry_bit`,
  `sreg_effective`, `Ept::translate_gpa`, `w15_msr_bitmap_pass`),
  `kernel/src/arch/x86_64/svm.rs` (`SvmMaps` IOPM/MSRPM construction +
  `intercept_io_range`/`intercept_msr`, `VmcbPage` intercept doors,
  `svm_vmrun_stub`, `lapic_exit_vector`),
  `kernel/src/syscall/abi.rs` (`VCPU_RUN_EXIT_*` wire constants).
- **Method:** static read-only line-by-line audit; mechanism chains only,
  no hypothesis-as-bug; `kernel/src/**` untouched.
- **Verdict:** `1C / 0M / 4m / 3n` -- the decode tables are total (no
  panic, no fabricated variant), the inject/defer machinery never drops
  uncounted, and every record reaches the ring-3 leg honestly. The live
  defect class is on the SVM side: the permission bitmaps are born
  all-zero, so an unlisted guest port/MSR access runs on real hardware.

## Severity legend

| Code | Meaning |
| ---- | ------- |
| C | Critical: directly exploitable or corrupts security invariants on realistic input |
| M | Major: exploitable under plausible conditions, or a security gate that does not gate |
| m | Minor: latent defect, wrong-direction default, or reachable-on-valid-input misbehavior |
| n | Nit/record: dead code, drift surface, diagnostic honesty, or disclosed-by-design gaps |

---

## F-VXD-1 -- m: unconditional instruction exits retire un-emulated -- a guest instruction that never ran and was never reported

**Sites:** `kernel/src/arch/x86_64/vmxrun.rs:1508-1561`
(`exit_advances_rip` allowlist) vs `kernel/src/vm.rs:3354-3360`
(`vmx_exit_reason_to_vmexit` default arm).

**Mechanism chain:**

1. The arm advances `GUEST_RIP` by `VM_EXIT_INSTRUCTION_LEN` for every
   reason in the `exit_advances_rip` table before the record is decoded
   (vmxrun.rs:1258-1260). The table names not only the emulated classes
   (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS) but every instruction-caused
   reason the SDM lists -- GETSEC(11), INVD(13), INVLPG(14), RDPMC(15),
   RDTSC(16), RSM(17), VMCALL(18), VMCLEAR/VMLAUNCH/VMPTRLD/VMPTRST/
   VMREAD/VMRESUME/VMWRITE/VMXOFF/VMXON(19-27), DR access(29),
   MWAIT(36), MONITOR(39), PAUSE(40), GDTR/IDTR(46), LDTR/TR(47),
   INVEPT(50), RDTSCP(51), INVVPID(53), WBINVD(54), XSETBV(55),
   APIC-write(56), RDRAND(57), INVPCID(58), VMFUNC(59), ENCLS(60),
   RDSEED(61), XSAVES/XRSTORS(63/64), PCONFIG(65), UMWAIT(67),
   TPAUSE(68), LOADIWKEY(69), ENCLV(70), ENQCMD*(72/73), NOTIFY(75).
2. A subset of those exits is architecturally unconditional and needs
   no arming: VMCALL(18), the nine VMX instructions(19-27),
   INVEPT(50), INVVPID(53), VMFUNC(59), GETSEC(11), INVD(13).
3. `vmx_exit_reason_to_vmexit` maps every one of them to
   `VmExit::Unknown { raw: record.reason }` (vm.rs:3360).
4. The leg reports `VCPU_RUN_EXIT_UNKNOWN` to the VMM; the vCPU parks;
   the next `SYS_VCPU_RUN` resumes -- the instruction was retired by
   the advance but its effect was never produced. There is no
   re-fault, no error, and nothing in the record distinguishes
   "emulated" from "skipped": the guest's `vmcall` hypercall returns
   without a door ever firing, its `vmfunc`/`invept`/`invvpid`
   silently no-ops, its `invd` is discarded.
5. Conditional reachability note: on the armed surface today
   (unconditional-IO + all-MSR + masked CR0.PG/CR4.VMXE|SMXE +
   exception bitmap + preemption timer + optional int-window), the
   guest needs only execute one of the unconditional instructions --
   ordinary silicon behavior, no defect required upstream.

**Failure sequence:** guest `vmcall` (a hypervisor call) -> exit
reason 18 -> `advance_guest_rip` retires it -> decode yields
`Unknown{raw}` -> leg re-runs -> guest observes the call returned
with no effect -- the security check the hypercall would have run is
gone without a trace. The same shape silently neuters a nested
hypervisor's `vmlaunch`/`vmresume` (the L1 believes the L2 ran).

**Fix direction:** shrink `exit_advances_rip` to the reasons the arm
actually emulates (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS plus the w21
EFER-reflect), so every unhandled exit class re-faults at the same
RIP in a bounded, leg-visible loop -- or give the decode a distinct
`Unemulated` variant so the leg can refuse rather than resume.

## F-VXD-2 -- C: SVM IOPM/MSRPM are born zeroed -- unlisted guest port and MSR accesses run on real hardware

**Sites:** `kernel/src/arch/x86_64/svm.rs` `SvmMaps` construction
(`new_zeroed_order("vm-iopm")`/`new_zeroed_order("vm-msrpm")`, only the
`#[cfg(feature = "guest-apic-bus")]` block writes the `0xff` IOPM fill
and intercepts `{0x1b, 0x6e0, 0xc0000080, 0xc0000100, 0xc0000101,
0x800..=0x8ff}`); `kernel/src/vm.rs:2068` (`intercept_msr` only ever
sets bits -- there is no all-intercepted starting point);
`vm.rs:2126` (`intercept_io_range` same).

**Mechanism chain:**

1. The SVM IOPM is a port-permission *deny* map in this design's use:
   a zero bit lets the guest IN/OUT execute against real port
   hardware; a one bit exits to the leg. `new_zeroed_order` produces
   16 KiB of zeros.
2. Under `hypervisor-svm` without `guest-apic-bus` the map is never
   filled: every one of the 65,536 I/O ports is guest-native. A guest
   `out 0xcf8/0xcfc` reconfigures real PCI BARs; `0x3f8` writes the
   kernel's own serial console; `0x20/0xa0` mask real PIC lines;
   `0x92` toggles the A20 gate.
3. The MSRPM is zeroed on **every** build -- the `guest-apic-bus`
   block intercepts only the six named MSRs plus the x2APIC window.
   Every other MSR -- the MTRR family (memory-type rewrite of host
   memory), `IA32_APIC_BASE`'s host-facing bits are covered but the
   machine-check banks (0x400..), microcode update (0x79),
   `SPEC_CTRL`/`PRED_CMD`/`FLUSH_CMD` (speculation controls),
   `HWCR`/`DE_CFG`, thermal and power MSRs -- reads or writes the
   host's own registers on guest terms.
4. `SYS_VM_SET_IO_INTERCEPT`/`SYS_VM_SET_MSR_INTERCEPT` can only ever
   *arm* more exits (`intercept_io_range(.., true)`); they cannot
   restore a deny baseline that was never written, and under
   `guest-apic-bus` the IOPM arm calls are already no-ops (the map is
   full). The VMX arm proves the intended posture:
   `CPU_BASED_UNCOND_IO_EXITING` exits every port and the MSR bitmap
   exits every index except the W15 swap set -- confinement is
   opt-out on Intel, opt-in on AMD.
5. Guest-visible consequence: a VM that the VMX build confines to the
   VMM's device model reaches physical hardware and host control
   registers when the same `Vm` runs on the SVM backend. This is the
   confinement boundary itself failing open.

**Failure sequence (MSR leg, any hypervisor-svm build):** guest
`wrmsr` `SPEC_CTRL` -> no intercept bit -> silicon commits the write
to the shared MSR -> the host's speculation-mitigation posture is
guest-authored until the next host write. (I/O leg, non-`gab` build):
guest `out 0xcf8, <addr>` + `0xcfc` cycles -> host PCI config space
walked and reprogrammed from the guest.

**Confidence:** high on the bitmap truth (the zero-fill is verbatim);
the security consequence follows the published SVM IOPM/MSRPM
semantics. Conditional on the `hypervisor-svm` feature build; the
widest form additionally excludes `guest-apic-bus`.

**Fix direction:** fill both maps `0xff` at `SvmMaps` construction
(the IOPM fill leaves `guest-apic-bus` and covers the MSRPM too),
then let the doors open exactly the bits the VMM asked for -- the
fail-closed default the VMX arm already has.

## F-VXD-3 -- m: a mid-flight kick consumes before the exit decode -- the retired instruction's emulation request is lost

**Sites:** `kernel/src/arch/x86_64/vmxrun.rs:1399`
(`kick_pending.swap` -> `VmExit::Kick`) ordered after
`:1258-1260` (`advance_guest_rip`); SVM twin `kernel/src/vm.rs:3626`
ordered after `:3604-3614` (`set_guest_rip(nrip)`).

**Mechanism chain:**

1. A `SYS_VCPU_KICK` arriving while the guest runs lands
   `kick_pending` (the door's fast wake).
2. The guest then takes an instruction-class exit -- CPUID, an I/O
   port access, an RDMSR/WRMSR, a masked CR write. The arm has
   already retired the instruction (`RIP := NRIP` / the VMX advance
   is unconditional on the reason class) but the *emulation* of that
   instruction lives in the exit record the leg is about to receive.
3. The fold's kick consume runs before the record is built: both
   arms `return Ok(VmExit::Kick)` first. The decoded `Io`/`Cpuid`/
   `Msr`/CR event is never constructed and never reported.
4. The leg sees `Kick`, resumes the vCPU, and the guest executes the
   next instruction with the prior one's emulation dropped -- a
   `cpuid` leaf query reads back its own un-answered input, an `in`
   leaves RAX holding whatever it held, a masked `mov cr0` write is
   gone entirely.
5. `kick_pending` was already consumed (the swap cleared it), so no
   later path re-reports the lost exit: single-shot loss under a
   timing race the VMM cannot observe.

**Failure sequence:** CPU B issues `SYS_VCPU_KICK` at the guest's
`cpuid` boundary -> exit 10 -> RIP advances -> kick swap wins ->
`VmExit::Kick` -> leg re-runs -> guest continues past an un-emulated
`cpuid` with stale results.

**Fix direction:** run the kick consume before `advance_guest_rip`
(a pending kick then simply re-takes the exit -- the instruction was
never retired and the next entry produces the same record) or carry
the decoded exit alongside `Kick` so the leg can serve both.

## F-VXD-4 -- m: the I/O decode drops the string/REP qualifiers and cannot express `ins*`

**Sites:** `kernel/src/vm.rs:3241-3266` (VMX `Io` arm -- `qual & 0x7`
size, bit 3 direction, port, RAX value; qualification bits 4/5 =
string/REP never read), `kernel/src/vm.rs:3009-3035` (SVM IOIO twin
-- `exitinfo1` STR(2)/REP(3) bits dropped identically),
`vm.rs:564-569` (the wire encode has no string/rep/count fields).

**Mechanism chain:**

1. A guest `rep outsb`/`outs`/`insb`/`insw`/`insd`/`outs*` against an
   intercepted port exits like a scalar access; the decoded record
   describes exactly one element of width `size` with the RAX value.
2. For `outs*`/`rep outsb` the leg emulates one element's worth of
   output and the arm has already retired the *whole* string
   instruction -- RCX elements are silently truncated to one.
3. For `ins*`/`rep ins*` the direction bit reads `write=false` and
   the leg's answer lands in guest RAX through the register door --
   but `ins` writes guest memory at [RDI]; the guest's buffer is
   never filled and RAX takes a value it was never meant to hold.
   Both halves of the divergence are invisible on the wire.

**Fix direction:** decode the string/REP bits into the record (or
refuse them as `Unknown{raw}` like a malformed size -- the table's
own honesty rule) so the leg cannot misemulate a string op as a
scalar.

## F-VXD-5 -- m: `emulate_cr0_write` lands the guest's literal value with no fixed-bit reconciliation

**Sites:** `kernel/src/arch/x86_64/vmx.rs:2611-2631` (`vmwrite(
VMCS_GUEST_CR0, value)` verbatim) vs the CR4 twin `:2639-2649`
(`(value | fixed0) & fixed1`) and the door's `sreg_effective` CR0
clamp `:2684-2690`.

**Mechanism chain:**

1. The CR0 mask covers only `CR0.PG`, so a guest `mov cr0` exits when
   the write touches paging -- exactly the write that must keep the
   architecturally fixed bits consistent (`CR0.ET` and friends, the
   fixed0-required set on this carrier).
2. `emulate_cr0_write` stores `value` unmodified into
   `VMCS_GUEST_CR0` (the shadow gets the same). No fixed0/fixed1
   fold, no reserved-bit `#GP` synthesis -- the legality gate exists
   only for EFER WRMSR (`efer_wrmsr_illegal`, W21).
3. A guest value missing a fixed-1 bit or setting a reserved bit
   lands an architecturally illegal guest-CR0 field; the next
   VM-entry fails invalid-guest-state (reason 33 + bit31) on every
   retry -- the vCPU is wedged, fail-closed but permanently, on
   input the instruction itself would have `#GP`ed on real silicon.
4. The CR4 twin already does the reconcile -- the asymmetry between
   the two arms of the same decode is the defect's own signature.

**Fix direction:** reconcile `(value | fixed0) & fixed1` (with the
unrestricted-waived PE/PG carve-out `sreg_effective` already carries)
or run an `efer_wrmsr_illegal`-style legality check and reflect
`#GP(0)` through `reported_exception` the way the W21 EFER path does.

## F-VXD-6 -- n: partial-commit shape on the emulated-CR0 arm -- errors propagate after the instruction retired

**Sites:** `kernel/src/arch/x86_64/vmxrun.rs:1258-1259` (`let _ =`
swallows `advance_guest_rip`'s `Err`), `:1279-1337` (the
`emulate_cr0_write` + PDPT-repair `?` chain after the advance).

`advance_guest_rip` can fail (a `vmread`/`vmwrite` fault, len==0) --
the `let _ =` keeps RIP in place, which is the intended re-fault, but
the failure is invisible. Worse is the forward case: the advance
succeeds, then `emulate_cr0_write` or the PDPT repair propagates `Err`
through `vcpu_run` -- the instruction is already retired, `guest CR0`
may already be written, and the leg is told the run *failed*. A VMM
that retries `SYS_VCPU_RUN` continues a guest whose state advanced
through a call that reported failure -- the partial-commit defect
class the audit family keeps finding. Bounded and honest (the Err is
typed), but the guest-visible state and the reported verdict diverge.

**Fix direction:** either do the emulation first and the advance last
(failures then re-fault cleanly) or make the Err carry the
already-retired fact so the leg cannot mistake the run for untouched.

## F-VXD-7 -- n: backend legality asymmetry -- the SVM arm has no guest-instruction legality gate at all

**Sites:** `kernel/src/vm.rs:3397-3641` (`svm_vcpu_run` -- NRIP
advance + decode, no legality fold) vs `vmxrun.rs:1244-1257` (the W21
EFER `#GP` synthesis).

On VMX a guest `wrmsr` to EFER with a reserved bit or an LME flip
under `CR0.PG` is folded to a `VmExit::Exception{#GP(0)}` before the
record ships; on SVM the same instruction exits as `VmExit::Msr` and
the leg applies it verbatim -- the delivered guest-visible semantics
diverge by backend for identical guest code. Same class: a
host-arrived NMI exits `EXIT_NMI` and decodes to
`VmExit::ExternalInterrupt{vector:2}` (vm.rs:3069), indistinguishable
from a deliverable guest NMI -- a VMM that reflects it injects an NMI
the guest never raised (the VMX reason-0 type-2 arm makes the same
conflation). Neither is exploitable on its own; both are parity gaps
the contract never names.

## F-VXD-8 -- n: the LAPIC window is split-owned -- kernel emulates writes, the VMM owns reads

**Sites:** `kernel/src/vm/guest_apic_runtime.rs:202-363` (`observe`
consumes `EptViolation`/`Npf` writes into `0xfee0_0000..0xfee0_1000`
and x2APIC MSR writes `0x800..=0x83f`/`0x6e0`, returning `Unknown`/
`Eoi` on completion) -- there is no read arm, and the `GuestMemory`
map door (`vm.rs` `map_*` family) never refuses an overlap of the
window.

A gmem that maps the LAPIC GPA window to real guest frames produces a
window where a guest write is consumed by the kernel's APIC shadow
while the matching read is served by the VMM's (unaware) device model
-- write-read incoherence the guest can observe. The `store` decode
itself is carefully bounded (15-byte fetch through `linear`'s
canonical-checked four-level walk, LMA+!LA57 gate, `perms&1`
required); the defect is only that nothing declares who owns the
window, so both sides do.

**Fix direction:** either refuse `map_*` commits covering
`0xfee0_0000..0xfee0_1000` so the kernel emulation is the sole owner,
or extend `observe` with a read arm so a mapped window reports
consistently.

---

## Honest negatives (verified clean)

| # | Check | Result |
| - | ----- | ------ |
| HN-1 | Can an exit reach the leg undecoded or panic? | No -- both decoders are total; every unmapped/malformed word lands `Unknown{raw}` carrying the verbatim code (vm.rs:3087, 3360). Malformed I/O size fields report `Unknown{raw:qual}` rather than inventing a size (3247-3255, 3014-3021). |
| HN-2 | Exit-reason coverage vs the armed intercept surface | Armed = proc {HLT, unconditional-IO, MSR-bitmap, secondary{EPT,VPID,unrestricted}}, pin {preemption-timer}, exception bitmap {UD,DF,TS,NP,SS,GP,PF,AC,MC,XM,VE,CP}, CR0.PG + CR4.VMXE|SMXE masks, optional int-window. Every armed class maps to a real `VmExit` variant or the honest `Unknown`; ext-int exiting is deliberately off (the RIP-march bound is recorded at vmx.rs:1579-1590). |
| HN-3 | Qualification-derived host indexing | `cr_access_source_gpr`/`cr_access_set_gpr` take `qual>>8 & 0xf` into a total 16-arm match (vmxrun.rs:57-99); `store`'s fetch is bounded to 15 bytes through `linear`'s canonical+four-level walk; every GPA through `Ept::translate_gpa` is `< 2^48`-gated first (vmx.rs:1104). |
| HN-4 | Injection losses | The deferred/staged/tail machinery counts every drop (`W17_TAIL_*`, `W17_STARVE_*`, `W17_VECTORING_RELATCH`); a tail push failure re-parks or restores the latch; the entry-fail and IDT-vectoring relatch paths re-latch with the paired error code (vmxrun.rs:1094-1109, 1161-1203, 1213-1228). |
| HN-5 | Interrupt-window double-arm | The per-entry RMW sets bit 2 only while a deferred ext-int parks and clears it otherwise; a failed controls read skips the write entirely (vmxrun.rs:856-873). |
| HN-6 | EFER write legality (VMX) | `efer_wrmsr_illegal` is fail-closed (`unwrap_or(true)`), reflects `#GP(0)` via `reported_exception` with the code bit, and skips the RIP fold so the fault lands on the wrmsr (vmxrun.rs:1244-1257, 1437-1444). |
| HN-7 | APIC emulation bounds | `store` requires LMA and not-LA57, decodes only 32-bit `mov`-store forms, keys the APIC offset from the *faulting GPA* not the decoded operand, and the shadow is updated before the exit is re-reported; `Claim::drop`/`complete` restores IRR on an interrupted delivery. |
| HN-8 | SVM NRIP handling | `svm_exit_advances_rip` covers only the four emulated classes and validates `rip < next <= rip+15` from NRIPS/EXITINFO2 -- no guessed lengths (vm.rs:3381-3383, 3604-3611). |
| HN-9 | Kick/pause currency | `VmExit::Kick`/`Pause` never write `ever_entered`/`last_cpu` -- currency is entry-commit only (vm.rs:2438-2481). |
| HN-10 | LAST_VMEXIT stash | `handle_vmexit` always returns `Stop`; the stash is per-BSP and `VMX_RUN_GATE` serializes every session-mutating window (vmx.rs:1813-1847; vmxrun.rs:113-130). |
| HN-11 | Bitmap arming semantics | `intercept_io_range` saturates at port 0xffff; `intercept_msr` refuses out-of-range indexes with a typed error; both record into the door's tracker only after the backend accepted. |
| HN-12 | w17 starvation bound | A parked head demotes to the tail after `W17_STAGED_INJECT_MAX_PARK` consume passes; dedup checks precede every queue. |

## Coverage / limitations

Deep walk (every line read): `kernel/src/vm.rs` (4,329), `kernel/src/vm/
guest_apic_runtime.rs` (363), `kernel/src/arch/x86_64/vmxrun.rs`
(1,562) -- 3 files, 6,254 lines. Consumer sites enumerated and read at
site: `kernel/src/arch/x86_64/vmx.rs` (controls/probe/exit stub/decode
helpers/emulators/translate_gpa ~2,996 total), `kernel/src/arch/x86_64/
svm.rs` (VMCB intercept doors, SvmMaps construction, vmrun stub, NPT
translate), `kernel/src/syscall/abi.rs` (wire constants).

Not covered: `vmm_smoke/src/boot/insn.rs` beyond its decode contract
(the kernel mounts the file verbatim; only its `Op` surface was
audited), the ring-3 VMM leg's own emulation correctness (a separate
surface), live guest/hypervisor timing (a static audit cannot bound
interrupt-window delivery latency or real IPI races -- F-VXD-3's race
window is statically proven reachable, its frequency is not), and the
SVM arm's runtime behavior on hardware (K-pending per its own note).

## Recommended fix order

1. **F-VXD-2** (C) -- fill the SVM permission maps `0xff` at
   construction; the confinement default must match the VMX posture
   before any guest runs.
2. **F-VXD-1** (m) -- shrink the advance allowlist to emulated reasons
   (or report un-emulated exits distinctly) so a skipped instruction
   can never masquerade as a retired one.
3. **F-VXD-3** (m) -- move the kick consume ahead of the RIP advance
   on both arms so a lost decode is impossible.
4. **F-VXD-5** (m) -- reconcile fixed bits in `emulate_cr0_write` (or
   `#GP`-reflect like the EFER path).
5. **F-VXD-4** (m) -- surface string/REP qualifiers in the `Io` record
   or refuse string ops honestly.
6. **F-VXD-6** (n) -- order the CR-emulation commit before the RIP
   advance or disclose the partial state.
7. **F-VXD-7** (n) -- port the EFER legality fold to SVM; split the
   host-NMI/`ExternalInterrupt` conflation in the taxonomy.
8. **F-VXD-8** (n) -- declare the LAPIC window's owner at map time.

## Gates

- `rustfmt --edition 2021` on authored files: clean.
- Pin module: `r_audit_vmexit_dispatch` -- see `kernel/tests/r01a-host/src/`.
- `kernel/src/**`: untouched (audit-only contract honored).
