# EVIDENCE: w19-rng-bind hostile review -- verbatim re-derivation

Companion to `docs/review/REVIEW-W19-RNG-BIND.md`. All line
numbers are against the committed artifacts in this tree at
merge tip `8c47187e5b38c522c88566f3b657ca53a8a8c9ee`. A
machine-readable extract lives at
`kernel/logs/rev-w19-rng-bind/evidence-slices.log`.

## A. Canonical artifact identity

`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`:

    wc -l      -> 301,327 lines
    sha256sum  -> 3c198836ffa5a13080092efdf173570a775ef59809922bc
                  99a42699f958a0a7b

The lane's own sidecar
(`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.cmd.txt`)
agrees: `iter1_log_sha256=3c198836ffa5a130...`, `exit_status=0`,
`iter1_terminal_marker=observed`, recipe
`qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1`.
The impl doc's cited stamp (`sha256 082d3cbfe3471f19`, 301,312
lines) matches neither -- F-W19RB-REV-3.

## B. The bind chain, verbatim (carrier log)

    :12404 [vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044
    :16820 [guest] [ 0.000000] Command line: console=ttyS0,115200
           earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init
           rodata=off pfprobe loglevel=3 nohz=off rngprobe
    :22838 [vmm_smoke] w17 rng cfg rd off=0 n=4 v=0x10441af4
    :23298 [vmm_smoke] w17 rng cfg rd off=2 n=2 v=0x1044
    :32694 [vmm_smoke] w17 rng cfg rd off=0 n=4 v=0x10441af4
    :47428 [guest] ?vveridian-ldd guest: w19 rngprobe begin
    :47869 [guest] [rngprobe] wait=0
    :49553 [guest] [rngprobe] pci 00:04.0 vendor=0x1af4
           device=0x1044 driver=virtio-pci
    :51339 [guest] [rngprobe] virtio virtio2 id=0x0004
           status=0x0000000f driver=virtio_rng
    :52913 [guest] [rngprobe] hwrng avail=virtio_rng.0 none
           cur=virtio_rng.0 name=
    :56859 [guest] [rngprobe] dd rc=64 bytes=64
           hex=c78ba3cd9abd352b1093f67b0f0acb6de5f77ee71b8a4ba3
           2717f7380e5898b7421c067b8dba0f26f6d3aeb85a81e165add8af
           4eb2c58c46e157c8e099b9290d

Device-id decode: pci device `0x1044` = transitional virtio
device id 0x1040+4 (RNG); virtio bus `id=0x0004` is the same
type; `status=0xf` = ACKNOWLEDGE(1)|DRIVER(2)|FEATURES_OK(8)|
DRIVER_OK(4). `rng_current=virtio_rng.0` = hwrng-core
registration.

## C. The four drains + MSI-X pairing, verbatim

    :41942 [vmm_smoke] w14 irq inject addr=0xfee00000 data=0x21
    :41943 [vmm_smoke] w13 rng head=0 descs=1 bytes=64
    :41974 [vmm_smoke] w14 irq inject addr=0xfee00000 data=0x21
    :41975 [vmm_smoke] w13 rng head=0 descs=1 bytes=64
    :42659 [vmm_smoke] w14 irq inject addr=0xfee00000 data=0x22
    :52925 [vmm_smoke] w14 irq inject addr=0xfee00000 data=0x21
    :52926 [vmm_smoke] w13 rng head=0 descs=1 bytes=64
    :192181 [vmm_smoke] w14 irq inject addr=0xfee00000 data=0x21
    :192182 [vmm_smoke] w13 rng head=0 descs=1 bytes=64

Timeline against the probe markers:

    drain 1 :41943 -- before `rngprobe begin` (:47428) -> kernel fill
    drain 2 :41975 -- before `rngprobe begin`          -> kernel fill
    drain 3 :52926 -- after `hwrng` (:52913), before `dd` (:56859)
                                                      -> the gated read
    drain 4 :192182 -- mid dmesg-replay (59350-245793), long after
                       the read returned               -> later kernel pull

Re-derived attribution: 2 bind-time pool fills + the gated
read + 1 post-read kernel pull. The doc's "three ... at bind,
one the gated read" gets the aggregate right and the split
wrong -- F-W19RB-REV-2.

Final census, verbatim:

    :301299 w13 done: rng_present=1 rng_fills=4 rng_bytes=256
            rng_needs_reset=0 rng_notify=1 req=4
    :301304 w14 rng done: cfg=192,28 bar=6,10 capwr=2 en=1 fm=0
            vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=4 pba=0
            dec=4,0,0,0 msi=4,0,0,0,0,0
    :301305 w14 done: msi_delivered=5 msi_seen=5 latched=5
            nonapic=0 remote=0 undec=0 illegal=0 parked=0
    :301314 w17 rng done: cfg=192,28 io=18,34 dfeat=12 acc=4 st=13
            dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=0 bell=1

`msi_delivered=5` = 4 rng `0x21` injects + 1 blk `0x22` inject;
`dec=4,0,0,0`/`msi=4,0,0,0,0,0` pair each served rng chain with
its MSI-X delivery; `isr=0`/`dcfg=0` consistent with MSI-X +
no device config.

## D. The _CRS window -- byte-decode, both states

Base (`f6dcccba1` / pre-lane `vmm_smoke/src/boot/acpi.rs`,
`DSDT_AML[155]`):

    0x87, 0x17, 0x00, 0x00, 0x0C,            // DWordMemory, len 0x17
    0x01, 0x00, 0x00, 0x00,                  // gran = 0
    0x00, 0x00, 0x10, 0x00,                  // min  = 0x00100000
    0xFF, 0xFF, 0xFF, 0x3F,                  // max  = 0x3FFFFFFF
    0x00, 0x00, 0x00, 0x00,                  // trans= 0
    0x00, 0x00, 0x00, 0x10                   // len  = 0x3FF00000

vs e820 (zeropage.rs): `put_e820(0, 0, ram_size, RAM)` with
`ram_size >= 0x10000000` (GUEST_RAM_FLOOR = 256 MiB,
consumer.rs). Intersection `[0x100000, 0xFFFFFFF]` -- a real,
structural overlap of the window's bottom 255 MiB.

Tip (`8c47187e5`):

    0x87, 0x17, 0x00, 0x00, 0x0C,
    0x01, 0x00, 0x00, 0x00,                  // gran = 0
    0x00, 0x00, 0x00, 0x40,                  // min  = 0x40000000
    0xFF, 0xFF, 0xFF, 0xEF,                  // max  = 0xEFFFFFFF
    0x00, 0x00, 0x00, 0x00,                  // trans= 0
    0x00, 0x00, 0x00, 0xB0                   // len  = 0xB0000000

Placement check vs the guest's own arithmetic (dmesg replay):
`[gap 0x10000000-0xffffffff] available for PCI devices` -- the
window sits inside the gap, below the 0xFEC00000 LAPIC/HPET
band, disjoint from every e820 entry.

Guest-side acceptance, verbatim:

    :145915 pci_bus 0000:00: root bus resource
            [mem 0x40000000-0xefffffff window]
    :155236 pci 0000:00:02.0: BAR 0 [io  0x0000-0x00ff]
    :157459 pci 0000:00:02.0: BAR 1 [mem 0x00000000-0x00000fff 64bit]
    :159539 pci 0000:00:02.0: BAR 3 [mem 0x00000000-0x00000fff]
    :164161 pci 0000:00:03.0: BAR 0 [io  0x0000-0x00ff]
    :166384 pci 0000:00:03.0: BAR 1 [mem 0x00000000-0x00001fff 64bit]
    :168464 pci 0000:00:03.0: BAR 3 [mem 0x00000000-0x00000fff]
    :173086 pci 0000:00:04.0: BAR 0 [io  0x0000-0x00ff]
    :175309 pci 0000:00:04.0: BAR 1 [mem 0x00000000-0x00000fff 64bit]
    :177389 pci 0000:00:04.0: BAR 3 [mem 0x00000000-0x00000fff]
    :189991 pci 0000:00:03.0: BAR 1 [mem 0x40000000-0x40001fff 64bit]: assigned
    :192452 pci 0000:00:02.0: BAR 1 [mem 0x40002000-0x40002fff 64bit]: assigned
    :194774 pci 0000:00:02.0: BAR 3 [mem 0x40003000-0x40003fff]: assigned
    :197096 pci 0000:00:03.0: BAR 3 [mem 0x40004000-0x40004fff]: assigned
    :199572 pci 0000:00:04.0: BAR 1 [mem 0x40005000-0x40005fff 64bit]: assigned
    :201894 pci 0000:00:04.0: BAR 3 [mem 0x40006000-0x40006fff]: assigned
    :204018 pci 0000:00:02.0: BAR 0 [io  0x1000-0x10ff]: assigned
    :206153 pci 0000:00:03.0: BAR 0 [io  0x1400-0x14ff]: assigned
    :208277 pci 0000:00:04.0: BAR 0 [io  0x1800-0x18ff]: assigned

Model side commits the writes:

    :35095 w11 bar3 committed gpa=0x40003000 (internal=0x10000000)
    :35116 w12 bar3 committed gpa=0x40004000 (internal=0x10001000)
    :35207 w13 bar3 committed gpa=0x40006000 (internal=0x10002000)
    :41945 w13 notify page gmem gpa=0x40005000
    :42661 w11 notify page gmem gpa=0x40002000

`virtio-pci ... enabling device (0000 -> 0003)` for all three
functions at :223046/:225225/:227404.

## E. The acb2fecc9 counterexample (F-W19RB-REV-1 basis)

`kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`
carried the SAME overlapping `DSDT_AML` window (the acpi.rs
edit lands only in this lane) against a simpler e820:

    :18621 BIOS-e820: [mem 0x0-0xeffff]         System RAM
    :19505 BIOS-e820: [mem 0xf0000-0xfffff]     device reserved
    :20338 BIOS-e820: [mem 0x100000-0xfffffff]  System RAM

-- no w17r payload RSV splits (those land with the
clean-reboot pair inside the wedge window). And every BAR3
committed anyway, just above the RAM top -- i.e., inside the
e820-fallback window the kernel builds when it drops a
conflicting `_CRS`:

    :34125 w11 bar3 committed gpa=0x10003000 (internal=0x10000000)
    :34146 w12 bar3 committed gpa=0x10004000 (internal=0x10001000)
    :34237 w13 bar3 committed gpa=0x10006000 (internal=0x10002000)

The same log's rng function: enumerated (`cfg=200,23`) but
never driven (`io=0,0 dok=0 qen=0 vecw=0`) --
`CONFIG_HW_RANDOM_VIRTIO is not set` era:

    :36804 w17 rng done: cfg=200,23 io=0,0 dfeat=0 acc=0 st=0
           dok=0 fok=0 qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 bell=0
    :95167 w14 rng done: cfg=200,23 bar=6,10 capwr=0 en=0 fm=0
           vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0
           dec=0,0,0,0 msi=0,0,0,0,0,0
    :95177 w17 rng done: cfg=200,23 io=0,0 ... bell=0

Wedge era (`w19-net-traffic` log): same RSV-split e820 shape
(`RSV [0xf0000,0xed2fff]`, `RAM [0xed3000,0xfdfffff]`, `RSV
[0xfe00000,0xfffffff]` at :18618/:19502/:20336/:21220), and
the wedge census verbatim -- io datapath dead on both fns,
`b1=0x0` (BAR1 never assigned):

    :36731 w15net done: cfg=172,18 io=0,0 ... b0=0x1400 b1=0x0
           cmd=0x1 nrst=0
    :36732 w17 blk done: cfg=173,18 io=0,0 ... bell=0

No `can't assign`, `conflicts`, or BAR-assignment guest lines
are committed from the wedge era -- the assignment-failure
mechanism is uncommitted evidence (F-W19RB-REV-1).

## F. virtio_net residual (owned by w19-net-traffic)

    :237914 virtio-pci 0000:00:03.0: bad notification offset 1
            (x 4096) for queue 1 > 4
    :240577 (same)
    :243251 (same)
    :245793 virtio_net virtio1: probe with driver virtio_net
            failed with error -12

The notify BAR's window fits queue 0 only; net programs
multiple queues -> -12 (ENOMEM). Unchanged by this lane; rng
and blk bind fine because their queue counts fit.

## G. virtio spec/source cross-checks

* `vp_modern_map_capability` (drivers/virtio/
  virtio_pci_modern_dev.c): `if (length <= start)` ->
  `dev_err("virtio_pci: bad capability len %u (>%u expected)")`.
  The doc's quoted `bad capability len 0 (>0 expected)` matches
  this verbatim -- the kernel rejection is spec-faithful; the
  model emitted an invalid cap, and the omission fix is legal
  (device-cfg cap is required only when the device has config
  space; virtio-rng has none; the isr cap's `next` is zeroed
  in-place so nothing is orphaned).
* `Linux version 7.1.13 (buildroot@buildroot)` (:15314) -- the
  run is on the recipe-built Buildroot image; the bind itself
  proves `CONFIG_HW_RANDOM_VIRTIO=y` was effective.

## H. Paired FAILED-list re-derivation

Two pairings, clean worktrees, the lane's own invocation
(`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
cargo test --manifest-path <wt>/kernel/tests/r01a-host/
Cargo.toml --lib`):

Pairing 1 -- the lane's claimed pairing `1c85d13fc ->
b0f936826`:

    base: 8708 passed / 472 failed   (sidecar: 8708/472 -- exact)
    head: 8699 passed / 493 failed   (sidecar: 8695/497)
    sorted FAILED diff: 21 added / 0 healed

    added (all in the sidecar's named list):
      r26_2  driver_domains_table_pairs_disjoint_source_pin
      r26_8  driver_domains_table_pairs_disjoint_source_pin
      r29_5  driver_domains_windows_in_bounds_and_disjoint
      r36_2  migrated_span_bounds_source_pin
      r41_ev staging_span_relocation_probe
      r_audit_merge12_w1 defect_am12_1_dup_loader_arm
      r_corr_w13_guest_oom corr_rev5_stage_span_comment_now_live
      r_corr_w14_virtio_blk_e2e corr_rev1_carrier_log_committed_and_paired
      r_rev_w13_pic_8259 stage_span_carries_forward
      r_rev_w13_self_ipi stage_span_reaim_and_sibling_literals
      r_rev_w14_console_echo diff3_heal_and_live_cells_rederived
      r_rev_w14_userfault_thread7 fix_wiring_and_demand_rederived
      r_rev_w17_userspace_bind dsdt_pci0_hand_decoded
      r_rev_w17_userspace_bind named_bounds_verified
      r_w12_pit_rtc_rev1 rev_merge_surface_and_stage_span
      r_w14_userfault_thread7 stack_provision_scoped_to_vmm
      r_w14_userfault_thread7 stage_span_aimed_to_87
      r_w15_blk_mount loader_band_and_census_hold
      r_w15_exception_delivery stage_span_reaimed
      r_w15_init_runs stage_span_reaimed
      r_wave_a_c6 init_src_file_set_and_loc_final

    claimed but NOT reproduced (5): r_rev_w18_starve_bound,
      r_rev_w18_syscall_census, r_rev_w19_reset_trampoline,
      r_rev_w19_vm_reset_op `review_bookkeeping` (each asserts
      `git diff --name-only HEAD` production-path cleanliness --
      they flip only on a dirty worktree) and the re-aimed
      rng_absence_is_config_honest (flips only pre-re-aim).
      21 + 4 + 1 = the claimed 26 -- a mid-edit suite run's
      artifacts, not moved literals (F-W19RB-REV-4).

Pairing 2 -- the integration merge `f6dcccba1 -> 8c47187e5`
(what this delivery changed on wave1/integration):

    base: 8716 passed / 490 failed
    head: 8726 passed / 492 failed
    sorted FAILED diff: 2 added / 0 healed

    added:
      r_rev_w17_userspace_bind dsdt_pci0_hand_decoded
      r_rev_w17_userspace_bind named_bounds_verified

Both are review-frozen literals the lane itself predicted (the
moved `_CRS` window and the rng-bound truth). The ~19 other
names on the lane's list already stand red at `f6dcccba1`
(the w19-second-boot merge moved stack 8->16 and stage_span
3989->4001 first; the union left those literals unmoved), so
the merge's own net delta is the 2 CRS-window pins -- and
nothing healed.
