# W21 -- native reset doors end-to-end (`w21-cf9-reset`)

The brief: determine which reset door the guest's own reboot path
actually picks in our environment, and wire the two NATIVE hardware
doors end-to-end -- the i8042 CPU-reset pulse (the 0xFE command byte
to port 0x64) and the PCI reset-control register at I/O port 0xCF9
(the canonical 0x02/0x06/0x0E sequence) -- from a guest write to a
real w17r reset request, a SYS_VM_RESET transaction, a full platform
reset, and a second boot reaching userspace, all in one boot session.

Canonical log:
`kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`.

## Which door does the guest's own reboot path pick? (observed)

None of the native doors. The honest answer, derived from Linux
7.1.13 `arch/x86/kernel/reboot.c` plus the committed carrier logs:

1. `reboot_init()` sets `reboot_type`. Default is `BOOT_ACPI`, but
   the tail overrides it:
   `if (!rv && efi_reboot_required() && !efi_runtime_disabled())
   reboot_type = BOOT_EFI;`. `efi_reboot_required()`
   (arch/x86/platform/efi/quirks.c) is `return
   acpi_gbl_reduced_hardware ? true : false` -- and the carrier's
   FADT is HW-reduced. `efi_runtime_disabled()` is false
   (CONFIG_EFI_DISABLE_RUNTIME unset, no `noefi` cmdline). No DMI
   table is exported to the guest, so no quirk fires. Result:
   `reboot_type = BOOT_EFI` for the life of the boot.
2. `native_machine_emergency_restart()` then walks the door loop.
   BOOT_EFI calls `efi_reboot()` -> `efi.reset_system(...)`, which
   is a stub on a bzImage-booted guest with no EFI runtime -- it
   returns immediately. The loop advances straight to BOOT_BIOS.
3. BOOT_BIOS runs `machine_real_restart()`: CMOS write to RTC
   index/data ports (0x70/0x71 -- observed as io exits
   `qual=0x700040`/`qual=0x710048`), `load_trampoline_pgtable()`
   (the EPT-violation storm while the low trampoline page maps),
   `ljmpl` to the identity-mapped real-mode asm at ~0x9a03x
   (rip=0x9a039 writes EFER via WRMSR), and the teardown faults
   in real mode -- the delivery cascade escalates to the triple
   that the w17r door latches.

So on this image the kernel's restart chain is BOOT_EFI (no-op)
-> BOOT_BIOS (real-mode fault) -> triple. BOOT_KBD's twenty
`outb(0xfe, 0x64)` pulses and BOOT_CF9_SAFE's `outb(.., 0xcf9)`
sequence are never selected -- and never executed: the io-exit
port census of the committed w21-console-open log shows ZERO
trapped touches of 0x60, 0x64, 0x92, or 0xCF9 across the whole
run, and the same holds on this lane's run under the new
pre-dispatch door-touch census.

## The wire (this lane)

The doors still need exercising e2e, so the lane drives them
honestly from a guest userspace probe -- `tools/linux-guest/src/
cf9rst.c`, a static binary compiled into the initramfs by
post-build.sh, emitting its evidence over raw COM1
(ioperm+outb, the channel a torn-down console path cannot eat):

- `cf9rst cf9` -- ioperm(0xcf9,1), `inb(0xcf9)` the latched byte,
  `outb(cur|0x02, 0xcf9)` (SYS_RST prep), `outb(cur|0x0e, 0xcf9)`
  (FULL_RST assert). The canonical sequence verbatim.
- `cf9rst kbd` -- ioperm(0x60..0x67), a bounded `inb(0x64) & 0x02`
  IBF poll (the model's status arm answers 0x04, so the poll
  exits on the first read), then `outb(0xfe, 0x64)` -- the 8042
  pulse-low command, bit0 clear = CPU reset line.

The probe is typed into the live shell by a new per-generation
staged script, `W21_DOOR_SCRIPTS` = `["cf9rst cf9\n", "cf9rst
kbd\n", ""]`, spliced into the feed FIFO between w20 and w17 (the
door write must land before the w17 reboot driver's `reboot -f`
in each boot; the reset itself would otherwise discard the queued
bytes -- the uart queue is rebuilt per generation). The phase
cursor advances inside the w17r commit arm next to the other
script restaging, so each generation types exactly its own door
write: gen0 types cf9, gen1 types kbd, gen2 types nothing and the
w17 driver runs unmodified.

