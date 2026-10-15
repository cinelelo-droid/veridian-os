# Phase 7 gate definitions

Status: canonical command record for the `solo-integration` Phase 7 line.

## Target builds

Run target builds from the repository root with the toolchain pinned by `rust-toolchain.toml`:

```sh
cargo check -p veridian-kernel --target x86_64-unknown-none
cargo check -p veridian-kernel --target x86_64-unknown-none --features <profile>
cargo build -p veridian-kernel --target x86_64-unknown-none --features <profile>
```

Never change the pinned toolchain or remove `sha2`'s `force-soft` feature to clear a gate.

## Host suites

Host tests must run from a neutral working directory. `RUST_MIN_STACK=16777216` and serial test execution are mandatory:

```sh
cd /
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --no-fail-fast -- --test-threads=1
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/phase5-component-manifest/Cargo.toml --no-fail-fast -- --test-threads=1
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/phase5-platform-adapters/Cargo.toml --no-fail-fast -- --test-threads=1
```

Step-specific host crates, such as `crates/veridian-vfs-core`, use the same neutral-CWD, stack-size, no-fail-fast, and single-thread rules.

## TCG boot smoke

The sandbox/WSL fallback is QEMU TCG, never a simulated PASS:

```sh
timeout --foreground 240s qemu-system-x86_64 \
  -accel tcg -cpu max -machine q35 -m 256M -smp 1 \
  -serial stdio -no-reboot -no-shutdown -display none \
  -drive format=raw,file=fat:rw:<esp-dir> \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=<fresh-ovmf-vars>
```

A timeout is acceptable only when the profile intentionally parks after all required markers. The evidence sidecar records the timeout and proves the ordered marker set with line numbers. A fresh OVMF variables copy is required for every boot.

D1 appends:

```sh
-device intel-iommu,dma-translation=on \
-drive file=<d1.img>,format=raw,if=none,id=blk0 \
-device virtio-blk-pci,drive=blk0,disable-legacy=on,iommu_platform=on
```

## Default identity

Identity comparisons are fresh-vs-fresh only:

1. Build the prior head and candidate in separate, newly created target directories.
2. Do not allow any feature build to reuse either directory.
3. Convert both ELFs with `llvm-objcopy -O binary` when a binary baseline exists.
4. Compare defined symbol sets with `llvm-nm`; zero new default symbols are allowed unless the step deliberately changes core ABI.
5. Record binary sizes, hashes/differences, symbol additions/removals, prior head, and target-directory names in the evidence sidecar.

Incremental-vs-fresh and feature-vs-default comparisons are invalid evidence.

## Host-gated gates

These cannot be replaced by TCG evidence:

```sh
tools/run-r02bi3ar2-kvm.sh --features r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm --smp 4
```

The owner-side matrix is 3 runs at SMP1, 10 at SMP2, and 10 at SMP4 and requires `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct` where applicable. It covers WS4-CANON-1 and the T1 storm verdict.

PowerShell parity must run natively on the owner's Windows/WSL host:

```powershell
tools/validate_phase6.ps1
```

Its output must compare equal to the Bash twin. KVM-only, native PowerShell, and any additional E1 KVM items remain explicitly open until owner-side evidence is attached; no waiver or sandbox substitute is permitted.

## Durable evidence

Every step writes `kernel/logs/solo-integration/<step>-<name>.cmd.txt` containing timestamp, runner, exact features/backend/commands, return codes, marker line numbers, test counts, and a root-cause narrative for every diagnosed failure. `*.log` files are transient; `.cmd.txt` files are the committed evidence record.

## Native Alpha CI gates (added 2026-10-14, integration/native-alpha)

Two headless PowerShell gates now guard the release-image pipeline. Both are
lane-safe: they acquire the shared `veridian-wt/.lck-build` / `.lck-qemu`
mkdir-locks, bound every external process, and leave no stray processes.

