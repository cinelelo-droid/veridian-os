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
same-machine cross-path. Harness caveat: a second checkout nested INSIDE the
first worktree breaks the kernel link — cargo concatenates ancestor
`.cargo/config.toml` rustflags and passes `-Tkernel/linker.ld` twice.

Cross-path as a first-class gate mode: `repro-check.ps1 -CrossPathRoot
<sibling>` builds run 2 in a sibling checkout (its own `create-disk.ps1`)
instead of a second build in the same tree, then compares the artifact sets
across the two paths. Guards, all verdict `ERROR` on violation: sibling must
be a VeridianOS checkout, at the **same HEAD** (verified via `git rev-parse`),
not this tree, and not nested inside/containing it. The merge gate
auto-detects same-HEAD `l18x-*` siblings next to the worktree
(`-CrossPathRoot` overrides, `-NoCrossPath` forces same-path).

Cross-machine (different user/toolchain roots): **measured on lane18 @
post-merge 06f75be, nightly-2026-09-02** — evidence
`tools/ci-evidence/l18-sysroot-remap-*.txt`. `-RemapPathPrefix` now also
remaps the rustup sysroot (`--remap-path-prefix=<rustc --print sysroot>
=sysroot`) and the cargo home (`<CARGO_HOME>=cargo`), each in literal and
junction-resolved spellings. rustc 1.100 does **not** auto-remap the sysroot
under `-Zbuild-std` — core/alloc/compiler_builtins source paths leak into
DWARF and into panic-location strings (visible even in the flat
`kernel.bin`), and `.cargo\registry` dep sources leak the same way. Before
the remap: 95–400 absolute `C:\Users\<user>\...` strings per artifact. After:
zero machine-local absolute paths; canonical `sysroot\...`, `cargo\...`,
`veridian\...` roots only, and a real different-sysroot-prefix build (copied
toolchain + copied cargo home) produces **bit-identical artifacts**.
Canonicalization note: rustc resolves junctions/reparse points in embedded
paths, so the remap list covers both literal and resolved spellings —
junctions alone cannot spoof a second machine.

### Pre-merge gate (lane 18) — REQUIRED before merging into integration

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
```

This is the single pre-merge bar. It runs, in order:

1. `repro-check.ps1 -FailOnDiff -RemapPathPrefix veridian` — canonical-roots
   reproducibility, hard gate. When a same-HEAD `l18x-*` sibling checkout
   exists next to the worktree (or `-CrossPathRoot` is given), the second
   build runs there → true cross-path identity; otherwise two same-path
   builds (`repro_mode` on the verdict line records which ran).
2. `ci-boot-smoke.ps1 -Profile default,storage` — default boot chain +
   virtio-blk/VT-d storage row — only when `qemu-system-x86_64` is
   discoverable on the host; otherwise `boot=skipped` and the gate stands
   on repro alone. `storage-d2` is **deliberately outside the default
   bar**: the ring-3 `vfs_server`/`virtio_blk_driver` chain is red on
   known kernel-side issues (observed on lane18 @ e80ab12: both drivers
   `skipped: registry lookup timed out` at spawn; deeper still the
   `[D3] client read` path is red on `vfs-read-chunk` — apex
   E2E-REPORT.md, `crates/virtio-blk-driver/src/main.rs:950`). To run it
   tolerated:
   `-BootProfile default,storage,storage-d2 -ExpectedFailRows storage-d2`
   → reported `xfail`, does not fail the gate (an unexpected PASS reports
   `xpass`). `linux-guest-96m` stays off the bar (needs an SVM-capable
   accelerator; Windows TCG fails closed).
3. Optional `-CargoCheck`: `cargo check -p veridian-kernel --features <f>`
   per `-CheckFeatures` row (default `default,storage-d1`, mirroring the
   boot rows' kernel feature sets). Codegen-free → no lane mutex.

Both build/boot children acquire the shared lane mutexes themselves
(`veridian-wt\.lck-build` / `.lck-qemu`); the gate takes no extra lock.

Verdict contract (stable for CI):

```
MERGE-GATE <PASS|FAIL> repro=<REPRODUCIBLE|NONDETERMINISTIC|ERROR|INFRA> boot=<pass|fail|skipped> check=<pass|fail|skipped> repro_mode=<samepath|crosspath>
MERGE-GATE-ROW leg=<repro|boot|check> row=<name> verdict=<pass|fail|skipped|xfail|xpass> exit=<n> detail="<text>"
```

Exactly one `MERGE-GATE` line per invocation (also appended to
`target\ci\merge-gate\merge-gate.summary.txt`), preceded by one
`MERGE-GATE-ROW` line per leg row; the child's `REPRO-VERDICT` line is
re-emitted verbatim. Exit codes: 0 = PASS, 1 = gate verdict failed
(NONDETERMINISTIC, boot FAIL/FATAL_MARKER/unreached row, or a failed check
row), 2 = infra class (repro ERROR/INFRA, boot LOCK_TIMEOUT, check INFRA,
missing script). Precedence on a merge is `PASS` or the merge does not
land; `boot=skipped` is acceptable only on QEMU-less hosts.

Verified end-to-end 2026-10-16 on `lane/18-ci-repro` @ afee26f (merge of
integration tip 7f59026) — evidence `tools/ci-evidence/l18-merge-gate-afee26f.txt`:
`MERGE-GATE PASS repro=REPRODUCIBLE boot=pass check=pass repro_mode=crosspath`
with sibling `l18x-verify` at the same HEAD; 18/18 artifacts bit-identical
across the two checkout paths, boot rows `default`+`storage` green,
`cargo check` rows `default`+`storage-d1` green.
