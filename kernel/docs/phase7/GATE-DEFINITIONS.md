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
Markers + QemuExtraArgs per row, plus optional `StorageD1`/`ScriptedShell`/
`Smp`/`ScratchBlkImg` row flags; `-Smp`/`-ScriptedShell`/`-SkipBuild`/`-NoLock`
and all timeouts pass through). Exit code = worst exit over **blocking** rows.
Rows flagged `Advisory` run and report honestly but never drag the exit — the
known-fail-row mechanism. Machine-readable output for merge-gate consumers —
exactly one line per row:

```
PROFILE <name> <PASS|FAIL> markers=<n>/<m> advisory=<0|1>
```

plus `worst row exit: <n>` (blocking rows) and `worst row exit incl.
advisory: <n>` rollups, and a structured JSON result file at
`<LogDir>\profile-matrix.result.json` (one object per row: name, verdict,
exit, advisory, markers_found, markers_total, reason, log_dir; top-level
verdict/exit/worst_exit_incl_advisory + worktree/tip/timestamp).
`tools\ci-merge-gate.ps1` is the canonical preset — `-Profile all`, every
other arg forwarded verbatim.

Current rows (in `$GateProfiles`, `tools\ci-boot-smoke.ps1`):

| row | kernel features | devices / prereqs | role | notes |
|-----|-----------------|-------------------|------|-------|
| `default` | (none) | — | blocking | plain 11-marker gate |
| `default-shell` | (none) | — | blocking | scripted-shell variant: same chain + 5-step interactive shell probe |
| `r01b` | `r01b-runtime-ipc` | — | advisory | lane12 runtime-IPC trace: 9 boot markers -> `[R01B3A]` stream -> rendezvous + all-tests verdicts (`kernel/logs/lane12/EVIDENCE-r01b-runtime-ipc.md`, PASS @16.8 s TCG on the lane12 base). On current tip: FAIL ~10/12 — same racy kernel-bug family as `storage-d2` (null-RIP `#PF` seen one run, echo-CSpace `SYS_RETYPE` slot collision the next; lane13/lane02 domain). Advisory until those land, then flips to blocking with a one-token change |
| `storage` | `storage-d1` + `-StorageD1` staging | scratch virtio-blk image (auto-created) + q35/VT-d | advisory | lane08/lane02 full-stack recipe incl. the D3b vfs_server chain |
| `storage-d2` | `storage-d1` + `-StorageD1` staging | same as `storage` | advisory | D3b server split; known-fail mid-chain on lane13/lane02 kernel bugs (~17-19/26) — reported, not blocking |
| `linux-guest-96m` | `linux-guest-96m` | SVM-capable accelerator (WSL2 KVM) | advisory | fails closed at the SVM marker under Windows TCG — honest verdict, unreachable on this host |

#### `storage-d2` row (wired since lane02 merge ff5dfe7)

The D2/D3b ring-3 chain (ADR-0008 write-in-place, ADR-0009 server split)
needs `virtio_blk_driver.elf` + `vfs_server.elf` staged into initramfs.tar —
`create-disk.ps1 -StorageD1`, now merged. The row carries `StorageD1 = $true`;
the runner probes `-StorageD1` against the *target* tree's `create-disk.ps1`
param surface before any build/boot, so it still fails closed in seconds on
a tree without the wiring (`exit=1`, INFRA class, dependency named).

- **QEMU delta vs `storage`:** none — identical recipe (q35 +
  `intel-iommu,dma-translation=on`, scratch virtio-blk image on
  `disable-legacy=on,iommu_platform=on`, `-cpu max`, `-smp 1`).
- **Marker chain (`-Markers storage-d2`, 26 literals, lane-02):** the
  `storage` boot prefix through `broker grant complete` ->
  initramfs/userland boot -> `registry`/`llm_agent`/`vision_agent`/
  `virtio_blk_driver`/`vfs_server` spawn lines -> `[VFS] alive` + `blk
  provider endpoint ok` -> `[D3] provider hello ok` -> `[D3] vfs server:
  mount ok` -> `[VFS] registered as vfs` -> `[D3] client read via server:
  PASS bytes=768` -> `[D3] client write via server: PASS bytes=48`. Driver-
  side D1/D2/D3a prints are deliberately absent — they interleave with
  init's later spawn lines nondeterministically (lane-02 ordering audit).
- **Current verdict on tip:** FAIL mid-chain (~17-19/26) — lane13/lane02
  kernel bugs (racy `#PF` RIP=0 at vision spawn, registry-timeout vfs skip;
  lane06 evidence 7263d26). The row is `Advisory` until those land, then
  flips to blocking with a one-token change.

#### Latest full run on tip (`481f098`, merge-gate run 3)

```
default          PASS  markers=11/11
default-shell    FAIL  markers=11/11  exit=3  [FATAL] unhandled page fault (RIP=0 #PF during agent window)
storage          FAIL  markers=17/26  exit=3  (advisory) same null-RIP #PF at virtio_blk spawn
storage-d2       FAIL  markers=19/26  exit=1  (advisory) stall at '[VFS] alive'
linux-guest-96m  FAIL  markers=5/15   exit=1  (advisory) SVM unreachable under Windows TCG
r01b             FAIL  markers=10/12  exit=3  (advisory) same null-RIP #PF mid-trace
worst row exit: 3  ->  merge gate FAILS on tip
```

The same racy kernel-bug family (null-RIP `#PF`, `CS=0x8 err=0x10` —
lane06's documented dispatch-corruption signature, owned by lane13/lane02)
is **not row-scoped**: run 3 struck the blocking `default-shell` row after
all 11 boot markers, so the merge bar is red on tip until those fixes land.
The `[FATAL] unhandled page fault` reject marker converts each strike into a
fast `exit=3` FATAL_MARKER instead of a full QEMU-timeout stall. Prior run
(`a1997f7` tree) had `default`+`default-shell` PASS and `r01b` failing at
10/12 — intermittency confirmed across runs.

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
