# Lane 6 (orch2) — Solo boot path + QEMU runbook at `4531a4be9` (BLOCKED: no QEMU)

Date: 2026-12-09. Lane 6 (Boot/QEMU reliability), worktree
`/home/leonardo/wt/lane6w8`, branch `orch2/lane6-boot`.
Base: `4531a4be95a496ee236563dc0734416b4dfc88a6` ("Merge orch/lane7-irqlife…",
the pinned `solo-integration` tip; dashboard pin `e99faceaa` is a docs-only
child of it). This record supersedes the boot sections of
`2026-12-09-boot-runbook-qemu-pending.md` (base `ee39aafe3`) where they
conflict; F-BH2-5 in particular changed disposition (see §4).

**Status: BLOCKED / NOT BOOT-VALIDATED.** No QEMU binary exists on this host
(§3), so nothing below was observed at runtime. No BOOTED or
INTERACTIVELY-VALIDATED claim is made for `4531a4be9` on this host.

## 1. Boot path trace (bootloader → kernel → init shell), as-built at the pin

### 1.1 Image build and ESP layout (`tools/run-r02bi3ar2-kvm.sh:117-193`)

The runner builds, into a per-run ESP directory:

- bootloader: `cargo build -p veridian-bootloader --target x86_64-unknown-uefi`
  → `EFI/BOOT/BOOTX64.EFI` (line 186);
- kernel: `cargo build -p veridian-kernel --target x86_64-unknown-none
  --features r02b-i3ar2-linearizable` (default, line 25; feature defined
  `kernel/Cargo.toml:119`), `llvm-objcopy -O binary` → `EFI/veridian/kernel.bin`
  (lines 177-187);
- init: `cargo build -p init --target x86_64-unknown-none` with
  `-Tinit/linker.ld --entry=_start` → `EFI/veridian/init.elf` (lines 136-188);
- registry / llm_agent / vision_agent + `dummy.safetensors`, tarred as
  `EFI/veridian/initramfs.tar` (lines 139-189).

### 1.2 Bootloader (`bootloader/src/main.rs`, `bootloader/src/paging.rs`)

UEFI entry `main` (`main.rs:65-300`):

1. Loads `\EFI\veridian\kernel.bin` bounded (`checked_file_len` + `read_exact`,
   lines 28, 334-400; empty/oversized refused), claims a contiguous kernel
   window (`KERNEL_PHYS_LOAD = 0x200000` at line 37, else any conventional
   region; `claim_kernel_window`, lines 302-332), copies the image.
2. Loads optional `init.elf` (initrd, lines 104-132) and `initramfs.tar`
   (lines 134-166) into firmware pages; absence only warns here — the kernel
   side decides (fail-closed idle if no initrd, §1.3 step 8).
3. GOP framebuffer (92-102), ACPI RSDP (168-172), 1 MiB kernel stack (174-182).
4. Page tables (`paging.rs:47-105`): identity map 0..4 GiB and the higher-half
   kernel window at `KERNEL_VIRT_BASE = 0xFFFF_FFFF_8000_0000` (line 40), all
   2 MiB huge leaves with `PRESENT|WRITABLE|HUGE_PAGE` and **no NX bit**
   (`paging.rs:67,84`). A `pd_extra` slot maps phys 0..1 GiB a second time at
   the next PDPT index (`paging.rs:93-102`).
5. `BootInfo` is initialized via `MaybeUninit::write(BootInfo::empty())` before
   any reference (lines 199-201, F-BH2-7), the S7a pending-reservation stash
   (24 slots, lines 44-63) is drained into `reserved_ranges` fail-closed
   (212-227), magic/map/fb/kernel/stack/initrd/initramfs fields are filled
   (228-240), `ExitBootServices` runs (245), the exit memory map is converted
   (`CONVENTIONAL→Usable`, boot-services→`BootloaderReclaimable`,
   ACPI/Mmio/Reserved labels; lines 260-279) and the exit-map buffer itself is
   reserved (247-257).