### Boot smoke gate (lane 17)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1
```

Builds the ESP via `create-disk.ps1`, boots QEMU headless with the guest
serial routed to `target\ci\boot-smoke.serial.log`, and asserts an ordered
11-marker chain (bootloader -> kernel selftests -> init -> registry ->
llm_agent spawn) with a reject list (KERNEL PANIC, DOUBLE FAULT, ...).
Exit 0 = PASS, 1 = FAIL/INFRA/BOOT_TIMEOUT. Logs under `target\ci\`.

#### Composite profile mode (`-Profile`)

`-Profile <name[,name]|all>` runs each named `$GateProfiles` row through the
same gate as a bounded child process (row table supplies KernelFeatures +
Markers + QemuExtraArgs per row; `-Smp`/`-ScriptedShell`/`-SkipBuild`/`-NoLock`
and all timeouts pass through). Exit code = worst row exit. Machine-readable
output for merge-gate consumers — exactly one line per row:

```
PROFILE <name> <PASS|FAIL> markers=<n>/<m>
```

plus a `worst row exit: <n>` rollup line. `tools\ci-merge-gate.ps1` is the
canonical preset (`-Profile default,storage`, all other args forwarded).

Current rows (in `$GateProfiles`, `tools\ci-boot-smoke.ps1`):

| row | kernel features | devices / prereqs | notes |
|-----|-----------------|-------------------|-------|
| `default` | (none) | — | plain 11-marker gate |
| `storage` | `storage-d1` | scratch virtio-blk image (auto-created by the runner) + q35/VT-d | lane08 recipe, verified PASS on `_integration` |
| `linux-guest-96m` | `linux-guest-96m` | SVM-capable accelerator (WSL2 KVM) | fails closed at the SVM marker under Windows TCG — honest verdict |
| `r01b` | `r01b-runtime-ipc` | — | lane12 runtime-IPC trace: 9 boot markers -> `[R01B3A]` stream -> rendezvous + all-tests verdicts (`kernel/logs/lane12/EVIDENCE-r01b-runtime-ipc.md`, PASS @16.8 s TCG) |
| `storage-d2` | `storage-d1` | **skeleton** — see below | fails closed at the CreateDiskArgs prereq probe until `-StorageD1` staging lands |

#### `storage-d2` row design (pending lane02 VFS-mount merge)

The D2/D3b ring-3 chain (ADR-0008 write-in-place, ADR-0009 server split)
needs `virtio_blk_driver.elf` + `vfs_server.elf` staged into initramfs.tar,
which is the lane08 `create-disk.ps1 -StorageD1` recipe (899f7f5) — L02's
blk->vfs chain domain, not yet merged to integration.

- **Activation:** self-activating skeleton. The row carries
  `CreateDiskArgs = @('-StorageD1')`; the runner probes every `-Name` token
  against the *target* tree's `create-disk.ps1` param surface before any
  build/boot. Unsupported => `PROFILE storage-d2 FAIL markers=0/29` in
  seconds, reason naming the missing dependency (`exit=1`, INFRA class). The
  day `-StorageD1` merges, the same row runs for real with zero table edits.
- **QEMU delta vs `storage`:** identical — q35 + `intel-iommu,dma-translation=on`
  + scratch virtio-blk image on `disable-legacy=on,iommu_platform=on`,
  `-cpu max`, `-smp 1`. No new devices; the delta is entirely in initramfs
  content and the marker chain.
- **Marker chain (`-Markers storage-d2`, 29 literals):** the `storage` boot
  prefix through `broker grant complete` -> initramfs/userland boot ->
  `virtio_blk_driver.elf` spawn -> `[D1] driver alive/queue ready/blk status
  ok/superblock magic VRD1FS` -> `[D1] VFS mount ok` + `VFS read "hello.txt"`
  -> `[D2] write submitted bytes=44` + `write+readback: PASS bytes equal` ->
  `[D3] multisector stream: PASS bytes=768 ops=1` + `blk provider registered`
  -> `[D3] vfs server: mount ok` + `[VFS] registered as vfs` + `[D3] client
  read via server: PASS bytes=768`. Only causally-ordered prints are listed —
  scheduler-dependent interleavings (driver-alive vs vfs_server spawn line,
  provider-thread prints vs `[VFS] alive`) are deliberately excluded.
- **Expected verdict once wired:** PASS, `markers=29/29`. Enabling it in the
  merge gate is a one-token change to the preset profile list.

### Build-reproducibility release gate (lane 18)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\repro-check.ps1 -FailOnDiff
```

