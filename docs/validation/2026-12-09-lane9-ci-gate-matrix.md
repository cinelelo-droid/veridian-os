# Lane 9 CI gate matrix on wave-7 tip 560f9bec9 + both pins + forced init relink

Date: 2026-12-09. Branch: `orch2/lane9-ci6`, from wave-7 integrated tip
`560f9bec9d7db7a91d770628f7c0a74909d3a444` ("Dashboard: wave-7 integrated
section (9 lanes APPROVED, gates green, TESTED only)"). Worktree
`/home/leonardo/wt/lane9w10` was found clean but checked out on
`orch2/lane9-ci5` (`7694be374`, the wave-6 matrix commit); `orch2/lane9-ci6`
was created from `560f9bec9` in the same worktree before any edit, and that
base is the source for every result below. This lane is the only lane running
FULL suites this wave; all results were executed on this host on the base
above, not copied from prior logs. This supersedes the wave-6 matrix on
`7635120f6` (r01a 1451/19, vfs-core 1234); the counts grew with wave-7 tests.
This wave also closes the three gaps the wave-6 matrix disclosed: the ESP pin
is re-checked from staged payload bytes (§3), the init link is FORCED to
relink (§4), and the microtensor/virtio statuses are rechecked verbatim (§2).

Host run discipline (shared-target caution): all host `cargo test` runs from
`/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. The kernel build is the exception
explained after the table in §1: it must run from the worktree root so cargo
discovers `.cargo/config.toml`. Disk started at 7,668,326,400 bytes free
(7.2G, 91% on the 80G filesystem) and closed at 7,361,404,928 bytes free
(6.9G, 91%) after temp cleanup (§7). No image over 20MB was built: the only
artifacts were the 8,388,608-byte D1 image and the 15,656,960-byte ESP tar
under `/tmp`, both deleted after capture, and no agent payload was rebuilt
(§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, env above) | rc 0 — `1471 passed; 0 failed; 19 ignored` (1490 tests); doc-tests `0 passed; 1 ignored`; merged doctests `19 passed`. Matches the wave-8 baseline 1471/19 + 19 doctests exactly; no clean-rerun needed |
| veridian-vfs-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml` | rc 0 — `1246 passed; 0 failed; 0 ignored` + `1 passed` doc-test |
| ABI freeze | `bash tools/check-abi-freeze.sh` | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `bash tools/check-inv-sym-parity.sh` | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-shared`, `Compiling veridian-kernel`, `Finished dev profile`, 475 warnings; ELF 12,306,752 bytes |
| microtensor-core | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` | rc 0 — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed` |
| microtensor-kv-cache | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` | rc 0 — compiles, defines ZERO tests (see §2) |
| virtio-blk-driver | `cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` | rc 101 — structural E0152, 0 tests run (see §2) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `560f9bec9`. The r01a count
equality (1471 passed / 19 ignored, 1490 listed, plus 19 merged doctests)
confirms the shared target dir carried no foreign artifacts this run, so the
`cargo clean -p r01a-host-invariants` rerun caution was not triggered. The
vfs-core count is exactly the expected 1246 passed (plus the 1 doc-test),
with zero failed or ignored.

Kernel-build note (honest two-attempt record): the same kernel command first
run from `/tmp` with `--manifest-path` failed rc 101 at link with undefined
symbols `__kernel_end` and `__bss_end`. That is a cargo config-discovery
artifact, not a code failure: `.cargo/config.toml` in the worktree root sets
`rustflags = ["-C", "link-arg=-Tkernel/linker.ld", ...]` for
`x86_64-unknown-none`, and cargo only discovers `.cargo/config.toml` from the
current-directory hierarchy, so a `/tmp` cwd loses the kernel linker script.
The canonical invocation, as in `tools/run-phase4-virtio.sh` `build_disk`
(lines 133-138: plain `cargo build -p veridian-kernel --target
x86_64-unknown-none` after `cd "$project_root"`), is from the worktree root;
re-run that way it is rc 0 above (log also recorded one shared-target
`Blocking waiting for file lock on build directory` wait).

## 2. Honest limits (E0152 and empty suites), rechecked verbatim

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc 101:
  `error[E0152]: found duplicate lang item panic_impl` at the
  `#[panic_handler]` in `crates/virtio-blk-driver/src/main.rs:605`, plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation error
  handler in: std`; `could not compile virtio-blk-driver (bin
  "virtio-blk-driver" test) due to 2 previous errors`. Zero tests ran. The
  crate is bin-only, so there is no host-testable target at all. Do not read
  this as a pass.
- **microtensor-kv-cache — zero coverage, not a pass (unchanged):** compiles
  cleanly (rc 0) but defines zero tests; unit and doc suites both report
  `running 0 tests`. Any future coverage claim for this crate needs new tests
  written first.
- **microtensor-core** is still the only microtensor crate with real host
  tests: 45 passed, doc-tests 0 passed.

## 3. Reproducible-image disposition — BOTH pins re-verified fresh this wave

Both pins were re-executed from scratch on `560f9bec9` this wave. No agent
payload was rebuilt: the four staged payloads were already present in the
shared target and each SHA-256 hash-matched `tools/esp-sha256.pin` exactly
before tarring, so no cargo build was needed for the ESP check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci6-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and byte
count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci6-d1.img` agreed. The temporary image was deleted
after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin match,
re-verified from staged payloads (wave-7 gap (a) closed).** The four payloads
were present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root), and each SHA-256 matched
`tools/esp-sha256.pin` exactly (registry
`2c74a35264c411dee628c81587a5e95a8b2eb066dda65dad936416afe1676407`,
llm_agent `c1baec480a7e8db8b04bce12fdc50565da75007fbd8e3f3131a053dcc6cdf873`,
vision_agent `7b5eea237aa74ad6232530eef8714e3c0ff3f466c059fb06effc1cc2f862ef47`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`).
They were copied (not rebuilt) to `/tmp/lane9ci6-espstage` under their `.elf`
names, re-hashed there with the same four digests, and checked with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci6-initramfs.tar
/tmp/lane9ci6-espstage`: rc 0, `bytes=15656960`,
`sha256=7c8f6dc001e7ef4ef665d211873e3b0a6431e0700eca3bba4241b02723f98827`,
`sha256_build2` identical, `reproducible=twice-byte-identical`,
`pin=match (tools/esp-sha256.pin)`, and all four `payload.*` digests printed
by the script match the pin. The temporary tar and stage directory were
deleted after capture. This re-proves only that the archive built from these
staged bytes still matches the pin; generation reproducibility
(byte-identical payload rebuild) remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md`, with the same ceiling: this
checkout path, host, and pinned toolchain only; cross-path rustc path
embedding is not claimed, and the pin detects such drift. The optional
release/feature-dependent virtio driver payload and the non-tar ESP files
(`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain unpinned by design.

## 4. Init link with FORCED relink on 560f9bec9 (wave-7 gap (b) closed)

The wave-6 matrix only spot-checked the init link without forcing a relink.
This wave forces one: `touch init/src/main.rs` (mtime only; `git status`
stayed clean, no content change), then the canonical release link verbatim
from `tools/run-phase4-virtio.sh` `build_disk` (lines 140-141):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

rc 0 with `Compiling init v0.1.0` and `Finished release profile` in 1.72s
— i.e. init genuinely recompiled and relinked, not a fresh-cache no-op
(11 pre-existing warnings, including the `memcpy`/`memset`
suspicious-runtime-symbol notes in `init/src/main.rs`). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime from `2026-12-09 15:05:44` (pre-touch) to
`2026-12-09 15:10:56` (forced relink) and is **301176 bytes — size-identical
to the 301176-byte baseline** (sha256
`6a2866880192eb9fafeb740249a27623af7582ca84c180ee91feb4d0324de3b9`; only size
equality to the baseline is claimed, not byte identity), and `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped`. Compile/link evidence only: the wave-6 B1 construction step in a
booted guest remains unverified without QEMU (§5).

## 5. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64` returns nothing
  (freshly checked this run; exit 127). No boot, TCG, or KVM campaign was run
  by this lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as it was
  at `560f9bec9` — including AGENTS.md RUN-01 items (`F-E2E-SOAK-2`,
  `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate described in
  `docs/validation/reproducible-image-lane9w9.md` §5 (command line verified
  by reading `tools/run-phase4-virtio.sh`, UNVALIDATED BY BOOT), and the
  wave-6 B1 guest construction step (§4, compile/link evidence only).
- Evidence ceiling of this lane: host unit/invariant suites + shell gates +
  host-side pin re-verification (§3; D1 fresh double-build, ESP from staged
  payloads with no payload rebuild) + the kernel build (§1) + the forced
  init release link (§4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it.

## 6. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci6`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged in
  earlier waves; no code changed (the init `touch` changed mtime only).
- TESTED: yes — full gate matrix in §1 executed on `560f9bec9` this run.
- Both image pins: **re-verified fresh this wave** (§3) — D1 by fresh
  double-build, ESP by `--check-pin` from already-staged payloads.
- Init link: **forced relink** rc 0, ELF 301176 bytes = baseline (§4).
- Kernel build: rc 0 from the worktree root (§1 note).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2, unchanged).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).

## 7. Disk state and temp cleanup (560f9bec9)

`df -h /` before: 80G filesystem, 69G used, **7.2G free (91%)** —
7,668,326,400 bytes free by `df -B1 /`. No cache purge was performed this
wave: free space never approached critical, and this lane's scope was the
gate matrix plus pin re-verification plus the forced init relink only.
`df -h /` after temp cleanup: **6.9G free (91%)** — 7,361,404,928 bytes free
(the shared filesystem also moved under parallel lanes this wave).

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci6-d1.img` (8,388,608 bytes),
`/tmp/lane9ci6-espstage/` and `/tmp/lane9ci6-initramfs.tar` (15,656,960
bytes), and the gate logs `/tmp/lane9ci6-*.log`. No image over 20MB was
built, no new target directory was created, and nothing under
`/home/leonardo/wt` or the shared target was deleted by this lane (the init
`touch` in §4 changed a source mtime only).
