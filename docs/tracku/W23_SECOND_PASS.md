# W23 SECOND-PASS -- the second-boot successor bound, e2e

Lane: `feat/w23-second-pass` off `wave1/integration` tip bd95f2e44.

## The named bound (w22-second-boot-bound)

After the w17r reset door commits, boot-2's `retfq` at
member+0x264 pops a far frame `[0x100266, cs=0x10]` at
rsp=0x3a0eff0 under gdtr=0x1da6010 (a guest-built runtime GDT
page, all-zero at census) -> sel=0x10 -> GDT[2] null descriptor
(0x1da6020) -> #GP -> empty IDT (idtr=0x0) -> 4096 same-rip
exits at rip=0x100264 -> w9 tight-loop bound.

## Root cause of the named bound -- NOT a divergent pass

The w22 doc's divergent-second-pass theory is falsified by the
member's own arithmetic (buildroot 7.1.13 payload, 3540-page
member at KERNEL_GPA=0x100000):

- startup_64's `leaq gdt64(%rip),%rax` at the run-time rip lands
  rax=0xed3000 (member rva(gdt64)=0xdd3000).
- `addq %rax,2(%rax)` mutates the pseudo-descriptor's stored base
  at member rva 0xdd3002: authored 0x10 -> 0xed3010 on boot-1.
- rva 0xdd3002 sits at member page ~3539 -- PAST the old 5-frame
  / 2560-page snapshot cover -- so the reset-commit restore never
  rewrote it.
- Boot-2 re-executes the identical addq on the stale byte:
  0xed3010 + 0xed3000 = 0x1da6010 -- the observed gdtr VERBATIM.
- That GPA is all-zero RAM -> the retfq's cs=0x10 reads GDT[2]'s
  null descriptor -> #GP -> empty-IDT reflect -> loop.

The w22 census's two claimed anomalies dissolve under the real
member:

- rsp=0x3a0eff0 = rbx(0x2c37000) + rva(boot_stack_end)=0xdd8000 -
  16 -- the NORMAL second-pass value (rbx =
  pref_addr 0x1000000 + init_size 0x2a4b000 - rva(_end) 0xe14000,
  exact). No divergent pass; the doc compared against
  Alpine-member constants.
- cs=0x1 was a misread -- the stack qword is 0x10, the real
  __KERNEL_CS for this layout.

Residual re-decoded (corr-w23-second-pass, F-W23SP-REV-1):
there is no anomaly. `print_hex` emits `0x%x` unpadded per
byte, so the committed `stk@0x3a0eff0=0x660x20x100x0...` tokens
decode uniquely to bytes `0x66 0x02 0x10` -- the pushed-rip
cell IS the lea result 0x100266 verbatim (rax is censused
0x100266) and the pushed cs 0x10 is __KERNEL_CS. The frame the
guest pushed is exactly correct; no stale qword exists. The
earlier pushed-rip figure (no longer committed) was a
padded-decode misread of the `0x2`+`0x10` token pair, and the
"stale stack qword the model did not write" provenance is
withdrawn.

## Fix already at tip

The merged 8-frame snap cover (W19SB_SNAP_FRAMES=8 -> 4096 pages)
predates this lane via w22-blk-persist; the member parse refuses
`page_count > 4096 - first_slot`, so 8 frames covers every legal
member. The fresh run shows `snap=3540p` with no TRUNC.

## The bound this lane's run exposed + closed

The reset door never fired on the fresh run: `reboot=t` on the
cmdline makes the guest's `reboot -f` run BOOT_TRIPLE --
`native_machine_emergency_restart` -> `idt_invalidate()`
(idtr=0x0+0x0) -> a deliberate `int3` at kernel rip
0xffffffff812d0590 (vmlinux disasm: `cc` immediately after
`call idt_invalidate`). On silicon the #BP delivery faults on the
dead IDT, the #DF faults the same way, and the CPU triple-faults
into reset -- the guest's own door.

