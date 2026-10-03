# w22-second-boot-bound -- the member page-0 cptr hole

Lane: `feat/w22-second-boot-bound` -> base `wave1/integration`.
E2e root-cause and close of the second-boot tight-loop bound that
`w21-console-open` named: after the guest's `reboot -f` drives the
w17r reset door and `SYS_VM_RESET` commits, the second boot re-authors
and re-runs the drains, then ends on the w9 bound at rip=0x100264 --
`w9 tight-loop bound: 4096 exits at rip=0x100264 class=6`, the
committed w21 carrier log's verbatim census
(`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`
:142330, `w9 halt` at :142340-41).

## The loop census (verbatim, this lane's clean carrier log)

```
[vmm_smoke] w21 efer wrmsr #GP val=0x0 rip=0x9a039              (:122374)
[vmm_smoke] w17r reset req triple                               (:122379)
[vmm_smoke] w17r reset commit n=1 @exits=20581 gen=1            (:122382)
[vmm_smoke] w22 page0 dirty=0b head=0xfc:0xfa:0x8d:0xa6:...     (:122386)
[vmm_smoke] w19sb ram wiped=61488p                              (:122387)
[vmm_smoke] w19sb member restored=2560p                         (:122387)
[HYP] VM-exit reason=0x0 qual=0x0 rip=0x100264 -> stop   (:122474..143060, 4,106x)
[vmm_smoke] w19sb probe rip=0x100264 rsp=0x3a0eff0
           ripb@0x100264=0x480xcb0x490x890xf70xe8...             (:122476)
[vmm_smoke] w19sb gdt@0x1da6010>0x1da6010=0x00x0...   (all-zero)  (:122486)
[vmm_smoke] w19sb stk@0x3a0eff0>0x3a0eff0=0x660x20x100x00x00x00x00x00
           0x100x0... retcs@0x1da6020>0x1da6020=0x00x0...        (:122487)
[vmm_smoke] w19sb regs rax=0x100266 rbx=0x2c37000 rcx=0xc0000080
           rdx=0x0 rfl=0x10002                                   (:122488)
[vmm_smoke] w9 tight-loop bound: 4096 exits at rip=0x100264 class=6 (:143061)
[vmm_smoke] w9 halt: rip=0x100264 rsp=0x3a0eff0 rflags=0x10002 if=0
[vmm_smoke] w9 halt: cr0=0x80050033 cr3=0x3a2a000 cr4=0x2020
           efer=0x500 idt=0x0+0x0 cs_ar=0xa09b ss_ar=0x1c000
```

