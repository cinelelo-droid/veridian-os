# Lane 4 (Linux Driver Domain Boot) — wave47 freeze summary

Branch `orch47/lane4`, base `b7e0cbf0c` (wave46 tip), frozen tip
`04331327a`. Status: **TESTED only**. The Linux guest has **never
booted to `/init`**; no Linux compatibility is claimed. Hardware/KVM
validation is **BLOCKED** on this host (no `/dev/kvm`; QEMU TCG does
not expose VMX/SVM to the guest, so the hypervisor smoke cannot run
under TCG). Every runtime statement below is code-read and host-pinned,
not guest-observed.

Diff vs base: 7 files, +854/−62. Production in
`kernel/src/arch/x86_64/linux_boot.rs`, `vmx.rs`, `svm.rs`; pins in
`kernel/tests/r01a-host/src/lane4_wave47_linux_pins.rs` (+ registration
in `lib.rs`, wave38 entry-pin update in `linux_boot_payload_tests.rs`);
blocker inventory in `docs/linux-boot-blockers-wave47.md`.

## Commits (4)

1. `23f0c71d8` — VMX Linux timer-wake parity + blocker inventory.
2. `f3ea5b5b9` — SVM onto shared `LinuxPicPitState`, full ICW1–ICW4.
3. `e16d2cf38` — first-unsupported + exit-budget reporting parity.
4. `04331327a` — Lane 8 ressalvas closed (ICW1 mask divergence
   documented, VMX PIT latch parity, stale-injection clear).

## What changed

### VMX timer wake (was the top code blocker)

SVM already woke a halted Linux guest by injecting IRQ0 on HLT exit
(IF=1, IRQ0 unmasked, PIT ch0 programmed); VMX stopped the guest
unconditionally on every HLT and tracked neither PIC1 vector base nor
PIT programming — on an Intel host the timer Linux waits for before
`/init` could never be delivered. Wave47 adds shared, host-testable
`LinuxPicPitState` in `linux_boot.rs`, VMX PIC/PIT tracking in
`emulate_linux_pio`, HLT inject + advance RIP + Resume when the wake
decision allows (Stop otherwise, as before), and clearing of the
VM-entry interruption-info field on every subsequent Linux exit so a
plain resume never re-delivers a stale vector.

### Shared PIC/PIT state machine

The SVM value heuristic for PIC1 data writes is deleted (masks such as
`0xf8`/`0x20`/`0x28` could be misread as a vector base). Both backends
feed the same `LinuxPicPitState`, which implements the real 8259
sequence: ICW1 arms ICW2 → ICW3 unless SNGL → ICW4 if IC4; data writes
are masks only after the sequence (Linux `init_8259A`'s ICW3/ICW4 would
previously have been read as masks on both backends). HLT wake on both
backends is the identical `timer_wake_vector(rflags)` decision.

### Reporting parity

Both backends log first-unsupported port/MSR/exit with rip,
reason/exitcode, qualification/exitinfo, port + direction + size
(string/rep IO included), MSR + RD/WR. Exit-budget exhaustion and the
`stopped:` line carry progress bits (`linux_progress_bits`:
UART/version/init/panic/HLT), counts, and first-unsupported fields, so
a serial capture alone distinguishes a slow boot from a stuck guest.
`ExitLimitReached` stays distinct from panic/init. Documented counting
asymmetry left unchanged (semantics): VMX stops before dispatching
exit 100,001; SVM dispatches exit 100,000 then stops.

### Lane 8 ressalvas — all closed (`04331327a`)

- **ICW1 mask reset:** code keeps fail-closed `0xff`; the Intel
  datasheet clears the IMR (`0x00`) on ICW1. Divergence is now
  documented consciously in code and pin: the mask's only consumer is
  the synthetic HLT wake, which must never fire mid-PIC-init, and
  Linux writes its real cached mask right after ICW4, so `0xff` costs
  nothing. Semantics unchanged and pinned.
- **VMX PIT latch parity:** VMX `PIT_CMD` channel-0 lo/hi now calls
  `pit_ch0_reset_latch()` exactly like SVM; cmd→lo→cmd→lo can no
  longer mark the timer programmed without a hi byte.
- **Stale-injection clear:** if the VM-entry intr-info vmwrite
  succeeds but `advance_guest_rip_by` fails, the field is cleared
  before Stop; a later plain resume cannot deliver a stale vector.

## Evidence (exact, as reported per task)

- r01a-host filtered `lane4_wave47` (+ `wave38_entry_if_clear` where
  noted): **4 → 6 passed / 0 failed** across tasks, final run
  `tools/run-r01a-host.sh -- lane4_wave47` **6 passed, 0 failed**,
  2361 filtered out (lane-local target, `CARGO_BUILD_JOBS=2`).
- `cargo check --manifest-path kernel/Cargo.toml --target
  x86_64-unknown-none --features
  hypervisor-linux-smoke,linux-guest-embedded-payload`: **rc=0** on
  every task (447–448 pre-existing warnings; embedded payload
  confirmed: bzImage 10,342,208 B, initramfs 817,664 B with static
  `/init`, no PT_INTERP).
- Full r01a suite not run by this lane (integrator gate). rustfmt:
  pin file formatted; `linux_boot.rs`/`vmx.rs`/`svm.rs` keep
  pre-existing format drift, not reformatted wholesale.
- Environment traps hit and worked around, for the integrator:
  shared `CARGO_TARGET_DIR` contaminated by build-std (E0152),
  `/tmp` 512 MiB tmpfs, rustup component conflicts under concurrent
  installs. Lane used lane-local target dirs (`target-host/`,
  `target-host2/`, untracked build artifacts, not committed).

## Next blockers (priority order, from the inventory)

1. **Execution environment — BLOCKED.** First real run needs a KVM
   host with nested VMX/SVM. Success criterion is the UART `/init`
   marker, not exit counts.
2. **Wake unvalidated** on either backend until that run.
3. **Fatal unknown exits/ports/MSRs** — first KVM run iterates from
   the first-unsupported reporting landed in task 3.
4. **100,000-exit budget** with unconditional IO exiting + serial
   console may expire before `/init`.
5. **No periodic timer** — wake only via HLT.
6. **Guest shape:** 1 vCPU, 128 MiB, no virtio in guest.

## Integrator notes

- `kernel/tests/r01a-host/src/lib.rs` registration overlaps other
  lanes (keep-both module registrations).
- Kernel ELF changes (linux_boot/vmx/svm); wave46 size pins do not
  carry over.
- Nothing here is BOOTED; do not claim Linux boot or compatibility
  from this lane. Native-line boot evidence is Lane 6's, separate.
