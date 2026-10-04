# REVIEW: w25-acpi-poweroff -- hostile independent re-derivation

Lane `rev-w25-acpi-poweroff` (branch `rev/w25-acpi-poweroff`).
Subject: `w25-acpi-poweroff` merged on `wave1/integration` at
`fe7cd1483` (merge parents `deaf14cb5`/`41858f4c9`; the impl lane
branched off `18c2f7f27`). Doc `docs/tracku/W25_ACPI_POWEROFF.md`;
evidence under `kernel/logs/w25-acpi-poweroff/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`8d9d63772fde36b2753a5a46489fcdbb8486e98a5e6c761d4f681691384c1860`,
52,657 lines, `exits=8917`; matches the committed `.cmd.txt`),
pre-door `baseline2-pre-door.host-smp1-m768.log` (33,538 lines,
sha256 `7eb44037fbfc55b2bb417f1ec169f0879db1c220469f9e6f98c5f423c2355a5a`,
has `.cmd.txt`), and the two bisection carriers
`diag4-s5-supported.host-smp1-m768.log` (69,158 lines, sha256
`4ead0f0b99342656bc8f966d7a248d8ae8d0ee6afa5138bdf8ebe426d6e123b5`)
and `diag4-direct-door-ok.host-smp1-m768.log` (51,775 lines,
sha256 `2e1b39a5915412f8e374e03dc64976e11d2232d831be29abc3ab3e9c3e914660`).
Impl pin `kernel/tests/r01a-host/src/r_w25_acpi_poweroff.rs`
(9 tests). Impl production delta (merge first-parent diff
`deaf14cb5..fe7cd1483`): `vmm_smoke/src/boot/acpi.rs`,
`vmm_smoke/src/linux_leg.rs`,
`tools/linux-guest/src/w25-poweroff-init.c`,
`tools/linux-guest/pack-w25-poweroff-initramfs.sh`,
`init/src/loader.rs` (stage_span re-aim only) -- zero
`kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke` sources, and the v6.6 guest kernel
sources the guest actually ran (Alpine `6.6.14-0-virt` on every
carrier, banner :8132/:8123/:8131). Kernel paths were checked
against `kernel/reboot.c`, `arch/x86/kernel/reboot.c`,
`drivers/acpi/sleep.c`, and `drivers/acpi/acpica/hwesleep.c` at
v6.6 -- never the lane doc's own narration. Every logged line
quoted here was extracted from the committed log bytes.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 4 notes

Every substantive claim re-derives SOUND end to end, including
all four refutation targets (below). The pre-door baseline is
real (`kernel_can_power_off()` empty -> the literal
`cmd = LINUX_REBOOT_CMD_HALT` rewrite -> `kernel_halt`'s
`System halted` printk -> bounded one-halt park, zero PM-reg
IO), the `\_S5_` package is byte-exact guest-side, the ACPICA
sequence is verbatim-correct for v6.6 (WAK_STS clear `v=0x80`
on SLEEP_STATUS, then one byte `0x34 = (5<<2)|SLP_EN` on
SLEEP_CONTROL), `s5_exits=8917` is a clean park at the door
exit -- not an unbounded halt storm (`halt_entries=0` vs the
baseline's `halt_entries=1`; the reboot syscall frame is
`seen=1 done=0`, never returned), and every census field has a
real counter and print site. The space=0 defect is bisected
honestly (registered S5 -> door byte to guest RAM -> zero arm
hits -> `do_exit`->panic; direct ioperm door fires the arm
end-to-end).

The four findings are narration/record class: two authored
comments name WAK_STS at `bit0` where ACPICA's constant and
the guest's own write are `0x80` (bit 7); the .gitignore
comment describes a legacy PM1a door at 0xB004 that the same
lane commit did not ship (extended door 0xB008); the doc's
"same persona" baseline gloss overstates (earlier revision,
no dump code); and the two diag carriers lack committed
`.cmd.txt` run headers. None of them touch the SOUND verdict
on any claim.

## Per-claim re-derivation

### (a) pre-door baseline: POWER_OFF aliases to kernel_halt, zero PM-reg IO -- VERIFIED

- v6.6 `__do_sys_reboot` (`kernel/reboot.c`):
  `if ((cmd == LINUX_REBOOT_CMD_POWER_OFF) && !kernel_can_power_off())
    cmd = LINUX_REBOOT_CMD_HALT;` -- the alias is a literal cmd
  rewrite; `case LINUX_REBOOT_CMD_HALT: kernel_halt();` then
  `do_exit(0)`. `kernel_halt` prints `pr_emerg("System halted\n")`
  then `machine_halt()` never returns. `kernel_can_power_off()`
  is `!power_off_handler_list empty || pm_power_off` -- on this
  model no S5 -> `acpi_power_off` never registers -> empty.
- Baseline log: `w25 poweroff req` :31296 ->
  `reboot: System halted` :31751 -> `w4 guest halt after
  exits=5396` :33208 -> `w4 run done: exits=5396
  guest_bytes=1086 unsupported_msrs=0` :33494 ->
  `w15 done: halt_entries=1 ... park_polls=2048` :33511 (the
  one `hlt` the parked CPU took) -> `w17r done: reqs=0 kbd=0
  cf9=0 triple=0 commit=0` :33526 + `w21cf9 done: d60=0 krd=0
  kwr=0 f92=0 crd=0 cwr=0` :33529 (no reset-door writes either)
  -> `w18 nr=169 seen=1 done=0` :33532 (the reboot syscall
  never returned) -> clean `exiting; teardown via
  SYS_PROCESS_EXIT` :33538.
- Zero `w25 slp`/`w25 s5`/`w25 done:` lines in the entire
  baseline -- the arms did not exist; "zero PM-reg IO" is
  literally true of the run, and the no-`\_S5_` state is
  transitively proven by the HALT alias being taken.

### (b) `\_S5_` package: advertised bytes == in-guest tail bytes -- VERIFIED byte-exact

- `vmm_smoke/src/boot/acpi.rs` grows `DSDT_AML` 155 -> 168
  appending `08 5C 5F 53 35 5F 12 06 02 0A 05 0A 00`.
  Decodes as NameOp `0x08` + NameString `\_S5_` + PackageOp
  `0x12` + PkgLength `0x06` (covers its own byte + NumElements
  `0x02` + ByteConst `0x0A 0x05` + ByteConst `0x0A 0x00`) =
  `Package { 0x05, 0x00 }` -> type_a=5, type_b=0. Appended
  outside the `\_SB_` ScopeOp -> root scope, matching the doc.
- Persona dump `w25 dsdt tail=` :46047 emits the same 13 bytes
  verbatim (one 8-hex-digit field per byte: `00000008 0000005c
  0000005f 00000053 00000035 0000005f 00000012 00000006
  00000002 0000000a 00000005 0000000a 00000000`).
- Guest-side resolution proven: `ACPI: PM: (supports S0 S5)`
  surfaced by the persona's SYS_syslog scan (`w25 kmsg:`
  :47894). Per `acpi_sleep_state_supported`
  (`drivers/acpi/sleep.c`): `\_S5_` must resolve AND, on
  reduced hardware, both `sleep_control.address` and
  `sleep_status.address` must be nonzero -- the space_id byte
  is NOT inspected (why the space=0 revision still registered;
  the doc/sidecar name this correctly).

### (c) the ACPICA sequence -- VERIFIED verbatim against v6.6 hwesleep.c

`acpi_hw_extended_sleep(u8 sleep_state)` at v6.6:
1. nonzero-address check on both GAS fields;
2. `acpi_write((u64)ACPI_X_WAKE_STATUS, &FADT.sleep_status)` --
   `ACPI_X_WAKE_STATUS = 0x80`;
3. `sleep_control = ((acpi_gbl_sleep_type_a << 2) & 0x1C) |
   0x20` -- literally `\_S5_`'s type_a through the door byte
   (the ACPICA comment: "We only use the first value returned
   by the \_Sx method");
4. `acpi_os_enter_sleep()` hook, then
   `acpi_write(sleep_control, &FADT.sleep_control)`;
5. the post-door poll `while (!(sleep_status & WAK_STS))`.

Canonical carrier, in order:
- `w25 poweroff req` :31304; `w25 facp fl=00100000
  evt=0000b000 cnt=0000b004 sctl=000000000000b008
  ssts=000000000000b00c` :37158 (HW_REDUCED bit 20 kept, the
  legacy PM1a pair still advertised, the extended pair at
  0xB008/0xB00C); `w25 dsdt tail=` :46047; `supports S0 S5`
  :47894;
- `reboot: Power down` :51146 -- `kernel_power_off`'s
  `pr_emerg("Power down\n")`, i.e. the full chain ran:
  `kernel_power_off -> do_kernel_power_off_prepare ->
  machine_power_off -> native_machine_power_off ->
  do_kernel_power_off -> acpi_power_off ->
  acpi_enter_sleep_state(S5) -> acpi_hw_extended_sleep`. The
  doc's named chain is verbatim-correct for v6.6
  (`native_machine_power_off` does `machine_shutdown()` +
  `do_kernel_power_off()` + `tboot_shutdown` -- and RETURNS if
  the sys-off handler returns, which is what let the space=0
  defect reach `do_exit`).
- `w25 slp sts wr v=0x80 @exits=8916` :52603 -- the
  WAK_STS-clear write, ACPICA's `0x80` constant exactly; the
  companion `w25 slp ctl wr v=0x0 @exits=8916` :52604 is the
  arm's non-door budget print of the still-clear ctl latch
  while the status write walks the window (the doc's gloss is
  accurate: the else-branch prints `v=<latch>`).
- `w25 s5 door wr v=0x34 typ=5 @exits=8917` :52610 --
  `0x34 = (5<<2)|0x20` = SLP_TYP 5 | SLP_EN, the extended-door
  contract `((type_a<<2)&0x1C)|0x20` byte-for-byte.
- The v=0x80 status write additionally proves the door is
  kernel-driven, not persona-driven: ACPICA clears with its
  `ACPI_X_WAKE_STATUS` constant, while the direct-door persona
  in diag4 wrote `v=0x1` (:51716) -- different values, kernel
  signature on the canonical.

### (d) s5_exits=8917: a clean park at the door, not an unbounded halt -- VERIFIED

- Model: inside the SLP_EN-latched window-write branch,
  `if w25_slp_typ == 5 { w25_s5_exits = exits; }`; the consumer
  loop breaks `if w25_s5_exits != u64::MAX` after the exit
  completes -- the vCPU is never re-entered into the guest's
  post-door WAK_STS poll (which would otherwise spin on the
  always-0 status read).
- Canonical: door exit :52610 is the run's LAST exit --
  `w4 run done: exits=8917 guest_bytes=1529
  unsupported_msrs=0` :52611; `w15 done: halt_entries=0`
  :52628 (no halt entry at all -- vs baseline
  `halt_entries=1`); `w18 nr=169 seen=1 done=0` :52651 (the
  reboot syscall never returned); `w25 done: evt_w=0 evt_r=0
  cnt_w=0 cnt_r=0 xslp_w=2 xslp_r=0 slp_en=1 slp_typ=5
  s5_exits=8917` :52647; `exiting; teardown via
  SYS_PROCESS_EXIT` :52657. Bounded and clean.

### (e) census fields vs print sites -- VERIFIED, none fabricated

All nine fields have a real counter/latch and a print site in
`linux_leg.rs` (:15923.. tail): `evt_w`/`evt_r`/`cnt_w`/`cnt_r`
from the legacy PM1a arms (all 0 in canonical -- the reduced
guest never drives them, consistent with the "honest
bound-name latches" claim); `xslp_w`/`xslp_r` count window
accesses (2 writes: the STS clear + the CTL door; 0 reads --
the post-door poll never ran); `slp_en` counts EN-latched
control writes across both arms (1); `slp_typ` is the last
decoded type (5); `s5_exits` prints `none` on the `u64::MAX`
sentinel. The census is honest.

### (f) persona + `reboot(RB_POWER_OFF)` == `poweroff -f`'s syscall -- VERIFIED

- `tools/linux-guest/src/w25-poweroff-init.c`: static /init;
  `ioperm(0x3f8,8,1)`+`outb` com1 marker path (survives console
  teardown); FACP/DSDT byte dumps; SYS_syslog kmsg scan;
  `sync()`; `reboot(RB_POWER_OFF)`; miss marker on nonzero
  return; `for(;;) pause()` park.
- The w18 syscall frame is literal proof:
  `w18 new nr=169 ip=0x448647 di=0xfee1dead si=0x28121969
  dx=0x4321fedc` :50789 -- `nr=169` = reboot, `di`/`si` =
  MAGIC1/MAGIC2, `dx=0x4321fedc` = `LINUX_REBOOT_CMD_POWER_OFF`
  = glibc `RB_POWER_OFF` -- the identical syscall busybox
  `poweroff -f` issues. `nr=103` (SYS_syslog) `seen=1 done=1`
  :52650 confirms the kmsg scan ran.
- `w18 live nr=169 ... ax=0xffffffffffffffda hits=364` :52655
  is the still-in-flight syscall at census time (`done=0`).

### (g) the space=0 bisect -- VERIFIED, mechanism complete

- `diag4-s5-supported` (space_id=0): S5 registers
  (`supports S0 S5` :47902 -- `acpi_sleep_state_supported`
  only checks `.address` nonzero), `reboot: Power down`
  :51154 -- then the door byte goes to guest RAM at the memory
  GAS, zero IO exit: ZERO `w25 slp`/`w25 s5` lines in all
  69,158 lines. The sys-off handler "succeeds" (its WAK_STS
  poll reads back the `0x80` just written to RAM) ->
  `native_machine_power_off`/`kernel_power_off` return ->
  `do_exit(0)` -> `Kernel panic - not syncing: Attempted to
  kill init! exitcode=0x00000000` :53514, trace `do_exit+0x949/
  0xac0` :56252 -> `__do_sys_reboot+0x1e9/0x230` :56725,
  userspace `RIP: 0033:0x448647` :58134 -- the same reboot
  call-site IP the canonical w18 frame records. Panic ->
  reboot -> the second boot replays the panic (w9 logbuf
  replay garble :67715+) -> harvested.
- `diag4-direct-door-ok`: the persona drives the door itself
  -- `w25 direct door wr` :51649 -> `w25 slp sts wr v=0x1`
  :51716 + `w25 slp ctl wr v=0x0` :51717 -> `w25 s5 door wr
  v=0x34 typ=5 @exits=8724` :51729 -> `w25 done: ... xslp_w=2
  slp_en=1 slp_typ=5 s5_exits=8724` :51766 -> clean teardown
  :51775. The arm fires end-to-end with the space=0 FADT --
  the model was correct; only the GAS space byte was the
  defect. `space_id=1` (SYSTEM_IO) lands the canonical.

## Refutation pass -- all four targets survive

1. **Is the SLP_TYP decode spec-faithful (HW_REDUCED
   sleep_control_reg semantics vs the PM1a split)?** Yes.
   Extended SLEEP_CONTROL: SLP_TYP at bits [4:2], SLP_EN at
   bit 5 -- ACPICA `ACPI_X_SLEEP_TYPE_POSITION=2`,
   `MASK=0x1C`, `ENABLE=0x20`; the model decodes
   `(ctl>>2)&0x7` / `ctl&0x20`. Legacy PM1_CNT: SLP_TYP at
   [12:10], SLP_EN at bit 13; the model decodes
   `(cnt>>10)&0x7` / `cnt&0x2000`. Both match spec + ACPICA.
2. **Does the model park at typ==5 for ANY SLP_EN write, or
   gate correctly?** Gated. The door print + decode run on
   every EN-latched window write, but the park commits only
   inside `if w25_slp_typ == 5`. An EN write with typ!=5
   prints and does not park (the guest would then stall in its
   own WAK_STS poll -- an honest unmodeled bound, not a false
   park).
3. **Is 'same syscall as poweroff -f' true (RB_POWER_OFF)?**
   Yes -- `dx=0x4321fedc` on the wire :50789 is
   `LINUX_REBOOT_CMD_POWER_OFF` == `RB_POWER_OFF`; busybox
   `poweroff -f` issues `reboot(RB_POWER_OFF)`. MAGIC1/MAGIC2
   in `di`/`si` verbatim.
4. **Any fabricated census field?** None -- all nine fields
   have real counters and print sites; `none` names the
   never-reached sentinel honestly.

## Checked and waived (not findings)

- The doc/TRACK-U stage_span literals (demand 132, band
  3888..4020) are stale at the merged tip (the union
  re-measured 113 PT_LOAD + 16 stack + DDENV = 130, band
  3888..4018) -- but the drift is disclosed verbatim in the
  loader re-aim comment block (`init/src/loader.rs` merge
  note), the lane sidecar's PAIRED ATTRIBUTION, and the pin
  comment; union re-measure drift is the documented norm.
  Waived.
- The doc's "panic->reboot loop" names the mechanism; the
  committed diag log carries exactly one panic->reboot cycle
  (panic :53514, end-panic marker :67164, replayed banner and
  logbuf :67715+). The loop continuation is deterministic
  re-execution of the same /init (same persona -> same RAM
  door -> same `do_exit`) rather than a second logged cycle.
  Waived.
- `[ACPI] PM timer descriptor frozen space=SystemIo
  addr=0xb008` :113 is QEMU's own PIIX4 PM_TMR on the host
  plane, unrelated to the guest's modeled IO window -- a
  cosmetic address overlap only. Waived.
- The EN check reads the LATCHED ctl per window write, so a
  post-door STS write would re-fire the door print and
  re-stamp `s5_exits`; unreachable in the shipped flow -- the
  leg parks at the door exit and never re-enters. Waived.
- `slp_en` is one counter shared by both arms (doc: "the
  SLP_EN-bearing write count") -- honest; canonical exercised
  only the extended door. Waived.
- `slp_typ` is the last-decoded type, not a count -- matches
  the census print. Waived.
- The persona's FADT dump prints the GAS addresses but not the
  space byte, so "byte-exact in-guest" covers the dumped
  fields; the space byte is proven functionally -- diag4 shows
  space=0 demonstrably sinks the door into RAM, and the
  canonical door firing is the stronger proof. Waived.
- `xslp_r=0` is consistent: the post-door WAK_STS poll never
  ran because the leg parks before re-entry. Waived.
- The baseline's garbled banner/kmsg tail (:33397+) is the
  `kmsg_dump(KMSG_DUMP_SHUTDOWN)` console replay on the halt
  path -- no panic markers exist in the baseline. Waived.

## Findings census

**0 critical / 0 major / 0 minor / 4 notes.**

- **F-W25PO-REV-1 (n)**: `vmm_smoke/src/linux_leg.rs` authored
  comments name `WAK_STS at bit0` on SLEEP_STATUS twice (the
  const block "SLEEP_STATUS @0xB00C (8-bit, WAK_STS at bit0,
  write-1-to-clear)" and the arm comment "(bit0, write-1-to-
  clear -- the latch stays 0, silicon-style)"). ACPICA's
  `ACPI_X_WAKE_STATUS` is `0x80` -- bit 7 -- and the guest's
  own clear write on the carrier is literally `v=0x80`. The
  bit index is spec-wrong in the committed comment; the model
  never decodes the position (W1C latch-stays-0), so the
  defect is comment-only. FIXED: the comments name bit 7 /
  `0x80`.
- **F-W25PO-REV-2 (n)**: the `.gitignore` comment block for
  `kernel/logs/w25-acpi-poweroff/` describes the door as
  "`acpi_hw_legacy_sleep` SLP_TYP|SLP_EN door write at PM1a_CNT
  0xB004" -- but the shipped design is
  `acpi_hw_extended_sleep` on `SLEEP_CONTROL` 0xB008, and the
  comment was committed in the same lane commit (`0c7f96904`)
  whose title says "extended-sleep GAS door". A stale
  mechanism description in authored bytes. FIXED: the comment
  names the extended door (0xB008).
- **F-W25PO-REV-3 (n)**: the doc's "(same persona, no `\_S5_`
  object, ...)" gloss on the pre-door baseline overstates:
  the baseline ran an earlier persona revision -- it emits
  `w25 poweroff req` and calls `reboot(RB_POWER_OFF)` but has
  none of the FACP/DSDT/kmsg dump code (zero dump lines in the
  baseline log; `guest_bytes=1086` vs canonical `1529`). Same
  poweroff driver core; not the same binary. FIXED: the doc
  names the earlier-revision persona.
- **F-W25PO-REV-4 (n)**: the two bisection carriers
  (`diag4-s5-supported` 69,158 lines sha256 `4ead0f0b..`,
  `diag4-direct-door-ok` 51,775 lines sha256 `2e1b39a5..`) are
  committed evidence with no `.cmd.txt` run headers -- their
  sha256s cannot be cross-verified the way baseline2 and the
  canonical carrier are (the F-W24BG3-REV-2 precedent). FIXED:
  commit both `.cmd.txt` siblings or record the shas in the
  lane doc.

## Defect pins (expected-red until corr-w25-acpi-poweroff)

- `defect_n_w25po_rev1_wak_sts_bit_index`
- `defect_n_w25po_rev2_gitignore_legacy_door`
- `defect_n_w25po_rev3_same_persona_revision`
- `defect_n_w25po_rev4_diag_cmdtxt_missing`
