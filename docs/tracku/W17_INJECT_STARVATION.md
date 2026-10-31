# W17-INJECT-STARVATION -- inject-slot starvation fix + exception priority

Status: **DONE** on `feat/w17-inject-starvation` (base
`origin/wave1/integration`). Corrective/e2e lane: fixes the REAL
kernel livelock the `w17-virtio-bind-probe` lane caught on
hardware. Canonical evidence:
`kernel/logs/w17-inject-starvation/carrier-release.host-smp1-m768.log`
(sidecar
`kernel/logs/solo-integration/w17-inject-starvation.cmd.txt`).

## 1. The bug (verbatim from the probe's [DECISAO] report)

The probe (`feat/w17-virtio-bind-probe`, canonical log
`kernel/logs/w17-virtio-bind-probe/carrier-release.host-smp1-m768.log`
on its branch) got the guest to `Freeing initrd memory: 1840K` --
huge progress vs the w16 park -- then at t=244.38 hit
`ioremap: invalid physical address 83828e1900000000` -> WARN ud2 at
`__ioremap_caller.cold` -> #UD exits forever. Every
`SYS_VM_INJECT_INTERRUPT` from ~exit 12950 returned
`InjectOccupied`; one window exit fired, the deferred vector never
landed, and the window never re-armed. 40k+ identical WRMSR/exc
exit pairs, zero forward progress.

