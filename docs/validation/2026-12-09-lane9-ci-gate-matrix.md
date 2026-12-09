# Lane 9 CI gate matrix on wave-12 tip cb3f1bc83 + both pins + forced init relink + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci11`, from wave-12 integrated tip
`cb3f1bc831ca22a005f4d3ded5170f26fb557a03` ("Dashboard: wave-12 integrated
section (argv carriage landed, ESP tar list closed, TESTED only)").
Worktree `/home/leonardo/wt/lane9w10` was found clean (`git status` empty)
but checked out on `orch2/lane9-ci10` (`3e958616f`, the wave-11 matrix
commit); `orch2/lane9-ci11` was created from `cb3f1bc83` in the same
worktree before any edit, and that base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-11 matrix on `4315da3a5` (r01a 1586
passed / 19 ignored + 19 doctests, vfs-core 1318 passed, kv-cache 78
passed, microtensor-core 45 passed); the baselines on `cb3f1bc83` are
r01a 1607 passed / 19 ignored + 19 doctests, veridian-vfs-core 1328
passed, microtensor-kv-cache 78 passed, and microtensor-core 45 passed,
and all reconcile exactly on their FIRST attempts this wave (no
`cargo clean -p` rerun was needed or spent — see the note in §1).

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a and vfs-core runs (it does not
affect the count). The shell gates ran from the worktree root. The kernel
build is the exception explained after the table in §1: it must run from
the worktree root so cargo discovers `.cargo/config.toml`. Disk started
at 12,891,684,864 bytes free (13G, 85% on the 80G filesystem) and closed
at 12,177,133,568 bytes free (12G, 86%) after temp cleanup (§8); the
shared filesystem moved down under parallel lanes during the run. No
image over 20MB was built: the only artifacts were the 8,388,608-byte D1
image and the 15,656,960-byte ESP tar under `/tmp`, both deleted after
capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 on the FIRST attempt (no clean needed) — `1607 passed; 0 failed; 19 ignored` (1626 listed); doc-tests `0 passed; 1 ignored` plus merged `19 passed`. Exactly the `cb3f1bc83` baseline; delta 0 |
| veridian-vfs-core | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` (from `/tmp`) | rc 0 on the FIRST attempt (no clean needed) — `1328 passed; 0 failed; 0 ignored` + `1 passed` doc-test. Exactly the `cb3f1bc83` baseline; delta 0 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.69s, 500 warnings (kernel bin); ELF 12,415,320 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the baseline; delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the `cb3f1bc83` baseline; delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=37 fail=0` (37 OK lines, migration list closed) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 16 tests`, `OK` |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `cb3f1bc83`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Shared-target note (honest attempt record): every host suite passed on
its FIRST attempt this wave (rc 0 for r01a-host, veridian-vfs-core,
microtensor-kv-cache, and microtensor-core; each exactly one attempt),
so the one sanctioned per-package `cargo clean -p` rerun was NOT spent
on any package. There is no first-attempt failure to record this wave;
no foreign-residue failure occurred.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk` (plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path`
misses the worktree `.cargo/config.toml` rustflags (kernel linker
script); the from-root invocation above is rc 0.

## 2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:605` (the `#[panic_handler]` fn
  at lines 604-610), plus `the #[alloc_error_handler] in libveridian
  conflicts with allocation error handler in: std`; `could not compile
  virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous
  errors`. Zero tests ran. The crate is bin-only (`src/main.rs` only),
  so there is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above), exactly the `cb3f1bc83` baseline.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `cb3f1bc83` this wave. No
agent payload was rebuilt: the four staged payloads were already present
in the shared target and each SHA-256 hash-matched `tools/esp-sha256.pin`
exactly before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci11-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci11-d1.img` agreed. The temporary image was deleted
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
They were copied (not rebuilt) to `/tmp/lane9ci11-espstage` under their
`.elf` names, re-hashed there with the same four digests, and checked
with `bash tools/build-esp.sh --check-pin /tmp/lane9ci11-initramfs.tar
/tmp/lane9ci11-espstage`: rc 0, `bytes=15656960`,
`sha256=7c8f6dc001e7ef4ef665d211873e3b0a6431e0700eca3bba4241b02723f98827`,
`sha256_build2` identical, `reproducible=twice-byte-identical`,
`pin=match (tools/esp-sha256.pin)`, and all four `payload.*` digests
printed by the script match the pin. The temporary tar and stage
directory were deleted after capture. This re-proves only that the archive
built from these staged bytes still matches the pin; generation
reproducibility (byte-identical payload rebuild) remains as proven in
wave 4 and stated in `docs/validation/reproducible-esp-lane9w10.md` §3,
with the same ceiling: this checkout path, host, and pinned toolchain
only; cross-path rustc path embedding is not claimed, and the pin detects
such drift. The optional release/feature-dependent virtio driver payload
and the non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`)
remain unpinned by design.

