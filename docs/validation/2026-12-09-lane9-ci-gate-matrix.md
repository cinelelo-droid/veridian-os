# Lane 9 CI gate matrix on wave-15 tip 760849380 + both pins + forced init relink + init section baseline + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci14`, from wave-15 integrated tip
`7608493800a813f0671b15d256dc707481c763e7` ("Dashboard: wave-15 integrated
section (argv2, empty RSDT, serial quieting, TESTED only)").
Worktree `/home/leonardo/wt/lane9w10` was found clean (`git status` empty)
but checked out on `orch2/lane9-ci13` (`9cf557904`, the wave-14 matrix
commit); `orch2/lane9-ci14` was created from `760849380` in the same
worktree before any edit, and that base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-14 matrix on `2b097304f` (r01a 1677
passed / 19 ignored + 19 doctests, veridian-vfs-core `--lib` 1335 passed,
microtensor-kv-cache 78 passed, microtensor-core 45 passed, lane6
16/42/24, init ELF 336112 bytes). The baselines on `760849380` are r01a
1708 passed / 19 ignored + 19 doctests, veridian-vfs-core 1339 passed,
microtensor-kv-cache 78 passed, microtensor-core 45 passed, and init ELF
336120 bytes (wave-15 baseline, release canonical). r01a reconciled on
its SECOND attempt after the one sanctioned per-package clean (see the
attempt record in §1); vfs-core, kv-cache, and microtensor-core each
reconciled on their FIRST attempt.

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a and vfs-core runs (it does not
affect the count). The shell gates ran from the worktree root. The kernel
build is the exception explained after the table in §1: it must run from
the worktree root so cargo discovers `.cargo/config.toml`. Disk started
at 10,656,247,808 bytes free (11G, 87% on the 80G filesystem) and closed
at 13,920,710,656 bytes free (14G, 83%) after temp cleanup (§8); the
increase is the sanctioned `cargo clean -p` below (5545 files, 5.0GiB
removed) net of rebuilds and parallel-lane traffic on the shared
filesystem. No image over 20MB was built: the only artifacts were the
8,388,608-byte D1 image and the 15,656,960-byte ESP tar under `/tmp`, both
deleted after capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | First attempt FAILED — `1688 passed; 20 failed; 19 ignored`, all 20 a PoisonError cascade from one root CDT-count assertion (`left: 10, right: 8` at `src/lib.rs:1057`); after ONE sanctioned `cargo clean -p r01a-host-invariants` (5545 files, 5.0GiB), second attempt rc 0 — `1708 passed; 0 failed; 19 ignored`; doc-tests `19 passed` plus `0 passed; 1 ignored` harness. Exactly the `760849380` baseline; delta 0 |
| veridian-vfs-core | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` (from `/tmp`) | rc 0 — lib `1339 passed; 0 failed; 0 ignored`, doc-tests `1 passed`. Exactly the `760849380` baseline; delta 0 (+4 vs the wave-14 matrix's 1335 on `2b097304f`) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.59s, 521 warnings (kernel bin); ELF 12,446,320 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the baseline; delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the `760849380` baseline; delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 26 tests`, `OK` (+2 vs wave-14's 24, see §5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `760849380`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Attempt record (honest): r01a-host FAILED its FIRST attempt this wave
(`1688 passed; 20 failed; 19 ignored`): one test,
`tests::cspace_authorization_failures_and_rights_reduction_use_real_operations`,
panicked on a global CDT-count assertion (`left: 10, right: 8` at
`kernel/tests/r01a-host/src/lib.rs:1057`) while holding the harness lock,
and the other 19 failures are the PoisonError cascade behind it (16 more
`test lock` / harness-mutex poisonings in `tests::` and `sysarg_matrix_tests::`).
1688 + 20 = 1708, i.e. every non-ignored test is accounted for and the
cascade explains the shortfall against the baseline exactly. Under the
shared-target foreign-residue rule this lane then spent its ONE sanctioned
per-package clean — `cargo clean -p r01a-host-invariants` (5545 files,
5.0GiB removed from the shared target) — and reran the full suite once:
rc 0, `1708 passed; 0 failed; 19 ignored` + 19 doctests, exactly the
baseline. No third attempt was taken. veridian-vfs-core, microtensor-kv-cache,
and microtensor-core each passed on their FIRST attempt (rc 0, exactly one
attempt each). virtio-blk-driver failed its single attempt with the
structural E0152 in §2, as expected; no clean was spent there, since a
clean cannot change a duplicate-lang-item error.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk` (plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path`
misses the worktree `.cargo/config.toml` rustflags (kernel linker
script); the from-root invocation above is rc 0. The wave-14 matrix
recorded the same build at 12,450,376 bytes with 513 warnings; this wave
records 521 warnings at 12,446,320 bytes (-4,056 bytes).

## 2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:605` (the `#[panic_handler]` fn),
  plus `the #[alloc_error_handler] in libveridian conflicts with
  allocation error handler in: std`; `could not compile
  virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous
  errors`. Zero tests ran. The crate is bin-only (`src/main.rs` only),
  so there is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above), exactly the `760849380` baseline.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `760849380` this wave. No
agent payload was rebuilt: the four staged payloads were already present
in the shared target and each SHA-256 hash-matched `tools/esp-sha256.pin`
exactly before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci14-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci14-d1.img` agreed. The temporary image was deleted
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
They were copied (not rebuilt) to `/tmp/lane9ci14-espstage` under their
`.elf` names, re-hashed there with the same four digests, and checked
with `bash tools/build-esp.sh --check-pin /tmp/lane9ci14-initramfs.tar
/tmp/lane9ci14-espstage`: rc 0, `bytes=15656960`,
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

## 4. Init link with FORCED relink on 760849380

`touch init/src/main.rs` (mtime only; `git status` stayed clean, no
content change), then the canonical release link verbatim from
`tools/run-phase4-virtio.sh` `build_disk` (init build at lines 140-141):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

Before the touch the shared-target release ELF already stood at the
wave-15 baseline: 336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`,
mtime `2026-12-09 17:32:38Z`. The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` and `Finished release
profile` in 1.87s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 pre-existing warnings in the init bin, plus 2 in
`veridian-vfs-proto`). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 17:37:33Z` and is **336120 bytes with
sha256 `9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`**
— size delta 0 against the wave-15 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the release
link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269528, data 408, bss 2097272, dec
2367208. Compile/link evidence only: guest execution remains unverified
without QEMU (§6).

### Init ELF sections: wave-15 baseline table for the next wave

Section sizes of the freshly linked wave-15 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-14
matrix recorded the same table for its ELF, which is what makes the
comparison below possible.

Against wave-14 (336112 bytes): **+8 bytes total, entirely in
`.rodata`** (77248 -> 77256); every executable section, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-14 table. Against the stated wave-15 baseline the total reconciles
exactly (336120, delta 0, byte-identical SHA-256 before and after the
forced relink); its carried `.rodata` figure of 77248 is the wave-14
value — the linked ELF on `760849380` carries 77256, which is exactly
the +8 that takes 336112 to 336120. The linked-input diff between
`2b097304f` and `760849380` (init links `veridian-shared`, `libveridian`,
and `veridian-vfs-proto`: `init/src/loader.rs` 32 changed,
`wire_transport.rs` +74, `fs_mock.rs` +23, `memory.rs` +120) therefore
nets to +8 bytes of `.rodata` and nothing else in the init link this
wave. No further attribution is claimed.

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (unchanged; the
  fixture file is unchanged between `2b097304f` and `760849380`).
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
  different artifact) — 42 this wave and 42 on wave-14 (fixture file
  unchanged between the tips).
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 26 tests`, `OK` (26 this wave vs 24 on wave-14; the +2
  are the wave-14 marker pins (`markers14`: Lane 6 boot14 advisory
  `acpi_rsdp` layout marker `4f9734f94` plus the wave-15 integrator pin
  update `7a13982e5`; the fixture file is the only one of the three
  changed between the tips: +70/-4 lines). The roster also covers
  advisory boot-step markers, the copy-to-user reason suffix, unanchored
  kernel/loader mentions, missing-sidecar handling, the
  overall-exit-status fallback, marker anchoring, 124-timeout semantics,
  W+X audit surfacing, and CLI exit codes 0/1/2.

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `760849380`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (freshly checked this run, at start and again
  after cleanup). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane. **BOOTED:
  not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `760849380` — including AGENTS.md RUN-01 items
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

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci14`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `760849380` this run. r01a matches its baseline exactly
  on its SECOND attempt after the one sanctioned per-package clean
  (§1 attempt record); vfs-core, kv-cache, and microtensor-core match
  their baselines exactly (delta 0) on their FIRST attempts.
- kv-cache: **78 passed** (§2) — covered, exactly the baseline.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§4); delta 0
  against the wave-15 baseline total, with the wave-15 section table
  recorded as the next wave's baseline (§4 section subsection; +8 B of
  `.rodata` against wave-14).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 8. Disk state and temp cleanup (760849380)

`df -B1 /` before: 80G filesystem, 70,630,711,296 bytes used,
**10,656,247,808 bytes free (87%)**. The one sanctioned
`cargo clean -p r01a-host-invariants` (§1) removed 5545 files (5.0GiB)
from the shared target; rebuilds plus parallel-lane traffic on the
shared filesystem moved the needle back partway. `df -B1 /` after temp
cleanup: **13,920,710,656 bytes free (83%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci14-d1.img` (8,388,608 bytes),
`/tmp/lane9ci14-espstage/` and `/tmp/lane9ci14-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci14-*.log` (absence of
`/tmp/lane9ci14-*` verified after deletion). No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in §4
changed a source mtime only; the `cargo clean -p` removed only
shared-target build artifacts of the one named package).