6. Handoff contract (281-299): `mov cr3, pml4` then jump to `KERNEL_VIRT_BASE`
   with `rdi = BootInfo` (physical, identity-mapped) and `rsp = stack_top`
   (physical). The kernel entry symbol is `_start` at the base of the
   higher-half mapping.

### 1.3 Kernel (`kernel/src/main.rs`, `kernel/src/mm/mod.rs`)

`_start(boot_info)` (`main.rs:747-1090`):

1. Zero BSS (they may hold invalid tags), stash `BOOT_INFO` via the direct map,
   serial init, banner, BootInfo magic validation — panic on mismatch
   (750-785). Framebuffer console if GOP present (787-804).
2. Arch BSP init (GDT/TSS/IDT, 820-822), `int3` handler smoke (824-829).
3. `mm::init(boot_info)` (832; `mm/mod.rs:36-253`):
   - step 1: VMM adopts the bootloader PML4 via `init_from_current`
     (`mm/mod.rs:41-42`, `vmm.rs:263-269`) — so the §1.2 W+X tables become the
     kernel CR3 tables;
   - step 3: PMM buddy init from the UEFI map minus reservations, with
     `verify_reservations` self-test (123-135);
   - step 4: direct map; LAPIC/IOAPIC/framebuffer mapped NX (144-176);
   - step 4.5: identity PDPT entries 1..=3 cleared (1..4 GiB removed), CR3
     reload (178-203) — identity 0..1 GiB, the kernel window and `pd_extra`
     remain mapped **W+X**;
   - step 4c: F-BH2-5 reclaim (216-240, §4);
   - step 7: PMM/VMM self-tests (248-250).
4. Kernel stack switches to the direct map (835-845); capability system (916),
   scheduler (919), interrupt controller (932), syscall interface (962),
   bring-up self-tests (965).
5. Userland transition (967-1080): in the default profile (no
   `component-manifest` feature) the legacy path reads the init ELF at
   `initrd_start` via the direct map and `loader::spawn_user_process` spawns
   init (1062-1076). With no initrd it only warns "System will idle" (1078-1080).
   The `component-manifest` profile instead requires a hash-pinned
   `manifest.vcmf` in the initramfs and rejects fail-closed (993-1038) — it is
   not the runner's default profile.
6. `scheduler::start()` (1083), then the BSP idle `hlt` loop (1085-1089). A
   successful boot therefore never exits QEMU on its own; runners time it out
   (§2).

EFER note: the kernel boot path does not set `EFER.NXE`. Syscall init sets only
SCE (`arch/x86_64/syscall.rs:28-33`); `EFER_NXE` appears only in VMX/SVM guest
state handling. Until NXE is set, NX bits are inert on this path — setting NX
in tables (§5) and setting NXE must land together.

### 1.4 Init shell gate (`init/src/main.rs`, `init/src/shell_verify.rs`)

After spawning console/shell services, init runs the Phase 6 simulated-input
suite (`main.rs:5527-5627`): it types `help\n` then `mem\n` through the
console notification, drains the shell→init shmem queue (`shmem_pop`), and
accumulates each drained window into a bounded 512-byte buffer. The verdict
uses `shell_verify::bytes_contain` over the whole accumulated window
(`main.rs:5555-5556` `help|echo`; `5588-5589` `Telemetry|System`) — matching
single drained bytes was the old F-L1-GATE-1 defect and could never pass.

Semantics are evidence-honest: both markers observed →
"[init] Console Server & Shell validation successful!"; otherwise
"[init] Console Server & Shell validation UNVERIFIED … continuing"
(`main.rs:5599-5606`) — absence is reported as no-evidence (console-srv may
consume the bytes first), never certified as success. `shell_verify.rs` is
`core`-only and is included by path in the host harness
(`kernel/tests/r01a-host/src/lib.rs`, `init_shell_verify`), so the same matcher
runs under host tests (§6).

## 2. Exact QEMU command/profile needed to boot the pin

Canonical entry (wrapper adds the WS4-CANON-1 sidecar + classification):

```sh
# from /home/leonardo/wt/lane6w8 (clean checkout of orch2/lane6-boot)
tools/phase2_boot_run.sh run --smp 1 --run-id <cell>-<runNN> --out <DIR>
```

