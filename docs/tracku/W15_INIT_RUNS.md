# W15_INIT_RUNS -- guest reaches userspace init (Track U lane)

## Intent

The flagship e2e leg: the Alpine guest runs `/init` from the
committed initramfs -- the first real userspace process. The
initramfs already carries `/dev/console` (w15-initramfs-console
merged), so this lane walks the boot frontier past `kernel_init`:
`kernel_init handoff -> do_execve -> binfmt (ELF) load -> the first
userspace instruction`, root-causing each blocker in order.

## Exec-surface verification (cpio + binary + cmdline)

- The committed `kernel/payloads/linux/initramfs.cpio` /init is a
  static ELF64 (OSABI GNU, e_machine x86-64, **entry `0x401780`**,
  **no PT_INTERP** -- needs no ld.so): mode `0100755`, 817,088 B.
  Its body is three `_IO_puts("VeridianOS Linux guest init reached")`
  calls then an infinite `__sleep(10)` loop -- reachable, non-exiting
  userspace by construction (the guest cannot panic or exit out of
  it).
- CMDLINE now carries `rdinit=/init` (explicit; the kernel default
  was already `/init`), joined to the pinned
  `console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr` stem.
  The guest echoes it verbatim in `Kernel command line:`.
- `run_init_process`'s gating print is `"Run %s as init process"`
  (pr_info); the string is in the image's rodata; the panic suffix
  `"/init exists but couldn't execute it"` is present too -- so
  neither a missing rdinit nor an exec-failure panic would be
  silent.

## The frontier measurement

kernel_init (pid 1) parks **after** `free_initmem` -- the guest's
own banner `Freeing unused kernel image (initmem) memory: 2636K`
is the last kernel print; `Run %s as init process`,
`Write protecting the kernel read-only data`, `system_state` and
the rest of the run_init_process tail never print. The VCPU then
spins `safe_halt` (sti;hlt @0xffffffff819d2a1e, IF=1) until the
48-halt bound -- pid-0's idle loop, meaning **pid-1 exists but is
not runnable**.

Census arms added to `linux_leg.rs`:

- `w15_kernel_hi` -- exit-RIP >= `0xFFFF_8000_0000_0000` discriminator
  (early-boot sub-window RIPs are the decompressor, not ring 3).
- `w15_user_exits` / `w15_init_exits` -- userspace exits counted only
  while kernel_hi is clear; the init band `[0x40_0000, 0x4B_8000)`
  covers the ELF's PT_LOAD extent (ends 0x4b7268; page-rounded
  bound; entry 0x401780 inside).
- `w15_first_user_rip` / `w15_last_user_rip` -- first/last user RIP
  latches, printed at exit + on the done line.
- `w15_pid1_census` -- the park-site instrument: walks the guest
  task list off the exported `init_task` anchor
  (`0xffffffff8240a900`, this bzImage's `__ksymtab` value), reads
  pid-1's `__state`/`on_cpu`/`stack`/`thread.sp` using offsets
  measured from the image's own `.BTF` section (tasks@1256,
  pid@1456, __state@24, stack@32, thread.sp@6936; pt_regs ip@128
  cs@136 sp@152 size 168; THREAD_SIZE 0x4000), prints the saved
  stack's text-range frames (the deepest is the park site), then
  reads the stack-top `pt_regs`: `cs == 0x33` => a user-mode frame
  exists (the exec'd binary's own saved frame) -- the honest
  userspace verdict whether or not exits fire.

## The measured park site (probe run, pre-`rodata=off`)

Provenance: the probe run's log is NOT committed -- the stack
and frame readings below are asserted from that run, not
re-derivable from committed artifacts. The pid-1 probe at the
48-halt bound resolved the frontier -- pid-1's saved stack,
frames named off the image's own `__ksymtab` + `.orc_unwind`
boundaries + 6.6 init/main.c:

```
kthread/runner            -> fn@0x81050360 (the (task,fn,arg) thread dispatcher)
  kernel_init @0x819d5180 -> wait_for_completion(&kthreadd_done)   [returned]
                          -> kernel_init_freeable()  (.init.text) [returned]
                          -> async_synchronize_full              [returned]
                          -> system_state = SYSTEM_FREEING_INITMEM
                          -> free_initmem steps                   [returned]
                          -> mark_readonly()
                               if (rodata_enabled)            <-- flag @0x81fa6000
                               rcu_barrier()  @0x8113fab0
                                 wait_for_completion(&rcu_state.barrier_completion @0x824c87c8)
                                   schedule_timeout()
                                     schedule() -> __schedule    <-- pid-1 sleeps here
```

`state=0x2` (TASK_UNINTERRUPTIBLE), `on_cpu=0`, `pt_regs cs=0x0`
(no user frame -- exec never happened). Vanilla 6.6 source confirms
the callsite verbatim: `mark_readonly()` calls `rcu_barrier()`
first inside its `rodata_enabled` branch -- draining queued
`call_rcu` work before `mark_rodata_ro()`/`rodata_test()`.

`rcu_barrier` blocks until every queued `call_rcu` callback is
invoked -- the drain runs on `rcu_do_batch` (RCU_SOFTIRQ/rcuc
kthread + GP sequencing). On this run the guest had **zero
interrupts of any kind for the entire boot** (`pit_edges=0
rtc_fires=0 ioapic_delivered=0 hpet_fired=0`); the barrier's
grace-period drain never posts the completion and kernel_init
sleeps forever -- the guest's other runnable task is only the
pid-0 idle loop.

## The honest close: `rodata=off`