## 4. Init link with FORCED relink on cb3f1bc83

`touch init/src/main.rs` (mtime only; `git status` stayed clean, no
content change), then the canonical release link verbatim from
`tools/run-phase4-virtio.sh` `build_disk` (init build at line 141):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

rc 0 with `Compiling init v0.1.0` and `Finished release profile` in
2.13s — i.e. init genuinely recompiled and relinked, not a fresh-cache
no-op (11 pre-existing warnings in the init bin). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime from `2026-12-09 16:05:38` (pre-touch) to
`2026-12-09 16:07:59` (forced relink) and is **305384 bytes —
size-identical to the 305384-byte wave-12 baseline** (sha256
`79e85f491ab62b0411d0462403c83abff8f30c92808fe1b814bae25b2a8016ec`,
identical to the pre-touch hash observed this run; only size equality to
the baseline is claimed, not byte identity to it), and `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. Compile/link evidence only: guest execution remains
unverified without QEMU (§6).

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed`.
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=37 fail=0`: bash -n clean (8 scripts, including
  `run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh`, `run-r02bi3ar2-kvm.sh`,
  and `build-esp.sh`); one preserving `build-esp.sh` call in each of
  `run-phase4-virtio.sh`, `run-qemu-linux-kvm.sh`,
  `run-iommu-kvm.sh`, `run-r02b-ilc-kvm.sh`, `run-r02bi3a-kvm.sh`,
  `run-r02bi3af-kvm.sh`, and `run-r02bi3ar2-kvm.sh`; zero bare-tar
  sites remain in `tools/run-*.sh` (the ESP migration list is closed);
  for base, +virtio, qemu-multi, qemu-single, iommu, ilc, i3a, i3af,
  and i3ar2 member sets the payload SHA-256s and member sets are
  identical before/after with ustar magic at offset 257; missing
  member fails closed. (37 this wave; the wave-11 base reported 33.)
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 16 tests`, `OK` (marker anchoring, 124-timeout semantics,
  W+X audit surfacing, CLI exit codes 0/1/2).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `cb3f1bc83`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (freshly checked this run, at start and again
  after cleanup). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane. **BOOTED:
  not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `cb3f1bc83` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§4,
  compile/link evidence only).
- Evidence ceiling of this lane: host unit/invariant suites + shell
  gates + lane6 fake fixtures (§5) + host-side pin re-verification (§3;
  D1 fresh double-build, ESP from staged payloads with no payload
  rebuild) + the kernel build (§1) + the forced init release link (§4).
  Anything requiring a booted guest remains environment-conditioned
  until a host with QEMU runs it.

## 7. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci11`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `cb3f1bc83` this run. r01a, vfs-core, kv-cache, and
  microtensor-core all match their baselines exactly (delta 0) on their
  FIRST attempts (rc 0, no clean spent; §1 note).
- kv-cache: **78 passed** (§2) — covered, exactly the baseline.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 305384 bytes = baseline (§4).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 8. Disk state and temp cleanup (cb3f1bc83)

`df -B1 /` before: 80G filesystem, 68,395,274,240 bytes used,
**12,891,684,864 bytes free (85%)**. No cache purge was performed
this wave: no `cargo clean -p` rerun was needed (§1 note), free space
never approached critical, and this lane's scope was the gate matrix
plus pin re-verification plus the forced init relink only.
`df -B1 /` after temp cleanup: **12,177,133,568 bytes free (86%)**
(the shared filesystem moved down under parallel lanes this wave).

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci11-d1.img` (8,388,608 bytes),
`/tmp/lane9ci11-espstage/` and `/tmp/lane9ci11-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci11-*.log`. No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` or the shared target was deleted by this lane (the
init `touch` in §4 changed a source mtime only).