That invokes `tools/run-r02bi3ar2-kvm.sh --run-root <DIR> --smp 1`, i.e. after
the §1.1 build:

```sh
timeout --foreground 90s qemu-system-x86_64 \
  -accel kvm -cpu host,migratable=off -machine q35 -m 256M -smp 1 \
  -serial stdio -no-reboot -no-shutdown \
  -drive format=raw,file=fat:rw:<DIR>/esp \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=<DIR>/ovmf/OVMF_VARS-r02bi3ar2.fd \
  -display none
```

OVMF selection (`run-r02bi3ar2-kvm.sh:195-223`): pflash pair
`OVMF_CODE_4M.fd`/`OVMF_VARS_4M.fd` (else `OVMF_CODE.fd`/`OVMF_VARS.fd`) under
`/usr/share/OVMF/` with the vars file copied per-run; else a unified
`/usr/share/ovmf/OVMF.fd`, `/usr/share/qemu/OVMF.fd` or `target/ovmf/OVMF.fd`
via `-bios`. RAM/timeout/features are flag-driven (`--memory` default 256,
`--timeout` default 90, `--features` default `r02b-i3ar2-linearizable`,
lines 20-30, 55-71); keep them explicit on evidence runs.

Expected smp=1 evidence (`phase2_boot_run.sh:49-68`): sidecar
`iter1_exit_status=124` (timeout-idle is success — the kernel idles after
boot, §1.3 step 6) and all three serial markers:
`[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets`,
`[R02BI3AF0] BSP-only before INIT`,
`[R02BI1] topology frozen … compatibility=BspOnly`. smp=2/4 rows instead
require the `[R02BI3AR2] final online mask …` / `Online commit completed` /
`AP deadline honored` markers and the `verify-r02bi3ar2-log.sh` artifacts
(lines 58-64, 105-114). A RED run is terminal (C-1): investigate, no rerun
shopping. Capture the full serial log + `.cmd.txt` sidecar per run.

Profile caveats that must not be silently inherited:

- **No TCG fallback in the runner.** It dies without `qemu-system-x86_64`
  (line 78), `/dev/kvm` (86-87), or literal `svm` in `/proc/cpuinfo` (88; an
  Intel `vmx`-only host fails despite the `svm|vmx` grep). On a KVM-denied
  host use a manual TCG invocation with the staged ESP, e.g. replace
  `-accel kvm -cpu host,migratable=off` with `-accel tcg -cpu max` and label
  the evidence TCG — never rewrite the sidecar to look like KVM.
- The sidecar hardcodes `backend=WSL2-KVM` (`run-r02bi3ar2-kvm.sh:266`) and
  the wrapper bakes `mem=256M|ovmf=4M|backend=WSL2-KVM` into its env string
  (`phase2_boot_run.sh:44`). This host is bare-metal AMD; correct the backend
  label in the evidence record for any run here.

## 3. QEMU install blocker (measured 2026-12-09, this host, this session)

| Fact | Observed value | Method |
|---|---|---|
| `qemu-system-x86_64` | absent (`command -v` empty, exit 127) | `command -v qemu-system-x86_64 qemu-system-aarch64` |
| apt candidate `qemu-system-x86` | `1:8.2.2+ds-0ubuntu1.20` (noble-updates), not installed | `apt-cache policy qemu-system-x86` |
| apt candidate `ovmf` | `2024.02-2ubuntu0.10` (noble-updates), not installed | `apt-cache policy ovmf` |
| OVMF firmware paths | all absent: no `/usr/share/OVMF`, `/usr/share/ovmf`, `/usr/share/qemu/OVMF.fd` | `ls` of the runner's candidate paths |
| Unattended install | impossible: `sudo -n true` → "sudo: a password is required" (exit 1) | `sudo -n true` |
| Disk | 80 G total, **5.7 G free**, 93% used (`/`) | `df -h /home/leonardo` |
| KVM readiness (for after install) | `/dev/kvm` present (`root:kvm`, `crw-rw----`); `svm` in `/proc/cpuinfo` | `ls -l /dev/kvm`, `grep -o svm /proc/cpuinfo` |