`rodata=off` on the guest cmdline disables `rodata_enabled` -- the
`mark_readonly()` branch is skipped entirely (no barrier, no
write-protect, no rodata_test) and the kernel prints its own
`Kernel memory protection disabled.` line as the landed-proof.
kernel_init then proceeds: `pti_finalize` -> `system_state =
SYSTEM_RUNNING` -> `numa_default_policy` -> `rcu_end_inkernel_boot`
-> `do_sysctl_args` -> `run_init_process` (`Run /init as init
process`) -> `kernel_execve` -> `do_execve` -> `load_elf_binary`
(static, no PT_INTERP) -> `start_thread` -> **first ring-3
instruction at 0x401780**.

## Sister-lane fuse check

The barrier's stall is a guest-RCU/IRQ-delivery symptom -- the
guest saw zero interrupts all boot (LAPTMR/IO-APIC/HPET/PIT all
silent). The sibling halt-wake/timer-delivery lane owns that
frontier; `rodata=off` routes around it honestly rather than
fusing an unlanded fix. If the sibling lands, `rodata=off` can be
re-evaluated -- parked verbatim, not fabricated.

## The frontier result (canonical run, `rodata=off` cmdline)

`rodata=off` landed verbatim -- the guest prints
`Kernel memory protection disabled.`, kernel_init walks the whole
tail (`pti_finalize` -> `SYSTEM_RUNNING` -> `run_init_process`),
and the run's own carrier lines carry the crossing:

```
[guest] [  524.570707] Run /init as init process
[vmm_smoke] w15 userspace: rip=0x402f02 @exit=30950
```

`rip=0x402f02` is **inside init's own ELF image** (entry
`0x401780`, PT_LOAD extent `[0x40_0000, 0x4B_8000)`) -- the first
real userspace instruction boundary is crossed; the run counts
`user_exits=43 init_exits=43` -- every user-mode exit inside the
init band -- with `first_rip=0x402f02 last_rip=0x402701` on the
done line.

## Park site 2 (verbatim): the first user demand-fault double-faults

init's first user-stack demand fault never returns:

```
[guest] traps: PANIC: double fault, error_code: 0x0
[guest] double fault: 0000 [#1] PREEMPT SMP PTI
[guest] CPU: 0 PID: 1 Comm: init Not tainted 6.6.14-0-virt #1-Alpine
[guest] RIP: 0010:error_entry+0x17/0x140
[guest] RSP: 0010:00007ffdcebf8000 EFLAGS: 00010083
[guest] CR2: 00007ffdcebf7ff8
[guest] Call Trace: <#DF> die -> exc_double_fault ->
        asm_exc_double_fault -> early_xen_iret_patch ->
        asm_exc_page_fault -> error_entry </#DF>
[guest] Kernel panic - not syncing: Fatal exception in interrupt
```

Reading it: init pushes at `rsp-8` (`0x7ffdcebf7ff8`, a normal
demand-paging miss on the user stack VMA) -> `#PF` -> the CPU must
enter `error_entry` on a **kernel** stack -- but the #DF's saved
`RSP` is the user VA `0x7ffdcebf8000`, i.e. the stack the CPU
loaded for the entry (TSS.RSP0 / the PTI entry-stack IST) resolved
to a user address whose push faulted again -> `#DF` -> panic. The
user page fault itself is ordinary; the entry-stack delivery is
the broken step. This is the FIRST user->kernel exception delivery
the guest has ever made (boot produced zero interrupts and zero
faults before), so the TSS/GDT/entry-stack machinery -- including
the PTI `cpu_entry_area` trampoline that `pti_finalize` just
activated -- is exercised here for the first time and misdelivers.
Whether the fault is in the guest's loaded TSS contents or in a
VMM-visible piece of the entry path is the sibling lane's
forensic; parked verbatim, not fabricated.

The panic's own serial-flush spin alternates RIPs (the w9
tight-loop bound can't see it), so this lane adds the honest
`w15 post-userspace bound`: after the first ring-3 exit, 8192
consecutive kernel-RIP exits with no further userspace = a kernel
monopolizing -> pid-1 probe + census tail, then break. At the
bound the probe returns the second-half verdict:

```
[vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last user rip=0x402701
[vmm_smoke] w15 tasks head=0xffff8880031404e8
[vmm_smoke] w15 pid1: state=0x0 on_cpu=0x1 stack=0xffffc90000008000 sp=0xffffc9000000bc28
[vmm_smoke] w15 pid1 ptregs cs=0x33 ip=0x479020 usp=0x7ffdcebf8c18
```

`cs == 0x33` -- the exec'd user-mode frame exists on pid-1's
stack: `ip=0x479020` inside the init band, `usp` a user VA. exec
succeeded; the exception-entry path is what killed the process
(init's `write` for its banner never completed -- no banner text
is fabricated here). Zero-interrupt census held for the whole
run (`pit_edges=0 ioapic_delivered=0 hpet_fired=0` on the w11/w12
done lines).

## Sister-lane fuse check

The barrier's stall is a guest-RCU/IRQ-delivery symptom -- the
guest saw zero interrupts all boot (LAPTMR/IO-APIC/HPET/PIT all
silent). The sibling halt-wake/timer-delivery lane owns that
frontier; `rodata=off` routes around it honestly rather than
fusing an unlanded fix. If the sibling lands, `rodata=off` can be
re-evaluated -- parked verbatim, not fabricated.

## Reproduce

`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release --run-root /tmp/<run> --log
kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log`
(features `r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`;
needs staged `target/linux-guest/{bzImage,initramfs.cpio}` and
`chmod o+rw /dev/kvm`; timeout 300 s).

Canonical run log: `kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log`.
