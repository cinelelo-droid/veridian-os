# Lane 9 CI gate matrix on wave-19 tip ce8c81aed + both pins + forced init relink + vb_decide spot + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci18`, from wave-19 integrated tip
`ce8c81aed8bd84b60f97b38ed524537a6472e034` ("Dashboard: wave-19 section
(tip c892f217c, TESTED only)"). Worktree `/home/leonardo/wt/lane9w10` was
found clean (`git status` empty) but checked out on `orch2/lane9-ci17`
(`68dbe7661`, the wave-18 matrix commit, not the base);
`orch2/lane9-ci18` was created from `ce8c81aed` in the same worktree before
any edit, and that base is the source for every result below. This lane is
the only lane running FULL suites this wave; all results were executed on
this host on the base above, not copied from prior logs. This supersedes
the wave-18 matrix on `5cfb4d1f3` (r01a 1774 passed / 19 ignored + 19
doctests, veridian-vfs-core lib 1354 passed, shared `vb_decide` filtered
64 passed, microtensor-kv-cache 78 passed, microtensor-core 45 passed,
lane6 16/42/31, init ELF 336120 bytes). The baselines on `ce8c81aed` are
r01a 1793 passed / 19 ignored + 19 doctests, veridian-vfs-core lib 1358
passed, shared `vb_decide` filtered 68 passed, microtensor-kv-cache 78
passed, microtensor-core 45 passed, lane6 16/42/32, and init ELF 336120
bytes (release canonical). Every suite reconciled on its FIRST attempt
this wave; no sanctioned per-package clean was spent (see the attempt
record in §1).

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from the
worktree root. The kernel build is the exception explained after the
table in §1: it must run from the worktree root so cargo discovers
`.cargo/config.toml`. Disk started at 10,076,176,384 bytes free (88% on
the 80G filesystem) and closed at 10,037,948,416 bytes free (88%) after
temp cleanup (§8); no clean was spent this wave, and parallel-lane
traffic on the shared filesystem accounts for the net decrease. No image
over 20MB was built: the only artifacts were the 8,388,608-byte D1 image
and the 15,656,960-byte ESP tar under `/tmp`, both deleted after capture,
and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1793 passed; 0 failed; 19 ignored` (1812 run); doc-tests `19 passed` plus `0 passed; 1 ignored` harness. Exactly the `ce8c81aed` baseline; delta 0 (+19 vs the wave-18 matrix's 1774 on `5cfb4d1f3`) |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1358 passed; 0 failed; 0 ignored`. Exactly the `ce8c81aed` baseline; delta 0 (+4 vs the wave-18 matrix's 1354) |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `68 passed; 0 failed; 0 ignored; 45 filtered out`. Matches the 68 `#[test]` functions in `shared/src/vb_decide.rs` (`mod tests` at line 1946); delta 0 (+4 vs the wave-18 matrix's 64) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.57s, 544 warnings (kernel bin); ELF 12,436,856 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the baseline; delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the `ce8c81aed` baseline; delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 32 tests`, `OK` (32 this wave vs 31 on wave-18; see §5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `ce8c81aed`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide` (filtered), microtensor-kv-cache, and microtensor-core each
passed on their FIRST attempt this wave (rc 0, exactly one attempt each,
exactly their baselines). No stale-binary phantom occurred and NO
sanctioned per-package clean was spent on any package. The exact package
names were read from the manifests before any clean was considered
(`r01a-host-invariants` from `kernel/tests/r01a-host/Cargo.toml`,
`veridian-shared` from `shared/Cargo.toml`, `veridian-vfs-proto` from
`crates/veridian-vfs-core/Cargo.toml`); none was needed. In particular
shared `vb_decide` passed first attempt with `68 passed`: the four
`substate_*` tests that were phantom names on `5cfb4d1f3` (wave-18
matrix §1) now exist in `ce8c81aed` source (`git diff 5cfb4d1f3..ce8c81aed`
for `shared/src/vb_decide.rs` is +697 lines with exactly four new
`#[test]` functions:
`substate_accessor_exact_value_spots`,
`substate_accessor_grid_agrees_with_held_fields`,
`substate_forged_dirty_sessions_agree_until_reset`,
`substate_grid_covers_every_non_ready_entry_origin`), so the 68 count
matches the 68 `#[test]` functions in source with no clean and no rerun.
virtio-blk-driver failed its single attempt with the structural E0152 in
§2, as expected; no clean was spent there, since a clean cannot change a
duplicate-lang-item error.

Kernel-build note: the kernel command was run from the worktree root, as
in `tools/run-phase4-virtio.sh` `build_disk` (plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path`
misses the worktree `.cargo/config.toml` rustflags (kernel linker
script); the from-root invocation above is rc 0. The wave-18 matrix
recorded the same build at 12,438,288 bytes with 538 warnings; this wave
records 544 warnings at 12,436,856 bytes (-1,432 bytes, +6 warnings). No
further attribution is claimed for the kernel size delta.

## 2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Zero tests
  ran. The crate is bin-only (`src/main.rs` only), so there is no
  host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above), exactly the `ce8c81aed` baseline.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 68 passed, 45 filtered out (the rest of `veridian-shared`), on
  its first attempt with no clean spent (§1 attempt record).

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `ce8c81aed` this wave. No
agent payload was rebuilt: the four staged payloads were already present
in the shared target and each SHA-256 hash-matched `tools/esp-sha256.pin`
exactly before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci18-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci18-d1.img` agreed. The temporary image was deleted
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
They were copied (not rebuilt) to `/tmp/lane9ci18-espstage` under their
`.elf` names, re-hashed there with the same four digests, and checked
with `bash tools/build-esp.sh --check-pin /tmp/lane9ci18-initramfs.tar
/tmp/lane9ci18-espstage`: rc 0, `bytes=15656960`,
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

## 4. Init link with FORCED relink on ce8c81aed

`touch init/src/main.rs` (mtime only; `git status` stayed clean, no
content change), then the canonical release link verbatim from
`tools/run-phase4-virtio.sh` `build_disk` (init build with the
`-Tinit/linker.ld` rustflags):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

Before the touch the shared-target release ELF already stood at the
wave-19 baseline: 336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`,
mtime `2026-12-09 18:14:14Z`. The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` (after `veridian-shared`,
`veridian-vfs-proto`, and `libveridian`) and `Finished release
profile` in 1.90s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 pre-existing warnings in the init bin). The linked
ELF `/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 18:16:59Z` and is **336120 bytes with
sha256 `9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`**
— size delta 0 against the wave-19 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the release
link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269528, data 408, bss 2097272, dec
2367208. Compile/link evidence only: guest execution remains unverified
without QEMU (§6).

### Init ELF sections: wave-19 baseline table for the next wave

Section sizes of the freshly linked wave-19 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-18
matrix recorded the same table for its ELF, which is what makes the
comparison below possible.

Against wave-18 (336120 bytes): **delta 0 in every section** — `.text`,
all five service/shell text sections, `.rodata`, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-18 table, and the total SHA-256 is identical before and after the
forced relink. The linked inputs did change between `5cfb4d1f3` and
`ce8c81aed` (`init/src/loader.rs` 16 lines changed per
`git diff --stat 5cfb4d1f3..ce8c81aed`; `shared/src/vb_decide.rs` +697
lines with exactly four new `#[test]` functions, §1 attempt record),
yet the linked ELF is byte-identical, so the changed code does not reach
the init link output. No further attribution is claimed.

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-18).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0`: bash -n clean (8 scripts, including
  `run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh`, `run-r02bi3ar2-kvm.sh`,
  and `build-esp.sh`); one preserving `build-esp.sh` call in each of
  `run-phase4-virtio.sh`, `run-qemu-linux-kvm.sh`,
  `run-iommu-kvm.sh`, `run-r02b-ilc-kvm.sh`, `run-r02bi3a-kvm.sh`,
  `run-r02bi3af-kvm.sh`, and `run-r02bi3ar2-kvm.sh`; zero bare-tar
  sites in `tools/run-*.sh`; for base, +virtio, qemu-multi, qemu-single,
  iommu, ilc, i3a, i3af, and i3ar2 member sets the payload SHA-256s and
  member sets are identical before/after with ustar magic at offset 257;
  missing member fails closed; and five tail checks (create-disk.ps1
  pinned single bare-tar site, its FAT placeholder pinned, tools sweep
  exactly-one-bare-site, zero cpio constructions, D1 image pinned as a
  different artifact) — 42 this wave and 42 on wave-18.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 32 tests`, `OK` (32 this wave vs 31 on wave-18; net +1:
  `test_wave18_llm_and_vision_agent_argv_lines_matched` added, per
  `git diff 5cfb4d1f3..ce8c81aed` for that fixture). The roster also
  covers advisory boot-step markers, the copy-to-user and TCB
  configure/start reason suffixes, unanchored kernel/loader mentions,
  missing-sidecar handling, the overall-exit-status fallback, marker
  anchoring, 124-timeout semantics, W+X audit surfacing, and CLI exit
  codes 0/1/2.

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `ce8c81aed`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (rc 127; freshly checked this run, at start and
  again after cleanup). No boot, TCG, or KVM campaign was run by this
  lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `ce8c81aed` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§5) + host-side pin
  re-verification (§3; D1 fresh double-build, ESP from staged payloads
  with no payload rebuild) + the kernel build (§1) + the forced init
  release link (§4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## 7. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci18`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `ce8c81aed` this run. r01a, vfs-core, kv-cache,
  microtensor-core, and shared `vb_decide` match their baselines exactly
  (delta 0) on their FIRST attempts; no sanctioned clean was spent (§1
  attempt record).
- kv-cache: **78 passed** (§2) — covered, exactly the baseline.
- vb_decide spot: **68 passed** filtered (§1, §2) — exactly the baseline.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§4); delta 0
  against the wave-19 baseline total, with the wave-19 section table
  recorded as the next wave's baseline (§4 section subsection; every
  section identical to wave-18).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## 8. Disk state and temp cleanup (ce8c81aed)

`df -B1 /` before: 80G filesystem, 71,210,782,720 bytes used,
**10,076,176,384 bytes free (88%)**. No sanctioned per-package clean was
spent this wave (§1 attempt record); rebuilds plus parallel-lane traffic
on the shared filesystem moved the needle down overall. `df -B1 /` after
temp cleanup: **10,037,948,416 bytes free (88%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci18-d1.img` (8,388,608 bytes),
`/tmp/lane9ci18-espstage/` and `/tmp/lane9ci18-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci18-*.log` (absence of
`/tmp/lane9ci18-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in §4
changed a source mtime only).
