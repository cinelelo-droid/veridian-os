# W15-EXCEPTION-DELIVERY -- the #DF frontier

Lane `w15-exception-delivery` on `feat/w15-exception-delivery` off
`wave1/integration`. Mission (work order verbatim): root-cause why
`error_entry+0x17` ran on a user VA at init's first user-stack
demand fault -- which stack the TSS/IST model handed the #DF --
then implement honestly whatever delivery semantics are missing
(TSS RSP0/ISTn on ring-3->ring-0 entry, #DF/#MC IST, IDT gate
decode) so the guest #PF lands on the KERNEL stack and init's
demand-paged stack resolves past the bound.

## Payload correction (load-bearing)

The sibling `w15-init-runs` canonical log was produced by a STALE
`target/linux-guest/` artifact: its log boots Alpine
`6.6.14-0-virt` (`buildozer@build-3-19-x86_64`), but the committed
recipe (`tools/linux-guest/` -- buildroot-2026.08, linux 7.1.13,
busybox/uClibc static) produces a different kernel. `addr2line`
against the built vmlinux maps every sibling RIP to a wrong
function (`0xffffffff819d2a1e` inside `pei_capability_pool_num`,
`error_entry+0x17` offset ~0x7000 off). Every sibling dump
(`RIP: 0010:error_entry`, `CR2: 00007ffdcebf7ff8`,
`w15 userspace: rip=0x402f02`, `ptregs cs=0x33`) describes the
ALPINE guest; the honest current payload is the buildroot one the
runner stages from `target/linux-guest/{bzImage,initramfs.cpio}`
whose `/init` is `tools/linux-guest/rootfs-overlay/init` --
`veridian-ldd guest: /init reached` then `exec /bin/sh` on
`/dev/console`.

## What landed

- `vmm_smoke/src/linux_leg.rs`:

  - `w15_lin` -- PTI-safe guest linear read (live CR3, then the
    kernel-PGD sibling at CR3 +/-0x1000).
  - `w15_exc_forensics` -- the delivery-inputs dump: `cs`/`ss`
    selector+AR, `tr` selector+AR+base+limit, GDTR/IDTR base+limit,
    CR0/CR4/EFER; TSS `rsp0`/`ist1`/`ist2`/`ist3`; gate decode
    (off/sel/ist/ty/dpl/p + target-segment DPL) for every vector;
    live CS+TR descriptor decode off GDTR (16-byte system-desc base);
    8-word frame window at the exiting RSP; walks of `rsp-8` and
    `rsp-0x1000`. Armed once at the first-userspace latch and for
    the first 16 `VCPU_RUN_EXIT_EXCEPTION` exits (compact form
    thereafter).
  - `w15_watchdog_spawn`/`w15_watchdog_entry`/`w15_timed_recv` --
    a managed twin (bootcheck role-twin recipe) that arms a bounded
    `SYS_RECV` (R15 deadline, 64 ms) on a never-signalled endpoint
    and issues one `vcpu_kick` per lapse. Each kick tears the
    in-flight run span open as `VCPU_RUN_EXIT_KICK`, folded into
    the w9 periodic-RIP sampler arm -- a no-exit guest spin now
    produces RIP samples + the park census/bound instead of an
    unobservable 100%-CPU wedge. Slots 236 (TCB) / 237 (endpoint);
    spawn refusal is non-fatal.
  - `[vmm_smoke] w15 beat @exit=` -- 65536-exit heartbeat
    (rip/rsp/cs) so a long run between exits still shows liveness.
  - Crossing latch: `w15 userspace: rip=.. @exit=..` now prints
    `cs=<sel>/<ar> ss=<sel>/<sar>` -- the ring state at the moment
    the first fault can fire, pinned before delivery.
  - `w15_tick_census` -- the every-clock ledger at the park
    bound: `w10_lapic_dump` (lvtt/svr/tmict/tmcct/pending +
    `apic_delivered` + stub-page live regs), `w15 tick pit`
    (irq0_claimed/ch0_edges/OUT), `w15 tick hpet`
    (counter/fires/legacy_irq0_claimed), `w15 tick rtc`
    (fires/nmi_dis/seconds), `w15 tick ioapic`
    (delivered/pending_out/last pin+vec/RTE[2]/RTE[8]). Prints
    after the pid-1 census inside the halt-48 bound.
  - `w15 hpet off=` -- bounded (64) trace of non-MAIN_CNT-window
    HPET MMIO accesses inside `w11_mmio_service`; the shared
    `w11 mmio` print's 48-line cap hid any HPET probe traffic.
  - `w15_lapic_stub_scan` -- the bound-time ground truth: the
    `gmap.read` verdict (bytes copied) plus a nonzero-dword scan
    of the stub page itself -- a nonzero page with a zero reg
    file names a model door; an all-zero page names the guest's
    own program path.
  - `w15 done:` tail adds `excd_lines=` and `init_exits=`.

