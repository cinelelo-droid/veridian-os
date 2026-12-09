# Lane 9 CI gate matrix on wave-6 tip + both image pins + init link spot-check

Date: 2026-12-09. Branch: `orch2/lane9-ci5`, from solo-integration tip
`7635120f6` ("docs(orch): wave-6 integrated at 9923f06fb, B1 cleared,
pins updated"). Worktree `/home/leonardo/wt/lane9w10` was found clean
but checked out on `orch2/lane9-ci4` (`9a768300d`, the wave-5 matrix
commit, already merged into the tip via `fe54ba4e1`);
`orch2/lane9-ci5` was created from `7635120f6` in the same worktree
before any edit, and that branch base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-5 matrix on `9ee3371b7`
(r01a 1419/19, vfs-core 1234); the r01a count grew with wave-6 tests
(B1 vfs-boot wiring, entry-window admission, stored-plan usercopy).

Host run discipline (shared-target caution): all `cargo test` runs from
`/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. Disk started at about
8.3G free (90% used on the 80G filesystem) and closed at
8,427,249,664 bytes free (90%) after the gate builds; no incremental
purge was needed or performed this wave. No image over 20MB was built:
the only artifacts were the 8,388,608-byte D1 image and the
15,656,960-byte ESP tar under `/tmp`, both deleted after capture, and
no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1451 passed; 0 failed; 19 ignored` (1470 tests); doc-tests `0 passed; 1 ignored`; plus one additional `19 passed` suite. Matches the `7635120f6` baseline 1451/19 exactly; no clean-rerun needed |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-vfs-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1234 passed; 0 failed; 0 ignored` + `1 passed` doc-test |
| virtio-blk-driver | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |
| microtensor-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed` |
| microtensor-kv-cache | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on the wave-6 tip. The
r01a count equality (1451 passed / 19 ignored, 1470 listed) confirms
the shared target dir carried no foreign artifacts this run, so the
`cargo clean -p r01a-host-invariants` rerun caution was not triggered.
The vfs-core count is exactly the expected 1234 passed (plus the 1
doc-test), with zero failed or ignored.

## 2. Honest limits (E0152 and empty suites)

- **virtio-blk-driver — structural host-test block, not a test failure:**
  `cargo test` fails to link with `error[E0152]: found duplicate lang
  item panic_impl` and an `#[alloc_error_handler]` conflict against
  `std` (via `libveridian`). The crate is bin-only, so there is no
  host-testable target at all. Its tests, if any, can only run inside
  a kernel/QEMU context. Recorded as BLOCKED-STRUCTURAL; do not read
  this as a pass.
- **microtensor-kv-cache — zero coverage, not a pass:** compiles
  cleanly (rc 0) but defines zero tests; every suite reports
  `running 0 tests`. Any future coverage claim for this crate needs
  new tests written first.
- **microtensor-core** is the only microtensor crate with real host
  tests: 45 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `7635120f6` this wave. No
agent payload was rebuilt: the ESP check ran from payloads already
staged in the shared target, so no cargo build was needed for it.
Both staged payload digests and the D1 digest match their pin files
exactly.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci5-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`,
`python=Python 3.12.3`, `rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly. The temporary image
was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin match,
re-verified from staged payloads.** The four payloads were present in
`/home/leonardo/veridian-os/target` (`x86_64-unknown-none/debug/`
`registry`, `llm_agent`, `vision_agent`, plus `dummy.safetensors` at
the target root), and each SHA-256 was compared to
`tools/esp-sha256.pin` before tarring — all four matched
(registry `2c74a352…`, llm_agent `c1baec48…`, vision_agent
`7b5eea23…`, dummy `155b2f7b…`). They were copied (not rebuilt) to
`/tmp/lane9ci5-espstage` under their `.elf` names and checked with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci5-initramfs.tar
/tmp/lane9ci5-espstage`: rc 0, `sha256=7c8f6dc0…23f98827`,
`bytes=15656960`, `reproducible=twice-byte-identical`, `pin=match`.
The temporary tar and stage directory were deleted after capture.
This re-proves only that the archive built from these staged bytes
still matches the pin; generation reproducibility (byte-identical
payload rebuild) remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md`, with the same ceiling:
this checkout path, host, and pinned toolchain only; cross-path rustc
path embedding is not claimed, and the pin detects such drift. The
optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## 4. Init link spot-check on the wave-6 tip

Wave-6 Lane 1 cleared the VFS seam B1 by linking `veridian-vfs-core`
into `init` (`50656faa8`); its recorded gate was a release link with
the init RUSTFLAGS producing a 301176-byte ELF. Re-run verbatim on
`7635120f6` (init sources unchanged since `50656faa8`):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`

rc 0 (`Finished release profile`, warnings only — 11 pre-existing
warnings including the `memcpy`/`memset` suspicious-runtime-symbol
notes in `init/src/main.rs`). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
is 301176 bytes — byte-size identical to the wave-6 Lane 1 record —
and `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, not stripped`. Compile/link evidence only:
the B1 construction step in a booted guest remains unverified without
QEMU (§5), exactly as Lane 1 recorded. No forced relink was performed
(the shared target was not cleaned, to avoid disturbing parallel
lanes); the size equality is against the same unchanged init sources.

## 5. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` returns
  nothing (freshly checked this run; exit 127). No boot, TCG, or KVM
  campaign was run by this lane; no serial evidence exists for this
  base from this lane. **BOOTED: not validated anywhere in this
  document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `7635120f6` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the wave-6 B1 guest construction step
  (§4, compile/link evidence only).
- Evidence ceiling of this lane: host unit/invariant suites + shell
  gates + host-side pin re-verification (§3; D1 fresh double-build,
  ESP from staged payloads with no payload rebuild) + the init
  release-link spot-check (§4). Anything requiring a booted guest
  remains environment-conditioned until a host with QEMU runs it.

## 6. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci5`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as
  merged in earlier waves; no code changed.
- TESTED: yes — full gate matrix in §1 executed on `7635120f6` this run.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link spot-check: rc 0, ELF 301176 bytes (§4).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 7. Disk state and temp cleanup (wave-6 tip)

Free space at start: about 8.3G (90% used, 80G filesystem). No cache
purge was performed this wave: free space never approached critical,
and this lane's scope was the gate matrix plus pin re-verification
plus the init spot-check only. Free space at close: 8,427,249,664
bytes (90%) after the gate builds wrote to the shared target.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci5-d1.img` (8,388,608 bytes),
`/tmp/lane9ci5-espstage/` and `/tmp/lane9ci5-initramfs.tar`
(15,656,960 bytes), and the gate logs `/tmp/lane9ci5-*.log`. No image
over 20MB was built, no new target directory was created, and nothing
under `/home/leonardo/wt` or the shared target was deleted by this
lane.

