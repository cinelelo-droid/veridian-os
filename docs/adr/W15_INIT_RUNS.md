# ADR W15_INIT_RUNS -- exec path decisions for the init-runs leg

## Decision

The lane's exec-path instrumentation and any changes it forces
stay in the vmm_smoke linux_leg + the payload/initramfs/boot
surface. The kernel-init frontier itself is guest-internal --
guest code, guest scheduler, guest exec path -- so the host's job
is measurement + the honest hand-off of anything the guest
needs, not reimplementation.

### rdinit=/init on the committed cmdline

`rdinit=/init` joined the pinned cmdline stem. Alpine's stock
6.6 kernel defaults `rdinit` to `/init` already, so the flag is
a contract, not a behavior change: it names the exec target the
initramfs carries and makes every future "did the guest even try
init?" question decidable from the cmdline echo alone. `init=` was
rejected -- the committed initramfs IS the rootfs (no real root
mount), so only `rdinit` reaches `/init` without a rootfs mount
dependency.

### Census arms: kernel-high discriminator + band + latches

Userspace counting is gated on RIP >= `0xFFFF_8000_0000_0000`
first -- the guest's early boot ran decompressor code at low RIPs
in ring 0 and earlycon prints make spurious low exits; only after
the kernel-linear top is seen does a low-RIP exit mean ring 3.
The init band `[0x40_0000, 0x4B_8000)` covers the committed
init ELF's PT_LOAD extent (the extent ends `0x4b7268`; the bound
is the extent rounded up to a page; entry `0x401780` is inside
it) rather than the whole userspace range -- a narrower,
falsifiable "init ran" signal than "any userspace ran".
First/last RIP latches record the exact crossing point on first
entry.

### The pid-1 park probe (task-struct census)