- `vmm_smoke/src/linux_leg.rs` (the binding fix): the five
  authored `GpaMap` records (ZPAGE/CMDLINE/GDT/ACPI/LAPIC_STUB)
  are pushed at `GpaMap` construction, BEFORE the zero legs.
  `recs` is 64 slots and the zero legs overflow it (~one record
  per 4096-page window commit + one per 2 MiB huge batch over
  the 61,532-page zero fill of the 256 MiB plan -- the log's own
  `zeros=604 (+119x2MiB)` census over `ram=0x10000000`; m768 is
  the host flag, not the guest's), so the late pushes dropped
  silently -- `find` missed LAPIC_STUB_GPA, `gmap.read`/`write`
  returned 0, `mmio_sync` never ran, and every xAPIC MMIO
  register `setup_local_APIC` wrote stayed invisible (the
  `w15 stub read=0` verdict).

- `vmm_smoke/src/boot/acpi.rs` -- the honest tick-source fix:
  `emit_madt` now emits a type-0 Processor Local-APIC record
  `{acpi_uid, apic_id, flags=enabled}` for every id <= 0xFE and
  keeps the type-9 Local-x2APIC record only for ids that cannot
  fit the 8-bit field (the QEMU convention, via
  `madt_entry_len`/`madt_len`).

- `init/src/loader.rs` -- vmm_smoke `stage_span` re-aimed
  `3888..3979 -> 3888..3980` (demand 92 = 83 PT_LOAD + 8 stack
  + DDENV), then fused `-> 3888..3989`: the wave1 tip landed
  the w15-halt-wake + w15-init-runs chains mid-lane; the fused
  union ELF measures demand 93 (84 PT_LOAD + 8 stack + DDENV)
  and the tip's wider halt-wake band still contains it inside
  the fence (3989..4096).

- `.gitignore` -- `!kernel/logs/w15-exception-delivery/**/*.log`
  negation (F-W14BE-REV-1 lesson).

- `kernel/tests/r01a-host/src/r_w15_exception_delivery.rs` -- 13
  host pins (cmdline `rdinit=/init` + `rodata=off`, census/first-user
  arms, pid-1 probe geometry, forensics + watchdog literals, tick
  census, MADT type-0 record + hpet trace, authored-first gmap
  records + stub scan, stage_span re-aim, canonical-log needles,
  docs, gitignore, bookkeeping).

## The delivery model (what the forensics is checking)

#PF is OUT of `W9_DEADLY_EXCEPTION_BITMAP` by design -- guest page
faults deliver inside the guest under hardware semantics; only
the deadly set exits. The run path writes
`VM_ENTRY_INTR_INFO`+`EXCEPTION_ERROR_CODE` for injected events
and re-enters on door-dirty sreg writes; guest-evolved state is
never clobbered (sync reads the VMCS back post-exit). So for
`error_entry` to see a user RSP, one of: (a) the TSS `rsp0`/`ist`
fields the guest populated are wrong (dump: `w15 tss`), (b) the
gate's target resolves same-privilege (dump: `w15 gate` + target
DPL + `cs_ar` at crossing), (c) the TR the crossing runs under is
not the TSS the dump expects (dump: `w15 gdt cs/tr`), or (d) the
frame the delivery pushed sits in a window the walk resolves
user-side (dump: `w15 fr+`, `w15 walk`).

## Root cause (two deterministic runs)

run4 (pre-watchdog) and run5 (armed) park at the IDENTICAL bound:
the committed run completes 34,113 exits (earlier probe counts
uncommitted) through
`Serial: 8250/16550 driver`, hlt's at the halt RIP resolved
offline to `pv_native_safe_halt`
(kernel stack, CPL0, rflags=0x206 IF=1), and re-halts forever --
a JIFFIES STALL, not an exception delivery and not a compute
spin (the kick-fed sampler sees `if=0` on the rare returns, the
idle loop runs with IF=1).