`w19_deliver_verdict`'s LMA branch assumed LMA implies a live IDT:
it probed the (live) kernel-stack push window via `w22_push_rsp`
+ `w22_push_dead` and returned `Inject(vec)` forever -- the arm
reflects the REPORTED stage vector, not the literal int3 vec 3
(the armed exception bitmap bounces each generated delivery
fault back as its own exit, so the vec reaching the arm is the
escalated #GP -- the post-fix census names it verbatim: `w19
dlvry v=0xd -> triple`). The model reflected the undeliverable
vector, the guest re-faulted at the same rip, and the w9
4096-exit bound tripped BEFORE the door.
Census verbatim: `w9 halt: rip=0xffffffff812d0590
rsp=0xffffc900001bfdb8 rflags=0x10046 if=0`, `idt=0x0+0x0`,
cr3=0x48d8000; zero `w17r reset req` lines in the log.

FIX (leg-side only, `vmm_smoke/src/linux_leg.rs`): the LMA fast
reflect now holds only while vec's IDT gate resolves --
`w19_gate_state(vec) == W19Gate::Ok` keeps the prior push-window
probe + `Inject(vec)`; a dead gate falls through to the shared
delivery cascade the non-LMA path already runs (BeyondLimit ->
#GP stage -> gate 8 -> `W19Dlvry::Triple` -> `w17r reset req
triple` -> door -> commit). For the int3 with idt_limit=0:
gate3 -> BeyondLimit -> fault_vec=13 -> gate13 BeyondLimit ->
gate8 BeyondLimit -> Triple. No kernel/src, ABI, or
reset-contract change.

## Evidence

- kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.before.log
  -- the pre-fix run: `reboot: Restarting system` -> 4096 same-rip
  EXCEPTION exits at rip=0xffffffff812d0590 -> w9 bound; zero
  w17r lines.
- kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log
  -- the post-fix run (163,433 lines): the wedge census freezes
  the door site verbatim (`rip-walk=ok gpa=0x12d0590
  insn=0xcc...`, `idt=0x0+0x0`, `gate8=0x80:np:blim`,
  `gate14=0xe0:np:blim`), `w19 dlvry v=0xd -> triple` ->
  `w17r reset req triple @exits=20611` -> `w17r reset commit
  n=1 gen=1` -> `w22 page0 dirty=0b` + `w19sb member
  restored=3540p` -> boot-2 progression:
  flat-32 entry -> `w7 state cr0-pg` with `gdtr=0xed3010/0x2f`
  (the PRISTINE single-apply -- the named retfq bound's defect
  is gone) -> decompressor -> kernel boot banner -> earlycon ->
  device drains -> the post-userspace bound window (w18 frames
  incl. a parked `nr=169` sys_reboot with the
  fee1dead/28121969 magics -- boot-1's in-flight residue, see
  the correction below) -> `w15 post-userspace bound: 8192
  kernel exits, last user rip=0x49d890` -> task/frame census ->
  teardown. `w19sb done: resets=1 stage=console`.

## The successor bound, honestly named

`w15 post-userspace bound: 8192 kernel exits` -- the bound
froze on boot-2's bring-up kernel churn (corrected under
F-W23PU-REV-3, note appended below: boot-2 never crossed
ring-3; the parked nr=169 frame is boot-1's in-flight
sys_reboot residue carrying LINUX_REBOOT_MAGIC1/2 in its
registers); the second restart's kernel path never completed inside
the 8192-exit streak (PCI config churn, WRMSR, HLT classes; the
`No irq handler for 0.48` virtio re-raise storm interleaves --
the same storm blk-persist named, present in boot-1 as well).
The second int3 door never re-fires inside the window -- the
kernel does not reach `idt_invalidate` again within the census.
This is the virtio-transports re-raise successor bound the lane
brief pre-named; it is reported, not gold-plated.

## Correction (corr-w23-post-userspace, F-W23PU-REV-3)

The reading above that boot-2's guest reached userspace and
re-ran `reboot -f` is withdrawn -- adjudicated against this
lane's own committed carrier
(`kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log`)
by `rev-w23-post-userspace`
(`docs/reviews/REVIEW-W23-POST-USERSPACE.md`, C-3): boot-2
never crossed ring-3.

- The `w18 live nr=169 ... hits=384` frame the bound walk
  printed is boot-1's init in-flight inside sys_reboot: the
  fee1dead/28121969/0x1234567 registers are
  LINUX_REBOOT_MAGIC1/2/CMD verbatim, `ax=0xffffffffffffffda`
  is the -ENOSYS entry_SYSCALL_64 in-flight stamp, and the slot
  was first sighted @exit=20222 -- pre-commit -- then
  re-printed ~8100 exits later off the stale w18 slot table
  (`w18 nr=169 seen=1 done=0 err=0`: entered, never retired).
- Boot-2 produced ZERO CPL3 exits: one `w15 userspace` print
  total (boot-1's @exit=6073), all 9 `w18 new nr=` sightings
  @exit<=20222 < commit @20611, `w19sb done: stage=console`
  (the USERSPACE stage needs a post-commit `cs&3==3` exit --
  none ever sampled), and `user_exits=5054 init_exits=5054`
  all inside boot-1's init band.
- The bound census task list is kernel-thread-only: head
  `w16 task pid=1 comm=swapper/0 st=0x102 oncpu=0`, every task
  `oncpu=0`, `w15 pid1: not found in task list`, dead pid1
  ptregs `cs=0x1f0f ip=0x0 usp=0x0`.
