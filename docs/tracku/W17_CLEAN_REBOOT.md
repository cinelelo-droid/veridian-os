# W17 -- clean-reboot: the reset path mapped, armed, and the honest bound

Lane `w17-clean-reboot`. Base `origin/wave1/integration` @32c9bcca8
(corr-w16-pf-delivery merged -- #PF exits to the VMM and every
boot needs the reflect path). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w17-clean-reboot.cmd.txt`.

## The reset paths the image can take

The buildroot guest reboots through
`native_machine_emergency_restart`'s boot-type loop:
BOOT_ACPI (noop -- the FADT is HW-reduced), BOOT_KBD
(`kb_wait()` on `inb(0x64)&0x02` then `outb(0xfe, 0x64)`),
BOOT_ACPI again, BOOT_EFI, BOOT_BIOS, BOOT_CF9_SAFE (port
0xCF9 reset-control), BOOT_TRIPLE (`idt_invalidate()` + int3 ->
triple fault -> `VCPU_RUN_EXIT_SHUTDOWN`). `reboot -f` in
init drives that chain directly.

## The doors armed (all leg-side, ahead of the CF8 window)

- **8042 pulse, port 0x64 write**: latches on
  `v >= 0xF0 && v & 1 == 0` (0xFE pulse -- bit0 is the
  reset-now bit the guest clears). The matching status-read
  arm returns `0x04` (system flag set, IBF clear) so
  `kb_wait()` exits its poll on the first read instead of
  hanging on a permanently-full input buffer.
- **PCI reset-control, port 0xCF9**: a byte-wide LPC port
  distinct from the CF8/CF9 PCI config byte lane -- the arm
  sits ahead of the `PCI_CONFIG_ADDR_PORT..` window on both
  the write and read sides, with `w17r_cf9_shadow` feeding
  the read-back the kernel writes before pulsing.
- **Triple fault**: `VCPU_RUN_EXIT_SHUTDOWN` while
  `w17r_commit < W17R_MAX_RESETS` latches the same pending
  reset instead of ending the leg.

Each door increments its own census (`w17r_kbd` / `w17r_cf9` /
`w17r_triple`), prints `w17r reset req <door>`, and sets
`w17r_pending`.

## The commit machinery

A top-of-loop block runs when `w17r_pending` is latched:

- **defers** while `w15_inj_in_flight` -- the armed inject
  belongs to the vCPU state the commit replaces
  (`w17r_defer += 1`, next pass re-tries);
- **drops the latch** at `w17r_commit >= W17R_MAX_RESETS` (2)
  so a reboot loop cannot hide an unbounded wedge;
- otherwise commits: re-stages the five authored guest slots
  (zeropage/cmdline/GDT through the W11 map window or
  `w17_restage_frame` scratch-map), reconstructs the legacy
  models (uart/pit/pic/hpet/ioapic/lapic/CF8/host trackers),
  clears the leg's segment shadows (efer/fs_base/gs_base) and
  the BAR3/notify trackers, zeroes the bound-detector streaks,
  resets `w17r_script_off` so boot-2 re-feeds `W17_SCRIPT`,
  then `author_vcpu_entry` re-writes the flat-32 entry state
  verbatim (`w17r re-authored: flat-32 entry`).

`w17r_reserve_payload` adds e820 RESERVED entries (indices
2,3) over the bzImage/initrd spans in the boot-1 zeropage
closure, so a second boot's own memory census keeps them
intact. `W17_SCRIPT` feeds `echo w17-reboot` / `reboot -f` /
a sysrq fallback through the existing uart RX path once the
w15 script completes and RDAI is armed and unmasked.

## Base regression found and unblocked in-leg

`main.rs`'s contract probe commits
`vm_inject_interrupt(vm_cptr, 0x40)` ("accepted" door leg).
On this base that ext-int parks in `staged_inject` across the
whole IF=0 early-boot stretch; the w16-pf-delivery bitmap
(bit 14 of `W9_DEADLY_EXCEPTION_BITMAP`) makes
`copy_bootdata`'s universal #PF at physmap+0x7000 exit to the
VMM every boot, and `inject_interrupt_vcpu` refuses every
fresh inject while the slot is occupied (F-W16NB-REV-1). The
probe slot is armed before the guest's first entry, so the
first reflect is refused -- a guaranteed livelock at ~exit
21 on every run; every prior canonical log predates the
pf-delivery merge. Verified: the bisect run with the e820
reserve disabled wedged identically, so the reserve is not
the wedge; the probe is.

Fix (test-domain only): the accepted arm is gated on
`w4_payload_armed` -- `linux_leg::w17r_payload_armed()`
returns true when the payload info page at
`PAYLOAD_INFO_VADDR` parses with `member_count >= 2`, i.e.
only on the linux-carrier profile. The detection lives in the
leg so main.rs keeps zero `boot::` sites (the parked /init
consumer bound holds). Every other payload profile keeps the
probe. The refused arm
(`vm_inject_interrupt refused on non-vm`) runs
unconditionally after the gate either way.

## The honest bound, verbatim

Past the fix the guest boots real kernel init -- earlycon is
live, `printk: legacy bootconsole [uart0] enabled`, the tick
producers arm and fire -- to ~8s of guest boot-time, where
the F-W16XI class recurs deeper: the guest's own LVTT
TSC-deadline inject (vec=0xec, committed every idle cycle)
holds the slot while a write-#PF reflect starves at
`rip=0xffffffff822ac270` (CR2 `0x4dc45d`, err=0x2 write to a
not-present page). Every reflect is refused `interrupt
inject slot occupied`; nothing guest-side can advance.

That starvation is a kernel-side queue/occupancy problem --
`inject_interrupt_vcpu`'s refusal pre-pass never consults the
staged tail -- and fixing it is the w17-inject-starvation
lane's domain, not this lane's. What this lane owns is the
honest bound: `W17R_STARVE_BOUND` = 512 refused injects at
one unchanged rip prints `w17r starve bound:` and ends the
run through the normal census tail instead of riding
`MAX_CONSUMER_EXITS` into the 300s QEMU timeout with no
teardown at all.

Canonical run verdict: `w17r done: reqs=0 kbd=0 cf9=0
triple=0` -- no reset request ever reached a door. The doors
sit armed and the commit machinery is real, but on this base
the guest cannot reach userspace far enough to issue
`reboot -f`. Per the brief: documented verbatim, not faked.

## Instruments added (all leg-side)

- `W17R_KBD_PORT`/`W17R_CF9_PORT` consts; door arms on the
  write side (0x64 pulse filter, 0xCF9 nonzero) and read
  side (0xCF9 shadow, 0x64 status=0x04), both ahead of the
  PCI_CONFIG_ADDR window; SHUTDOWN triple-fault arm.
- The `w17r_pending` commit block + `W17R_MAX_RESETS` cap +
  `w17r_commit`/`w17r_defer` census.
- `w17r_reserve_payload` (e820 RESERVED over kernel+initrd)
  and `w17_restage_frame` (STAGE_VADDR map/fill/unmap) +
  `author_vcpu_entry` (the flat-32 entry author, moved
  verbatim out of section 6).
- `W17_SCRIPT` + `w17r_script_off` feed into the uart RX
  path (gated on w15-script completion + RDAI armed +
  pin2 unmasked), reset on each commit.
- `W17R_STARVE_BOUND` = 512 + `w17r_starve_rip`/
  `w17r_starve_n` -- the occupied-slot storm bound.
- `w17r done:` census tail: reqs / per-door counts / commit /
  defer / pending / script offset.

## Discipline kept

- Zero `kernel/src`/`shared/` bytes -- vmm_smoke is
  test-domain; `vm.rs`/`vmxrun.rs` are another lane's.
- Real mechanisms only: doors ride the existing exit arms
  and the existing inject contract (peek-to-pick,
  commit-then-take); the commit restages pages the leg
  already owns and re-authors state it authored once.
- The probe skip is payload-detected, not carrier-named --
  the gate is the info page's own magic+membership, so a
  non-linux profile keeps the contract verbatim.
- `reqs=0` is the honest census -- the starve bound names
  where the guest actually stops; no reset is fabricated.