The run5 bound ledger names every clock:

- LAPIC: `lvtt=0x0 svr=0x0 tmict=0 tmcct=0 pending=0` -- no
  register was ever written through EITHER door (x2APIC MSRs
  and the xAPIC MMIO stub page both clean).
- PIT: `ch0_edges=0 irq0_claimed=0` -- never armed (the
  TSC-deadline + known-kHz path makes `apic_needs_pit()` false).
- HPET: `counter=0 fired=0 leg_claimed=0` -- GEN_CFG enable
  never written; `hpet_enable` bailed before `hpet_counting`.
- IO-APIC: `delivered=1 last pin=2 vec=0x20 rte2=0x20` -- the
  IRQ0->GSI2 route is armed; the single delivery is the lone
  "No irq handler for 0.32" early IRQ0.

First candidate (landed, real but not binding): the emitted
MADT carried ONLY type-9 Local-x2APIC records. The guest prints
`x2apic: IRQ remapping doesn't support X2APIC mode` (no IRQ
remapping, no hypervisor leaf -> `x2apic_disable`), and a
type-9-only table gives it no Local-APIC record to fall back
on. `emit_madt` now emits a type-0 record per id <= 0xFE (the
QEMU convention); the APIC table went 0x52 -> 0x4A and the
bound did not move.

Binding cause (run7's `w15 stub read=0 nz=0` verdict):
`GpaMap.recs` is a fixed 64-slot table whose `push` drops
silently at the cap. The zero legs push ~one record per
4096-page window commit plus one per 2 MiB huge batch -- the
256 MiB guest plan's 61,532-page zero fill overflows the table
before the
authored band commits, so the LAPIC_STUB record never entered.
`find` missed -> `read`/`write` at the stub returned 0 ->
`mmio_sync` never ran -> the SVR/LVTT/DFR/LDR writes
`setup_local_APIC` genuinely issued stayed invisible ->
lvtt=0 kept the TSC-deadline comparator's `can_fire` gate
closed -> the registered clockevent never delivered -> jiffies
froze -> the halt-48 park. The authored records now go in
before the zero legs; ordering, not capacity, was the fault.

## Carrier log (this lane)

`kernel/logs/w15-exception-delivery/carrier-release.host-smp1-m768.log`
-- see the cmd sidecar `kernel/logs/solo-integration/w15-exception-delivery.cmd.txt`
for the verbatim run command + census tail. Run notes live in the
TRACK-U row.

## Parked legs (verbatim)

- run8 (committed canonical): `w9 halt loop bound: 48
  consecutive halt-class exits` at exits=34113, guest-time
  ~256 s, last guest print `Serial: 8250/16550 driver` -- a
  quiet halt park inside the serial8250 initcall
  (0x3f8-0x3ff PIO churn, then the halt site resolved offline
  to `pv_native_safe_halt` -- symbol names uncommitted). LAPIC door proven live:
  `lvtt=0x400ec svr=0x1ff`, stub page nz=7 (`w15 stub
  read=4096`), five `w8 msr w0x6e0` arms all fired + injected
  (`w10 inject vec=0xec exits=N ok=1`). The guest stopped re-arming
  after the fifth deadline -- the parked wait is guest-side
  (nohz/broadcast delegation or a jiffie-dependent wait class
  meeting an idle-quiet tick); `w15_pid1_census` could not
  name it (`tasks head=0x0`). Exception delivery stays
  unexercised this lane -- no userspace reached; the #DF
  frontier carries to the next leg.

## Disclosures (corr-w15-exception-delivery)

- Fuse heal (F-W15ED-REV-2): the `wave1/integration` tip this
  lane fused carried committed merge-conflict markers inside
  `linux_leg.rs` (the `w15 done:` census block, merge
  `ab436d34f`) -- the base did not parse. The union heal kept
  both census prints; no line-text was dropped.
- Unhandled-vector class (F-W15ED-REV-4): the nine
  `No irq handler for 0.48` guest prints are the leg's W9
  cadence fallback direct-injecting ISA IRQ0 vector 0x30 =
  decimal 48 when `ioapic.assert_line(2)` resolves no route at
  a cadence fire -- a door `ioapic delivered=1` never tallies.
  The guest registered no handler on the legacy-PIT vector
  space; `w15 tick w9inj vec=0x30 n=` now counts the door at
  the bound.
