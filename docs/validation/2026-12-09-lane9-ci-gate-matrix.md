# Lane 9 CI gate matrix on wave-8 tip d605ef963 + both pins + forced init relink + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci7`, from wave-8 integrated tip
`d605ef963b6ab4eb69758a8ec1e30d70172bb166` ("Dashboard: wave-8 integrated
section (9 lanes APPROVED, gates green, TESTED only)"). Worktree
`/home/leonardo/wt/lane9w10` was found clean but checked out on
`orch2/lane9-ci6` (`0e73ea91d`, the wave-7 matrix commit); `orch2/lane9-ci7`
was created from `d605ef963` in the same worktree before any edit, and that
base is the source for every result below. This lane is the only lane running
FULL suites this wave; all results were executed on this host on the base
above, not copied from prior logs. This supersedes the wave-7 matrix on
`560f9bec9` (r01a 1471/19 + 19 doctests, vfs-core 1246 + 1 doctest); the
baselines on `d605ef963` are r01a 1501 passed / 19 ignored + 19 doctests and
veridian-vfs-core 1285 passed, and both reconcile exactly (see the
clean-rerun note in §1).

Host run discipline (shared-target caution): all host `cargo test` runs from
`/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from the
worktree root. The kernel build is the exception explained after the table
in §1: it must run from the worktree root so cargo discovers
`.cargo/config.toml`. Disk started at 16,472,215,552 bytes free (16G, 80% on
the 80G filesystem) and closed at 15,571,910,656 bytes free (15G, 81%) after
temp cleanup (§8); the shared filesystem also moved under parallel lanes.
No image over 20MB was built: the only artifacts were the 8,388,608-byte D1
image and the 15,656,960-byte ESP tar under `/tmp`, both deleted after
capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 after one clean-rerun (see note below) — `1501 passed; 0 failed; 19 ignored` (1520 listed); doc-tests `0 passed; 1 ignored` plus merged `19 passed`. Exactly the `d605ef963` baseline; delta 0 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` (from `/tmp`) | rc 0 after one clean-rerun (see note below) — `1285 passed; 0 failed; 0 ignored` + `1 passed` doc-test. Exactly the `d605ef963` baseline; delta 0 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Compiling veridian-shared`, `Finished dev profile` in 14.58s, 488 warnings; ELF 12,310,280 bytes |
| microtensor-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`, env above) | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed` |
| microtensor-kv-cache | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`, env above) | rc 0 — compiles, defines ZERO tests (see §2) |
| virtio-blk-driver | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`, env above) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=21 fail=0` (21 OK lines, including the iommu site) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 16 tests`, `OK` |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `d605ef963`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and
no boot evidence is claimed by any of them (§5, §6).

Shared-target clean-rerun note (honest two-attempt record for both big
suites): on the FIRST attempts this wave, both suites failed against a
worktree that was clean (`git status` empty) and compiled from local paths
in the shared target. veridian-vfs-core reported `1283 passed; 2 failed`
(rc 101): `walk::tests::oversized_dirent_name_parks_with_bad_name_marker`
(walk.rs:581) and `walk::tests::truncated_dirent_name_parks_with_bad_name_marker`
(walk.rs:598), each `left: Err(Readdir) right: Err(BadName)`. r01a-host
reported `1480 passed; 21 failed; 19 ignored` (rc 101, 1520 listed): one root
assertion (`tests::cspace_authorization_failures_and_rights_reduction_use_real_operations`,
lib.rs:1057, CDT count `left: 11 right: 8`) plus 20 `PoisonError` cascade
failures through the harness mutex. Per the shared-target discipline, each
package got exactly one `cargo clean -p` rerun from `/tmp` —
`cargo clean -p veridian-vfs-proto` (removed 858 files, 435.8MiB) and
`cargo clean -p r01a-host-invariants` (removed 2387 files, 1.9GiB) — and
both reruns then matched their `d605ef963` baselines exactly (table above,
rc 0). The first-attempt failures are therefore recorded as shared-target
foreign residue, not as code results on this base; neither first attempt is
read as a pass.

Kernel-build note: the kernel command was run from the worktree root, as in
`tools/run-phase4-virtio.sh` `build_disk` (lines 133-138: plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path` misses
the worktree `.cargo/config.toml` rustflags (kernel linker script), the
wave-8 lesson; the from-root invocation above is rc 0 (log also recorded
shared-target file-lock waits under parallel lanes).

## 2. Honest limits (E0152 and empty suites), rechecked verbatim

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc 101:
  `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:605` (the `#[panic_handler]` fn at
  lines 604-610), plus `the #[alloc_error_handler] in libveridian conflicts
  with allocation error handler in: std`; `could not compile
  virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous
  errors`. Zero tests ran. The crate is bin-only (`src/main.rs` only), so
  there is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — zero coverage, not a pass (unchanged):** compiles
  cleanly (rc 0) but defines zero tests; unit and doc suites both report
  `running 0 tests`. Any future coverage claim for this crate needs new tests
  written first.
- **microtensor-core** is still the only microtensor crate with real host
  tests: 45 passed, doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `d605ef963` this wave. No agent