Runs `create-disk.ps1` twice from clean `target\` state and SHA-256-compares
all produced artifacts (bootloader .efi, kernel ELF + flat .bin, init +
registry + llm_agent + vision_agent ELFs, initramfs.tar, ESP tree copies,
disk.img). The determinism work is in `create-disk.ps1`: GNU-tar/bsdtar
dialect detection pins `--mtime=@0 --owner/group=0 --numeric-owner --sort=name`,
and `Set-PeBuildMetadataZeroed` zeroes the PE TimeDateStamp + RSDS GUID/age.

Verdict contract (stable for CI):

```
REPRO-VERDICT status=<REPRODUCIBLE|NONDETERMINISTIC|ERROR> artifacts=<n> diffs=<n> missing=<n> fail_on_diff=<0|1>
```

Exactly one `REPRO-VERDICT` line is printed per invocation outcome and is
appended to the persisted report. Exit codes: 0 = REPRODUCIBLE (or advisory
run completed), 1 = NONDETERMINISTIC under `-FailOnDiff`, 2 = pipeline/tool
failure (`status=ERROR`, no comparison produced). Without `-FailOnDiff` the
tool is advisory: it still builds, compares, and writes the report, but a
NONDETERMINISTIC verdict exits 0 — use for diagnosis, not for gating.

Report convention: `target\repro\repro-report.txt` is the canonical report
(gitignored build output, per-run). Committed evidence snapshots live under
`tools\ci-evidence\`; `-KeepSnapshots` retains `target\repro\run1|run2`
artifact copies + `initramfs.listing.txt` tar listings for diff forensics.

Verified 2026-10-15 on the post-apex merged tree (`lane/18-ci-repro` merge
commit 400c42a atop `integration/native-alpha` 2e6cf9a): 17/17 artifacts
bit-identical across two clean same-path builds (`debug` mode, ~110 s/run),
`REPRO-VERDICT status=REPRODUCIBLE artifacts=17 diffs=0 missing=0`.

Cross-path (different checkout directories): **measured on 400c42a** —
evidence `tools/ci-evidence/l18-crosspath-400c42a.txt`. Without remapping,
every ELF embeds the absolute checkout path exactly once
(`DW_AT_comp_dir` of the workspace crate — the string-length difference
between checkout paths then shifts all later `.debug_str` offsets, so ~1.2M
bytes differ in an equal-size kernel ELF). `BOOTX64.EFI`, `kernel.bin`,
`disk.img` are already path-independent (PE normalization + debug-section-free
flat binary). With `tools\create-disk.ps1 -RemapPathPrefix veridian`
(equivalently `repro-check.ps1 -RemapPathPrefix veridian`) **all 8 measured
artifacts are bit-identical across the two checkouts** — the guarantee becomes
same-machine cross-path. Residual limitation: `.cargo\registry` and
`.rustup` toolchain paths stay absolute (`C:\Users\leo1l\...`), so
cross-machine/cross-user reproducibility would need registry + sysroot
remaps as well. Harness caveat: a second checkout nested INSIDE the first
worktree breaks the kernel link — cargo concatenates ancestor
`.cargo/config.toml` rustflags and passes `-Tkernel/linker.ld` twice.
