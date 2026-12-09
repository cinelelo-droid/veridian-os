# Lane 9 CI gate matrix on wave-13 tip e197965ca + both pins + forced init relink + init growth accounting + lane6 fixtures

Date: 2026-12-09. Branch: `orch2/lane9-ci12`, from wave-13 integrated tip
`e197965cac5018a47e81a21bb0834eac11137ec6` ("Dashboard: wave-13 integrated
section (START delivery landed, cap 4096, TESTED only)").
Worktree `/home/leonardo/wt/lane9w10` was found clean (`git status` empty)
but checked out on `orch2/lane9-ci11` (`29f982bbd`, the wave-12 matrix
commit); `orch2/lane9-ci12` was created from `e197965ca` in the same
worktree before any edit, and that base is the source for every result
below. This lane is the only lane running FULL suites this wave; all
results were executed on this host on the base above, not copied from
prior logs. This supersedes the wave-12 matrix on `cb3f1bc83` (r01a 1607
passed / 19 ignored + 19 doctests, veridian-vfs-core 1328 passed + 1
doc-test on the non-`--lib` invocation, kv-cache 78 passed,
microtensor-core 45 passed, lane6 16/37/16, init ELF 305384 bytes). The
baselines on `e197965ca` are r01a 1640 passed / 19 ignored + 19 doctests,
veridian-vfs-core `--lib` 1332 passed, microtensor-kv-cache 78 passed,
and microtensor-core 45 passed. All reconcile on the rerun recorded in
§1 (the first r01a attempt failed one threaded test; the one sanctioned
per-package clean rerun was spent there — see the note in §1).

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a and vfs-core runs (it does not
affect the count). The shell gates ran from the worktree root. The kernel
build is the exception explained after the table in §1: it must run from
the worktree root so cargo discovers `.cargo/config.toml`. Disk started
at 10,974,654,464 bytes free (11G, 87% on the 80G filesystem) and closed
at 13,463,019,520 bytes free (13G, 84%) after temp cleanup (§8); the
increase is the sanctioned `cargo clean -p` removal in §1 partly offset
by rebuilds and parallel-lane traffic on the shared filesystem. No
image over 20MB was built: the only artifacts were the 8,388,608-byte D1
image and the 15,656,960-byte ESP tar under `/tmp`, both deleted after
capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | First attempt rc 101 — `1639 passed; 1 failed; 19 ignored` (1659 listed), failing `r02bi3ar2_model::threaded_commit_duplicate_effects_advance_once` (`commit failed: WrongState { observed: A1EffectsPublished }`). After the ONE sanctioned clean (below), rerun rc 0 — `1640 passed; 0 failed; 19 ignored`; doc-tests `0 passed; 1 ignored` plus merged `19 passed`. Exactly the `e197965ca` baseline on the rerun; both attempts are recorded in the note below |
| veridian-vfs-core | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --lib --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` (from `/tmp`) | rc 0 — `1332 passed; 0 failed; 0 ignored` (1332 listed). Exactly the `e197965ca` `--lib` baseline; delta 0 (the wave-12 matrix ran without `--lib` and reported 1328 lib + 1 doc-test on `cb3f1bc83`) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.56s, 503 warnings (kernel bin); ELF 12,450,376 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the baseline; delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Exactly the `e197965ca` baseline; delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines; +5 tail checks vs wave-12's 37, see §5) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 23 tests`, `OK` (+7 vs wave-12's 16, see §5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `e197965ca`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Shared-target note (honest attempt record, both attempts reported):
r01a-host FAILED its first attempt (rc 101, `1639 passed; 1 failed; 19
ignored`, the single failure being the threaded
`r02bi3ar2_model::threaded_commit_duplicate_effects_advance_once`). The
one sanctioned per-package clean rerun was spent on this package: the
first clean spelling `-p r01a-host` matched no package (rc 101, the
crate is `r01a-host-invariants` per its `Cargo.toml`), then
`cargo clean -p r01a-host-invariants --manifest-path
/home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` with the
shared `CARGO_TARGET_DIR` returned rc 0 (`Removed 6075 files, 5.1GiB
total` — shared dependencies of that package, not agent payloads; the
four ESP payloads in §3 were verified intact by hash afterwards). The
rerun passed exactly at baseline (rc 0, `1640 passed; 0 failed; 19
ignored` + 19 doctests). Whether the first failure was stale shared-
target residue or a threaded-test flake cannot be distinguished from
this evidence; no further rerun was taken. veridian-vfs-core,
microtensor-kv-cache, and microtensor-core each passed on their FIRST
attempt (rc 0, exactly one attempt each, no clean spent on them).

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
  ending at lines 607-610), plus `the #[alloc_error_handler] in libveridian
  conflicts with allocation error handler in: std`; `could not compile
  virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous
  errors`. Zero tests ran. The crate is bin-only (`src/main.rs` only),
  so there is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above), exactly the `e197965ca` baseline.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `e197965ca` this wave. No
agent payload was rebuilt: the four staged payloads were already present
in the shared target and each SHA-256 hash-matched `tools/esp-sha256.pin`
exactly before tarring (verified again after the §1 clean, which did not
touch them), so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci12-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci12-d1.img` agreed. The temporary image was deleted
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
They were copied (not rebuilt) to `/tmp/lane9ci12-espstage` under their
`.elf` names, re-hashed there with the same four digests, and checked
with `bash tools/build-esp.sh --check-pin /tmp/lane9ci12-initramfs.tar
/tmp/lane9ci12-espstage`: rc 0, `bytes=15656960`,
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

## 4. Init link with FORCED relink on e197965ca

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

Before the touch, the shared-target release ELF already stood at the
wave-13 size: 336104 bytes, sha256
`e741a7b3343a7a9138d242a99dee08f263de653a46b7153c09f1325edc2bb7ae`,
mtime `2026-12-09 16:22:00Z`. The forced relink returned rc 0 with
`Compiling init v0.1.0` and `Finished release profile` in 2.13s —
i.e. init genuinely recompiled and relinked, not a fresh-cache
no-op (11 pre-existing warnings in the init bin). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 16:28:23Z` and is **336104 bytes with
the identical sha256** (`e741a7b3343a7a9138d242a99dee08f263de653a46b7153c09f1325edc2bb7ae`
pre- and post-relink, so the release link is byte-deterministic on this
host), and `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, not stripped`. `size` reports text 269512,
data 408, bss 2097272, dec 2367192. Compile/link evidence only: guest
execution remains unverified without QEMU (§6).