payload was rebuilt: the four staged payloads were already present in the
shared target and each SHA-256 hash-matched `tools/esp-sha256.pin` exactly
before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci7-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and byte
count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci7-d1.img` agreed. The temporary image was deleted
after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin match,
re-verified from staged payloads.** The four payloads were present in
`/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root), and each SHA-256 matched
`tools/esp-sha256.pin` exactly (registry
`2c74a35264c411dee628c81587a5e95a8b2eb066dda65dad936416afe1676407`,
llm_agent `c1baec480a7e8db8b04bce12fdc50565da75007fbd8e3f3131a053dcc6cdf873`,
vision_agent `7b5eea237aa74ad6232530eef8714e3c0ff3f466c059fb06effc1cc2f862ef47`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`).
They were copied (not rebuilt) to `/tmp/lane9ci7-espstage` under their `.elf`
names, re-hashed there with the same four digests, and checked with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci7-initramfs.tar
/tmp/lane9ci7-espstage`: rc 0, `bytes=15656960`,
`sha256=7c8f6dc001e7ef4ef665d211873e3b0a6431e0700eca3bba4241b02723f98827`,
`sha256_build2` identical, `reproducible=twice-byte-identical`,
`pin=match (tools/esp-sha256.pin)`, and all four `payload.*` digests printed
by the script match the pin. The temporary tar and stage directory were
deleted after capture. This re-proves only that the archive built from these
staged bytes still matches the pin; generation reproducibility
(byte-identical payload rebuild) remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md`, with the same ceiling: this
checkout path, host, and pinned toolchain only; cross-path rustc path
embedding is not claimed, and the pin detects such drift. The optional
release/feature-dependent virtio driver payload and the non-tar ESP files
(`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain unpinned by design.

## 4. Init link with FORCED relink on d605ef963

`touch init/src/main.rs` (mtime only; `git status` stayed clean, no content
change), then the canonical release link verbatim from
`tools/run-phase4-virtio.sh` `build_disk` (lines 140-141):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

rc 0 with `Compiling init v0.1.0` and `Finished release profile` in 1.83s
— i.e. init genuinely recompiled and relinked, not a fresh-cache no-op
(11 pre-existing warnings). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime from `2026-12-09 15:17:32` (pre-touch) to
`2026-12-09 15:22:35` (forced relink) and is **301176 bytes — size-identical
to the 301176-byte baseline** (sha256
`6a2866880192eb9fafeb740249a27623af7582ca84c180ee91feb4d0324de3b9`, identical
to the pre-touch hash observed this run; only size equality to the baseline
is claimed, not byte identity to it), and `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped`. Compile/link evidence only: the wave-6 B1 construction step in a
booted guest remains unverified without QEMU (§6).

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed`.
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=21 fail=0`: bash -n clean; one preserving `build-esp.sh` call
  in each of `run-phase4-virtio.sh`, `run-qemu-linux-kvm.sh`, and
  `run-iommu-kvm.sh`; the other 4 bare-tar sites untouched; for base,
  +virtio, qemu-multi, qemu-single, and iommu member sets the payload
  SHA-256s and member sets are identical before/after with ustar magic at
  offset 257; missing member fails closed.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):** rc 0 —
  `Ran 16 tests`, `OK` (marker anchoring, 124-timeout semantics, W+X audit
  surfacing, CLI exit codes 0/1/2).

All three use fake binaries or synthetic logs; none invokes real QEMU and
none is boot evidence for `d605ef963`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` and
  `command -v qemu-system-i386` both return nothing (freshly checked this
  run; exit 127 each). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as it was
  at `d605ef963` — including AGENTS.md RUN-01 items (`F-E2E-SOAK-2`,
  `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate described in
  `docs/validation/reproducible-image-lane9w9.md` §5 (command line verified
  by reading `tools/run-phase4-virtio.sh`, UNVALIDATED BY BOOT), and the
  wave-6 B1 guest construction step (§4, compile/link evidence only).
- Evidence ceiling of this lane: host unit/invariant suites + shell gates +
  lane6 fake fixtures (§5) + host-side pin re-verification (§3; D1 fresh
  double-build, ESP from staged payloads with no payload rebuild) + the
  kernel build (§1) + the forced init release link (§4). Anything requiring
  a booted guest remains environment-conditioned until a host with QEMU
  runs it.

## 7. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci7`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged in
  earlier waves; no code changed (the init `touch` changed mtime only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5, executed
  on `d605ef963` this run. r01a and vfs-core match their baselines exactly
  (delta 0) AFTER the one allowed `cargo clean -p` rerun each; their first
  attempts failed on shared-target foreign residue (§1 note) and are not
  claimed as passes.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 301176 bytes = baseline (§4).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2, unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 8. Disk state and temp cleanup (d605ef963)

`df -h /` before: 80G filesystem, 61G used, **16G free (80%)** —
16,472,215,552 bytes free by `df -B1 /`. No cache purge beyond the two
per-package `cargo clean -p` reruns in §1 was performed this wave: free
space never approached critical, and this lane's scope was the gate matrix
plus pin re-verification plus the forced init relink only.
`df -h /` after temp cleanup: **15G free (81%)** — 15,571,910,656 bytes free
(the shared filesystem also moved under parallel lanes this wave).

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci7-d1.img` (8,388,608 bytes),
`/tmp/lane9ci7-espstage/` and `/tmp/lane9ci7-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci7-*.log`. No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` or the shared target was deleted by this lane beyond
the two per-package cleans in §1 (the init `touch` in §4 changed a source
mtime only).
