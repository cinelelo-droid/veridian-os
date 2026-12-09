# Lane 6 — Boot runbook + F-BH2-5 disposition (QEMU pending, UNVALIDATED BY BOOT)

Date: 2026-12-09. Lane: 6 (Platform & Boot Reliability), Wave 2.
Branch: `orch/lane6-boot2`. Tip: `ee39aafe3` (`solo-integration`).
PATH B: `qemu-system-x86_64` is NOT installed on this machine
(`command -v` empty; no `/usr/bin/qemu*`); `/usr/share/OVMF` and
`/usr/share/qemu` are absent. `/dev/kvm` exists and is usable
(a `KVM_CREATE_VM` ioctl succeeds). Nothing below was boot-validated:
no QEMU run was possible, and per lane rules no results are invented.

## 1. F-BH2-5 disposition on the current tip: still OPEN

Wave-1 definition (`c1c46da6:docs/tracku/AUDIT_FINDINGS.md`):
`MemoryRegionKind::BootloaderReclaimable` is never reclaimed —
`collect_reservations` pushes every non-`Usable` region as a reservation
and no later pass imports `BOOT_SERVICES_*` pages; the whole reclaimable
class is withheld for the kernel's lifetime (MiB-scale, bounded by
firmware BS usage). Site then: `kernel/src/mm/pmm.rs:451-458`,
`shared/src/boot_info.rs:39,125`.

Current-tip code walk (all refs are `ee39aafe3`):

- Producer: `bootloader/src/main.rs:260-270` converts
  `MemoryType::BOOT_SERVICES_CODE | BOOT_SERVICES_DATA` to
  `MemoryRegionKind::BootloaderReclaimable` in the handoff map.
  The mapping itself is correct per the UEFI spec (post-`ExitBootServices`
  these pages are free firmware memory).
- Consumer: `kernel/src/mm/pmm.rs:213-222` pushes EVERY non-`Usable`
  map region into the permanent reservation set, and `pmm.rs:234-236`
  only adds `Usable` regions to the free lists. There is no second pass
  that frees `BootloaderReclaimable` (or `AcpiReclaimable`) after init.
- `kernel/src/mm/mod.rs:277-288` (`calculate_total_physical`) counts
  reclaimable regions for direct-map sizing only; it does not free them.
- The S7a explicit-reservation mechanism (`bootloader/src/main.rs:47-63`,
  drained at `main.rs:212-223`; consumed at `kernel/src/mm/mod.rs:100-125`)
  already tracks every kernel-owned allocation inside those pages
  (kernel window, stack, initrd/initramfs, BootInfo frame, 9 page-table
  frames max vs 24 stash slots, exit-map buffer — worst case ~15/24 slots,
  bounded OK), so a future reclaim pass could free BS pages minus
  `reserved_ranges`. No such pass exists today.

Disposition: F-BH2-5 remains OPEN on `ee39aafe3`. Impact is bounded
waste (firmware BS footprint, MiB-scale), not corruption: the pages are
withheld, never double-allocated (`verify_reservations`,
`kernel/src/mm/pmm.rs:339-361`). A fix must add a post-init reclaim
that frees `BootloaderReclaimable` ranges excluding `reserved_ranges`,
plus a host regression test proving no free frame intersects a reserved
range after reclaim. Lane 6 did NOT implement it here (no QEMU to
regress-test); suggested as the next Lane 6 task.

## 2. Static validation of the boot-runner chain (host-only)

Both scripts pass `bash -n`. `shellcheck` is not installed; the review
below is manual against the current tip.

- `tools/run-r02bi3ar2-kvm.sh` (314 lines): arg parsing covers
  `--features/--smp/--repeat/--timeout/--memory/--log/--esp/--run-root/
  --skip-build/--release/--show-display`. Hard gates at lines 76-88:
  requires `cargo`, `rustc`, `qemu-system-x86_64`, `timeout`, `tar`,
  `python3`, `uname`, `lscpu`, `uptime`, plus `/dev/kvm` readable/writable
  and `svm` in `/proc/cpuinfo`. There is NO TCG fallback: KVM denial is
  fatal (`die`), so the task's "TCG fallback if KVM denied" entry must be
  a manual command (see §3), not a runner flag.
- ESP layout built at lines 185-189 matches the bootloader contract
  (`bootloader/src/main.rs:28-34`): `EFI/BOOT/BOOTX64.EFI`,
  `EFI/veridian/kernel.bin`, `init.elf`, `initramfs.tar`. Kernel feature
  default `r02b-i3ar2-linearizable` exists (`kernel/Cargo.toml:119`).
  Toolchain present: `rustc 1.100.0-nightly (2026-09-01)`.
