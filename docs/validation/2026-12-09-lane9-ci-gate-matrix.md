# Lane 9 CI gate matrix on wave-3 tip + ESP reproducibility completion

Date: 2026-12-09. Branch: `orch2/lane9-ci2`, from solo-integration tip
`d964dba47` ("docs(orch): wave-3 integrated at 0e637e19d, all gates
green, disk warning"). Worktree `/home/leonardo/wt/lane9w10` (clean at
start). This lane is the only lane running FULL suites this wave; all
results below were executed on this host on the base above, not copied
from prior logs. This supersedes the wave-2 matrix on `eb61a1206`
(r01a 1207/19, vfs-core 1184); counts grew with wave-3 tests.

Host run discipline (shared-target caution): all `cargo test` runs from
`/tmp` with `--manifest-path`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. Disk was critical
throughout (4.3G free at start, under 1G free at close); every image
built stayed at or under 100MB (D1 image 8MiB, ESP tar 15MiB) and
proof artifacts were deleted after capture.

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1310 passed; 0 failed; 19 ignored` (lib suite, 1329 tests); doc-tests `0 passed; 1 ignored`; plus one additional `19 passed` suite. Matches the `d964dba47` baseline 1310/19 exactly; no clean-rerun needed |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-vfs-core | `cargo test --manifest-path crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1213 passed; 0 failed; 0 ignored` + `1 passed` doc-test |
| virtio-blk-driver | `cargo test --manifest-path crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |
| microtensor-core | `cargo test --manifest-path crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored` |
| microtensor-kv-cache | `cargo test --manifest-path crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on the wave-3 tip. The
r01a count equality (1310 passed / 19 ignored) confirms the shared
target dir carried no foreign artifacts this run.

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

## 3. Reproducible-image disposition — D1 verified, ESP completed

**D1 disk image (`tools/build-image.sh`, Lane 9 Wave-9): re-verified
green on this base.** Observed output matches
`tools/image-sha256.pin` exactly (`sha256=e4af856c…668a5f4a`,
`bytes=8388608`, `reproducible=twice-byte-identical`).

**ESP `initramfs.tar` (`tools/build-esp.sh`): completed this lane.**
The wave-2 matrix left WIP `1affb6a8c` unmerged because its referenced
doc and pin did not exist and it pinned archive metadata only. This
lane cherry-picked the draft, fixed its stale union-plan header, and
supplied both missing pieces: `tools/esp-sha256.pin` (archive digest
plus per-payload digests) and
`docs/validation/reproducible-esp-lane9w10.md`. Payload generation
was proven byte-identical under clean rebuild for all three agents
(registry/llm/vision, debug `x86_64-unknown-none`) and for
`dummy.safetensors`; the archive itself was built three times with
identical digest (`7c8f6dc0…23f98827`, 15,656,960 bytes) and extracted
payloads compared equal to the stage files. `--check-pin` reports
`pin=match`. Ceiling, stated in the ESP doc: generation
reproducibility is proven for this checkout path, host, and pinned
toolchain only; cross-path rustc path embedding is not claimed, and
the pin detects such drift. The optional release/feature-dependent
virtio driver payload and the non-tar ESP files (`BOOTX64.EFI`,
`kernel.bin`, `init.elf`) remain unpinned by design.

## 4. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` returns
  nothing. No boot, TCG, or KVM campaign was run by this lane; no
  serial evidence exists for this base from this lane. **BOOTED: not
  validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `d964dba47` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`) and the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT).
- Evidence ceiling of this lane: host unit/invariant suites + shell
  gates + host-side image rebuilds (D1 and ESP tar). Anything
  requiring a booted guest remains environment-conditioned until a
  host with QEMU runs it.

## 5. Status

- IMPLEMENTED: yes — this doc, `tools/build-esp.sh`, `tools/esp-sha256.pin`,
  and `docs/validation/reproducible-esp-lane9w10.md`.
- TESTED: yes — full gate matrix in §1 executed on `d964dba47` this run.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
