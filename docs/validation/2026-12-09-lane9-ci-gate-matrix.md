# Lane 9 CI gate matrix on wave-14 tip 2b097304f + both pins + forced init relink + init section baseline + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci13`, from wave-14 integrated tip
`2b097304fdcac6b78a32c7642d8101bd9c7ed309` ("Dashboard: wave-14 integrated
section (argv producer, RSDP, FuncReq gate, TESTED only)").
Worktree `/home/leonardo/wt/lane9w10` was found clean (`git status` empty)
but checked out on `orch2/lane9-ci12` (`1cfdaa18b`, the wave-13 matrix
commit); `orch2/lane9-ci13` was created from `2b097304f` in the same
worktree before any edit, and that base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-13 matrix on `e197965ca` (r01a 1640
passed / 19 ignored + 19 doctests, veridian-vfs-core `--lib` 1332 passed,
microtensor-kv-cache 78 passed, microtensor-core 45 passed, lane6
16/42/23, init ELF 336104 bytes). The baselines on `2b097304f` are r01a
1677 passed / 19 ignored + 19 doctests, veridian-vfs-core `--lib` 1335
passed, microtensor-kv-cache 78 passed, microtensor-core 45 passed, and
init ELF 336112 bytes (wave-14 baseline, release canonical). All
reconcile on their FIRST attempts this wave (see the note in §1); the
one sanctioned per-package clean rerun was not spent.

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a and vfs-core runs (it does not
affect the count). The shell gates ran from the worktree root. The kernel
build is the exception explained after the table in §1: it must run from
the worktree root so cargo discovers `.cargo/config.toml`. Disk started
at 11,804,299,264 bytes free (11G, 86% on the 80G filesystem) and closed
at 10,761,641,984 bytes free (11G, 87%) after temp cleanup (§8); no
sanctioned clean was taken this wave, so the decrease is rebuilds plus
parallel-lane traffic on the shared filesystem. No image over 20MB was
built: the only artifacts were the 8,388,608-byte D1 image and the
15,656,960-byte ESP tar under `/tmp`, both deleted after capture, and no
agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | First attempt rc 0 — `1677 passed; 0 failed; 19 ignored` (1696 listed); doc-tests `0 passed; 0 failed; 1 ignored` plus merged `19 passed`. Exactly the `2b097304f` baseline; delta 0; no clean spent |
| veridian-vfs-core | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --lib --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` (from `/tmp`) | rc 0 — `1335 passed; 0 failed; 0 ignored` (1335 listed). Exactly the `2b097304f` `--lib` baseline; delta 0 (+3 vs the wave-13 matrix's 1332 on `e197965ca`) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 3.27s, 513 warnings (kernel bin); ELF 12,450,376 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the baseline; delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the `2b097304f` baseline; delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 24 tests`, `OK` (+1 vs wave-13's 23, see §5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `2b097304f`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Attempt record (honest, first attempts only): r01a-host passed on its
FIRST attempt this wave (rc 0, `1677 passed; 0 failed; 19 ignored` + 19
doctests), so the ONE sanctioned per-package clean rerun was NOT spent
and no second attempt exists to report. veridian-vfs-core,
microtensor-kv-cache, and microtensor-core likewise each passed on their
FIRST attempt (rc 0, exactly one substantive attempt each; the
microtensor-core log was re-captured once after a shell-substitution
typo in the capture wrapper — the suite itself ran from cache in 0.01s
both times with the identical 45-passed result, and no code changed
between the two captures). virtio-blk-driver failed its single attempt
with the structural E0152 in §2, as expected; no clean was spent there
either, since a clean cannot change a duplicate-lang-item error.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk` (plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path`
misses the worktree `.cargo/config.toml` rustflags (kernel linker
script); the from-root invocation above is rc 0. The wave-13 matrix
recorded the same ELF size (12,450,376 bytes) with 503 warnings; this
wave records 513 warnings at the identical size.

## 2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:605` (the `#[panic_handler]` fn
  ending at lines 607-610), plus `the #[alloc_error_handler] in libveridian
  conflicts with allocation error handler in: std`; `could not compile
  virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous
  errors`. Zero tests ran. The crate is bin-only (`src/main.rs` only),
  so there is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above), exactly the `2b097304f` baseline.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `2b097304f` this wave. No
