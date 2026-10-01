# W14-USERFAULT-THREAD7 -- the USERFAULT thread-7 park root-cause + fix

Lane: `feat/w14-userfault-thread7` off `origin/wave1/integration`
@`13364103c`. Evidence: canonical prior tail
`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`
(164,434 lines) and the fresh post-fix canonical
`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`.

## The named frontier

The w13 carrier run ended:

```text
Freeing unused kernel image (initmem) memory: 2636K
[vmm_smoke] w4 guest halt after exits=31760
[#PF-EMERG] cr2=0x00007ffffffeb430 rip=0x0000000000410092
            rsp=0x00007ffffffeb408 err=0x0000000000000006
[#PF DEBUG] addr=0x7ffffffeb430 RIP=0x410092 CS=0x23 err=0x6
            RSP=0x7ffffffeb408
[USERFAULT] ring-3 fault, no fault_handler -- parking thread 7
            as Faulted (vector=14 rip=0x410092)
```

The committed log line carries an em-dash (U+2014) between
`no fault_handler` and `parking`; the quote above normalizes it
to `--` (the rest of the line is byte-verbatim).

## Cause-class decomposition

**Who is thread 7.** The vmm_smoke driver domain's bound user
thread. Log order at the spawn: `[loader] Spawning driver domain
'vmm_smoke.elf'` (L216) then `[SCHED] Created managed user thread
"tcb-child" idx=7` (L218). Not the guest's first userland thread --
the guest is an in-guest OS booting under the carrier, and the
domain thread was created before the guest even started -- and not
a kernel worker ("managed user thread", CS=0x23 on the fault
frame). The `Freeing unused kernel image (initmem)` line belongs
to the *guest's* own kernel stream -- init's first-exec has nothing
to do with the fault; the guest had already run for 31,760 exits.

**What raises the #PF.** A host ring-3 WRITE fault: err = 0x6 =
(user | write | !present), cr2 = 0x7ffffffeb430, rsp =
0x7ffffffeb408. The loader provisions each driver domain's initial
stack as `DOMAIN_STACK_PAGES = 4` pages ending at
0x7FFF_FFFF_0000, i.e. the mapped region is
[0x7FFF_FFFE_C000, 0x7FFF_FFFF_0000). The faulting address is
3,024 bytes below the floor and the stack pointer is already below
it -- a `sub rsp` in the caller crossed the mapped boundary
silently and the first spill write faulted. **Not** an EPT extent
miss (the census at the tail shows zero `ept violation` exits --
the exit class census sits at reason=0x1e I/O and the terminal
0x0c shutdown), **not** a guest page fault mis-delivered into the
VMM (the fault is a host userland VA in the domain's own image),
and **not** a door write to an unmapped region (the fault lands on
the stack page boundary, not a door page -- and the door-VA census
binds it: DDENV_MAP_VADDR = 0x7FFF_FD00_0000 sits 0x2FE_B430 ~= 47.9
MiB below cr2).

**Why the stack overflowed at that exact moment.** The HALT arm in
`vmm_smoke/src/linux_leg.rs` fires once at the first guest halt
(`halt_dumped` latch) and calls `w9_halt_census`, whose entry chain
(door write arms, `gmap` reads, the `w9 halt: rip=` print preamble)
carries the lane's deepest measured stack depth. The census's first
print `w9 halt: rip=` never landed -- serial is unbuffered -- so the
fault happened inside the census entry chain, 19,448 B (0x4BF8 ~= 19.0
KiB) live against a 16 KiB provision.

**Who parks it.** The kernel's own page-fault door:
`kernel/src/arch/x86_64/interrupts.rs` -- `page_fault_handler`
prints `[#PF-EMERG]`/`[#PF DEBUG]`, `handle_user_fault` routes the
ring-3 vector, finds no per-TCB `fault_handler`, and `park_faulted`
prints `[USERFAULT]` and blocks the thread as Faulted
(F-ARCH-1-4, designed semantics). vmm_smoke has no userland-fault
park arm; the park is correct behavior for a thread whose stack is
gone. The DEFECT is the provision, not the park.

## Decision

`init/src/loader.rs`:

- `domain_stack_pages(spec)` -- a per-spec stack-size resolver:
  8 pages for `vmm_smoke.elf` (32 KiB = ~1.7x headroom over the
  measured 19,448 B (~19.0 KiB) census depth), `DOMAIN_STACK_PAGES`
  (4) for
  every other driver domain. Scoped to the one domain that owns
  the census arm instead of over-provisioning all of them.
- Wired into both sites that must agree -- the `stage_demand`
  preflight and the staging loop -- so the declared span always
  equals the provisioned stack.
- vmm_smoke `stage_span` re-aimed `3888..3971` -> `3888..3975`
  (demand 83 -> 87 = 78 PT_LOAD + 8 stack + DDENV), inside the
  same SPAWN_POOL fence headroom.
- `vmm_smoke/src/linux_leg.rs`: `w9_halt_census` gains a
  mechanical depth bound (corr-w14-userfault-thread7) --
  `DOMAIN_STACK_BUDGET` (8 pages = 32 KiB, mirroring this
  provision) asserts the live census-entry stack depth, so the
  next census-chain growth trips a named `[vmm_smoke] PANIC`
  instead of silently re-underrunning into the same park.

Zero `kernel/src`/`shared/` bytes -- the defect is a test-domain
provisioning bound in init's loader, not kernel semantics.
The park path (`no fault_handler` -> `park_faulted`) is untouched:
a real future fault still parks, so the fix removes the fault,
never hides it.

## Outcome (fresh canonical log)

`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`
(160,249 lines): the halt waypoint fires at exits=30852 and the
census now completes -- `w9 halt: rip=`/sregs/stack-scan all land.
Zero USERFAULT/PF-EMERG. The run then closes by its own designed
path: `w9 halt loop bound: 48 consecutive halt-class exits` ->
`w4 run done: exits=30899` -> `exiting; teardown via
SYS_PROCESS_EXIT` -- the runner's terminal marker observed
(misses=0). The frontier is closed, not moved.

## Parked items

- The 19,448 B (~19.0 KiB) census call-chain depth is itself large
  for a
  stack-resident path (the 160-word stack scan in `w9_halt_census`
  reads via gmap, not through its own locals -- the depth is
  call-chain accumulation, not one frame). Trimming the chain is
  a vmm_smoke-internal cleanup, parked -- the provision is sized to
  the depth the code actually needs.
- Guest-side continuation past the census waypoint (whatever the
  next frontier is) is the next lane's mission if the frontier
  moves -- the fix's obligation ends at thread 7 surviving the
  census.
- PCI-decode platform work stays owned by the pci-hostbridge lane
  (rev in flight) per the work order.