### Init ELF growth: wave-12 305384 B -> wave-13 336104 B (+30720 B, +10.06%)

The wave-12 matrix (§4 of the superseded wave-12 revision) recorded the
release ELF at 305384 bytes, sha256
`79e85f491ab62b0411d0462403c83abff8f30c92808fe1b814bae25b2a8016ec`. The
wave-13 ELF above is 336104 bytes: **+30720 bytes (+10.06%)**. Only the
size delta is claimed against wave-12, not byte identity.

Section table of the freshly linked wave-13 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516,
`.echo_srv.text` 780, `.registry_srv.text` 1005, `.shmem_srv.text` 386,
`.console_srv.text` 3291, `.shell.text` 5294 (executable text total
192272), `.rodata` 77240, `.data` 408, `.bss` 2097272 (NOBITS, no file
bytes), `.symtab` 16488, `.shstrtab` 132, `.strtab` 28006 (the ELF is
not stripped, so symbol/string tables are part of the 336104 file
bytes).

**Per-section attribution is inconclusive from available artifacts —
stated honestly rather than guessed.** No wave-12 section table exists
in this lane's evidence: the shared-target ELF had already been
overwritten by a wave-13 build before this lane started (the pre-touch
artifact above was already 336104 bytes at 16:22Z), and the wave-12
matrix recorded only total size and sha256. What can be established is
the linked-code diff between the two tips: init links `veridian-shared`,
`libveridian`, and `veridian-vfs-proto` (the `veridian-vfs-core` crate).
Between `cb3f1bc83` and `e197965ca` those linked inputs changed by:
vfs-core `wire_transport.rs` (+186 lines), `fs_mock.rs` (+82),
`block_transport.rs` (38 changed lines), `server.rs` (11); `init/src/runtime.rs`
(the syscall7 explicit 0/0 CONFIGURE fix, 9 lines); and `shared/src/vb_decide.rs`
(+456 lines, a `pub mod` in `shared/src/lib.rs:17` with no reference
found under `init/src` or `libveridian/src`, so it is likely
dead-code-eliminated from the init link and cannot be credited with
growth on this evidence). The large kernel-side wave-13 additions
(scheduler START delivery, usercopy EDIT sites, linux_boot cmdline
accessor) are not linked into init and cannot explain init ELF growth
directly. The +30720 B growth is therefore real and recorded, its
section-level split is not attributable without a wave-12 section table
or a rebuild of the wave-12 ELF under identical flags, which this lane
did not do (the shared target is in use by parallel lanes).

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (unchanged).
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
  missing member fails closed; and five tail checks new this wave
  (create-disk.ps1 pinned single bare-tar site, its FAT placeholder
  pinned, tools sweep exactly-one-bare-site, zero cpio constructions,
  D1 image pinned as a different artifact) — 42 this wave vs 37 on
  wave-12, the +5 accounted for by those tail checks.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 23 tests`, `OK` (23 this wave vs 16 on wave-12; the added
  methods cover advisory boot-step markers, the copy-to-user reason
  suffix, unanchored kernel/loader mentions, missing-sidecar handling,
  and the overall-exit-status fallback, alongside the previously
  covered marker anchoring, 124-timeout semantics, W+X audit surfacing,
  and CLI exit codes 0/1/2).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `e197965ca`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (freshly checked this run, at start and again
  after cleanup). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane. **BOOTED:
  not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `e197965ca` — including AGENTS.md RUN-01 items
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

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci12`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `e197965ca` this run. r01a matches its baseline exactly
  on the sanctioned-clean rerun (first attempt 1639/1 failed, reported
  in §1); vfs-core, kv-cache, and microtensor-core match their
  baselines exactly (delta 0) on their FIRST attempts.
- kv-cache: **78 passed** (§2) — covered, exactly the baseline.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 336104 bytes (§4); growth vs
  wave-12 (+30720 B) recorded with section-level attribution honestly
  inconclusive (§4 growth subsection).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 8. Disk state and temp cleanup (e197965ca)

`df -B1 /` before: 80G filesystem, 70,312,304,640 bytes used,
**10,974,654,464 bytes free (87%)**. The one sanctioned
`cargo clean -p r01a-host-invariants` (§1) removed 6075 files /
5.1GiB from the shared target; the four ESP payloads were verified
intact by SHA-256 afterwards (§3), and free space measured
15,386,861,568 bytes (82%) mid-run after that clean and the r01a
rebuild. `df -B1 /` after temp cleanup: **13,463,019,520 bytes free
(13G, 84%)** (the shared filesystem moved under parallel lanes during
the run; the net increase over the start is the §1 clean partly offset
by rebuilds).

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci12-d1.img` (8,388,608 bytes),
`/tmp/lane9ci12-espstage/` and `/tmp/lane9ci12-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci12-*.log` (absence of
`/tmp/lane9ci12-*` verified after deletion). No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in §4
changed a source mtime only; the §1 clean removed only shared-target
build artifacts of the r01a-host-invariants package and its shared
dependencies).
