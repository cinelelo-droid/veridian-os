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
