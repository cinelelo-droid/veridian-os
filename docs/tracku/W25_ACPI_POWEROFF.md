# w25-acpi-poweroff -- guest orderly shutdown proved e2e

Successor lane dispatched on `feat/w25-acpi-poweroff` off
`wave1/integration` (tip `18c2f7f27`). Goal: prove the guest's
`poweroff` composes end to end -- `reboot(LINUX_REBOOT_CMD_POWER_OFF)`
-> `kernel_power_off` -> `do_kernel_power_off_prepare` ->
`machine_power_off` -> `do_kernel_power_off` -> `acpi_power_off`
-> the ACPI S5 transition (the `(SLP_TYP<<2)|SLP_EN` byte into the
FADT's `sleep_control_reg` per the tables the model emits) -> a
clean vCPU park + teardown census, never an unbounded halt storm.
The reset doors are already proven (kbd 0x64, cf9 0xCF9, the
triple-fault cascade); POWEROFF was never exercised because the
model's FADT advertised no S5 object the guest could reach. All
work is vmm_smoke + tools-side; zero kernel/src + shared bytes.

## Measurement first: which door the guest actually reaches

The pre-door baseline carrier (same persona, no `\_S5_` object,
no sleep arms -- `baseline2-pre-door.host-smp1-m768.log`) records
the guest's answer verbatim:

```
[guest] veridian-ldd guest: w25 poweroff req
[guest] [   46.515865] reboot: System halted
[vmm_smoke] w4 guest halt after exits=5396
[vmm_smoke] w4 run done: exits=5396 guest_bytes=1086 unsupported_msrs=0
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

The kernel walked `reboot(POWER_OFF)` into `kernel_halt` --
`__do_sys_reboot` falls through to `kernel_halt` when
`kernel_can_power_off()` is empty (kernel/reboot.c), and it is
empty because `acpi_power_off` only registers when
`acpi_sleep_state_supported(ACPI_STATE_S5)` holds
(drivers/acpi/sleep.c). No PM1a write, no cf9, no kbd pulse --
the door-less run parks on the leg's halt bound.

## Mechanism (the path the kernel actually drives)

This guest is an honest HW_REDUCED platform (no PIC/PIT timer
route -- clearing flag bit 20 panics the kernel in check_timer's
IO-APIC setup, proven by carrier run). A reduced FADT gets its S5
path through the V5 **extended-sleep registers**, not the legacy
PM1_CNT door: `acpi_hw_extended_sleep` writes
`ACPI_X_WAKE_STATUS` (0x80) to `sleep_status_reg`, runs the OSL
hook, then writes one byte `(slp_typ<<2)|SLP_EN(1<<5)` to
`sleep_control_reg` -- the door.

Tables side (`vmm_smoke/src/boot/acpi.rs`):

- FADT flags bit 20 (HW_REDUCED) stays **set** (flags word
  0x00100000) -- honest for the no-PIC VM.
- Legacy PM1a fields still advertised (EVT 0xB000 len 4, CNT
  0xB004 len 2) -- harmless bound-name surface; a reduced guest
  never drives them.
- `sleep_control_reg` GAS @244 -> port 0xB008,
  `sleep_status_reg` GAS @256 -> port 0xB00C: 8-bit, byte-access,
  space_id=SYSTEM_IO (space 1). **space 0 is SYSTEM_MEMORY** --
  an earlier revision emitted 0, which made ACPICA write the door
  byte to guest RAM at 0xB008: no IO exit, zero arm hits, the
  guest fell into the do_exit->panic loop. The diag runs
  (`diag4-s5-supported`/`diag4-direct-door-ok` logs) bisected it:
  `supports S0 S5` in kmsg
  proved the handler registered while a direct ioperm door write
  from the persona proved the arm fired; the only remaining
  failure was the GAS space byte.
- DSDT grows a hand-encoded root-scope `\_S5_` package --
  `Name (\_S5_, Package (0x02) { 0x05, 0x00 })`, 13 bytes,
  155 -> 168 total -- so `acpi_get_sleep_type_data` reads
  type_a=5; without it the poweroff handler never registers.

Model side (`vmm_smoke/src/linux_leg.rs`):

- Extended-sleep window `0xB008..0xB010`: byte-lane decode
  latching `w25_xslp_ctl` on SLEEP_CONTROL writes; SLEEP_STATUS
  writes are write-to-clear (the latch stays 0, silicon-style)
  and print under `W25_PM_LOG_BUDGET=16`. Reads serve the ctl
  latch / 0 / 0xff.
- Every control write with SLP_EN set decodes and prints
  `w25 s5 door wr v=.. typ=.. @exits=..` unconditionally; at
  `typ == 5` the leg commits the park (`w25_s5_exits = exits`)
  and breaks the consumer loop after the exit returns -- on
  silicon the S5 write powers the machine off mid-instruction,
  so the leg does not re-enter the vCPU; the guest's post-door
  WAK_STS poll never runs.
- The legacy PM1a arms stay (EVT `0xB000..0xB004` two u16
  halves, CNT `0xB004..0xB006` with the SLP_TYP<<10|SLP_EN<<13
  decode + same park commit) as honest bound-name latches --
  the canonical census reads `evt_w=0 cnt_w=0`.
- Tail census `w25 done: evt_w=.. evt_r=.. cnt_w=.. cnt_r=..
  xslp_w=.. xslp_r=.. slp_en=.. slp_typ=.. s5_exits=..` --
  `none` names a guest that never reached the door.

Guest persona (`tools/linux-guest/src/w25-poweroff-init.c`,
packed by `pack-w25-poweroff-initramfs.sh`):

- A tiny static /init (no busybox): `veridian-ldd guest: w25
  poweroff req` on COM1 via ioperm+outb (survives console
  teardown), a guest-side FADT/DSDT byte dump (`w25 facp
  fl=.. evt=.. cnt=.. sctl=.. ssts=..`, `w25 dsdt tail=..`)
  proving the advertised bytes byte-exact in-guest, a
  `SYS_syslog` ring-buffer scan (`w25 kmsg: ..`) surfacing the
  loglevel-suppressed `ACPI: PM: (supports S0 S5)` registration
  line, sync(), then `reboot(RB_POWER_OFF)` -- the identical
  syscall busybox `poweroff -f` issues. A refused call marks
  the miss; then pid-1 parks.

Loader side: `init/src/loader.rs` stage_span re-aim only --
re-measured demand on the built ELF (readelf PT_LOAD page-span +
16 stack + DDENV): **132**, band `3888..4020` inside the fence
headroom.

## Evidence (verbatim, canonical carrier)

```
[guest] veridian-ldd guest: w25 poweroff req
[guest] veridian-ldd guest: w25 facp fl=00100000 evt=0000b000 cnt=0000b004 sctl=000000000000b008 ssts=000000000000b00c
[guest] veridian-ldd guest: w25 dsdt tail=.. (\_S5_{5,0} bytes)
[guest] veridian-ldd guest: w25 kmsg: <6>[..] ACPI: PM: (supports S0 S5)
[vmm_smoke] w25 slp sts wr v=0x80 @exits=8916
[vmm_smoke] w25 slp ctl wr v=0x0 @exits=8916
[vmm_smoke] w25 s5 door wr v=0x34 typ=5 @exits=8917
[vmm_smoke] w25 done: evt_w=0 evt_r=0 cnt_w=0 cnt_r=0 xslp_w=2 xslp_r=0 slp_en=1 slp_typ=5 s5_exits=8917
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

`v=0x80` on the status register is ACPICA's `ACPI_X_WAKE_STATUS`
clear; `v=0x34` on the control register is `(5<<2)|0x20` --
SLP_TYP 5, SLP_EN -- exactly `\_S5_`'s type_a through the door
byte. `slp ctl wr v=0x0` between them is the non-door budget
print showing the ctl latch still clear while the status write
walks the window. Field-by-field census asserts live in
`r_w25_acpi_poweroff.rs`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/
  Cargo.toml --lib r_w25_acpi_poweroff` -> see sidecar.
- `VMM_SMOKE_FEATURES=w22-virtio-console cargo build -p
  vmm_smoke --target x86_64-unknown-none --release` -> clean.
- `bash tools/check-abi-freeze.sh` -> PASS (see sidecar).
- Paired FAILED-diff vs base `18c2f7f27` -> see sidecar.
- `git diff` on kernel/src -> empty; US-ASCII authored lines.
