# Wave 47 Lane 6 — first real TCG boot on solo-integration line

Date: 2026-12-13. Base: `b7e0cbf0c`. Host: no `/dev/kvm`, QEMU 8.2.2,
OVMF 4M pflash, `-accel tcg -cpu max -machine q35 -m 256M -smp 1`.
Classification: **BOOTED** (bootloader + kernel + init spawn observed on
serial). Not INTERACTIVELY VALIDATED; init IPC bootstrap fails (below).

## Blockers found and fixed in lane

1. Runner hard-required KVM (`/dev/kvm` + vmx/svm, `-accel kvm -cpu host`).
   Fixed: accel derived via `detect_boot_accel`, TCG fallback `-cpu max`,
   sidecar records `accel=`/`cpu=` (`db1c26f7c`).
2. `tools/phase2_boot_run.sh` and `tools/run-r02bi3ar2-kvm.sh` were
   `100644` in git; harness execs the runner directly and died rc=2
   (`08bf1ba86`).
3. ELF loader `MAX_LOADED_PAGES = 512` rejected debug init
   (`[ELF] PT_LOAD segment too large (522 pages)`, segments total 1006
   pages) and spawn panicked at `kernel/src/loader/mod.rs:122`.
   Raised to 2048 (`4b95e14eb`).

## Evidence

- Canonical harness run (`--run-id lane6-wave47-run02`, 90 s profile):
  RED. Serial reached `[BOOT] Loading initrd...` only — 90 s is far too
  short for TCG FAT reads of kernel 7.5 MB + init 9.25 MB +
  initramfs 15.7 MB under host load. Log sha256
  `401ea2b04e36224bff3652f1107192061aeb349de8768520d55b24a4803018cc`.
- Same ESP, `--skip-build --timeout 300`: bootloader loaded kernel,
  initrd, initramfs; kernel booted through MM/ACPI/SMP freeze
  (`[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets`,
  `[R02BI3AF0] BSP-only before INIT`, topology frozen `BspOnly`),
  scheduler, syscall config, userland transition; then ELF cap panic
  (blocker 3). Log sha256
  `fd252e413c84608515e1979069f14ba3122780797ce624daec92c318c55102f2`.
- After blocker-3 fix, rebuild + `--timeout 300` (08:53–08:58 UTC):
  all three PT_LOAD segments loaded, telemetry/stacks/initramfs mapped,
  `[LOADER] Process spawned and scheduled`,
  `[SCHED] Scheduler started`, `[init-rx] receiver online`, then
  `[SYSCALL] SYS_RETYPE: Non-RAM/Reserved memory can only be retyped
  to normal kernel objects` and `[init-tx] endpoint retype failed`;
  guest idle until timeout (exit 124). Log
  `boot47-out3/logs/r02bi3ar2-smp1.log` (197 lines, 11491 B), sha256
  `705d51ef28265afc05752dfb6a4125b58565926927f26412c750073db1201be9`,
  sidecar `backend=LINUX-TCG accel=tcg cpu=max`.

## Next blocker (not fixed here; cap/init scope)

Bootstrap IPC endpoint retype is refused by
`is_address_in_usable_ram` (`kernel/src/cap/space.rs`): the bootstrap
Untyped comes from PMM (`create_root_cspace`), which includes reclaimed
bootloader frames, while the check consults BootInfo `Usable` regions
only. Do not weaken the check blindly — reconcile PMM allocation vs
BootInfo region kinds (Lane 3 / security review).

## Notes

- TCG first-boot profile needs a longer timeout (300 s worked; 90 s
  cannot). Canonical phase2 env string still pins `cpu=host` — left
  untouched deliberately; sidecar is truthful.
- Toolchain: `rustup target add x86_64-unknown-uefi` fails on this host
  (component conflicts: clippy/rust-src); bootloader builds anyway via
  repo `build-std` config with `RUSTUP_AUTO_INSTALL=0` and toolchain
  `bin/` first in PATH.
- Fixtures: `tools/test_first_boot_harness.sh` 63 passed, 0 failed.

## Update: SYS_RETYPE blocker fixed, init past bootstrap (run boot47-out4)

Fix `5c1e9428b`: untyped provenance recorded at mint (PMM = RAM,
slot20/framebuffer = device; device yields only IoMem, RAM never
yields IoMem) plus deny-wins RAM classification
(`ram_range_is_pmm_owned`: contained in Usable/BootloaderReclaimable,
no overlap with any other label or reserved_ranges/kernel image,
sub-1 MiB/overflow refused; AcpiReclaimable stays non-RAM). Same
predicate at SYS_VSPACE_MAP_FRAME. Slot20 selection skips
BootloaderReclaimable. Host pins: negative table + provenance census,
5 passed / 0 failed filtered.

TCG re-run 300 s (`--run-root boot47-out4 --smp 1 --timeout 300`,
accel=tcg cpu=max): serial 301 lines, sha256
`6477e29f2b81887b1f28ca849198ca0905c42fbdc0b11afec1045ebd58607af0`.
`[init-tx] bootstrap IPC endpoint ready` and
`[init-rx] bootstrap IPC endpoint ready` observed; no Non-RAM
refusal. Init proceeded through validation paths, spawned
llm_agent/registry/vision_agent, LLM KV/microtensor/f32/int4/SMP
validations passed, and was in `bench_256 matmul` when the 300 s
timeout (exit 124, timeout-idle after progress, not a pass) ended
the run. Registry lookup/reply errors and cross-root worker unmap
failure observed mid-boot are next blockers. Still BOOTED, not
INTERACTIVELY VALIDATED (no shell interaction observed).
