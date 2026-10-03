# W19 Reset Trampoline -- the rip=0x9a03b panic->reset bound

Lane `w19-reset-trampoline` (impl, feat/w19-reset-trampoline off
origin/wave1/integration). Task: root-cause why the guest reboot
trampoline wedges at `rip=0x9a03b`; fix what is in vmm_smoke /
VMX-model scope (exit handling, unrestricted-guest setup,
real-mode state authoring, the keyboard/CF9 door reachability);
if the honest answer is a kernel/src or ABI gap, stop at the
bound with the named gap.

Verdict: **FIX in vmm_smoke scope** -- the wedge is a
delivery-fault loop in the event-reflect path, not a real-mode
gap. The fix emulates, in userland, the cascade silicon runs
inside the guest (delivery fault -> #DF -> triple fault), so an
unreachable guest IDT lands the run on the VCPU_RUN_EXIT_SHUTDOWN
reset door -- `reqs>=1` on `w17r_triple` and the reset commits.

## The wedge as recorded

The ext-reset-correctness carrier (reproduced verbatim at
`kernel/logs/w19-reset-trampoline/
carrier-release.host-smp1-m768.log`) drives a real SysRq-C panic;
the guest reaches `panic -> emergency_restart ->
machine_emergency_restart -> native_machine_emergency_restart`,
whose door cycle on this guest (7.1.13, no QEMU DMI quirk,
reboot_type=BOOT_ACPI default) is:

```
BOOT_ACPI -> BOOT_KBD (outb 0xfe,0x64 x10) -> BOOT_ACPI ->
BOOT_KBD -> BOOT_EFI -> BOOT_BIOS -> BOOT_CF9_SAFE -> BOOT_TRIPLE -> ...
```

The kbd door (port 0x64) and the later doors never fire in the
log; the run ends in a 4,096-deep storm of identical exits:

```
[vmm_smoke] w15 sys ret rip=0x9a03b
[vmm_smoke] w8 msr w0xc0000080=0x0          # guest: wrmsr EFER <- 0
[vmm_smoke] exit class=6 rip=0x9a03b reason=0x0 qual=0x9a03b err=0x10   # first: fetch #PF
[vmm_smoke] exit class=6 rip=0x9a03b reason=0x0 qual=0x70 err=0x0       # then: delivery faults
... x4095 ...
```

Halt census at the wedge (`w9 halt: rip=0x9a03b ...`):

```
cr0=0x80050033 (PG+PE+WP+ET+NE on), cr3=0x9c000 (trampoline pgd),
cr4=0x1126f0 (PAE on), efer=0 (32-bit compat),
idt=0xfffffe0000000000+0xfff, cs_ar=0xc09b
```

## Root cause -- delivery-fault loop

The guest is mid-`machine_real_restart_asm`
(`arch/x86/realmode/rm/reboot.S`, kernel 7.1.13). The copied
blob places `machine_real_restart_paging_off` at phys ~0x9a030:

```
+0x00  xor eax,eax
+0x02  xor edx,edx
+0x04  mov ecx,0xc0000080     # MSR_EFER
+0x09  wrmsr                  # EFER <- 0: LMA drops, stays compat
+0x0b  mov eax,edi            # <-- rip=0x9a03b, the fetch that faults
+0x0d  lidtl pa_machine_real_restart_idt   # NOT YET RUN
+0x14  lgdtl pa_machine_real_restart_gdt
+0x1b  mov ecx,0x10; seg reloads; ljmpw 8:real_mode_seg
```

`idt=0xfffffe0000000000` proves `lidtl` has not run -- the IDTR
still holds the kernel's virtual IDT. The sequence:

1. The guest writes EFER=0 while CR0.PG=1, CR4.PAE=1: the
   translation regime switches from 4-level long mode to 32-bit
   PAE, which resolves linear addresses through the VMCS PDPTR
   fields -- NOT by re-reading the guest PDPT on every access.
   The guest loaded CR3=0x9c000 while LMA=1, when hardware does
   not load PDPTRs, so the VMCS PDPTR fields were never
   populated by this guest. The composed L2 entry also loads
   PDPTRs from the vmcs12 fields -- stale fields mean the next
   fetch walks garbage. The first exit (`qual=0x9a03b,
   err=0x10` = instruction-fetch, page not present) is that
   fetch faulting under the new regime.

2. The reflect arm injects #PF (v=14). Legacy-mode event
   delivery uses `IDTR.base[31:0]`; the guest's stale IDTR
   truncates to base 0, so the IDT[14] gate descriptor read
   lands at linear `0 + 14*8 = 0x70`. That read faults too --
   two compounding shadows: hardware walks 32-bit PAE through
   the same stale VMCS PDPTR fields (the exit's `qual=0x70
   err=0x0` is that read faulting), AND even through the
   guest's true tables the descriptor contents are non-present
   (the wedge census walks the read ok -- `gate14=0x70:ok`
   chain `0x384a067,0x384b067,0x384c067` -- but the gate bytes
   it resolves to carry present=0). A delivery fault generates
   #DF(8); #DF delivery faults identically -- that is the
   architectural triple fault.

3. On silicon the cascade completes in-guest: reset. Under our
   bitmap interception each generated stage exits
   (`reason=0x0 qual=0x70` = the gate read at linear 0x70) and
   the reflect arm re-injected the same #PF forever -- the
   structural wedge. Every exit carries the identical
   signature.

## Fix -- vmm_smoke delivery cascade (exit handling)

In `vmm_smoke/src/linux_leg.rs`, the EXCEPTION arm now routes
the reflect through `w19_deliver_verdict`, which runs the
cascade silicon runs in-guest. corr (w19-reset-trampoline): the
verdict also takes the reported exception's error code and gates
every inject on entry-legality -- VM-entry intr-info bit 11 must
be 1 for a code-carrying vector {8, 10-14, 17} whenever CR0.PE=1
(or unrestricted-guest=0), and must be 0 under PE=0+UG (SDM
26.2.1.3). The door pairs a code only when the injected vector
equals the reported exception's vector, so the leg predicts
`carryable(v) = not code-carrying(v) or (v == reported and
code present) == PE`:

```
verdict(v):
  v == 8:  gate8 Ok + carryable:    Inject(8)   # paired #DF -- SDM 24.8.3
           gate8 Ok + not carry:    BoundDoor   # unpaired #DF / PE=0 paired
           gate8 not-Ok:            Triple      # #DF delivery fault
  gate_state(v) -> Ok + carryable:  Inject(v)
               -> Ok + not carry:   BoundDoor   # code-carrying vec the door
                                              # cannot express this pass
               -> else f = BeyondLimit->13 | Unmapped->14 | NotPresent->11
  gate_state(f) -> Ok + carryable:  Inject(f)   # PE=0 only -- an unpaired
                                              # f is legal there, never
                                              # under PE=1
  else gate_state(8) -> Ok + carryable:     Inject(8)
                     -> Ok + no-carry,      BoundDf   # reflect itself legal:
                        reflect legal:                # it re-runs the cascade
                                                      # in silicon, lands #DF
                        -> not-Ok:        Triple      # #DF delivery faults
                                                      # = triple
```

`gate_state` reads the guest IDT descriptor through a mode-aware
walk (`w19_walk3`): paging off -> linear passthrough; LMA ->
4-level; PAE -> 3-level PDPT at CR3[31:5]; legacy 2-level ->
32-bit PDE/PTE with the 4MB PSE bit. The legacy path truncates
IDTR.base to low 32 bits exactly as hardware does, and a gate
whose descriptor content reads present=0 is NotPresent, not
Ok. corr (w19-reset-trampoline, F-W19RT-REV-3): under
CR0.PE=0 the table is the real-mode IVT -- 4-byte far pointers
at `vec * 4`, no present bit, IDTR.limit bounding the 4-byte
unit (SDM 20.1.1) -- so `gate_size` is 4 there and the
present-bit verdict is skipped. A gmap read hole (a table page
the model cannot read) is inconclusive and does NOT escalate --
only a confirmed not-present entry does. The residual that
leaves: a truly dead table page the gmap cannot read still
maps Hole -> Ok, so the plain reflect lands and can re-wedge
the same delivery-fault storm class -- now named `unproven`
in the wedge census's second gate field (the first field stays
the translation verdict: `ok`/`np`/`hole`).

Scope: the cascade only runs outside long mode
(`efer & 0x400 == 0`). The reboot transition this lane owns
drops LMA on the trampoline pgd; an LMA guest's early-boot
reflect class (the w17/w18 lanes' vector-14 storm at
`rip=0xffffffff822ac270`) delivers fine on the unchanged
path and never enters the cascade.

Three bounds VM-entry cannot cross this pass -- each named, none
injected blindly:

- **A synthesized #DF cannot be expressed.** corr
  (w19-reset-trampoline, F-W19RT-REV-2): the old claim that #DF
  is entry-invalid outright was wrong -- SDM 24.8.3 prescribes
  vec 8 / hardware-exception / deliver-error-code with code 0,
  and the door produces exactly that for a reflected #DF whose
  `reported_exception` pairs (8, Some(0)): `Inject(8)` is
  legal and fires. What the door CANNOT do is synthesize a
  #DF: it pairs an error code only when the injected vector
  equals the reported vector, so a #DF raised by the cascade
  for a vec!=8 report always carries bit 11 = 0 -- and for a
  code-carrying vector that is entry-invalid wherever the SDM
  requires the code (PE=1, the w16 pfprobe abort evidence:
  `ii=0x8000030e` -> `vm_instruction_error=0x7`; under
  PE=0+UG the inverse -- a paired code forces bit 11 = 1 where
  0 is required, so even the paired inject can go invalid).
  When the cascade proves the terminal state (vec's delivery
  fault AND #DF's delivery fault -- i.e. gate 8 also
  unreachable), the arm latches the same reset request the
  SHUTDOWN arm makes (`w17r_reqs/w17r_triple/w17r_pending`):
  the triple fault IS the reset door; on hardware it exits as
  SHUTDOWN.
- **Deliverable gate 8, uncarryable #DF, legal reflect** --
  silicon would enter the #DF handler but the door cannot
  carry the injected #DF this pass; the arm logs
  `w19 bound: gate8 ok, no DF door` once per vector storm and
  falls back to the plain reflect, which re-runs the delivery
  cascade in silicon and lands the handler gate 8 proved.
- **No legal delivery at all (`BoundDoor`)** -- the cascade
  picked a vector the door cannot carry (an unpaired
  code-carrying vector under PE=1, or a paired one under
  PE=0+UG) and the plain reflect is itself entry-invalid. The
  arm logs `w19 bound: inject door cannot pair v=` once per
  storm, then latches the reset door (`w17r reset req bound`)
  -- the bounded end instead of the doomed inject the w16
  pfprobe abort recorded; past `W17R_MAX_RESETS` it ends the
  leg at `w19 bound: door past reset door`.

The unmodified-[v] path is unchanged: a reachable IDT injects
the original vector with the original literal (the sibling
`w16 inj v=0xe` pin is preserved -- escalated injects log
`w19 dlvry v=0xe -> inj v=0xX` or `-> triple`, naming the real
outcome). A triple verdict past `W17R_MAX_RESETS` (the model
grants two resets; silicon would reset-loop forever) ends the
leg at the named bound `w19 bound: triple past reset door`
rather than storming the exit cap.

## Evidence

Canonical carrier log (ext-reset trigger initramfs, SysRq-C panic,
sha256 `4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36364e25`):
`kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log`

The wedge breaks at the first trapped exception -- the cascade
proves the triple fault, the door latches, two resets commit, and
the leg ends at the named bound instead of the 4,096-exit storm:

```
[vmm_smoke] w15 sys ret rip=0x9a03b exits=8978
[vmm_smoke] w8 msr w0xc0000080=0x0
[vmm_smoke] w19 wedge: rip=0x9a03b cr0=0x80050033 cr3=0x9c000 cr4=0x1126f0 efer=0x0 cs=0x8@0x0+0xffffffff
[vmm_smoke] w19 wedge: rip-walk=np
[vmm_smoke] w19 wedge: idt=0xfffffe0000000000+0xfff eff=0x0 gate8=0x40:ok chain=0x384a067,0x384b067,0x384c067,leaf gate14=0x70:ok chain=0x384a067,0x384b067,0x384c067,leaf
[vmm_smoke] w19 dlvry v=0xe -> triple
[vmm_smoke] w17r reset req triple @exits=8979
[vmm_smoke] w17r reset commit n=1 @exits=8979
[vmm_smoke] w17r re-authored: flat-32 entry
[vmm_smoke] w4 exception vector=0xd rip=0x1000fd[vmm_smoke] w19 dlvry v=0xd -> triple
[vmm_smoke] w17r reset req triple @exits=8988
[vmm_smoke] w17r reset commit n=2 @exits=8988
[vmm_smoke] w17r re-authored: flat-32 entry
[vmm_smoke] w4 exception vector=0xd rip=0x1000fd[vmm_smoke] w19 dlvry v=0xd -> triple
[vmm_smoke] w19 bound: triple past reset door
[vmm_smoke] w4 run done: exits=8997 guest_bytes=3045 unsupported_msrs=0
```

Census tails, verbatim:

```
[vmm_smoke] w15 done: kernel_hi=0 user_exits=3 init_exits=1 first_rip=0x401000 @exit=5434 last_rip=0x9a03b exc_lines=5
[vmm_smoke] w16 done: pf_exits=9
[vmm_smoke] w17r done: reqs=2 kbd=0 cf9=0 triple=2 commit=2 defer=0 pending=0 script=0/90 drain=16
```

`reqs=2` on `triple=` -- the lane goal (a reset door latched,
`reqs>=1`) is met on the triple door the cascade proves. The two
committed resets each re-author the flat-32 entry; the second
boot's `startup_32` #GP at `rip=0x1000fd` triples the same way,
which is why the cap line appears.

## Bounds noted (not fixed, in vmm_smoke scope or out)

- The ROOT fetch fault at 0x9a03b is a composed-model shadow
  gap: VMCS PDPTR fields are not door-authored on the LMA->0
  transition (they reload on mov-cr3/entry; the guest's mov-cr3
  predates the EFER write). Whether the door path can populate
  them is a kernel/src question -- out of this lane's scope;
  the fix makes the run take the same door silicon takes, so
  the goal is met without it.
- BOOT_KBD (0x64) and BOOT_CF9 (0xcf9) doors remain latched but
  unreached on this run: the guest enters the trampoline before
  cycling back to them; on silicon it would never return.
- The second boot exposed by the now-committing door: the
  re-authored flat-32 entry (`rip=0x100000`) #GPs at +0xfd
  (inside `startup_32`), so every post-commit boot is itself a
  triple-faulter -- the run ends at the `w19 bound: triple
  past reset door` cap after reqs=2, commit=2. Whether the
  w17r commit's page restage covers what the first boot
  scribbled is a commit-domain question (corr-w17
  machinery), out of this lane's door bound.