- OVMF search order (`find_ovmf_args`, lines 195-223):
  `/usr/share/OVMF/OVMF_CODE_4M.fd` → `OVMF_CODE.fd` (pflash pair),
  else `/usr/share/ovmf/OVMF.fd` → `/usr/share/qemu/OVMF.fd` →
  `target/ovmf/OVMF.fd` (`-bios`). NONE of these paths exist on this
  machine today; installing `ovmf` (or staging `target/ovmf/OVMF.fd`)
  is a precondition in §3.
- `tools/phase2_boot_run.sh` (140 lines): `run` and `finalize` modes
  verified; the `--smp 1` green gate (lines 53-56) greps for three
  markers that all exist in the current kernel source:
  `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets`
  (`kernel/src/main.rs:567`), `[R02BI3AF0] BSP-only before INIT`
  (`kernel/src/main.rs:368`), `[R02BI1] topology frozen ...`
  (`kernel/src/main.rs:583`). The `verify-r02bi3ar2-log.sh` helper it
  calls at line 108 exists (`tools/verify-r02bi3ar2-log.sh`). Sidecar
  contract (`iter1_exit_status=124`, timeout-expected idle) is consistent
  with the runner's `timeout --foreground` semantics (line 283).

## 3. Exact commands once QEMU lands (runbook)

```sh
# 0. Preconditions (Debian/Ubuntu):
sudo apt install qemu-system-x86 ovmf
command -v qemu-system-x86_64 && ls /usr/share/OVMF/ && test -r /dev/kvm && test -w /dev/kvm
# 1. From a clean checkout of this branch at ee39aafe3 (or its successor):
cd /home/leonardo/wt/lane6
# 2. Canonical documented entry, smp 1 (Lane 6 Wave-2 PATH A entry):
tools/phase2_boot_run.sh run --smp 1 --run-id <cell>-<runNN> --out <DIR>
# Expected: GREEN smp=1; log <DIR>/logs/r02bi3ar2-smp1.log contains the
# three markers from §2; sidecar shows iter1_exit_status=124 (timeout-idle).
# 3. Bare-runner equivalent (same profile the wrapper invokes):
tools/run-r02bi3ar2-kvm.sh --run-root <DIR> --smp 1
# 4. If KVM is denied on the future host (no TCG flag in the runner),
# manual TCG fallback with the already-staged ESP (adjust OVMF paths):
qemu-system-x86_64 -accel tcg -cpu max -machine q35 -m 256M -smp 1 \
  -serial stdio -no-reboot -no-shutdown \
  -drive format=raw,file=fat:rw:<DIR>/esp \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=<DIR>/ovmf/OVMF_VARS-r02bi3ar2.fd \
  -display none
# 5. smp 2/4 campaign (wrapper adds verifier artifacts):
tools/phase2_boot_run.sh run --smp 2 --run-id <cell>-<runNN> --out <DIR>
```

Capture the FULL log to a file in the worktree and report BOOTED
(quote the §2 markers) or the exact failure (last 30 lines + diagnosis).
Rerun shopping on a RED run is forbidden (C-1): investigate instead.

## 4. Top boot-reliability risks (with file:line evidence)

1. F-BH2-5 reclaim gap (this record, §1): `kernel/src/mm/pmm.rs:213-236`
   withholds all `BootloaderReclaimable` forever; waste is MiB-scale and
   grows with firmware BS usage. Fix needs a reclaim pass + host test.
2. F-BH2-3 / A-BOOT-1-3 W+X boot pagetables adopted as kernel CR3:
   `bootloader/src/paging.rs:66-70,82-83` marks huge pages
   PRESENT|WRITABLE with no NX; `kernel/src/mm/vmm.rs:264`
   (`init_from_current`) adopts that PML4. Still OPEN per AGENTS.md;
   out of Lane 6 Wave-2 scope but the highest-severity adjacent boot risk.
3. Runner KVM-only + OVMF-path assumptions: `tools/run-r02bi3ar2-kvm.sh:86-88`
   fatal on KVM denial; OVMF candidates at lines 205-216 all absent here.
   First future run must budget for `apt install qemu-system-x86 ovmf`.
4. Sidecar `backend=WSL2-KVM` string is hardcoded
   (`tools/run-r02bi3ar2-kvm.sh:266`); on this bare-metal AMD host the
   record must say KVM/bare-metal, or backend provenance is mislabeled.
5. `phase2_boot_run.sh:44` bakes `mem=256M` and `ovmf=4M` into the env
   string while the runner defaults (`--memory`, OVMF search order) can
   diverge silently; keep flags explicit on every evidence run.