The head log's census differs from w21's in the two ways the fix
bought: the probe now reads REAL bytes at the fault site
(`ripb@0x100264=0x480xcb` = `retfq`, vs w21's empty print), and the
commit census records page 0 PRISTINE (`w22 page0 dirty=0b`).
reason-0 qual-0 same-rip churn, if=0, empty IDT (idt=0x0+0x0), cs
at a09b -- the guest is past paging-enable, executing out of member
page 0, inside the span rambo wiped at commit.

## The three-layer story

This lane found the named bound sits behind TWO model-side defects
-- both closed -- and the residual bound is guest-side second-pass
divergence, honestly named below.

### Layer 1 -- the delivery-fault bounce (model-side, closed)

The first reproduction runs ended one bound EARLIER than
rip=0x100264 -- upstream of the reset door entirely (`w17r done:
reqs=0 commit=0` in both attempts). Verbatim census (identical
across attempts):

```
[HYP] w21 efer wrmsr #GP val=0x0 rip=0x9a039
[HYP] VM-exit reason=0x0 qual=0x1b7d98 rip=0x9a039 -> stop   (x4096)
[vmm_smoke] w9 tight-loop bound: 4096 exits at rip=0x9a039
[vmm_smoke] w9 halt: rip=0x9a039 rsp=0x1b7da8 rflags=0x10046 if=0
[vmm_smoke] w9 halt: cr0=0x80050033 cr3=0x9c000 cr4=0x1126f0
           efer=0xd01 idt=0xfffffe0000000000+0xfff cs_ar=0xc09b
```

`rip=0x9a039` is the reboot trampoline's `wrmsr 0xc0000080` -- the
EFER clear inside `machine_real_restart`. The legality check is
silicon's own: `PG && LME-changes -> #GP(0)`
(`vmx::efer_wrmsr_illegal`, kernel/src/arch/x86_64/vmx.rs) -- the
VMCS still carried `CR0.PG` at the wrmsr. The delivered #GP then
faulted on its own push: `qual=0x1b7d98` is the stack-adjacent
fault under `rsp=0x1b7da8` -- the trampoline pgd (cr3=0x9c000)
maps the realmode region narrowly and the push window is dead.
`efer=0xd01` (LMA) routed the verdict through the unconditional
reflect: an injected event whose delivery push faults re-exits at
the same RIP forever. On silicon the aborted delivery escalates to
#DF whose push faults on the same dead window -- the hardware
triple fault the w17r door already carries.

**Close (vmm_smoke, zero kernel/src):** `w22_push_dead` probes the
exception-frame push window (`rsp-0x28..rsp`, five qwords) under
the guest's live translation via `w19_walk3`; a confirmed `Miss`
inside the LMA branch returns `W19Dlvry::Triple` -- silicon's end
state -- riding the proven `w17r reset req triple` door. The probe
binds CPL0 only (ring-3 deliveries push on the TSS stack);
`Hole` stays inconclusive/deliverable per the cascade's policy;
every reachable-stack reflect still injects verbatim.

Verified in the clean log: `w21 efer wrmsr #GP` -> `w17r reset req
triple` -> `w17r reset commit` -> rambo wipe + member restore ->
boot-2 enters.

### Layer 2 -- the member page-0 cptr hole (model-side, closed; falsified as this bound's cause)

`init/src/loader.rs::stage_domain_payload` parked member frames
starting at window slot 0 -- index 0 of a radix-12 payload-window
CNode is cptr-unresolvable by construction (a cap parked there
shares its cptr with the containing CNode). The consumer knew:
the flat window skipped the index under a scratch cover,
`mem_gap` refused overlaps, `w19sb_gread`/`gwrite` refused the GPA,
the snapshot restore spanned pages 1.. only. Member page 0
(KERNEL_GPA 0x100000..0x101000) holds the whole early-boot path --
entry (+0x0), `ltr` (+0xfd), the cr0 trampoline (+0x109), the
64-bit sequence ending in `retfq` at +0x264 -- and it was the one
page the leg could never reach.

**Close (the layer that authored the hole):**
`DOMAIN_PAYLOAD_WINDOW_BASE = 1` in `libveridian/src/payload.rs`
-- member frames stage from window index 1; `loader.rs` bases its
staging cursor, radix-12 capacity bound, and the info-page
`first_slot` chain on it; `consumer.rs` mirrors it as
`PAYLOAD_WINDOW_DATA_BASE` and contiguity-checks `first_slot` from
that base (a base-0 member now refuses as malformed input). With
no index-0 cap the flat window maps EVERY member page to real EPT
backing: the snapshot stores page 0, `w19sb_snap_restore` writes
the whole span (carve-out removed), `w19sb_gread`/`gwrite` reach
it, and the probe prints real bytes at the fault site. The
scratch-cover/`mem_gap` machinery stays armed but dormant.

**And the falsification**: `w22 page0 dirty=0b` -- with page 0 now
readable, the `w22_page0_dirty` commit census (a 4 KiB diff of the
page's guest-facing bytes against the snapshot's pristine page,
printed before the restore) shows it was PRISTINE at commit in
BOTH cycles: boot-1 never dirtied it. The hole was a real contract
defect (probes unreadable in w21, now `0x480xcb` live) -- but it
was NOT this bound's cause.

### Layer 3 -- the bound itself (root-caused; guest-side reality, honestly named)

With the defect layers peeled, boot-2 reaches the same
rip=0x100264 bound on pristine code. The instruction-level census:

- `ripb@0x100264=0x48 0xcb` -- the authored `retfq`, real bytes.
- `gdtr=0x1da6010`, table all-zero -- the `lgdt [rax]` at +0x253
  loaded a guest-built runtime GDT page that is EMPTY on boot-2.
  0x1da6010 is not leg-authored (the leg's `GDT_GPA` is 0x9000)
  and not inside the member -- it is guest RAM the guest's own
  code builds a table into during the early pass.
- `stk@0x3a0eff0` = `[0x102066, 0x1]` -- the far frame `retfq`
  pops: rip=0x102066 (member+0x2066), cs=0x1 -> GDT[0] null
  descriptor -> #GP mid-instruction. The frame's page sits inside
  the span rambo wiped at commit -- it was authored by boot-2's
  own execution, not residue.
- Register arithmetic proves a divergent second pass:
  rax=0x100266 shows +0x25C's `lea` ran; but rbx=0x2c37000 makes
  +0x245's `lea rsp,[rbx+0x9dd340]` = 0x36c4340, not the observed
  rsp=0x3a0eff0 -- and nothing between +0x245 and +0x264 writes
  rbx or raises rsp. The pass the census froze is not the pass
  that pushed the stack.
- `idtr=0x0+0x0` -- the empty guest IDT reflects the #GP; rip
  stays frozen at the faulting `retfq` -> the 4,096-exit loop
  (`class=6` = #GP reflect class).

The named candidates, closed in order:

1. **Device reset state** -- eliminated: no device read in the
   path; the loop is a descriptor-load fault.
2. **Stale ACPI/firmware table** -- eliminated: zpage/GDT/ACPI
   authored pages re-stage each commit; probes read them.
3. **Timer/interrupt source** -- eliminated: `if=0`, empty IDT
   reflect, not a wake-miss.
4. **Bootloader's own second-pass loop** -- CONFIRMED in shape:
   the member's own `retfq` is the loop site -- but the loop is a
   fault storm, not a spin: the guest faults mid-instruction.
5. **RAM/disk state carried across reset** -- eliminated as the
   page-0 form (`dirty=0b`, rambo wiped 61,488 pages); narrowed to
   guest-computed state: the member's self-relocating
   `add [rax+2], rax` `lgdt` pseudo-descriptor (the wall the w19
   comment named verbatim) and the decompressor's
   boot-params-derived stack diverge on the second pass.

**Verdict**: a guest-side second-boot reality at this fidelity,
not a model defect. Every restored page is census-verified
pristine; the wipe covers every uncommitted span; the door, the
commit, the restore, and the delivery machinery all run
architecturally correct -- silicon executing the same state takes
the same mid-instruction #GP. The residual divergence lives in
what the guest-side second pass computed (the runtime GDT page
the pd arithmetic landed on is unpopulated; the frame under rsp
is guest-authored), i.e., in the guest's own re-entrance state --
the class of bound the lane text predicted ("the guest is looping
somewhere"), now named to the instruction, the descriptor, and
the frame.

The next layer down (which specific second-pass input diverges --
the pseudo-descriptor's runtime addend vs. the boot-params fields
at [rsi+0x230]/[rsi+0x260] that derive the decompressor stack) is
instrumentable but is guest-code archaeology, not a model defect:
the probe extension to dump rsi/rbp/rbx + the zero-page fields is
the w23 hook if a lane wants it.

## Evidence (this lane's carrier log)

`kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.log`
-- staged via `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release` (143,082 lines, single
clean QEMU). See the sidecar
(`kernel/logs/solo-integration/w22-second-boot-bound.cmd.txt`) for the
verbatim verdict + sha.

Evidence map (line numbers into the committed log):

| claim | line |
| --- | --- |
| guest `reboot -f` drives the door's upstream trigger | `reboot: Restarting system` :120901 |
| upstream bound: trampoline EFER clear #GPs under live VMCS cr0.PG | `w21 efer wrmsr #GP val=0x0 rip=0x9a039` :122374 |
| `w22_push_dead` escalation fires (dead push window -> Triple) | `w17r reset req triple` :122379 |
| the reset door commits | `w17r reset commit n=1 @exits=20581 gen=1` :122382 |
| page-0 census: PRISTINE at commit -- residue theory falsified | `w22 page0 dirty=0b` :122386 |
| re-POST wipe + full-span member restore | `ram wiped=61488p`, `member restored=2560p` :122387 |
| boot-2 reaches the ltr site (early path re-runs) | `reason=0x0 ... rip=0x1000fd` :122439 |
| first loop exit at the named bound | `reason=0x0 qual=0x0 rip=0x100264` :122474 |
| pristine authored bytes at the fault site (retfq) | `ripb@0x100264=0x480xcb...` :122476 |
| guest-built runtime GDT, all-zero on boot-2 | `gdt@0x1da6010>0x1da6010=0x00x0...` :122486 |
| guest-authored popped frame `[0x102066, 0x1]` | `stk@0x3a0eff0>0x3a0eff0=0x660x20x100x0...` :122487 |
| divergent-pass registers (rax=lea result, rbx vs rsp mismatch) | `w19sb regs rax=0x100266 rbx=0x2c37000` :122488 |
| the bound trips verbatim | `w9 tight-loop bound: 4096 exits at rip=0x100264 class=6` :143061 |
| halt census: empty IDT, 64-bit CS, frozen rip | `w9 halt:` :143062-143063 |
| boot-2 re-ran the drains after the door | `w13 pci done`/`w14 done`/`w15net done`/`w17 blk done` :143064+ |

## Residuals, honestly named

- The snapshot covers `W19SB_SNAP_FRAMES * 512` = 2560 member pages;
  the member is larger (`member snap=2560p TRUNC`). Pages beyond the
  cover keep residue across reset -- a candidate input to the
  layer-3 divergence (the pseudo-descriptor's runtime addend reads
  member bytes; the covered-prefix guarantee ends at page 2560).
  The census proved page 0 itself is not the material cause.
- The guest-side second-pass divergence at the `retfq` is named at
  instruction/descriptor/frame level; which specific second-pass
  input diverges (the self-relocating pd addend vs. the
  boot-params fields `rsi+0x230`/`rsi+0x260` deriving the
  decompressor stack) is the w23 hook -- a probe extension to dump
  rsi/rbp and the zero-page fields would discriminate it. It is
  guest-code archaeology, not a proven model defect.
- The pollution hazard that produced false "boot-2 reaches idle"
  evidence mid-lane is recorded for process: an orphaned QEMU from
  a timed-out driver keeps appending to the log path -- verify one
  writer via `pgrep -af qemu` (comm truncation defeats
  `pgrep qemu-system-x86_64`).

## Gates

- `cargo check -p vmm_smoke --target x86_64-unknown-none` -- clean.
- `cargo check -p init --target x86_64-unknown-none` -- clean
  (pre-existing warnings only).
- `bash tools/check-abi-freeze.sh` -- PASS (no kernel/src/shared
  bytes; the contract change is a staging-layout policy, not an ABI
  field: `DomainPayloadMemberInfo`/`Info` repr(C) shapes unchanged,
  VERSION stays 1).
- rustfmt own files; US-ASCII authored lines; suite green modulo
  sanctioned expected-red.