## The model change (one re-aim)

The leg's CF9 write arm latched `v != 0` -- the canonical
sequence's first byte (0x02, SYS_RST raise) would have fired the
reset at the wrong point in the dance. QEMU's
`ich9_rst_cnt_write` latches `val & 0xA` and asserts
`qemu_system_reset_request` only on a write with bit2 set
(FULL_RST). The arm now matches: every write still shadows
(`w17r_cf9_shadow = v;` for the 0xCF9 readback arm), but the
request latches on `v & 4 != 0` -- the 0x0E assert byte. The
kbd arm (`v >= 0xF0 && v & 1 == 0`, the 8042 pulse family with
bit0 clear) and the 0x64 status arm (0x04: system flag set, both
buffers empty) already carried faithful semantics and are
unchanged.

## Instrumentation

A pre-dispatch door-touch census counts every trapped touch of
the four door ports by direction, before the dispatch arms run:
`w21d_d60` (8042 data), `w21d_krd`/`w21d_kwr` (8042 command/
status), `w21d_f92` (port 0x92 fast-reset -- not modeled, counted
so a guest that walked it would still name the door), `w21d_crd`/
`w21d_cwr` (the LPC reset-control register). The first 24 touches
print verbatim as `w21rst door p=... wr v=... / rd @exit=...`,
and the tail prints `w21cf9 done: d60= krd= kwr= f92= crd=
cwr=` beside `w17r done: reqs= kbd= cf9= triple= commit= defer=
refused= gen= pending= script=`.

## The second-boot frontier (two walls found and fixed)

The reset door was already wired in w19/w21-console-open, but on
this image (buildroot 7.1.13) the committed run never produced a
working second boot: every re-authored entry wedged at
`rip=0x100264` on reason-0 exits -- the `retf` #GP at member+0x264,
the wall the w19sb machinery names. Two defects, both in-scope in
`vmm_smoke/`:

1. **Member snapshot TRUNC.** `w19sb_snap_store` caps the
   file-pristine snapshot at `W19SB_SNAP_FRAMES * 512` pages. The
   cap was sized for the Alpine-era ~0x9DA_000 image (2522 pages);
   the buildroot bzImage member is 3540 pages, so the tail 980
   pages never restored (`member snap=2560p TRUNC`). The
   decompressor's in-image GDT + self-relocating `lgdt`
   pseudo-descriptor sit at member page ~3540 (gpa 0xed3010): on
   boot-2 the `add [rax+2], rax` self-relocation applied a SECOND
   time to the already-relocated operand, landing GDTR at
   0x1da6010 = 0xed3010 + 0xed3000 (a wiped, non-GDT page), and the
   far return tripped #GP forever with an empty IDT. Fix:
   `W19SB_SNAP_FRAMES` 5 -> 8 (4096 pages), so the whole member
   restores pristine (`member snap=3540p`, `member restored=3539p`
   -- page 0 stays the window hole by design).
2. **Stale post-userspace latch.** With the member wall gone,
   gen-2 booted clean -- PCI enumeration, CPUID storms, real
   forward progress -- but died on the w15 post-userspace bound:
   `w15_first_user_rip` was still latched from boot-1, so the
   8192-kernel-exit streak counted the fresh boot's kernel-init
   churn and killed gen-2 mid-init at guest-time [6.74s]. Every
   sibling bound-detector latch is already cleared in the commit
   arm; the userspace latch was the missing one. Fix: clear
   `w15_first_user_rip`/`w15_first_user_exit`/`w15_last_user_rip`/
   `w15_post_streak` alongside `w15_kernel_hi` in the same reset
   block -- the bound now arms only on a generation that HAS
   reached userspace.

## The gen-2 datapath frontier (stale gmem routes)

With the boot walls gone, gen-2's own deadlock surfaced: pid1's
first blk read parked forever on `filemap_read_folio`. The chain,
every link guest-verified (irq_desc/msi_desc walks, pdev resources,
per-transport shadow polls): the model completed the request and
published `used.idx=1`, read the MSI-X table entry at blk's pinned
BAR3 page (pin = ram_size = 0x10000000), found data=0x21 -- rng's
vector, not blk's 0x22 -- and injected it; the guest dispatched
irq26, rng's queue interrupt (`vring_interrupt` on rng's vq), got
IRQ_NONE, and the folio never arrived. Two reset-time map defects
produced it, both in `vmm_smoke/`:

a. **Stale gmem routes.** gen-1's `gmem_map` records (guest
   BAR3/notify GPA -> pin frame) persisted across SYS_VM_RESET.
   gen-1 had committed blk's shadow at guest gpa 0x10003000; gen-2's
   guest assigned rng's BAR3 the same 0x10003000, so every rng
   table write routed into blk's pin frame -- rng's {0x20,0x21}
   is what blk's model-side read found.
b. **Un-re-armed pins.** gen-2's commits failed anyway (`bar3 map
   failed` on all four writes): the eager arm re-ran
   `vspace_map_frame` at the pin's flat-window VA, still bound from
   gen-1 (pin frames are model-side state, like the transports),
   so the guest-gpa bridge never re-armed even where it would have
   been needed.

Fixes, all in `vmm_smoke/src/linux_leg.rs`: at reset commit,
`gmem_unmap` every tracked BAR3/notify route before the trackers
forget it (`w17r stale unmap n=7` on gen-2, `n=5` on gen-3); on a
BAR3 commit, unmap a moved base's old route before arming the new
one; and when the pin is already armed (`w1x_bar3_pin_slot`, new
per-device state that persists across reset like the transport),
re-arm only the guest-gpa bridge -- `gmem_map(gmem, pin_slot,
guest_gpa)` -- instead of re-mapping the VA. gen-2 and gen-3 then
committed all four BAR3 writes and booted to userspace behind
their own door writes.

## Evidence

All line numbers cite the committed carrier log
`kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`
(sha256 `bdf524daa7d3325e8460a2ea0c3ad0d84401904ca84e9cdd0721cb764d218c99`,
324,869 lines -- the committed bytes as tracked). One boot session,
three generations:

- gen-1 boots to userspace: `w15 userspace` @exit=6047
  (line 44457).
- The gen-1 door script types `cf9rst cf9`; the probe's raw-COM1
  banner interleaves with console bytes on the shared wire
  (`[guest] dev/vda bs=512 skw21cif9 cfp9 pr=e`, line 118753 --
  `w21cf9 cf9 pre` byte-mixed, so the pinned evidence is the
  trapped-io trace). The trace shows the guest's own PIO verbatim:
  `w21rst door p=0xcf9 rd` (inb, rip=0x401103, line 118765),
  `wr v=0x2` (SYS_RST prep, rip=0x401109, line 118777),
  `wr v=0xe` (FULL_RST assert, rip=0x40110f, line 118789).
- The 0x0E assert latches the request: `w17r reset req cf9 v=14`
  (118790) -> `[VM] SYS_VM_RESET gen=1` (118798) ->
  `w17r reset commit n=1 @exits=19851 gen=1` (118799) -> `w17r stale
  unmap n=7`
  (118800). gen-2 re-arms: all four `bar3 committed` writes land
  (137257, 138440, 139591, 141572 -- zero `bar3 map failed`), and
  gen-2 reaches userspace @exit=25859 (149677).
- The gen-2 script types `cf9rst kbd`; same interleave
  (`[guest] w2s1cf9 kbd`, 210809), same trapped-io trace:
  `w21rst door p=0x64 rd` (the IBF poll, 210893),
  `wr v=0xfe` (the 8042 CPU-reset pulse, 210905) ->
  `w17r reset req kbd v=254` (210906) ->
  `[VM] SYS_VM_RESET gen=2` (210914) ->
  `w17r reset commit n=2 @exits=37165 gen=2` (210915) ->
  `w17r stale unmap n=5` (210916). gen-3
  re-arms all four BAR3 writes (229106..233339) and reaches
  userspace @exit=43115 (241388).
- gen-3 runs the stock w17 reboot: `reboot: Restarting system`
  (302666). The BOOT_EFI->BOOT_BIOS path spins the real-mode
  trampoline at rip=0x9a039 on PIO exits (class=6) -- the
  bound the run lands on is `w9 tight-loop bound: 4096 exits`
  (324619), the honest named bound: the third triple never
  composes as a counted w17r req, so the door bound arm
  (`w19 bound: triple past reset door`) is reachable code but
  not the observed frontier here.
- Tail census: `w4 run done: exits=58830` (324818),
  `w17r done: reqs=2 kbd=1 cf9=1 triple=0 commit=2 defer=2
  refused=0 gen=2` (324842), `w21cf9 done: d60=0 krd=1 kwr=1
  f92=0 crd=1 cwr=2` (324845 -- exactly the probe's five touches:
  cf9 inb + 0x02 + 0x0E writes; kbd rd + 0xFE wr; zero 0x60/0x92),
  `exiting; teardown via SYS_PROCESS_EXIT` (324865).

Evidence-hygiene disclosures (named by corr-w21-cf9-reset, closing
the hostile review's four note findings):

- **Carrier identity.** The identity recorded at lane time
  (sha256 `1ad080fd7d7baf578eb873e3fa1bd8367bb8f4a741e078216372b3718f01c15e`,
  324,868 lines) pairs the serial payload minus the file's last
  line: QEMU's own stderr `qemu-system-x86_64: terminating on signal 15
  from pid 545081 ()` landed on the same redirected fd after the
  teardown tail (`head -n 324868` of the committed file re-derives
  `1ad080fd...` exactly). The canonical identity above and the impl
  sidecar now record the committed bytes: `bdf524da...` at
  324,869 lines.
- **Run-tree lineage vs the merged leg.** The carrier ran on the
  lane's branch-point lineage `f474f9020`, which predates
  `7a96e1ac1` (w23-irq-storm). The merged leg prints
  `w23 done:`/`w23 rte:`/`w23 pic:` unconditionally at teardown,
  yet the committed log carries zero `w23` bytes -- its teardown
  jumps `w16intx done` (324837) straight to `w15 sys done`
  (324838). The log's `vec30=66` plus 34 guest `No irq handler
  for 0.48` lines are the pre-fix masked-RTE fabrication storm
  on all three generations; a reader diffing this log's census
  surface against the post-fix model must read the storm as
  run-tree drift, not a regression of the merged leg.
- **Unexercised diagnostics.** `w21_vecirq_dump` -- the ~390-line
  late-park diagnostic arm (`w21 bars`/`vecirq`/`rngtbl`/
  `pdevres`/`msixva` print families) -- is reachable only from
  the post-commit halt-wake path (`w15_halt_probe_pending &&
  exits - w17r_gen_exits >= 12_000`) and is unexercised in the
  committed run: zero bytes for all five families. The
  machinery rides the diff diegetic-only; no claim above
  depends on its output.

## Verdict

Both NATIVE doors proven e2e in ONE boot session: the guest's own
0xCF9 sequence (0x02 -> 0x0E) and its own 0x64 pulse (0xFE) each
became a w17r reset req, a SYS_VM_RESET commit, a full platform
reset, and a next generation reaching userspace -- gen-2 AND gen-3
behind `w17r reset commit n=1/n=2`. The stock-path answer is
verified at census level: Linux picks BOOT_EFI (HW-reduced FADT)
-> BOOT_BIOS -> real-mode teardown; BOOT_KBD/BOOT_CF9_SAFE are
never selected (w21cf9 done counts only the probe's five touches
across 58,830 exits). The run's named bound: gen-3's reboot
trampoline tight-loops at rip=0x9a039 (w9 bound, 4096 exits) --
the third-generation triple never reaches the door latch. Two
reset-time map defects the lane closed (stale gmem routes, un-re-
armed pins) are the true frontier it named and fixed; carrier
wrapper mechanics note: QEMU writes serial straight to the log
file (`-serial stdio` + shell redirect), so a dead wrapper can no
longer eat the tail census.

Files touched: `vmm_smoke/src/linux_leg.rs` (W21_DOOR_SCRIPTS +
phase cursor + feed gates at both sites + door-touch census +
CF9 arm re-aim + census tail + W19SB_SNAP_FRAMES widen +
post-userspace latch reset + stale-route reset unmap + moved-BAR3
unmap + armed-pin re-arm), `tools/linux-guest/src/cf9rst.c`
(new), `tools/linux-guest/post-build.sh` (compile stanza),
`init/src/loader.rs` (vmm_smoke stage_span re-aim for the grown
ELF), `kernel/tests/r01a-host/src/r_w21_cf9_reset.rs` (new pins),
lib.rs admits, `.gitignore` negation, TRACK-U row.