Unblock (user action, interactive password required):
`sudo apt install qemu-system-x86 ovmf`, then re-verify disk headroom before
installing (5.7 G free is tight; the package set plus build artifacts must
fit) and re-run §2. Until then every boot claim for this pin stays BLOCKED.

## 4. Disposition changes since the `ee39aafe3` runbook

- **F-BH2-5 is FIXED at the pin** (was OPEN in the prior runbook §1):
  `1382669a5` "fix(pmm): F-BH2-5 reclaim BootloaderReclaimable minus
  reserved_ranges" adds `PMM::reclaim_bootloader_regions`
  (`kernel/src/mm/pmm.rs:307-441`), called once from `mm::init` step 4c after
  the direct map is active, excluding the step-3 reservation set and every
  non-Usable/non-reclaimable label, then re-running `verify_reservations`
  (`mm/mod.rs:216-240`). Host regression:
  `phase2_tests/pmm_reservation.rs`.
- F-L1-GATE-1 (shell drained-byte matching) is fixed at
  `2f2576848` (§1.4).
- The PTE W+X audit helper exists (`5c9abc1e9`, `shared/src/pte_audit.rs`,
  ancestor of the pin) but has **no guest call site** — its module doc
  (lines 18-38) prescribes the QEMU-gated wiring at the end of `mm::init`.
  §6 adds the kernel-host-test follow-through; guest wiring stays pending a
  bootable host.

## 5. Remaining boot-reliability risks at the pin

1. **Adopted boot tables are W+X** (F-BH2-3 / A-BOOT-1-3, still open):
   identity 0..1 GiB, kernel-window and `pd_extra` alias huge leaves are
   PRESENT|WRITABLE without NX (`paging.rs:67,84,100`), adopted as CR3 by
   `init_from_current`. Step 4.5 removes only identity 1..4 GiB.
2. **EFER.NXE not set** on the boot path (§1.3), so (1) cannot be fixed by
   table flags alone; NXE + re-tighten + `pd_extra` removal is one QEMU-gated
   change, verifiable via `pte_audit` serial output (expected PASS lines per
   range, `pte_audit.rs:30-38`).
3. Runner fragility: KVM/`svm`-only gates, hardcoded `WSL2-KVM` backend
   labels (§2 caveats).
4. No boot evidence exists for this pin on this host (§3); SMP, shell and
   soak behavior at `4531a4be9` are all unobserved here.

## 6. Host follow-through in this commit (no guest change)

`kernel/tests/r01a-host/src/phase2_tests/pte_audit_boot.rs` (5 tests, mock
tables mirroring `paging.rs`, production `pte_audit` included by path):

- `adopted_boot_tables_are_wx_without_nx` — pins today's exposure exactly:
  2048 identity + 4 kernel-window + 512 `pd_extra` W+X leaves;
- `step45_cleanup_leaves_first_gib_wx` — step 4.5 leaves 512 W+X leaves
  below 1 GiB;
- `nx_fixed_boot_tables_audit_clean` — the fixed shape audits clean on all
  three ranges (the §5.2 target);
- `gib_huge_and_4k_pt_leaves_are_audited` — 1 GiB PDPT-huge and 4 KiB PT
  leaf levels (not covered by the shared-crate tests);
- `ranges_clipped_inside_a_huge_leaf_report_the_leaf_once` — mid-leaf range
  clipping semantics.

Gates run from `/tmp` (repo `.cargo/config.toml` build-std breaks in-repo
host builds with E0152; see `tools/run-r01a-host.sh:9-14`), with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```sh
cd /tmp && CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
  RUST_MIN_STACK=67108864 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml pte_audit_boot
# → 5 passed; 0 failed (full harness run: "1052 passed; 0 failed; 19 ignored")

cd /tmp && CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
  cargo test --manifest-path shared/Cargo.toml pte_audit
# → 5 passed; 0 failed
```

No QEMU command was run (none exists to run); no boot result is claimed.
