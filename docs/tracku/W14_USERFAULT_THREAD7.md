# W14-USERFAULT-THREAD7 -- lane doc

Branch `feat/w14-userfault-thread7` off
`origin/wave1/integration` @`13364103c`; PR base
`wave1/integration`, title `w14-userfault-thread7: xN`.

## Mission (work order)

The Alpine guest boots to `[vmm_smoke] w4 guest halt after
exits=31760` with tail `#PF-EMERG -> [USERFAULT] ... parking
thread 7` on the w13 canonical carrier log -- the true current
frontier after the guest-oom fix. Root-cause WHY thread 7 takes a
#PF-EMERG/USERFAULT and who parks it, then fix at the real cause.

## Root cause (all three axes decomposed)

1. **Thread 7 is the vmm_smoke domain's bound user thread** --
   log order proves it: `[loader] Spawning driver domain
   'vmm_smoke.elf'` (L216) then `[SCHED] Created managed user
   thread "tcb-child" idx=7` (L218). Not the guest's init
   (initmem-free is guest-side), not a kernel worker (the fault
   frame is ring-3, CS=0x23).

2. **The #PF is a stack underrun, not an address-space or EPT
   class fault.** err=0x6 decodes user|write|!present; cr2
   0x7ffffffeb430 and rsp 0x7ffffffeb408 are both ~3 KiB below the
   4-page domain-stack floor 0x7ffffffec000 (16 KiB ending at
   0x7fffffff0000). A callee's `sub rsp` walked past the mapped
   boundary silently; the first spill write faulted. The tail
   census shows zero `ept violation` exits -- the extent class is
   ruled out -- and the fault VA is host-side userland, not a
   guest PF mis-delivery.

3. **The park is the kernel's designed path, not vmm_smoke's arm
   and not a defect.** `page_fault_handler` (interrupts.rs)
   prints `[#PF-EMERG]`/`[#PF DEBUG]`; `handle_user_fault`
   routes ring-3 only; with no per-TCB `fault_handler`,
   `park_faulted` prints `[USERFAULT]` and blocks the thread
   Faulted (F-ARCH-1-4). The fix therefore removes the fault, it
   does not touch the park.

The first guest halt fires `w9_halt_census` once (the
`halt_dumped` latch) -- the lane's deepest call chain -- whose
19,448 B (~19.0 KiB) measured depth exceeds the 16 KiB provision.
Its first print `w9 halt: rip=` never landed (serial is
unbuffered), so the fault sits in the census entry chain.

## Fix at the cause

`init/src/loader.rs` only (test-domain provisioning bound; zero
`kernel/src`/`shared`/`vmm_smoke` bytes at the impl lane -- the
corr lane's depth bound below is the only later vmm_smoke byte):

- `fn domain_stack_pages(spec) -> u64` -- 8 pages for
  `vmm_smoke.elf`, `DOMAIN_STACK_PAGES` (4) for every other
  driver domain. Named bound over measured depth.
- Wired into `stage_demand` AND the stack staging loop so the
  declared span always equals the provision.
- `stage_span` for the vmm spec re-aimed `3888..3971` ->
  `3888..3975` (demand 83 -> 87 = 78 PT_LOAD + 8 stack + DDENV),
  still inside the 3975..4096 fence headroom, with the
  `Re-aim (w14-userfault-thread7)` comment.
- `vmm_smoke/src/linux_leg.rs`: `w9_halt_census` gains a mechanical
  depth bound (corr-w14-userfault-thread7) --
  `DOMAIN_STACK_BUDGET` (8 pages = 32 KiB, mirroring the provision)
  asserts the live census-entry stack depth so the next census-chain
  growth trips a named `[vmm_smoke] PANIC` instead of silently
  re-underrunning into the same USERFAULT park.

Rejected alternatives: a vmm_smoke trampoline/census
simplification (hides the provisioning bound -- workaround class);
a global `DOMAIN_STACK_PAGES` bump (over-provisions every domain);
registering a `fault_handler` for thread 7 (hides the fault --
directly forbidden).

## Evidence

Canonical fresh log:
`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`
(same recipe as w13: `--linux-guest-carrier --cpu host --smp 1
--memory 768 --release`).

NEW TAIL VERBATIM (160,249 lines; terminal marker observed,
misses=0) -- the frontier CLOSED, not moved:

```text
[vmm_smoke] w4 guest halt after exits=30852
[vmm_smoke] w9 halt: rip=0xffffffff819d2a1f rsp=0xffffffff82403e80 rflags=0x246 if=1
[vmm_smoke] w9 halt: cr0=0x80050033 cr3=0x242e000 cr4=0x1126b0 efer=0xd01 idt=0xfffffe0000000000+0xfff cs_ar=0xa09b ss_ar=0x1c000
[vmm_smoke] w9 stk+0x0=0xffffffff819d46a9
[... the 160-word stack scan completes ...]
[vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits
[vmm_smoke] w4 run done: exits=30899 guest_bytes=14690 unsupported_msrs=3
[vmm_smoke] w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0 undecoded=0
[vmm_smoke] w12 done: pit_edges=0 rtc_fires=0 rtc_seconds=308 pit_claimed=0 present=1 tx_chunks=0 tx_bytes=0 needs_reset=0 notify_pages=0
[vmm_smoke] w13 done: pic_raises=0 pic_injects=0 pic_out=0 pic_spurious=0 pic_imr=0x0
[vmm_smoke] w13 done: rx_delivered=0 rbr_reads=2 oe=0 irq_edges=0 inj4=0 armed=0
[vmm_smoke] w13 done: rng_present=1 rng_fills=0 rng_bytes=0 rng_needs_reset=0 rng_notify=0
[SYSCALL] SYS_CNODE_REVOKE: target slot is empty
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Zero `[#PF-EMERG]`/`[#PF DEBUG]`/`[USERFAULT]`/`parking thread`
in the run -- thread 7 took the census on the 32 KiB stack and
the domain exited by its own designed path (halt-loop bound ->
done-census -> SYS_PROCESS_EXIT teardown, the runner's terminal
marker).

## Bookkeeping

- `docs/adr/W14_USERFAULT_THREAD7.md` (this lane's ADR)
- `kernel/tests/r01a-host/src/r_w14_userfault_thread7.rs` -- 11
  pins: prior-tail verbatim + order, thread-7 identity, underrun
  decode, tail exit census, print-owner + park semantics,
  scoped provision + two-site wiring, stage_span 87 arithmetic,
  census-arm preserved (not hidden), new-tail census-survival,
  docs, lib.rs/TRACK-U/sidecar/gitignore.
- lib.rs x3: sorted MODS insert, sorted ROWS insert, END decl.
- TRACK-U +1 END row; `.gitignore` negation for the lane log dir.
- Sidecar: `kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt`.

## Expected-red (integrator-owned sibling drift, named not chased)

Sibling pins binding `limit: 3971` / demand-83 stage_span
literals go red on this honest rewrite -- the same class as every
prior stage_span re-aim. Named verbatim in the sidecar's
EXPECTED-RED section: `r36_2.rs:570`, `r_mm_audit1.rs:488`
formula needles; `r_w12_pit_rtc_rev1`, `r_rev_w13_virtio_rng`,
`r36_2`, `r29_5`, `r26_2`, `r_audit_merge12_w1`, `r41_ev`,
`r26_8` limit/demand pins. Zero sibling bytes edited.
