# Lane 9 CI gate matrix on wave-4 tip + disk hygiene execution

Date: 2026-12-09. Branch: `orch2/lane9-ci3`, from solo-integration tip
`dc9c8f4b7` ("docs(orch): wave-4 integrated at bb6b1e65d, disk
reclaimed to 6.8G free"). Worktree `/home/leonardo/wt/lane9w10` was
found clean but checked out on `orch2/lane9-ci2` (`c55464af8`);
`orch2/lane9-ci3` was created from `dc9c8f4b7` in the same worktree
before any edit, and that branch tip is the base for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-3 matrix on `d964dba47`
(r01a 1310/19, vfs-core 1213); counts grew with wave-4 tests.

Host run discipline (shared-target caution): all `cargo test` runs from
`/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. Disk started critical
(7,259,484,160 bytes free, 92% used); regenerable incremental caches
were purged before the gates and again after them (§6), leaving
12,810,969,088 bytes free (85%). No image over 20MB was built: the
only artifact was the 15,656,960-byte ESP tar under `/tmp`, deleted
after capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1357 passed; 0 failed; 19 ignored` (lib suite, 1376 tests); doc-tests `0 passed; 1 ignored`; plus one additional `19 passed` suite. Matches the `dc9c8f4b7` baseline 1357/19 exactly; no clean-rerun needed |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-vfs-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1230 passed; 0 failed; 0 ignored` + `1 passed` doc-test (see note below) |
| virtio-blk-driver | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |
| microtensor-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed` |
| microtensor-kv-cache | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on the wave-4 tip. The
r01a count equality (1357 passed / 19 ignored) confirms the shared
target dir carried no foreign artifacts this run. The vfs-core lib
count observed here is 1230 passed, four above the 1226 figure in the
wave-4 task descriptor; `cargo test -- --list` on the same manifest
listed 1231 test entries (1230 lib + 1 doc), so the count is driven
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

## 3. Reproducible-image disposition — ESP pin re-checked, no rebuild

No ESP clean-rebuild was run this wave, by task direction: the pin
file was already verified in wave 4, and disk discipline forbade
rebuilding agent payloads. `--check-pin` was run only because the
payloads were already staged in the shared target, so no cargo build
was needed to re-check them.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin match,
re-verified from staged payloads.** The four payloads were present in
`/home/leonardo/veridian-os/target` (`x86_64-unknown-none/debug/`
`registry`, `llm_agent`, `vision_agent`, plus `dummy.safetensors` at
the target root), and each SHA-256 was compared to
`tools/esp-sha256.pin` before tarring — all four matched. They were
copied (not rebuilt) to `/tmp/lane9ci3-espstage` under their
`.elf` names and checked with `bash tools/build-esp.sh --check-pin
/tmp/lane9ci3-initramfs.tar /tmp/lane9ci3-espstage`: rc 0,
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

**D1 disk image (`tools/build-image.sh`): carried, not re-run.** No
D1 image was built this wave (disk discipline; the wave-3 lane
verified `sha256=e4af856c…668a5f4a`, `bytes=8388608` against
`tools/image-sha256.pin` on `d964dba47`). That verification is not
claimed as re-executed on `dc9c8f4b7`.

## 4. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` returns
  nothing (freshly checked this run; exit 127). No boot, TCG, or KVM
  campaign was run by this lane; no serial evidence exists for this
  base from this lane. **BOOTED: not validated anywhere in this
  document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `dc9c8f4b7` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`) and the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT).
- Evidence ceiling of this lane: host unit/invariant suites + shell
  gates + host-side ESP pin re-check from staged payloads (§3; no D1
  rebuild, no payload rebuild). Anything requiring a booted guest
  remains environment-conditioned until a host with QEMU runs it.

## 5. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci3`
  plus the disk deletions in §6 (outside the repo). The ESP builder,
  pin, and ESP doc stand as merged in wave 4; no code changed.
- TESTED: yes — full gate matrix in §1 executed on `dc9c8f4b7` this run.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 6. Disk hygiene execution (wave-4 tip)

Inventory was taken before any deletion (`df -B1`, `du` on the shared
target, `/home/leonardo/wt`, and `/tmp`). Free space at start:
7,259,484,160 bytes (92% used, 80G filesystem).

Itemized inventory before deletion:

- Shared target `/home/leonardo/veridian-os/target`: 7,089,778,688
  bytes total. `debug/` 6,061,965,312 (`incremental/` 5,056,733,184
  across 58 dirs; `build/` 1,143,590,912; no `deps/` or
  `.fingerprint/` present — host deps had already been removed, so
  gates below rebuilt them). `x86_64-unknown-none/` 999,133,184
  (`debug/incremental/` 713,801,728 across 26 dirs; `debug/build/`
  304,971,776). `x86_64-unknown-linux-gnu/` 11,055,104.
- Worktrees `/home/leonardo/wt`: 22,170,624,000 bytes across 55
  worktrees (source only; this worktree 138,989,568 bytes, no local
  `target/`). Other lanes' worktrees were inventoried only — nothing
  deleted there.
- `/tmp`: 4,013,731,840 bytes total. Largest entries:
  `lane9w5-fx` 2,214,744,064, `lane9work` 625,991,680, `irqw6`
  503,164,928, `lane2w2-host` 261,640,192, `vfshost` 249,643,008,
  `esp-base` 109,563,904; all modified 2026-12-09 13:00–13:57. No
  `*archon*` leftovers exist on this host.

Deleted — only regenerable caches that can be named safely, namely
cargo incremental dirs under the shared target (contents removed,
directories kept; no `cargo clean -p` of any package, so deps and
`build/` artifacts needed next wave are preserved):

- Before the gates: `target/debug/incremental/*` (5,056,733,184
  bytes) and `target/x86_64-unknown-none/debug/incremental/*`
  (713,801,728 bytes). Free space rose from 7,251,173,376 to
  12,863,635,456 bytes (+5,612,462,080).
- After the gates (incremental regrown by the builds: debug
  2,740,518,912, unknown-none 190,787,584): same two dirs emptied
  again. Free space at close: 12,810,969,088 bytes (85%); shared
  target down to 1,518,727,168 bytes (deps + build artifacts kept).
- This lane's own temp artifacts: `/tmp/lane9ci3-espstage/` and
  `/tmp/lane9ci3-initramfs.tar` (15,656,960 bytes) deleted after the
  §3 pin check; gate logs under `/tmp/lane9ci3-*.log` deleted after
  this doc was written.

Retained, deliberately: every other lane's `/tmp` scratch directory
above. Ownership is unconfirmed, mtimes are same-day, and sibling
lanes run in parallel on this host, so deleting them could destroy
live lane evidence. They are itemized here for the integrator or
their owners to remove once their lanes close. No worktree under
`/home/leonardo/wt` was deleted or trimmed.

Net effect: free space 7,259,484,160 → 12,810,969,088 bytes
(+5,551,484,928, 92% → 85% used) across both purges
(8,701,841,408 bytes of incremental cache removed in total, of which
2,931,306,496 regenerated during the gate runs and removed again).