The decisive instrument: user-mode code produces almost no
VM-exits (syscalls stay guest-internal), so `user_exits == 0`
cannot distinguish "init never ran" from "init ran silently".
The probe reads pid-1's own book instead: `init_task` is
`__ksymtab`-exported (0xffffffff8240a900 in this image), the task
walk finds pid 1, and the blocked task's saved `thread.sp` + the
stack-top `pt_regs` answer both questions at once -- where it
parked (deepest live frame) and whether a `cs == 0x33` user frame
exists (exec's hand-off succeeded). All field offsets are
BTF-measured from this exact bzImage and pinned in the code as
provenance comments.

### stage_span re-aim 3888..3977 -> 3888..3978

The census arms + the pid-1 probe grew the vmm_smoke ELF one
PT_LOAD page over the w14-virtio-blk-e2e fused tip (measured
staging demand 90 = 81 PT_LOAD + 8 stack + DDENV; the lane was
cut from 62c42561f at demand 89 and rebased onto 220ecf982,
which had already re-aimed to 3977 for its own demand 89 -- the
re-aim moved with the union). The declared `stage_span` is
re-aimed in place under the `SPAWN_POOL_LIMIT` fence, same
re-aim convention the prior lanes used -- the comment carries
the measured arithmetic and the lane name.

## The measured blocker and the `rodata=off` decision

The probe run's pid-1 stack named the exact park site:
`kernel_init -> mark_readonly() -> if (rodata_enabled)
rcu_barrier() -> wait_for_completion -> schedule`. Vanilla 6.6
`init/main.c` has this verbatim -- `mark_readonly()` leads with
`rcu_barrier()` to drain queued `call_rcu` work before the
write-protect sweep. On this guest the barrier's completion never
posts: the boot ran with **zero interrupts delivered** (census:
PIT/IO-APIC/HPET edges all 0) and the GP-drain machinery stalls
with only the idle loop left runnable.

The close is a guest boot param, not a VMM-side patch:
`rodata=off` clears `rodata_enabled`, so the whole
`mark_readonly()` branch -- barrier, `mark_rodata_ro()`,
`rodata_test()` -- is skipped by guest code itself, and the
kernel's own `Kernel memory protection disabled.` print proves
the param landed. kernel_init then proceeds through
`run_init_process` -> `kernel_execve` -> `load_elf_binary` ->
`start_thread` to ring 3 at the init ELF's entry `0x401780`.
This is honest: the protection is off by explicit config (a
documented param for exactly this class of early-boot
constraint), the mechanism log is unmodified, and nothing
pretends the barrier completed.

## Parked items (verbatim)

- **`rcu_barrier()` stall under zero-IRQ boot** -- the barrier's
  GP drain (RCU_SOFTIRQ/rcuc + grace-period sequencing) never
  completes when the guest receives no interrupts. Root device-
  level cause is the timer/IRQ-delivery frontier the sibling
  halt-wake lane owns: LAPIC timer armed but never fires
  (`tmict` latched, `pending` never sets; `pit_edges=0`,
  `ioapic_delivered=0`, `hpet_fired=0` for the whole run).
  `rodata=off` routes around; the underlying IRQ-delivery gap
  stays parked for that lane. Probe-run stack -- asserted,
  not re-derivable (the probe log is not committed): `pid1:
  state=0x2 on_cpu=0x0`, `ptregs cs=0x0`; the resolved frame
  chain `schedule -> schedule_timeout -> wait_for_completion ->
  rcu_barrier -> kernel_init -> kthread runner -> fork tail`
  names the park site off the image's `__ksymtab`/`.orc_unwind`.
- **First-userspace evidence instrument** -- kept the
  `cs == 0x33` stack-top pt_regs check; on the probe park it read
  `cs=0x0 ip=0x0` (kernel-thread skeleton frame, exec never
  happened). On the `rodata=off` run it becomes the honest
  userspace verdict even when VM-exits alone can't tell ring 3
  from ring 0.
- **First user demand-fault -> double fault at `error_entry+0x17`**
  -- `rodata=off` worked: `Run /init as init process` printed and
  ring 3 ran (`w15 userspace: rip=0x402f02`, then `0x401f85`,
  `0x401fe6`, ... inside the init ELF). init's first user-stack
  demand fault (`CR2=0x7ffdcebf7ff8` = `rsp-8`, an ordinary
  missing-page push) never returns: the #DF dump shows
  `RSP=0x7ffdcebf8000` -- a **user** VA -- inside `error_entry`,
  meaning the CPU entered the #PF handler on a stack that wasn't
  the mapped kernel/entry stack (TSS.RSP0 or the PTI
  `cpu_entry_area` IST trampoline delivered a user VA, or the
  entry-stack pages weren't where the guest's tables say). This
  is the guest's FIRST user->kernel exception delivery ever --
  boot produced zero interrupts and zero faults before -- so the
  TSS/GDT/entry-stack machinery is exercised for the first time
  and misdelivers; which side (guest TSS contents vs VMM-visible
  entry path) is the sibling lane's forensic. Verbatim guest
  dump: `PID: 1 Comm: init`, `RIP: error_entry+0x17`,
  `CR2=0x7ffdcebf7ff8`, trace `asm_exc_page_fault -> error_entry
  -> <#DF>`. Parked verbatim.
- **Post-userspace bound** -- the panic's serial-flush spin
  alternates RIPs, evading the w9 tight-loop bound; the run adds
  `w15_post_streak` (8192 consecutive kernel-RIP exits after
  ring-3 started, no further userspace -> probe + census tail).
  Honest bound: 8192 kernel exits >> any legit post-init kernel
  burst at this guest's serial rate.

## Alternatives considered

- **Extending initramfs /init with busybox/mount**: the committed
  init is already exec-reachable (static, no interpreter) and its
  own contract is "print + sleep" -- nothing the image lacks
  blocks its exec. If the probe later shows exec DID reach it,
  extending the payload is a different lane's question.
- **kexec-file/SYS_EXECVE-style host-side spawn**: out of domain --
  the VMM runs the guest, it does not author guest tasks.