Mechanism: a deferred external interrupt parked the single
`staged_inject` slot and never met a deliverable boundary again.
Mandatory exception reflection (the guest's #UD WARN) commits via
`SYS_VM_INJECT_INTERRUPT` -- every commit refused on the occupied
slot, so the exception could never stage and the guest just kept
taking the same ud2 -> #UD-exit -> refused-reflect cycle. Three
real holes, all in `kernel/src` (none ABI-frozen):

## 2. What landed (three holes closed + review add-ons)

1. **Priority inversion -> exception priority on the staged
   head.** `VmObject::inject_demotable(vcpu, vector)` (vm.rs)
   admits exactly one shape: `vector < 32` against a staged head
   `>= 32` -- an exception-class commit demotes the parked ext-int
   to `staged_inject_tail` (carrying its captured code) instead of
   refusing, then stages normally. This is the same `*v < 32`
   priority rule the consume path already applies INSIDE the tail
   (`position(|(v, _)| *v < 32)`), extended to the staged head.
   The door pre-pass in cap/space.rs keeps
   `vm::VmObject::inject_occupied(&**vcpu_ptr)` verbatim and ANDs
   it with `!inject_demotable(...)`: every other occupancy (async
   commit, exception-behind-exception or behind an NMI, SVM V_IRQ
   armed) still refuses `InjectOccupied` visibly
   (F-W16NB-REV-1 preserved). The same rule covers the Vm-level
   latch -- `inject_pending_demotable` admits an exception commit
   past a latched pending ext-int (the commit skips the latch
   write, the ext-int keeps its place, and the consume's
   `staged.or(pending)` takes the exception first while the
   pending-preserve queues the ext-int behind it): the carrier
   run's second livelock half -- the LAPIC tick always latched at
   #UD commit time, refusing every reflect. Census:
   `w17 demote vec=.. exc=..` / `w17 demote drop vec=..`
   (bounded 8).
2. **Starvation bound + pending preserve.**
   `VcpuObject.staged_inject_age: u32` counts consecutive consume
   passes a parked head re-parks without landing (reset on every
   commit-door write, restarted on a different vector's park).
   Past `W17_STAGED_INJECT_MAX_PARK = 32` the vector demotes to
   `staged_inject_tail` -- the single slot frees -- or drops with
   census on a full tail. The verbatim re-park
   `(*vcpu).staged_inject = deferred_vector;` is preserved inside
   the bound arm. ALSO: the consume's `staged.or(pending)` no
   longer eats `irq_injection.pending_vector` when a stage exists
   -- a pending equal to the staged vector is the same commit's
   shadow (the door writes both; absorbed, `W17_PEND_DUP`); a
   different pending is a real second inject and queues behind
   the head (`w17 pend queued`) or restores the latch on a full
   tail (`w17 pend keep`). Door injects -- the LAPIC tick's
   `w10 inject vec=` commits -- can no longer die silently behind
   a stuck stage.
3. **Re-arm semantics verified, phantom named.** The window re-arm
   rule is unchanged: `deferred_ext = ty == 0 && intst & 0b0100 == 0`
   on both defer channels -- the exit can only wake on a blocker
   it reports. The fail-closed `u64::MAX` read of GUEST_INT
   0x4824 has bit2 set, so the phantom correctly never arms; a
   phantom persisting across entries now counts in the bounded
   `w17 phantom vec=` census (checked on both the ext-int and the
   NMI arm).

**Bonus + REV add-ons** (pf-delivery hostile review
`kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md`,
merged @`db3121b0e` -- kernel-side items, owned in this lane):

- **F-W16PF-REV-2 (M) -- armed-event loss on entry bounce.** The
  probe-side evidence: `w16 del vec=0x40` armed intr-info 0x4016,
  then a `reason=0x80000021` invalid-guest-state bounce with
  intst=0x0 -- the consumed `staged_inject` never re-latched and
  vec=0x40 never delivered again. Both entry-fail surfaces now
  re-latch the armed vector with its paired code: the
  instruction-level failure path (`status != 0`, before the
  `ProbeFailed` return) and the reason-bit31 bounce path (after
  `entry_failed` decodes). `staged_inject = inject_vector` +
  `staged_inject_code` restore + `staged_inject_age = 0`; the
  retry's own consume re-presents the vector through the single
  inject path. A deferred vector is never armed, so the re-latch
  and the re-park cannot collide (pinned: relatch sites x2,
  re-park precedes). Census: `w17 relatch vec=` (bounded 8).
- **F-W16PF-REV-5 (n) -- `w16 def` unexercised + vestigial
  `Option<u32>`:** honest keep -- the tail element's code field is
  load-bearing for a queued EXCEPTION (its error code must outlive
  `reported_exception`, which the next non-Exception exit clears);
  ext-int pushes carry `None` because hardware carries no code for
  them. The starvation-demote path itself now exercises the
  requeue channel (parked ext-ints genuinely reach the tail).
- **F-W16PF-REV-6 (n) -- silent full-tail drop:** every
  `staged_inject_tail.push` site is counted: `w17 tail drop` on
  the defer requeue, `w17 demote drop` on the door demote,
  `w17 starve drop` on the bound. The `Vec<_,4>` capacity bound
  stays a named follow-up.
- **F-W16PF-REV-7 (n) -- same vector twice:** the door's
  occupancy read never inspected the tail, so a vector could
  queue in the tail while the same vector staged. Dedupe rule:
  every tail push checks the queued set (`any(|(v, _)| *v == _)`)
  and a fresh door commit supersedes a queued copy of its own
  vector (`position` + `remove`). Both directions count
  `w17 tail dup` (bounded 8).

## 3. Evidence

Canonical carrier run (release, cpu=host, smp=1, m768) on the
fixed tree --
`kernel/logs/w17-inject-starvation/carrier-release.host-smp1-m768.log`
(84,141 lines, sha256
`52f602989a74255f797cb8acd5a680af22bd0f06ea49a2e3de74b8a16ce93665`),
sidecar `kernel/logs/solo-integration/w17-inject-starvation.cmd.txt`.
The livelock is GONE, on both acceptance paths:

* The probe's exact parked site delivers: `w4 exception
  vector=0x6 rip=0xffffffff81205f43` -> `w17 demote vec=0xec
  exc=0x6` -> `w16 del vec=0x6 ty=3` at that same rip -- the #UD
  reflect commits past the latched LAPIC tick (pending-latch
  priority) and lands.
* The guest's own WARN handler runs end to end:
  `WARNING: arch/x86/mm/ioremap.c:206 at __ioremap_caller.
  isra.0.cold+0x25/0x62` -- registers + Call Trace through
  `__parse_discovery_table` -> `uncore_discovery` ->
  `intel_uncore_init` print verbatim, then boot CONTINUES
  (RTC/x509, virtio-blk/net/rng pci legs, `w16 del vec=0xec`
  ticks every round, 233 delivered #PFs, 962 userspace exits,
  `w15 done: kernel_hi=1 ... last_rip=0x479363`), to a clean
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`.
* The parked-head starvation machinery exercised: `w17 demote
  vec=0x40 age=33` (bound fire), `w17 demote vec=0x40 exc=0xe`
  (exception priority), `w17 tail dup` (dedupe absorbs the
  double-queue), `w16 del vec=0x40 ty=0` (the ext-int lands).
* `interrupt inject slot occupied` prints 3 times in 84,141
  lines / 14,001 exits -- genuine brief occupancy, not the
  probe's every-commit-since-12950 storm (40k+ identical
  WRMSR/exc pairs, zero progress).

## 4. Named follow-up bound (do NOT fix here)

`ioremap: invalid physical address 83828e1900000000` looks like a
model-served garbage BAR high dword in cfg decode -- test-domain,
recorded as the next lane's bound. The guest's own WARN handler
now runs (the reflect delivers); what the BAR decode serves is a
separate defect class.

## 5. Expected-red classes (enumerated in the sidecar)

- Census literals staled by this lane's appends (kernel_loc /
  sweep-w16 census / unsafe-site recount) -- integrator-owned,
  listed not chased.
- Frozen rev-side "rederived absence" pins whose needles assert
  the pre-fix code shape (`r_rev_w16_nohz_broadcast`
  `inject_mechanism_rederived`, `r_w16_nohz_broadcast`
  `defer_and_arm_mechanism_verbatim` /
  `deferred_entry_carries_no_event`) -- already red at base
  (pre-merge drift), unchanged by this lane.
- `r_vmm_audit1::f_vmm_1_2_inject_writes_fields_unlatched` --
  flat() needle asserts the pre-nohz-broadcast
  `inject_interrupt` body; already red at base.
- TRACK-U row-count drift (`r_w16_harness_m2::m2_bookkeeping`
  END-row) -- pre-existing.
