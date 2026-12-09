# Lane 9 CI gate matrix on wave-2 tip + reproducible-image disposition

Date: 2026-12-09. Branch: `orch2/lane9-ci`, from solo-integration tip
`eb61a12064595cd7c0d75ab4710241409f58a77a` ("docs(orch): wave-2 integrated
at 1dbbb0dff, gates green, WIP preserved, wave-3 map"). Worktree
`/home/leonardo/wt/lane9w10` (clean at start). This lane is the only lane
running FULL suites this wave; all results below were executed on this
host on the base above, not copied from prior logs.

Host run discipline (shared-target caution): all `cargo test` runs from
`/tmp` with `--manifest-path`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. Disk at end of run: 4.7G free
(80G volume, 94% used) — no disk images above 100MB were built.

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1207 passed; 0 failed; 19 ignored` (lib suite, 1226 tests); doc-tests `0 passed; 1 ignored`; plus one additional `19 passed` suite. Matches integrated baseline 1207/19 exactly; no clean-rerun needed |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-vfs-core | `cargo test --manifest-path crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1184 passed; 0 failed; 0 ignored` + `1 passed` doc-test |
| virtio-blk-driver | `cargo test --manifest-path crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |
| microtensor-core | `cargo test --manifest-path crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored` |
| microtensor-kv-cache | `cargo test --manifest-path crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on the wave-2 tip. The r01a
count equality (1207 passed / 19 ignored) confirms the shared target dir
carried no foreign artifacts this run.

## 2. Honest limits (E0152 and empty suites)

- **virtio-blk-driver — structural host-test block, not a test failure:**
  `cargo test` fails to link with `error[E0152]: found duplicate lang item
  panic_impl` and an `#[alloc_error_handler]` conflict against `std`
  (via `libveridian`). The crate is bin-only (`--lib` probe: `error: no
  library targets found in package virtio-blk-driver`), so there is no
  host-testable target at all. Its tests, if any, can only run inside a
  kernel/QEMU context. Recorded as BLOCKED-STRUCTURAL; do not read this
  as a pass.
- **microtensor-kv-cache — zero coverage, not a pass:** compiles cleanly
  (rc 0) but every source file contains 0 `#[test]` functions; both test
  suites report `running 0 tests`. Any future coverage claim for this
  crate needs new tests written first.
- **microtensor-core** is the only microtensor crate with real host
  tests: 45 passed.

## 3. Reproducible-image disposition — ONE path recommended

**Recommended and merged path: Lane 9 Wave-9 (`orch/lane9-repro`,
`ef7b7c87f`) — `tools/build-image.sh` + `tools/image-sha256.pin`.**

Evidence it runs green host-side today on this base (rebuilt 2026-12-09,
before merging):

```text
path=target/d1/storage-d1.img
bytes=8388608
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a
reproducible=twice-byte-identical
python=Python 3.12.3
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)
host=x86_64-unknown-linux-gnu
source_date_epoch=0
```

Digest equals the pin (`tools/image-sha256.pin`) exactly; size 8,388,608
bytes (8 MiB, within disk limits). The script wraps the canonical
`tools/build_d1_disk.py` (already on this base; ADR-0006 fixed layout),
pins `LC_ALL=C`/`TZ=UTC`/`SOURCE_DATE_EPOCH=0`/`PYTHONHASHSEED=0`, builds
twice from clean state, and aborts on any digest mismatch. Merged files
(taken unchanged from `ef7b7c87f`): `tools/build-image.sh`,
`tools/image-sha256.pin`, `docs/validation/reproducible-image-lane9w9.md`.

**Not merged: preserved WIP `1affb6a8c` (`tools/build-esp.sh`, 178 lines).**
Reasons: (a) it references artifacts that do not exist on its own commit —
`docs/validation/reproducible-esp-lane9w10.md` and `tools/esp-sha256.pin`
(script header line 31, pin-check block line 161) — so its `--check-pin`
mode cannot pass as preserved; (b) by its own header (lines 27–31) it pins
only archive metadata, not payload bytes, because rustc-built agent ELFs
embed source paths — the archive digest is therefore conditional on
identical pre-built payloads and is not end-to-end reproducible today;
(c) its own union plan (lines 33–38) anticipates folding into
`build-image.sh` as the `esp` step once Wave-9 lands, rather than existing
as a second builder. Disposition: keep preserved on
`orch/lane9-esp-repro`; revisit only with its doc + pin committed and a
payload-pinned double-build demonstrated. The D1 disk image (this merge)
and the ESP tar (that WIP) are different artifacts; this lane ships the
one that is complete and green.

## 4. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` and
  `qemu-system-aarch64` both return nothing. No boot, TCG, or KVM campaign
  was run by this lane; no serial evidence exists for this base from this
  lane. **BOOTED: not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as it
  was at `eb61a1206` — including AGENTS.md RUN-01 items (`F-E2E-SOAK-2`,
  `F-E2E-SVC-4`, `F-E2E-VFS-5`) and the D1 boot gate described in
  `docs/validation/reproducible-image-lane9w9.md` §5 (command line verified
  by reading `tools/run-phase4-virtio.sh`, UNVALIDATED BY BOOT).
- Evidence ceiling of this lane: host unit/invariant suites + shell gates
  + host-side image rebuild. Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it.

## 5. Status

- IMPLEMENTED: yes — this doc + merged Wave-9 builder/pin/doc (above).
- TESTED: yes — full gate matrix in §1 executed on `eb61a1206` this run.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
