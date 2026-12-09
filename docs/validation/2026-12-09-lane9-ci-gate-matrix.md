# Lane 9 CI gate matrix on wave-5 tip + both image pins re-verified fresh

Date: 2026-12-09. Branch: `orch2/lane9-ci4`, from solo-integration tip
`9ee3371b7` ("docs(orch): wave-5 integrated at 54c1376cd, disk
recovered to 12G free"). Worktree `/home/leonardo/wt/lane9w10` was
found clean but checked out on `orch2/lane9-ci3` (`989c7ca07`, the
wave-4 matrix commit, already merged into the tip via `b6fe3d6ad`);
`orch2/lane9-ci4` was created from `9ee3371b7` in the same worktree
before any edit, and that branch base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-4 matrix on `dc9c8f4b7`
(r01a 1357/19, vfs-core 1230); counts grew with wave-5 tests.

Host run discipline (shared-target caution): all `cargo test` runs from
`/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. Disk started at
11,827,675,136 bytes free (86% used) and closed at 10,105,733,120
bytes free (88%) after the gate builds; no incremental purge was
needed or performed this wave. No image over 20MB was built: the only
artifacts were the 8,388,608-byte D1 image and the 15,656,960-byte ESP
tar under `/tmp`, both deleted after capture, and no agent payload was
rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1419 passed; 0 failed; 19 ignored` (lib suite, 1438 tests); doc-tests `0 passed; 1 ignored`; plus one additional `19 passed` suite. Matches the `9ee3371b7` baseline 1419/19 exactly; no clean-rerun needed |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-vfs-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1234 passed; 0 failed; 0 ignored` + `1 passed` doc-test (see note below) |
| virtio-blk-driver | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |
| microtensor-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed` |
| microtensor-kv-cache | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on the wave-5 tip. The
r01a count equality (1419 passed / 19 ignored) confirms the shared
target dir carried no foreign artifacts this run. The vfs-core lib
count observed here is 1234 passed, four above the 1230 figure in the
wave-5 task descriptor; `cargo test -- --list` on the same manifest
listed 1235 test entries (1234 lib + 1 doc), so the count is driven
by this worktree's source, with zero failed or ignored. The delta is
recorded as observed rather than forced to the descriptor figure; no
clean-rerun was triggered (that caution applies to r01a counts).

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

Both pins were re-executed from scratch on `9ee3371b7` this wave; the
wave-4 "carried-not-rerun" debt for the D1 image is closed. No agent
payload was rebuilt: the ESP check ran from payloads already staged in
the shared target, so no cargo build was needed for it.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci4-d1.img` from this worktree:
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
`tools/esp-sha256.pin` before tarring — all four matched. They were
copied (not rebuilt) to `/tmp/lane9ci4-espstage` under their `.elf`
names and checked with `bash tools/build-esp.sh --check-pin
/tmp/lane9ci4-initramfs.tar /tmp/lane9ci4-espstage`: rc 0,
`sha256=7c8f6dc0…23f98827`, `bytes=15656960`,
`reproducible=twice-byte-identical`, `pin=match`. The temporary tar
and stage directory were deleted after capture. This re-proves only
that the archive built from these staged bytes still matches the
pin; generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md`, with the same ceiling:
this checkout path, host, and pinned toolchain only; cross-path rustc
path embedding is not claimed, and the pin detects such drift. The
optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## 4. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` returns
  nothing (freshly checked this run; exit 127). No boot, TCG, or KVM
  campaign was run by this lane; no serial evidence exists for this
  base from this lane. **BOOTED: not validated anywhere in this
  document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `9ee3371b7` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`) and the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT).
- Evidence ceiling of this lane: host unit/invariant suites + shell
  gates + host-side pin re-verification (§3; D1 fresh double-build,
  ESP from staged payloads with no payload rebuild). Anything
  requiring a booted guest remains environment-conditioned until a
  host with QEMU runs it.

## 5. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci4`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as
  merged in earlier waves; no code changed.
- TESTED: yes — full gate matrix in §1 executed on `9ee3371b7` this run.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 6. Disk state and temp cleanup (wave-5 tip)

Free space at start: 11,827,675,136 bytes (86% used, 80G filesystem).
No cache purge was performed this wave: free space never approached
critical, and this lane's scope was the gate matrix plus pin
re-verification only (no disk-hygiene execution task this wave). Free
space at close: 10,105,733,120 bytes (88%) after the gate builds wrote
to the shared target.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci4-d1.img` (8,388,608 bytes),
`/tmp/lane9ci4-espstage/` and `/tmp/lane9ci4-initramfs.tar`
(15,656,960 bytes), and the gate logs `/tmp/lane9ci4-*.log`. No image
over 20MB was built, no new target directory was created, and nothing
under `/home/leonardo/wt` or the shared target was deleted by this
lane.