agent payload was rebuilt: the four staged payloads were already present
in the shared target and each SHA-256 hash-matched `tools/esp-sha256.pin`
exactly before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci13-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci13-d1.img` agreed. The temporary image was deleted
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
They were copied (not rebuilt) to `/tmp/lane9ci13-espstage` under their
`.elf` names, re-hashed there with the same four digests, and checked
with `bash tools/build-esp.sh --check-pin /tmp/lane9ci13-initramfs.tar
/tmp/lane9ci13-espstage`: rc 0, `bytes=15656960`,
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

## 4. Init link with FORCED relink on 2b097304f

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

At the start of this run the shared-target release ELF already stood at
the wave-14 baseline size: 336112 bytes, sha256
`ffb2b8270a8ddb5287e62a023c36bee3ef482bd0136d1c0e9cf0669284925ac4`,
mtime `2026-12-09 16:33:54Z`. Immediately before the touch it read
336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`,
mtime `2026-12-09 16:38:53Z` — shared-target churn from a parallel lane
rebuilding init mid-run, recorded here so the pre/post pair is not
misread as this lane's own doing. The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` and `Finished release
profile` in 0.68s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 pre-existing warnings in the init bin, plus 2 in
`veridian-vfs-proto`). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 16:38:59Z` and is **336112 bytes with
sha256 `ffb2b8270a8ddb5287e62a023c36bee3ef482bd0136d1c0e9cf0669284925ac4`**
— size delta 0 against the wave-14 baseline of 336112 bytes, and
byte-identical to the artifact present at the start of this run, so the
release link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269520, data 408, bss 2097272, dec
2367200. Compile/link evidence only: guest execution remains unverified
without QEMU (§6).

### Init ELF sections: wave-14 baseline table for the next wave

Section sizes of the freshly linked wave-14 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77248 (`0x12dc0`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336112 file bytes).
This table is the baseline the next wave diffs against; the wave-13
matrix recorded the same table for its ELF, which is what makes the
comparison below possible.

Against wave-13 (336104 bytes): **+8 bytes total, entirely in
`.rodata`** (77240 -> 77248); every executable section, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-13 table. The linked-input diff between `e197965ca` and
`2b097304f` (init links `veridian-shared`, `libveridian`, and
`veridian-vfs-proto`: `wire_transport.rs` +93 lines, `server.rs` +53,
`fs_mock.rs` 57 changed, `init/src/loader.rs` 22 changed,
`init/src/runtime.rs` +35, `shared/src/vb_decide.rs` largely rewritten)
therefore nets to +8 bytes of `.rodata` and nothing else in the init
link this wave. No further attribution is claimed.

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (unchanged; the
  fixture file is unchanged between `e197965ca` and `2b097304f`).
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
  different artifact) — 42 this wave and 42 on wave-13 (fixture file
  unchanged between the tips).
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 24 tests`, `OK` (24 this wave vs 23 on wave-13; the +1 is
  `test_tcb_configure_and_start_error_suffixes_matched`, added by
  `7af5c712a` "Lane 6 boot13: advisory markers for wave-13
  CONFIGURE/START failures", the only fixture file changed between the
  tips: +41/-3 lines). The roster also covers advisory boot-step
  markers, the copy-to-user reason suffix, unanchored kernel/loader
  mentions, missing-sidecar handling, the overall-exit-status fallback,
  marker anchoring, 124-timeout semantics, W+X audit surfacing, and CLI
  exit codes 0/1/2.

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `2b097304f`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (freshly checked this run, at start and again
  after cleanup). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane. **BOOTED:
  not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `2b097304f` — including AGENTS.md RUN-01 items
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

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci13`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `2b097304f` this run. r01a matches its baseline exactly
  on its FIRST attempt (no sanctioned clean spent, §1 note); vfs-core,
  kv-cache, and microtensor-core match their baselines exactly
  (delta 0) on their FIRST attempts.
- kv-cache: **78 passed** (§2) — covered, exactly the baseline.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 336112 bytes (§4); delta 0
  against the wave-14 baseline, with the wave-14 section table recorded
  as the next wave's baseline (§4 section subsection; +8 B of `.rodata`
  against wave-13).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 8. Disk state and temp cleanup (2b097304f)

`df -B1 /` before: 80G filesystem, 69,482,659,840 bytes used,
**11,804,299,264 bytes free (86%)**. No sanctioned
`cargo clean -p` was taken this wave (r01a passed first attempt, §1),
so no target bytes were removed by this lane; rebuilds plus
parallel-lane traffic on the shared filesystem moved the needle.
`df -B1 /` after temp cleanup: **10,761,641,984 bytes free (11G, 87%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci13-d1.img` (8,388,608 bytes),
`/tmp/lane9ci13-espstage/` and `/tmp/lane9ci13-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci13-*.log` (absence of
`/tmp/lane9ci13-*` verified after deletion). No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in §4
changed a source mtime only).
