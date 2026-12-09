# Lane 9 CI gate matrix on 320fff5a0 + D1 pin + ESP pin match + forced init relink

Date: 2026-12-09. Branch: `orch2/lane9-ci20`, from solo-integration tip
`320fff5a03ea0d7a6069ced0901328bf16e8bc1c` ("Dashboard: wave-21 section
(tip 299f77731, TESTED only)"). Worktree `/home/leonardo/wt/lane9w10` was
found clean (`git status` empty) but checked out on `orch2/lane9-ci19`
(`aaf2daa4b`, the prior wave matrix commit, not the base);
`orch2/lane9-ci20` was created from `320fff5a0` in the same worktree
before any edit, and that base is the source for every result below.
This lane is the only lane running FULL suites this wave; all results
were executed on this host on the base above, not copied from prior
logs. This supersedes the wave-20 matrix on `3d7840357` (r01a 1820
passed / 19 ignored + 19 doctests, veridian-vfs-core lib 1361 passed,
shared `vb_decide` filtered 71 passed, microtensor-kv-cache 78 passed,
microtensor-core 45 passed, lane6 16/42/33, init ELF 336120 bytes,
kernel ELF 12435392 bytes with 550 warnings, D1 pin matched, ESP pin
mismatched the then-current pin). The baselines on `320fff5a0` are
r01a 1840 passed / 19 ignored + 19 doctests, veridian-vfs-core lib
1366 passed, shared `vb_decide` filtered 74 passed,
microtensor-kv-cache 78 passed, microtensor-core 45 passed, lane6
16/42/33, init ELF 336120 bytes (release canonical), kernel ELF
12439968 bytes with 550 warnings. Every host suite passed on its
FIRST attempt this wave; no sanctioned per-package clean was spent
(see the attempt record in §1). The D1 pin matches fresh; the ESP pin
now MATCHES the staged payloads (§3, `--check-pin` rc 0 against the
new pin on this base; no payload was rebuilt).

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from the
worktree root. The kernel build is the exception explained after the
table in §1: it must run from the worktree root so cargo discovers
`.cargo/config.toml`. Disk started at 9,734,336,512 bytes free (89% on
the 80G filesystem) and closed at 9,667,096,576 bytes free (89%) after
temp cleanup (§8); no clean was spent this wave, and parallel-lane
traffic on the shared filesystem accounts for the net decrease. No
image over 20MB was built: the only artifacts were the 8,388,608-byte
D1 image and the 15,677,440-byte ESP tar under `/tmp`, both deleted
after capture, and no agent payload was rebuilt (§3).

## 1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1840 passed; 0 failed; 19 ignored` (1859 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Delta +20 vs the `3d7840357` baseline of 1820 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1366 passed; 0 failed; 0 ignored`. Delta +5 vs the `3d7840357` baseline of 1361 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `74 passed; 0 failed; 0 ignored; 45 filtered out`. Matches the 74 `#[test]` functions in `shared/src/vb_decide.rs` (`mod tests` at line 1952); delta +3 vs the `3d7840357` baseline of 71 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.60s, 550 warnings (kernel bin); ELF 12,439,968 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `3d7840357`; see §5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `320fff5a0`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§5, §6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide` (filtered), microtensor-kv-cache, and microtensor-core each
passed on their FIRST attempt this wave (rc 0, exactly one attempt each).
No stale-binary phantom occurred and NO sanctioned per-package clean
was spent on any package. The exact package names were read from the
manifests before any clean was considered (`r01a-host-invariants` from
`kernel/tests/r01a-host/Cargo.toml`, `veridian-shared` from
`shared/Cargo.toml`, `veridian-vfs-proto` from
`crates/veridian-vfs-core/Cargo.toml`, `microtensor-core`,
`microtensor-kv-cache`, `virtio-blk-driver` from their manifests); none
was needed. In particular shared `vb_decide` passed first attempt with
`74 passed`, matching the 74 `#[test]` functions in source:
`git diff 3d7840357..320fff5a0` for `shared/src/vb_decide.rs` is +585
lines with exactly three new `#[test]` functions, taking the count
from 71 (`3d7840357`) to 74 with no clean and no rerun.
virtio-blk-driver failed its single attempt with the structural E0152
in §2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.

Kernel-build note: the kernel command was run from the worktree root, as
in `tools/run-phase4-virtio.sh` `build_disk` (plain
`cargo build -p veridian-kernel --target x86_64-unknown-none` after
`cd "$project_root"`). Running it from `/tmp` with `--manifest-path`
misses the worktree `.cargo/config.toml` rustflags (kernel linker
script); the from-root invocation above is rc 0. The wave-20 matrix
recorded the same build at 12,435,392 bytes with 550 warnings; this
wave records 550 warnings at 12,439,968 bytes (+4,576 bytes, +0
warnings). No further attribution is claimed for the kernel size delta.

## 2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item \`panic_impl\``, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`, then
  `= note: the lang item is first defined in crate \`std\``, then
  `= note: second definition in the local crate (\`virtio_blk_driver\`)`.
  Zero tests ran. The crate is bin-only (`src/main.rs` only), so there
  is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 74 passed, 45 filtered out (the rest of `veridian-shared`), on
  its first attempt with no clean spent (§1 attempt record).

## 3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `320fff5a0` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the new
pin on this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci20-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci20-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads.** The pin on this base (`tools/esp-sha256.pin`)
records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (registry `4b0e95e1…ac8ca`, llm_agent `78e4d060…e2771`,
vision_agent `d09cfc81…ef7ec`, dummy `155b2f7b…2526` — all four match;
on the prior wave the three ELFs had drifted from the then-current pin,
and this base carries the new pin that records these staged digests).
The staged files were copied (not rebuilt) to
`/tmp/lane9ci20-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci20-initramfs.tar
/tmp/lane9ci20-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## 4. Init link with FORCED relink on 320fff5a0

`touch init/src/main.rs` (mtime only; `git status` stayed clean, no
content change), then the canonical release link verbatim from
`tools/run-phase4-virtio.sh` `build_disk` (init build with the
`-Tinit/linker.ld` rustflags, lines 140-141):

`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml`
(run from the worktree root so `-Tinit/linker.ld` resolves)

Before the touch the shared-target release ELF already stood at the
expected baseline: 336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`,
mtime `2026-12-09 18:33:12Z`. The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` (after `veridian-shared`,
`veridian-vfs-proto`, and `libveridian`) and `Finished release
profile` in 1.93s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 pre-existing warnings in the init bin). The
linked ELF `/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 18:37:58Z` and is **336120 bytes with
sha256 `9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`**
— size delta 0 against the wave-20 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the release
link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269528, data 408, bss 2097272, dec
2367208. Compile/link evidence only: guest execution remains unverified
without QEMU (§6).

### Init ELF sections: wave-21 baseline table for the next wave

Section sizes of the freshly linked wave-21 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-20
matrix recorded the same table for its ELF, which is what makes the
comparison below possible.

Against wave-20 (336120 bytes): **delta 0 in every section** — `.text`,
all five service/shell text sections, `.rodata`, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-20 table, and the total SHA-256 is identical before and after the
forced relink. There is no `init/src` diff between `3d7840357` and
`320fff5a0` (`git diff --stat 3d7840357..320fff5a0 -- init/src/` is
empty; `shared/src/vb_decide.rs` alone is +585 lines in that base diff,
§1 attempt record), yet the linked ELF is byte-identical. No further
attribution is claimed.

## 5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-20).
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
  different artifact) — 42 this wave and 42 on wave-20.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `3d7840357`; the
  fixture file changed in that base diff but the test count is
  unchanged). The roster also covers advisory boot-step markers, the
  copy-to-user and TCB configure/start reason suffixes, unanchored
  kernel/loader mentions, missing-sidecar handling, the overall-exit-status
  fallback, marker anchoring, 124-timeout semantics, W+X audit
  surfacing, and CLI exit codes 0/1/2.

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `320fff5a0`.

## 6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (rc 127; freshly checked this run, at start and
  again after cleanup). No boot, TCG, or KVM campaign was run by this
  lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this document.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `320fff5a0` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§5) + host-side pin
  re-verification (§3; D1 fresh double-build match, ESP `--check-pin`
  match from staged payloads against the new pin with no payload
  rebuild) + the kernel build (§1) + the forced init release link (§4).
  Anything requiring a booted guest remains environment-conditioned
  until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED
  are not claimed.

## 7. Status

- IMPLEMENTED: doc-only this wave — this matrix on `orch2/lane9-ci20`.
  The ESP/D1 builders, pins, and reproducible-image docs stand as merged
  in earlier waves; no code changed (the init `touch` changed mtime
  only).
- TESTED: yes — full gate matrix in §1 plus lane6 fixtures in §5,
  executed on `320fff5a0` this run. r01a (1840), vfs-core (1366),
  kv-cache (78), microtensor-core (45), and shared `vb_decide` (74)
  each passed on their FIRST attempts; no sanctioned clean was spent
  (§1 attempt record).
- kv-cache: **78 passed** (§2) — covered, delta 0.
- vb_decide spot: **74 passed** filtered (§1, §2) — delta +3 vs
  `3d7840357`, matching source.
- D1 pin: **match, re-verified fresh this wave** (§3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§3) — `--check-pin` rc 0 from staged
  payloads against the new pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§4); delta 0
  against the wave-20 baseline total, with the wave-21 section table
  recorded as the next wave's baseline (§4 section subsection; every
  section identical to wave-20).
- Kernel build: rc 0 from the worktree root (§1 note); ELF 12439968
  bytes, 550 warnings.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## 8. Disk state and temp cleanup (320fff5a0)

`df -B1 /` before: 80G filesystem, 71,552,622,592 bytes used,
**9,734,336,512 bytes free (89%)**. No sanctioned per-package clean was
spent this wave (§1 attempt record); rebuilds plus parallel-lane traffic
on the shared filesystem moved the needle down overall. `df -B1 /` after
temp cleanup: **9,667,096,576 bytes free (89%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci20-d1.img` (8,388,608 bytes),
`/tmp/lane9ci20-espstage/` and `/tmp/lane9ci20-initramfs.tar` (15,677,440
bytes), and the gate logs `/tmp/lane9ci20-*.log` (absence of
`/tmp/lane9ci20-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in §4
changed a source mtime only).

---

# Wave-23 addendum: Lane 9 CI gate matrix on 468cfdbdf

Date: 2026-12-09. Branch: `orch2/lane9-ci21`, from solo-integration tip
`468cfdbdf7e36de59958e39ca84913c117b07841` ("Dashboard: wave-22 section
(tip cb23df1b1, TESTED only)"). Worktree `/home/leonardo/wt/lane9w10` was
found on `orch2/lane9-ci20` (`0b0fe45f5`); `orch2/lane9-ci21` was created
from `468cfdbdf` in the same worktree before any edit, and that base is
the source for every result below. Prior sections above are unchanged.
This lane is the only lane running FULL suites this wave; all results
were executed on this host on the base above, not copied from prior
logs. Baselines on `468cfdbdf`: r01a-host 1857 passed / 19 ignored +
19 doctests, veridian-vfs-core lib 1367 passed, shared `vb_decide`
filtered 78 passed, microtensor-kv-cache 78 passed, microtensor-core
45 passed, lane6 16/42/33, init ELF 336120 bytes, kernel ELF 12439968
bytes with 550 warnings. Every host suite passed on its FIRST attempt
this wave; no sanctioned per-package clean was spent (see §1 attempt
record). D1 pin matches fresh; ESP pin MATCHES from staged payloads
(§3). No mismatch against the expected values was observed this wave.

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, and
`RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from the
worktree root. The kernel build is the exception explained after the
table in §1: it must run from the worktree root so cargo discovers
`.cargo/config.toml`. Disk started at 9,562,533,888 bytes free (89% on
the 80G filesystem) and closed at 9,728,630,784 bytes free (89%) after
temp cleanup (§8); no clean was spent this wave, and parallel-lane
traffic on the shared filesystem accounts for the net increase. No
image over 20MB was built: the only artifacts were the 8,388,608-byte
D1 image and the 15,677,440-byte ESP tar under `/tmp`, both deleted
after capture, and no agent payload was rebuilt (§3).

## W23-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1857 passed; 0 failed; 19 ignored` (1876 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Delta +17 vs the `320fff5a0` baseline of 1840 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1367 passed; 0 failed; 0 ignored`. Delta +1 vs the `320fff5a0` baseline of 1366 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored; 45 filtered out`. Matches the 78 `#[test]` functions in `shared/src/vb_decide.rs` (`mod tests` at line 1952); delta +4 vs the `320fff5a0` baseline of 74 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 3.48s, 550 warnings (kernel bin); ELF 12,439,968 bytes |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W23-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `320fff5a0`; see §W23-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `468cfdbdf`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W23-5, §W23-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide` (filtered), microtensor-kv-cache, and microtensor-core each
passed on their FIRST attempt this wave (rc 0, exactly one attempt each).
No stale-binary phantom occurred and NO sanctioned per-package clean
was spent on any package. virtio-blk-driver failed its single attempt
with the structural E0152 in §W23-2, as expected; no clean was spent
there, since a clean cannot change a duplicate-lang-item error.
`git diff --stat 320fff5a0..468cfdbdf -- init/src/ shared/src/vb_decide.rs`
is empty for `init/src/` and +400 lines for `shared/src/vb_decide.rs`;
the `#[test]` count in `vb_decide.rs` is 78, matching the filtered run.

Kernel-build note: the kernel command was run from the worktree root, as
in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. This wave records 550 warnings at 12,439,968 bytes — delta 0
against the `320fff5a0` baseline of 12,439,968 bytes / 550 warnings.
`file` reports `ELF 64-bit LSB executable, x86-64, version 1 (SYSV),
statically linked, with debug_info, not stripped`.

## W23-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item \`panic_impl\``, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`, then
  `= note: the lang item is first defined in crate \`std\``, then
  `= note: second definition in the local crate (\`virtio_blk_driver\`)`.
  Zero tests ran. The crate is bin-only (`src/main.rs` only), so there
  is no host-testable target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 78 passed, 45 filtered out (the rest of `veridian-shared`), on
  its first attempt with no clean spent (§W23-1 attempt record).

## W23-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `468cfdbdf` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W23-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci21-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci21-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci21-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci21-initramfs.tar
/tmp/lane9ci21-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W23-4. Init link with FORCED relink on 468cfdbdf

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
expected baseline: 336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`.
The forced relink from this worktree returned rc 0 with
`Compiling init v0.1.0` (after `veridian-shared`) and `Finished release
profile` in 1.91s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 pre-existing warnings in the init bin). The
linked ELF `/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 18:47:24Z` and is **336120 bytes with
sha256 `9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`**
— size delta 0 against the wave-21 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the release
link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269528, data 408, bss 2097272, dec
2367208. Compile/link evidence only: guest execution remains unverified
without QEMU (§W23-6).

### Init ELF sections: wave-23 baseline table for the next wave

Section sizes of the freshly linked wave-23 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-21
section above recorded the same table for its ELF, which is what makes
the comparison below possible.

Against wave-21 (336120 bytes): **delta 0 in every section** — `.text`,
all five service/shell text sections, `.rodata`, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-21 table, and the total SHA-256 is identical before and after the
forced relink. There is no `init/src` diff between `320fff5a0` and
`468cfdbdf` (`git diff --stat 320fff5a0..468cfdbdf -- init/src/` is
empty; `shared/src/vb_decide.rs` alone is +400 lines in that base diff,
§W23-1 attempt record), yet the linked ELF is byte-identical. No
further attribution is claimed.

## W23-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-21).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-21.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `320fff5a0`).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `468cfdbdf`.

## W23-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (rc 127 each; freshly checked this run, at start
  and again after cleanup). No boot, TCG, or KVM campaign was run by
  this lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `468cfdbdf` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W23-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W23-5) + host-side pin
  re-verification (§W23-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W23-1) + the forced init
  release link (§W23-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W23-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci21`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init `touch` changed mtime only). No mismatch against
  the expected wave-23 values was observed; nothing was fixed.
- TESTED: yes — full gate matrix in §W23-1 plus lane6 fixtures in
  §W23-5, executed on `468cfdbdf` this run. r01a (1857), vfs-core
  (1367), kv-cache (78), microtensor-core (45), and shared `vb_decide`
  (78) each passed on their FIRST attempts; no sanctioned clean was
  spent (§W23-1 attempt record).
- kv-cache: **78 passed** (§W23-2) — covered, delta 0.
- vb_decide spot: **78 passed** filtered (§W23-1, §W23-2) — delta +4
  vs `320fff5a0`, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W23-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W23-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§W23-4); delta 0
  against the wave-21 baseline total, with the wave-23 section table
  recorded as the next wave's baseline (§W23-4 section subsection;
  every section identical to wave-21).
- Kernel build: rc 0 from the worktree root (§W23-1 note); ELF
  12439968 bytes, 550 warnings.
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W23-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W23-8. Disk state and temp cleanup (468cfdbdf)

`df -B1 /` before: 80G filesystem, 71,724,425,216 bytes used,
**9,562,533,888 bytes free (89%)**. No sanctioned per-package clean was
spent this wave (§W23-1 attempt record); rebuilds plus parallel-lane
traffic on the shared filesystem moved the needle overall. `df -B1 /`
after temp cleanup: 71,558,328,320 bytes used,
**9,728,630,784 bytes free (89%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci21-d1.img` (8,388,608 bytes),
`/tmp/lane9ci21-espstage/` and `/tmp/lane9ci21-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci21-*.log` (absence of
`/tmp/lane9ci21-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in
§W23-4 changed a source mtime only).

---

# Wave-24 addendum: Lane 9 CI gate matrix on c80d67fe9

Date: 2026-12-09. Branch: `orch2/lane9-ci22`, from solo-integration tip
`c80d67fe9daf575431f6e59568c9119a8b3c8cdc` ("Dashboard: wave-23 section
(tip cd707abd7, TESTED only)"). Worktree `/home/leonardo/wt/lane9w10` was
found on `orch2/lane9-ci21` (`95c00d28937bf357db5ed63997aecefdbec65d67`);
`orch2/lane9-ci22` was created from `c80d67fe9` in the same worktree
before any edit, and that base is the source for every result below.
Prior sections above are unchanged. This lane is the only lane running
FULL suites this wave; all results were executed on this host on the
base above, not copied from prior logs. Baselines on `468cfdbdf`:
r01a-host 1857 passed / 19 ignored + 19 doctests, veridian-vfs-core lib
1367 passed, shared `vb_decide` filtered 78 passed,
microtensor-kv-cache 78 passed, microtensor-core 45 passed, lane6
16/42/33, init ELF 336120 bytes, kernel ELF 12439968 bytes with 550
warnings. Expected wave-24 values (from the wave task): r01a-host 1893
passed / 19 ignored + 19 doctests, veridian-vfs-core lib 1369, shared
`vb_decide` 82, microtensor-kv-cache 78, microtensor-core 45, lane6
16+42+33, kernel ELF 12439992 bytes, init ELF 336120 bytes with sha256
`9a7c1334...`, D1 pin `e4af856c...` at 8388608 bytes, ESP pin MATCH at
15677440 bytes, virtio-blk-driver BLOCKED-STRUCTURAL (E0152, not a
pass), QEMU absent rc 127. Outcome: every expected value matched on
this base, with two recorded exceptions to the clean first-attempt
story — the shared `vb_decide` FIRST attempt returned a stale-binary
phantom count of 86 (see §W24-1 attempt record; a sanctioned
per-package clean and rerun returned the expected 82), and the kernel
bin generated 556 warnings against the 550 baseline (ELF size matches
the expected 12439992 bytes). Nothing was fixed; no code changed.

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`, `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
and `RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from
the worktree root. The kernel build is the exception explained after
the table in §W24-1: it must run from the worktree root so cargo
discovers `.cargo/config.toml`. Disk started at 8,933,556,224 bytes
free (90% on the 80G filesystem) and closed at 8,849,240,064 bytes free
(90%) after temp cleanup (§W24-8); one sanctioned per-package clean was
spent this wave (§W24-1 attempt record), and parallel-lane traffic on
the shared filesystem accounts for the net decrease. No image over
20MB was built: the only artifacts were the 8,388,608-byte D1 image
and the 15,677,440-byte ESP tar under `/tmp`, both deleted after
capture, and no agent payload was rebuilt (§W24-3).

## W24-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1893 passed; 0 failed; 19 ignored` (1912 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 1893/19/19; delta +36 vs the `468cfdbdf` baseline of 1857 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1369 passed; 0 failed; 0 ignored`. Matches expected 1369; delta +2 vs the `468cfdbdf` baseline of 1367 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 after sanctioned clean + rerun (see attempt record) — `82 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 82 and the 82 `#[test]` functions in `shared/src/vb_decide.rs` (`mod tests` at line 1977); delta +4 vs the `468cfdbdf` baseline of 78 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile` in 2.65s, 556 warnings (kernel bin); ELF 12,439,992 bytes. Matches expected 12439992; size delta +24 vs the `468cfdbdf` baseline of 12439968, warnings delta +6 vs 550 |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W24-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `468cfdbdf`; see §W24-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `c80d67fe9`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W24-5, §W24-6).

Attempt record (honest): r01a-host, veridian-vfs-core,
microtensor-kv-cache, and microtensor-core each passed on their FIRST
attempt this wave (rc 0, exactly one attempt each). Shared `vb_decide`
did NOT pass cleanly first time: its first filtered attempt returned
rc 0 but `86 passed; 0 failed; 0 ignored; 45 filtered out` against the
expected 82. Root-cause inspection before any clean: the 86th–82nd
delta was exactly four tests (`bye_then_hello_reentry_starts_erased_and_reexport_mints_one_again`,
`detach_ack_twice_after_detach_is_idempotent_accepted_snapshot`,
`second_hello_in_ready_preserves_dirty_triple_snapshot`,
`stray_bye_ack_in_ready_preserves_outstanding_func_and_ping_snapshot`)
whose names appear nowhere in this worktree (`grep -rn` over the
worktree found no definition), while the shared-target test binary
carried an mtime (`2026-12-09 18:56:14Z`) newer than this worktree's
`shared/src/vb_decide.rs` (`18:54:12Z`) — a stale-binary phantom from
the shared target, built from another lane's sources. The sanctioned
per-package clean `cargo clean -p veridian-shared` (with the same
`CARGO_TARGET_DIR` and manifest path; `Removed 360 files, 70.6MiB
total`, rc 0) was therefore spent on `veridian-shared` only, and the
filtered rerun recompiled (`Compiling veridian-shared v0.1.0
(/home/leonardo/wt/lane9w10/shared)`) and returned the expected
`82 passed; 0 failed; 0 ignored; 45 filtered out`, with the run list
matching the 82 source `#[test]` names exactly. No other package was
cleaned. virtio-blk-driver failed its single attempt with the
structural E0152 in §W24-2, as expected; no clean was spent there,
since a clean cannot change a duplicate-lang-item error.
`git diff --stat 468cfdbdf..c80d67fe9 -- init/src/ shared/src/vb_decide.rs`
is empty for `init/src/` and +335/−55 for `shared/src/vb_decide.rs`
(+4/−0 `#[test]` added); the `#[test]` count in `vb_decide.rs` is 82,
matching the cleaned rerun. The phantom first attempt is recorded
here verbatim rather than silently replaced: the expected value 82
was confirmed only after the clean, on this base.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. This wave records 556 warnings at 12,439,992 bytes — size delta
+24 and warning delta +6 against the `468cfdbdf` baseline of
12,439,968 bytes / 550 warnings; the size matches the expected
wave-24 value exactly. `file` reports `ELF 64-bit LSB executable,
x86-64, version 1 (SYSV), statically linked, with debug_info, not
stripped`.

## W24-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item \`panic_impl\`` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item \`panic_impl\``, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`, then
  `619 | / fn panic(_info: &PanicInfo) -> ! {`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 82 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed only after the sanctioned `veridian-shared` clean and
  rerun that removed the stale-binary phantom first attempt (§W24-1
  attempt record).

## W24-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `c80d67fe9` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W24-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci22-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci22-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci22-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci22-initramfs.tar
/tmp/lane9ci22-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W24-4. Init link with FORCED relink on c80d67fe9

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
expected baseline: 336120 bytes, sha256
`9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`
(mtime `2026-12-09 18:52:59Z`). The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` (after `veridian-shared`)
and `Finished release profile` in 2.00s — i.e. init genuinely
recompiled and relinked, not a fresh-cache no-op (11 pre-existing
warnings in the init bin). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 18:58:35Z` and is **336120 bytes with
sha256 `9a7c1334e3e513da53188566bd79e54ea4ef6304023f50b6fa387906a60288d0`**
— size delta 0 against the wave-21/23 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the
release link is byte-deterministic on this host. `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269528, data 408, bss 2097272, dec
2367208. Compile/link evidence only: guest execution remains unverified
without QEMU (§W24-6).

### Init ELF sections: wave-24 baseline table for the next wave

Section sizes of the freshly linked wave-24 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5294 (`0x14ae`) (executable text total 192272),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-23
section above recorded the same table for its ELF, which is what makes
the comparison below possible.

Against wave-23 (336120 bytes): **delta 0 in every section** — `.text`,
all five service/shell text sections, `.rodata`, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-23 table, and the total SHA-256 is identical before and after the
forced relink. There is no `init/src` diff between `468cfdbdf` and
`c80d67fe9` (`git diff --stat 468cfdbdf..c80d67fe9 -- init/src/` is
empty; `shared/src/vb_decide.rs` alone is +335/−55 lines in that base
diff, §W24-1 attempt record), yet the linked ELF is byte-identical.
No further attribution is claimed.

## W24-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-23).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-23.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `468cfdbdf`).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `c80d67fe9`.

## W24-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (rc 127 each; freshly checked this run, at start
  and again after cleanup). No boot, TCG, or KVM campaign was run by
  this lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `c80d67fe9` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W24-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W24-5) + host-side pin
  re-verification (§W24-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W24-1) + the forced init
  release link (§W24-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W24-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci22`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init `touch` changed mtime only). No mismatch against
  the expected wave-24 values remains after the §W24-1 attempt
  record; nothing was fixed.
- TESTED: yes — full gate matrix in §W24-1 plus lane6 fixtures in
  §W24-5, executed on `c80d67fe9` this run. r01a (1893), vfs-core
  (1369), kv-cache (78), and microtensor-core (45) each passed on
  their FIRST attempts; shared `vb_decide` passed only after the
  sanctioned `veridian-shared` clean removed a stale-binary phantom
  first attempt (§W24-1 attempt record).
- kv-cache: **78 passed** (§W24-2) — covered, delta 0.
- vb_decide spot: **82 passed** filtered (§W24-1, §W24-2) — delta +4
  vs `468cfdbdf`, matching source; first attempt phantom 86 recorded
  verbatim in §W24-1.
- D1 pin: **match, re-verified fresh this wave** (§W24-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W24-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§W24-4); delta 0
  against the wave-23 baseline total, with the wave-24 section table
  recorded as the next wave's baseline (§W24-4 section subsection;
  every section identical to wave-23).
- Kernel build: rc 0 from the worktree root (§W24-1 note); ELF
  12439992 bytes, 556 warnings (size matches expected wave-24 value;
  warnings +6 vs the 550 baseline).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W24-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W24-8. Disk state and temp cleanup (c80d67fe9)

`df -B1 /` before: 80G filesystem, 72,353,402,880 bytes used,
**8,933,556,224 bytes free (90%)**. One sanctioned per-package clean
was spent this wave (§W24-1 attempt record: `veridian-shared`, 360
files / 70.6MiB removed, then rebuilt by the rerun); rebuilds plus
parallel-lane traffic on the shared filesystem moved the needle
overall. `df -B1 /` after temp cleanup: 72,437,719,040 bytes used,
**8,849,240,064 bytes free (90%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci22-d1.img` (8,388,608 bytes),
`/tmp/lane9ci22-espstage/` and `/tmp/lane9ci22-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci22-*.log` (absence of
`/tmp/lane9ci22-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init `touch` in
§W24-4 changed a source mtime only).

# Wave-25 addendum: Lane 9 CI gate matrix on e64619a43

Date: 2026-12-09. Branch: `orch2/lane9-ci23`, from solo-integration tip
`e64619a436afee847a60f850b5f9484d731c215b` ("Dashboard: wave-24 section
(tip fc9c6db2a, TESTED only)"). Worktree `/home/leonardo/wt/lane9w10` was
found on `orch2/lane9-ci22` (`ec66fea4c`); `orch2/lane9-ci23` was created
from `e64619a43` in the same worktree before any edit, and that base is
the source for every result below. Prior sections above are unchanged.
This lane is the only lane running FULL suites this wave; all results
were executed on this host on the base above, not copied from prior
logs. Baselines on `c80d67fe9` (wave-24): r01a-host 1893 passed /
19 ignored + 19 doctests, veridian-vfs-core lib 1369 passed, shared
`vb_decide` filtered 82 passed, microtensor-kv-cache 78 passed,
microtensor-core 45 passed, lane6 16/42/33, init ELF 336120 bytes with
sha256 `9a7c1334...`, kernel ELF 12439992 bytes with 556 warnings.
Expected wave-25 values (from the wave task): r01a-host 1913 passed /
19 ignored + 19 doctests, veridian-vfs-core lib 1370, shared
`vb_decide` 86, microtensor-kv-cache 78, microtensor-core 45, lane6
16+42+33, kernel ELF 12439992 bytes, init ELF 336120 bytes with sha256
`c86ef5fb...` (wave-24 repaint sanitize; identical before/after within
this base), D1 pin `e4af856c...` at 8388608 bytes, ESP pin MATCH at
15677440 bytes, virtio-blk-driver BLOCKED-STRUCTURAL (E0152, not a
pass), QEMU absent rc 127. Outcome: every expected value matched on
this base after two recorded stale-binary phantom first attempts
(`veridian-vfs-core` and shared `vb_decide`, §W25-1 attempt record;
sanctioned per-package cleans and reruns returned the expected
values). Nothing was fixed; no code changed.

Host run discipline (shared-target caution): all host `cargo test` runs
from `/tmp` with absolute `--manifest-path` into this worktree,
`CARGO_BUILD_JOBS=3`, `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
and `RUST_MIN_STACK=67108864` for the r01a run. The shell gates ran from
the worktree root. The kernel build is the exception explained after
the table in §W25-1: it must run from the worktree root so cargo
discovers `.cargo/config.toml`. Disk started at 8,770,633,728 bytes
free (90% on the 80G filesystem) and closed at 9,374,986,240 bytes free
(89%) after temp cleanup (§W25-8); two sanctioned per-package cleans
were spent this wave (§W25-1 attempt record), and the cleans freed more
than the rebuilds consumed. No image over 20MB was built: the only
artifacts were the 8,388,608-byte D1 image and the 15,677,440-byte ESP
tar under `/tmp`, both deleted after capture, and no agent payload was
rebuilt (§W25-3).

## W25-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1913 passed; 0 failed; 19 ignored` (1932 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 1913/19/19; delta +20 vs the `c80d67fe9` baseline of 1893 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 after sanctioned clean + rerun (see attempt record) — lib `1370 passed; 0 failed; 0 ignored`. Matches expected 1370 and the 1370 `#[test]` in `crates/veridian-vfs-core/src/`; delta +1 vs the `c80d67fe9` baseline of 1369 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 after sanctioned clean + rerun (see attempt record) — `86 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 86 and the 86 `#[test]` functions in `shared/src/vb_decide.rs` (`mod tests` at line 1977); delta +4 vs the `c80d67fe9` baseline of 82 |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,439,992 bytes. Matches expected 12439992; size and warning deltas 0 vs the `c80d67fe9` baseline |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W25-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `c80d67fe9`; see §W25-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `e64619a43`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W25-5, §W25-6).

Attempt record (honest): r01a-host, microtensor-kv-cache, and
microtensor-core each passed on their FIRST attempts this wave (rc 0,
exactly one attempt each). veridian-vfs-core and shared `vb_decide` did
NOT pass cleanly first time; both first attempts returned rc 0 with
counts above the source `#[test]` totals — stale-binary phantoms from
the shared target, built from another lane's sources.

- vfs-core first attempt: `1372 passed; 0 failed; 0 ignored` (1372 run)
  against the expected 1370 and the 1370 `#[test]` attributes in
  `crates/veridian-vfs-core/src/`. The sanctioned per-package clean
  `cargo clean -p veridian-vfs-proto` (the package name in
  `crates/veridian-vfs-core/Cargo.toml`; a first try with
  `-p veridian-vfs-core` failed rc 101, `did not match any packages`,
  and changed nothing) removed `2278 files, 949.2MiB total` (rc 0), and
  the rerun recompiled (`Compiling veridian-vfs-proto v0.1.0
  (/home/leonardo/wt/lane9w10/crates/veridian-vfs-core)`) and returned
  the expected `1370 passed; 0 failed; 0 ignored` (1370 run).
- vb_decide first attempt: `89 passed; 0 failed; 0 ignored; 45 filtered
  out` (89 run) against the expected 86 and the 86 `#[test]` functions
  in `shared/src/vb_decide.rs` (131 `#[test]` in the whole
  `shared/src/` tree; the filter matches module path
  `vb_decide::tests::*`). The sanctioned per-package clean
  `cargo clean -p veridian-shared` removed `302 files, 57.4MiB total`
  (rc 0), and the filtered rerun recompiled (`Compiling veridian-shared
  v0.1.0 (/home/leonardo/wt/lane9w10/shared)`) and returned the expected
  `86 passed; 0 failed; 0 ignored; 45 filtered out`.

No other package was cleaned. virtio-blk-driver failed its single
attempt with the structural E0152 in §W25-2, as expected; no clean was
spent there, since a clean cannot change a duplicate-lang-item error.
`git diff --stat c80d67fe9..e64619a43` shows `shared/src/vb_decide.rs`
+284 lines (+4 `#[test]`), `crates/veridian-vfs-core/src/fs_mock.rs`
+97 lines, `init/src/main.rs` 21 changed lines (repaint sanitize), and
five r01a-host pin files plus three new pin/test files; the `#[test]`
counts in this worktree (vfs-core 1370, `vb_decide.rs` 86) match the
cleaned reruns. Both phantom first attempts are recorded here verbatim
rather than silently replaced: the expected values 1370 and 86 were
confirmed only after the cleans, on this base.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. The first from-root build was a cache hit (`Finished` with no
recompile), so `touch kernel/src/main.rs` (mtime only; `git status`
stayed clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
5.03s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-24; the ELF stayed at
12,439,992 bytes. `file` reports `ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped`.

## W25-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item \`panic_impl\`` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item \`panic_impl\``, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 86 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed only after the sanctioned `veridian-shared` clean and
  rerun that removed the stale-binary phantom first attempt (§W25-1
  attempt record).

## W25-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `e64619a43` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W25-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci23-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci23-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci23-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci23-initramfs.tar
/tmp/lane9ci23-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W25-4. Init link with FORCED relink on e64619a43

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
expected wave-25 baseline: 336120 bytes, sha256
`c86ef5fb2f4fcc1dca4318daa66101eb76d412cfbd637e38f7cd2f669ed78b6a`
(mtime `2026-12-09 19:03:23Z`). The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` (after `veridian-shared`)
and `Finished release profile` in 1.88s — i.e. init genuinely
recompiled and relinked, not a fresh-cache no-op (21 pre-existing
warning lines in the init build log). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 19:09:17Z` and is **336120 bytes with
sha256 `c86ef5fb2f4fcc1dca4318daa66101eb76d412cfbd637e38f7cd2f669ed78b6a`** —
size delta 0 against the wave-24 baseline of 336120 bytes, and
byte-identical to the artifact present before the touch, so the
release link is byte-deterministic on this host within this base; the
digest differs from wave-24 (`9a7c1334...`) because the wave-24 repaint
sanitize changed `init/src/main.rs` (21 lines, §W25-1). `file` reports
`ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked,
not stripped`. `size` reports text 269592, data 408, bss 2097272, dec
2367272. Compile/link evidence only: guest execution remains unverified
without QEMU (§W25-6).

### Init ELF sections: wave-25 baseline table for the next wave

Section sizes of the freshly linked wave-25 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5358 (`0x14ee`) (executable text total 192336),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16488 (`0x4068`),
`.shstrtab` 132 (`0x84`), `.strtab` 28006 (`0x6d66`) (the ELF is not
stripped, so symbol/string tables are part of the 336120 file bytes).
This table is the baseline the next wave diffs against; the wave-24
section above recorded its table for comparison.

Against wave-24 (336120 bytes): **delta 0 in total size; the only
section delta is `.shell.text` 5358 vs 5294 (+64)**, consistent with
the repaint sanitize in `init/src/main.rs` and the `size` text delta
(269592 vs 269528, +64); executable text total 192336 vs 192272 (+64);
`.text`, all other service text sections, `.rodata`, `.data`, `.bss`,
`.symtab`, `.shstrtab`, and `.strtab` are byte-size identical to the
wave-24 table. The growth was absorbed by alignment padding before
`.rodata`, so the file size and all other sections are unchanged. No
further attribution is claimed.

## W25-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-24).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-24.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on `c80d67fe9`).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `e64619a43`.

## W25-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `command -v qemu-system-x86_64`,
  `command -v qemu-system-i386`, and `command -v qemu-system-aarch64`
  all return nothing (rc 127 each; freshly checked this run, at start
  and again after cleanup). No boot, TCG, or KVM campaign was run by
  this lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `e64619a43` — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W25-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W25-5) + host-side pin
  re-verification (§W25-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W25-1) + the forced init
  release link (§W25-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W25-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci23`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-25 values remains after the
  §W25-1 attempt record; nothing was fixed.
- TESTED: yes — full gate matrix in §W25-1 plus lane6 fixtures in
  §W25-5, executed on `e64619a43` this run. r01a (1913), kv-cache (78),
  and microtensor-core (45) each passed on their FIRST attempts;
  vfs-core (1370) and shared `vb_decide` (86) passed only after
  sanctioned per-package cleans removed stale-binary phantom first
  attempts (§W25-1 attempt record).
- kv-cache: **78 passed** (§W25-2) — covered, delta 0.
- vb_decide spot: **86 passed** filtered (§W25-1, §W25-2) — delta +4
  vs `c80d67fe9`, matching source; first attempt phantom 89 recorded
  verbatim in §W25-1.
- D1 pin: **match, re-verified fresh this wave** (§W25-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W25-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336120 bytes (§W25-4); delta 0
  against the wave-24 baseline total, with the wave-25 section table
  recorded as the next wave's baseline (§W25-4 section subsection;
  only `.shell.text` +64 vs wave-24).
- Kernel build: rc 0 from the worktree root (§W25-1 note); ELF
  12439992 bytes, 556 warnings (size and warnings both delta 0 vs
  wave-24; both match the expected wave-25 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W25-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W25-8. Disk state and temp cleanup (e64619a43)

`df -B1 /` before: 80G filesystem, 72,516,325,376 bytes used,
**8,770,633,728 bytes free (90%)**. Two sanctioned per-package cleans
were spent this wave (§W25-1 attempt record: `veridian-vfs-proto`,
2278 files / 949.2MiB removed, and `veridian-shared`, 302 files /
57.4MiB removed, then rebuilt by the reruns); the cleans freed more
than the rebuilds consumed, so the needle moved in this lane's favor.
`df -B1 /` after temp cleanup: 71,911,972,864 bytes used,
**9,374,986,240 bytes free (89%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci23-d1.img` (8,388,608 bytes),
`/tmp/lane9ci23-espstage/` and `/tmp/lane9ci23-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci23-*.log` (absence of
`/tmp/lane9ci23-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W25-1/§W25-4 changed source mtimes only).

---

## Wave 26 addendum (base 8d7163eff)

Base `8d7163eff` ("Dashboard: wave-25 section", tip `1c9730b35`).
This addendum is append-only on `orch2/lane9-ci24`; nothing above
was edited. Evidence ceiling is TESTED only (no QEMU on this host).

## W26-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1935 passed; 0 failed; 19 ignored` (1954 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 1935/19/19; delta +22 vs the wave-25 baseline of 1913 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1372 passed; 0 failed; 0 ignored`. Matches expected 1372 and the 1372 `#[test]` in `crates/veridian-vfs-core/src/`; delta +2 vs wave-25 baseline of 1370 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `89 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 89 and the 89 `#[test]` functions in `shared/src/vb_decide.rs`; delta +3 vs wave-25 baseline of 86 (134 `#[test]` in whole `shared/src/` tree) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,481,448 bytes. Matches expected 12481448; warnings delta 0 vs wave-25, size +41,456 vs wave-25 (12,439,992) |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W26-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-25; see §W26-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `8d7163eff`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W26-5, §W26-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide`, microtensor-core, and microtensor-kv-cache each passed on
their FIRST attempts this wave (rc 0, exactly one attempt each), with
counts exactly matching the source `#[test]` totals in this worktree
(vfs-core 1372 run vs 1372 `#[test]`; `vb_decide` 89 run vs 89
`#[test]` in `shared/src/vb_decide.rs`). Unlike wave-25, NO
stale-binary phantom first attempt occurred, so NO sanctioned
per-package clean was spent this wave; no package was cleaned. Both
first-attempt counts above are the confirmed values on this base.
virtio-blk-driver failed its single attempt with the structural E0152
in §W26-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.
`git diff --stat e64619a43..8d7163eff` shows
`shared/src/vb_decide.rs` +279 lines, `crates/veridian-vfs-core/src/fs_mock.rs`
+146 lines, `init/src/main.rs` 21 changed lines, `kernel/src/cap/space.rs`
+47 lines, and five r01a-host test files (lane8 wave-24 pins plus
linux-boot-payload, shell-lineedit, spawn-validation, and usercopy-plan
suites); the `#[test]` counts in this worktree (vfs-core 1372,
`vb_decide.rs` 89) match the first-attempt reruns.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. The first from-root build was a cache hit (`Finished` with no
recompile), so `touch kernel/src/main.rs` (mtime only; `git status`
stayed clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
2.59s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-25; the ELF is 12,481,448
bytes. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, with debug_info, not stripped`.

## W26-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item panic_impl`, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 89 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed on first attempt with no clean spent (§W26-1 attempt
  record).

## W26-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `8d7163eff` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W26-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci24-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci24-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci24-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci24-initramfs.tar
/tmp/lane9ci24-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W26-4. Init link with FORCED relink on 8d7163eff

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
expected wave-26 baseline: 336192 bytes, sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
(mtime `2026-12-09 19:12:31Z`). The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` and `Finished release
profile` in 1.99s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op. The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 19:16:17Z` and is **336192 bytes with
sha256 `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`** —
byte-identical to the artifact present before the touch, so the
release link is byte-deterministic on this host within this base.
`file` reports `ELF 64-bit LSB executable, x86-64, version 1 (SYSV),
statically linked, not stripped`. `size` reports text 269608, data
408, bss 2097272, dec 2367288. Compile/link evidence only: guest
execution remains unverified without QEMU (§W26-6).

### Init ELF sections: wave-26 baseline table for the next wave

Section sizes of the freshly linked wave-26 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5374 (`0x14fe`) (executable text total 192352),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16512 (`0x4080`),
`.shstrtab` 132 (`0x84`), `.strtab` 28056 (`0x6d98`) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-25
section above recorded its table for comparison.

Against wave-25 (336120 bytes): **delta +72 in total size;
`.shell.text` 5374 vs 5358 (+16)**, consistent with the `size` text
delta (269608 vs 269592, +16); executable text total 192352 vs 192336
(+16); `.symtab` 16512 vs 16488 (+24) and `.strtab` 28056 vs 28006
(+50); `.text`, all other service text sections, `.rodata`, `.data`,
`.bss`, and `.shstrtab` are byte-size identical to the wave-25 table.
No further attribution is claimed.

## W26-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-25).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-25.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-25).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `8d7163eff`.

## W26-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `qemu-system-x86_64`, `qemu-system-i386`,
  and `qemu-system-aarch64` are all absent (`not found`, rc 127 each;
  freshly checked this run). No boot, TCG, or KVM campaign was run by
  this lane; no serial evidence exists for this base from this lane.
  **BOOTED: not validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `8d7163eff`‘s parent line — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W26-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W26-5) + host-side pin
  re-verification (§W26-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W26-1) + the forced init
  release link (§W26-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W26-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci24`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-26 values was found; nothing was
  fixed.
- TESTED: yes — full gate matrix in §W26-1 plus lane6 fixtures in
  §W26-5, executed on `8d7163eff` this run. r01a (1935), vfs-core
  (1372), shared `vb_decide` (89), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts; no
  phantom first attempt occurred and no clean was spent (§W26-1
  attempt record).
- vb_decide spot: **89 passed** filtered (§W26-1, §W26-2) — delta +3
  vs wave-25 baseline of 86, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W26-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W26-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336192 bytes, sha256
  `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
  identical before and after (§W26-4); delta +72 against the wave-25
  baseline total, with the wave-26 section table recorded as the next
  wave's baseline (§W26-4 section subsection; `.shell.text` +16,
  `.symtab` +24, `.strtab` +50 vs wave-25).
- Kernel build: rc 0 from the worktree root (§W26-1 note); ELF
  12,481,448 bytes, 556 warnings (warnings delta 0 vs wave-25; size
  +41,456 vs wave-25; both match the expected wave-26 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W26-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W26-8. Disk state and temp cleanup (8d7163eff)

`df -B1 /` before: 80G filesystem, 72,300,744,704 bytes used,
**8,986,214,400 bytes free (89%)**. No per-package clean was spent
this wave (§W26-1 attempt record); gate rebuilds consumed shared-target
space. `df -B1 /` after temp cleanup: 72,519,827,456 bytes used,
**8,767,131,648 bytes free (90%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci24-d1.img` (8,388,608 bytes),
`/tmp/lane9ci24-espstage/` and `/tmp/lane9ci24-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci24-*.log` (absence of
`/tmp/lane9ci24-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W26-1/§W26-4 changed source mtimes only).

---

## Wave 27 addendum (base 08077b1f6)

Base `08077b1f6` ("Dashboard: wave-26 section (tip 18459eced, TESTED
only)"). This addendum is append-only on `orch2/lane9-ci25`; nothing
above was edited. Evidence ceiling is TESTED only (no QEMU on this
host).

## W27-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1963 passed; 0 failed; 19 ignored` (1982 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 1963/19/19; delta +28 vs the wave-26 baseline of 1935 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1378 passed; 0 failed; 0 ignored`. Matches expected 1378 and the 1378 `#[test]` in `crates/veridian-vfs-core/src/`; delta +6 vs wave-26 baseline of 1372 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `93 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 93 and the 93 `#[test]` functions in `shared/src/vb_decide.rs`; delta +4 vs wave-26 baseline of 89 (138 `#[test]` in whole `shared/src/` tree) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,486,808 bytes. Matches expected 12486808; warnings delta 0 vs wave-26, size +5,360 vs wave-26 (12,481,448) |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W27-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-26; see §W27-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `08077b1f6`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W27-5, §W27-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide`, microtensor-core, and microtensor-kv-cache each passed on
their FIRST attempts this wave (rc 0, exactly one attempt each), with
counts exactly matching the source `#[test]` totals in this worktree
(vfs-core 1378 run vs 1378 `#[test]`; `vb_decide` 93 run vs 93
`#[test]` in `shared/src/vb_decide.rs`). NO stale-binary phantom first
attempt occurred, so NO sanctioned per-package clean was spent this
wave (phantom protocol allows at most one clean per package; none was
needed, so none of the manifest package names — `r01a-host-invariants`,
`veridian-shared`, `veridian-vfs-proto`, `microtensor-core`,
`microtensor-kv-cache`, `virtio-blk-driver` — was cleaned). Both
first-attempt counts above are the confirmed values on this base.
virtio-blk-driver failed its single attempt with the structural E0152
in §W27-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.
`git diff --stat 8d7163eff..08077b1f6` shows
`shared/src/vb_decide.rs` +444 lines, `crates/veridian-vfs-core/src/block_transport.rs`
+337 lines, `init/src/shell_filecmds.rs` 34 changed lines,
`kernel/src/cap/space.rs` and `kernel/src/sched/scheduler.rs` changes,
and four r01a-host test files (lane8 wave25 pins plus linux-boot-payload,
shell-lineedit, spawn-validation suites, with usercopy-plan expanded);
the `#[test]` counts in this worktree (vfs-core 1378,
`vb_decide.rs` 93) match the first-attempt runs.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. `touch kernel/src/main.rs` (mtime only; `git status` stayed
clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
2.61s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-26; the ELF is 12,486,808
bytes. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, with debug_info, not stripped`.

## W27-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  `the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std`; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: `error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std`, then
  `error[E0152]: found duplicate lang item panic_impl`, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 93 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed on first attempt with no clean spent (§W27-1 attempt
  record).

## W27-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `08077b1f6` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W27-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci25-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci25-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci25-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci25-initramfs.tar
/tmp/lane9ci25-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W27-4. Init link with FORCED relink on 08077b1f6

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
expected wave-27 baseline: 336192 bytes, sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
(mtime `2026-12-09 19:19:36Z`). The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` and `Finished release
profile` in 1.90s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 warnings in the init bin). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 19:22:09Z` and is **336192 bytes with
sha256 `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`** —
byte-identical to the artifact present before the touch, so the
release link is byte-deterministic on this host within this base.
`file` reports `ELF 64-bit LSB executable, x86-64, version 1 (SYSV),
statically linked, not stripped`. `size` reports text 269608, data
408, bss 2097272, dec 2367288. Compile/link evidence only: guest
execution remains unverified without QEMU (§W27-6).

### Init ELF sections: wave-27 baseline table for the next wave

Section sizes of the freshly linked wave-27 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5374 (`0x14fe`) (executable text total 192352),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16512 (`0x4080`),
`.shstrtab` 132 (`0x84`), `.strtab` 28056 (`0x6d98`) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-26
section above recorded its table for comparison.

Against wave-26 (336192 bytes): **delta 0 in total size and in every
section** — `.text`, all five service/shell text sections, `.rodata`,
`.data`, `.bss`, `.symtab`, `.shstrtab`, and `.strtab` are byte-size
identical to the wave-26 table, and the total SHA-256 is identical
before and after the forced relink. No further attribution is claimed.

## W27-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-26).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-26.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-26).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `08077b1f6`.

## W27-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `qemu-system-x86_64`, `qemu-system-i386`,
  and `qemu-system-aarch64` are all absent (`not found`, rc 127 each;
  freshly checked this run, at start and again after cleanup). No boot,
  TCG, or KVM campaign was run by this lane; no serial evidence exists
  for this base from this lane. **BOOTED: not validated anywhere in
  this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `08077b1f6`'s parent line — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W27-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W27-5) + host-side pin
  re-verification (§W27-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W27-1) + the forced init
  release link (§W27-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W27-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci25`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-27 values was found; nothing was
  fixed.
- TESTED: yes — full gate matrix in §W27-1 plus lane6 fixtures in
  §W27-5, executed on `08077b1f6` this run. r01a (1963), vfs-core
  (1378), shared `vb_decide` (93), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts; no
  phantom first attempt occurred and no clean was spent (§W27-1
  attempt record).
- vb_decide spot: **93 passed** filtered (§W27-1, §W27-2) — delta +4
  vs wave-26 baseline of 89, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W27-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W27-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336192 bytes, sha256
  `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
  identical before and after (§W27-4); delta 0 against the wave-26
  baseline in total size and in every section, with the wave-27
  section table recorded as the next wave's baseline (§W27-4 section
  subsection).
- Kernel build: rc 0 from the worktree root (§W27-1 note); ELF
  12,486,808 bytes, 556 warnings (warnings delta 0 vs wave-26; size
  +5,360 vs wave-26; both match the expected wave-27 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W27-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W27-8. Disk state and temp cleanup (08077b1f6)

`df -B1 /` before: 80G filesystem, 72,590,286,848 bytes used,
**8,696,672,256 bytes free (90%)**. No per-package clean was spent
this wave (§W27-1 attempt record); gate rebuilds consumed shared-target
space. `df -B1 /` after temp cleanup: 72,627,834,880 bytes used,
**8,659,124,224 bytes free (90%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci25-d1.img` (8,388,608 bytes),
`/tmp/lane9ci25-espstage/` and `/tmp/lane9ci25-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci25-*.log` (absence of
`/tmp/lane9ci25-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W27-1/§W27-4 changed source mtimes only).

---

## Wave 28 addendum (base c45dcbd61)

Base `c45dcbd61` ("Dashboard: wave-27 section (tip 0b7e58832, TESTED
only)"). This addendum is append-only on `orch2/lane9-ci26`; nothing
above was edited. Evidence ceiling is TESTED only (no QEMU on this
host).

## W28-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `1987 passed; 0 failed; 19 ignored` (2006 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 1987/19/19; delta +24 vs the wave-27 baseline of 1963 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1382 passed; 0 failed; 0 ignored`. Matches expected 1382 and the 1382 `#[test]` in `crates/veridian-vfs-core/src/`; delta +4 vs wave-27 baseline of 1378 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `96 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 96 and the 96 `#[test]` functions in `shared/src/vb_decide.rs`; delta +3 vs wave-27 baseline of 93 (141 `#[test]` in whole `shared/src/` tree) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,486,856 bytes. Matches expected 12486856; warnings delta 0 vs wave-27, size +48 vs wave-27 (12,486,808) |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W28-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-27; see §W28-5) |

All three shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `c45dcbd61`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W28-5, §W28-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide`, microtensor-core, and microtensor-kv-cache each passed on
their FIRST attempts this wave (rc 0, exactly one attempt each), with
counts exactly matching the source `#[test]` totals in this worktree
(vfs-core 1382 run vs 1382 `#[test]`; `vb_decide` 96 run vs 96
`#[test]` in `shared/src/vb_decide.rs`). NO stale-binary phantom first
attempt occurred, so NO sanctioned per-package clean was spent this
wave (phantom protocol allows at most one clean per package; none was
needed, so none of the manifest package names — `r01a-host-invariants`,
`veridian-shared`, `veridian-vfs-proto`, `microtensor-core`,
`microtensor-kv-cache`, `virtio-blk-driver` — was cleaned). Both
first-attempt counts above are the confirmed values on this base.
virtio-blk-driver failed its single attempt with the structural E0152
in §W28-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.
`git diff --stat 08077b1f6..c45dcbd61` shows
`shared/src/vb_decide.rs` +348 lines, `crates/veridian-vfs-core/src/block_transport.rs`
+392 lines, `kernel/src/cap/space.rs` and `kernel/src/sched/scheduler.rs`
changes, and the r01a-host test files (lane8 wave26 pins plus
linux-boot-payload, shell-lineedit, spawn-validation suites, with
usercopy-plan expanded); the `#[test]` counts in this worktree
(vfs-core 1382, `vb_decide.rs` 96) match the first-attempt runs.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. `touch kernel/src/main.rs` (mtime only; `git status` stayed
clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
6.33s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-27; the ELF is 12,486,856
bytes. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, with debug_info, not stripped`.

## W28-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  "the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std"; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: "error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std", then
  `error[E0152]: found duplicate lang item panic_impl`, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 96 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed on first attempt with no clean spent (§W28-1 attempt
  record).

## W28-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `c45dcbd61` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W28-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci26-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci26-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci26-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci26-initramfs.tar
/tmp/lane9ci26-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W28-4. Init link with FORCED relink on c45dcbd61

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
expected wave-28 baseline: 336192 bytes, sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
(mtime `2026-12-09 19:28:23Z`). The forced relink from this worktree
returned rc 0 with `Compiling init v0.1.0` and `Finished release
profile` in 2.05s — i.e. init genuinely recompiled and relinked, not a
fresh-cache no-op (11 warnings in the init bin). The linked ELF
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`
advanced in mtime to `2026-12-09 19:31:34Z` and is **336192 bytes with
sha256 `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`** —
byte-identical to the artifact present before the touch, so the
release link is byte-deterministic on this host within this base.
`file` reports `ELF 64-bit LSB executable, x86-64, version 1 (SYSV),
statically linked, not stripped`. `size` reports text 269608, data
408, bss 2097272, dec 2367288. Compile/link evidence only: guest
execution remains unverified without QEMU (§W28-6).

### Init ELF sections: wave-28 baseline table for the next wave

Section sizes of the freshly linked wave-28 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5374 (`0x14fe`) (executable text total 192352),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16512 (`0x4080`),
`.shstrtab` 132 (`0x84`), `.strtab` 28056 (`0x6d98`) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-27
section above recorded its table for comparison.

Against wave-27 (336192 bytes): **delta 0 in total size and in every
section** — `.text`, all five service/shell text sections, `.rodata`,
`.data`, `.bss`, `.symtab`, `.shstrtab`, and `.strtab` are byte-size
identical to the wave-27 table, and the total SHA-256 is identical
before and after the forced relink. No further attribution is claimed.

## W28-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-27).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-27.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-27).

All three use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `c45dcbd61`.

## W28-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `qemu-system-x86_64`, `qemu-system-i386`,
  and `qemu-system-aarch64` are all absent (`not found`, rc 127 each;
  freshly checked this run, at start and again after cleanup). No boot,
  TCG, or KVM campaign was run by this lane; no serial evidence exists
  for this base from this lane. **BOOTED: not validated anywhere in
  this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `c45dcbd61`'s parent line — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W28-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W28-5) + host-side pin
  re-verification (§W28-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W28-1) + the forced init
  release link (§W28-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W28-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci26`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-28 values was found; nothing was
  fixed.
- TESTED: yes — full gate matrix in §W28-1 plus lane6 fixtures in
  §W28-5, executed on `c45dcbd61` this run. r01a (1987), vfs-core
  (1382), shared `vb_decide` (96), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts; no
  phantom first attempt occurred and no clean was spent (§W28-1
  attempt record).
- vb_decide spot: **96 passed** filtered (§W28-1, §W28-2) — delta +3
  vs wave-27 baseline of 93, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W28-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W28-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **forced relink** rc 0, ELF 336192 bytes, sha256
  `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
  identical before and after (§W28-4); delta 0 against the wave-27
  baseline in total size and in every section, with the wave-28
  section table recorded as the next wave's baseline (§W28-4 section
  subsection).
- Kernel build: rc 0 from the worktree root (§W28-1 note); ELF
  12,486,856 bytes, 556 warnings (warnings delta 0 vs wave-27; size
  +48 vs wave-27; both match the expected wave-28 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W28-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W28-8. Disk state and temp cleanup (c45dcbd61)

`df -B1 /` before: 80G filesystem, 72,847,925,248 bytes used,
**8,439,033,856 bytes free (90%)**. No per-package clean was spent
this wave (§W28-1 attempt record); gate rebuilds consumed shared-target
space. `df -B1 /` after temp cleanup: 72,940,609,536 bytes used,
**8,346,349,568 bytes free (90%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci26-d1.img` (8,388,608 bytes),
`/tmp/lane9ci26-espstage/` and `/tmp/lane9ci26-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci26-*.log` (absence of
`/tmp/lane9ci26-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W28-1/§W28-4 changed source mtimes only).

## Wave 29 addendum (base 694fe2c95)

Base `694fe2c95` ("Dashboard: wave-28 section (tip 30c3bb6af, TESTED
only)"). This addendum is append-only on `orch2/lane9-ci27`; nothing
above was edited. Evidence ceiling is TESTED only (no QEMU on this
host).

## W29-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `2006 passed; 0 failed; 19 ignored` (2025 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 2006/0/19 plus 19 doctests; delta +19 passed vs the wave-28 baseline of 1987 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1383 passed; 0 failed; 0 ignored`. Matches expected 1383 and the 1383 `#[test]` in `crates/veridian-vfs-core/src/`; delta +1 vs wave-28 baseline of 1382 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `99 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 99 and the 99 `#[test]` functions in `shared/src/vb_decide.rs`; delta +3 vs wave-28 baseline of 96 (144 `#[test]` in whole `shared/src/` tree) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,487,088 bytes. Matches expected 12487088; warnings delta 0 vs wave-28, size +232 vs wave-28 (12,486,856) |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W29-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 OK lines) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-28; see §W29-5) |
| s10 matrix self-tests | `bash tools/test_s10_matrix.sh` | rc 0 — `s10 matrix self-tests: 5 passed, 0 failed` (5 OK lines; new this wave, see §W29-5) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `694fe2c95`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W29-5, §W29-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide`, microtensor-core, and microtensor-kv-cache each passed on
their FIRST attempts this wave (rc 0, exactly one attempt each), with
counts exactly matching the source `#[test]` totals in this worktree
(vfs-core 1383 run vs 1383 `#[test]`; `vb_decide` 99 run vs 99
`#[test]` in `shared/src/vb_decide.rs`). NO stale-binary phantom first
attempt occurred, so NO sanctioned per-package clean was spent this
wave (phantom protocol allows at most one clean per package; none was
needed, so none of the manifest package names — `r01a-host-invariants`,
`veridian-shared`, `veridian-vfs-proto`, `microtensor-core`,
`microtensor-kv-cache`, `virtio-blk-driver` — was cleaned). Both
first-attempt counts above are the confirmed values on this base.
virtio-blk-driver failed its single attempt with the structural E0152
in §W29-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.
`git diff --stat c45dcbd61..694fe2c95` shows
`shared/src/vb_decide.rs` +297 lines, `crates/veridian-vfs-core/src/server.rs`
and `block_transport.rs` changes, `kernel/src/cap/space.rs` and
`kernel/src/sched/scheduler.rs` changes, the r01a-host test files
(lane8 wave27 pins plus linux-boot-payload, shell-lineedit,
spawn-validation suites, with usercopy-plan expanded across the
wave-28 line), and `tools/s10_matrix.sh` / `tools/test_s10_matrix.sh`;
the `#[test]` counts in this worktree (vfs-core 1383, `vb_decide.rs`
99) match the first-attempt runs.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. `touch kernel/src/main.rs` (mtime only; `git status` stayed
clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
2.68s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-28; the ELF is 12,487,088
bytes. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, with debug_info, not stripped`.

## W29-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  "the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std"; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: "error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std", then
  `error[E0152]: found duplicate lang item panic_impl`, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 99 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed on first attempt with no clean spent (§W29-1 attempt
  record).

## W29-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `694fe2c95` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W29-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci27-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci27-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci27-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci27-initramfs.tar
/tmp/lane9ci27-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W29-4. Init link with FORCED relink on 694fe2c95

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

Honest note on this wave's starting state: the shared-target release
ELF was absent before the first link (`stat` failed on
`/home/leonardo/veridian-os/target/x86_64-unknown-none/release/init`),
unlike wave-28 where it stood present. Determinism was therefore
proven by two consecutive forced relinks this wave: the first returned
rc 0 with `Compiling init v0.1.0` and `Finished release` profile in
0.65s (11 warnings in the init bin), and the second `touch` + relink
returned rc 0 identically (`Compiling init v0.1.0`, `Finished
release` profile in 0.69s). Both links produced a **336192-byte ELF
with sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`**,
byte-identical to each other and to the wave-27/wave-28 artifact, so
the release link is byte-deterministic on this host within this base.
`file` reports `ELF 64-bit LSB executable, x86-64, version 1 (SYSV),
statically linked, not stripped`. `size` reports text 269608, data
408, bss 2097272, dec 2367288. Compile/link evidence only: guest
execution remains unverified without QEMU (§W29-6).

### Init ELF sections: wave-29 baseline table for the next wave

Section sizes of the freshly linked wave-29 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5374 (`0x14fe`) (executable text total 192352),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16512 (`0x4080`),
`.shstrtab` 132 (`0x84`), `.strtab` 28056 (`0x6d98`) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-28
section above recorded its table for comparison.

Against wave-28 (336192 bytes): **delta 0 in total size and in every
section** — `.text`, all five service/shell text sections, `.rodata`,
`.data`, `.bss`, `.symtab`, `.shstrtab`, and `.strtab` are byte-size
identical to the wave-28 table, and the total SHA-256 is identical
across both wave-29 forced relinks and to the wave-27/wave-28
artifact. No further attribution is claimed.

## W29-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 OK lines;
  unchanged from wave-28).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 OK lines, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-28.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):**
  rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-28).
- **s10 matrix self-tests (`bash tools/test_s10_matrix.sh`):** rc 0 —
  `s10 matrix self-tests: 5 passed, 0 failed` (5 OK lines; new this
  wave — the `c45dcbd61..694fe2c95` diff adds `tools/s10_matrix.sh`
  and `tools/test_s10_matrix.sh`, and the self-test stub matrix reports
  `GREEN 23/23` internally on the all-good case).

All four use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `694fe2c95`.

## W29-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `qemu-system-x86_64`, `qemu-system-i386`,
  and `qemu-system-aarch64` are all absent (`not found`, rc 127 each;
  freshly checked this run, at start (via the fixture block) and again
  after cleanup). No boot, TCG, or KVM campaign was run by this lane;
  no serial evidence exists for this base from this lane. **BOOTED:
  not validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `694fe2c95`'s parent line — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W29-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W29-5) + host-side pin
  re-verification (§W29-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W29-1) + the forced init
  release links (§W29-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W29-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci27`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-29 values was found; nothing was
  fixed.
- TESTED: yes — full gate matrix in §W29-1 plus lane6 fixtures in
  §W29-5, executed on `694fe2c95` this run. r01a (2006), vfs-core
  (1383), shared `vb_decide` (99), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts; no
  phantom first attempt occurred and no clean was spent (§W29-1
  attempt record).
- vb_decide spot: **99 passed** filtered (§W29-1, §W29-2) — delta +3
  vs wave-28 baseline of 96, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W29-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W29-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **two forced relinks** rc 0, ELF 336192 bytes, sha256
  `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
  identical across both relinks (§W29-4; the pre-link shared-target
  artifact was absent this wave, so determinism rests on the
  relink-to-relink identity); delta 0 against the wave-28 baseline in
  total size and in every section, with the wave-29 section table
  recorded as the next wave's baseline (§W29-4 section subsection).
- Kernel build: rc 0 from the worktree root (§W29-1 note); ELF
  12,487,088 bytes, 556 warnings (warnings delta 0 vs wave-28; size
  +232 vs wave-28; both match the expected wave-29 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W29-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W29-8. Disk state and temp cleanup (694fe2c95)

`df -B1 /` before: 80G filesystem, 73,060,769,792 bytes used,
**8,226,189,312 bytes free (90%)**. No per-package clean was spent
this wave (§W29-1 attempt record); gate rebuilds consumed shared-target
space. `df -B1 /` after temp cleanup: 73,212,022,784 bytes used,
**8,074,936,320 bytes free (91%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci27-d1.img` (8,388,608 bytes),
`/tmp/lane9ci27-espstage/` and `/tmp/lane9ci27-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci27-*.log` (absence of
`/tmp/lane9ci27-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W29-1/§W29-4 changed source mtimes only).

## Wave 30 addendum (base dc9482e2b)

Base `dc9482e2b` ("Dashboard: wave-29 section (tip d118e71f6, TESTED
only)"). This addendum is append-only on `orch2/lane9-ci28`; nothing
above was edited. Evidence ceiling is TESTED only (no QEMU on this
host).

## W30-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | `RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `2024 passed; 0 failed; 19 ignored` (2043 run); doc-tests `19 passed` plus `0 passed; 0 failed; 1 ignored` harness. Matches expected 2024/0/19 plus 19 doctests; delta +18 passed vs the wave-29 baseline of 2006 |
| veridian-vfs-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib` (from `/tmp`) | rc 0 FIRST attempt — lib `1385 passed; 0 failed; 0 ignored`. Matches expected 1385 and the 1385 `#[test]` in `crates/veridian-vfs-core/src/`; delta +2 vs wave-29 baseline of 1383 |
| shared vb_decide (filtered) | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide` (from `/tmp`) | rc 0 FIRST attempt — `105 passed; 0 failed; 0 ignored; 45 filtered out`. Matches expected 105 and the 105 `#[test]` functions in `shared/src/vb_decide.rs`; delta +6 vs wave-29 baseline of 99 (150 `#[test]` in whole `shared/src/` tree) |
| ABI freeze | `bash tools/check-abi-freeze.sh` (repo root) | rc 0 — `PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin)` |
| CPtr slots | `bash tools/check-cspace-slots.sh` (repo root) | rc 0 — `PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions)` |
| INV-SYM parity | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh` (repo root) | rc 0 — checker tests `21 passed`; `blk IDENTICAL cases=28 excluded=0`; `PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted)` |
| veridian-kernel build | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none` (from worktree root; see note below) | rc 0 — `Compiling veridian-kernel`, `Finished dev profile`, 556 warnings (kernel bin); ELF 12,487,416 bytes. Matches expected 12487416; warnings delta 0 vs wave-29, size +328 vs wave-29 (12,487,088) |
| microtensor-core | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `45 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| microtensor-kv-cache | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml` (from `/tmp`) | rc 0 FIRST attempt — `78 passed; 0 failed; 0 ignored`; doc-tests `0 passed`. Delta 0 |
| virtio-blk-driver | `CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml` (from `/tmp`) | rc 101 — structural E0152, 0 tests run (see §W30-2) |
| lane6 first-boot fixtures | `bash tools/test_first_boot_harness.sh` | rc 0 — `first-boot harness self-tests: 16 passed, 0 failed` (16 passed) |
| lane6 phase4-esp fixtures | `bash tools/test_run_phase4_esp.sh` | rc 0 — `RESULT pass=42 fail=0` (42 passed) |
| lane6 serial markers | `python3 tools/test_serial_log_markers.py` | rc 0 — `Ran 33 tests`, `OK` (33 this wave and 33 on wave-29; see §W30-5) |
| s10 matrix self-tests | `bash tools/test_s10_matrix.sh` | rc 0 — `s10 matrix self-tests: 26 passed, 0 failed` (26 passed; expanded this wave, see §W30-5) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on `dc9482e2b`. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W30-5, §W30-6).

Attempt record (honest): r01a-host, veridian-vfs-core, shared
`vb_decide`, microtensor-core, and microtensor-kv-cache each passed on
their FIRST attempts this wave (rc 0, exactly one attempt each), with
counts exactly matching the source `#[test]` totals in this worktree
(vfs-core 1385 run vs 1385 `#[test]`; `vb_decide` 105 run vs 105
`#[test]` in `shared/src/vb_decide.rs`). NO stale-binary phantom first
attempt occurred, so NO sanctioned per-package clean was spent this
wave (phantom protocol allows at most one clean `-p`/package recorded;
none was needed, so none of the manifest package names — `r01a-host-invariants`,
`veridian-shared`, `veridian-vfs-proto`, `microtensor-core`,
`microtensor-kv-cache`, `virtio-blk-driver` — was cleaned). Both
first-attempt counts above are the confirmed values on this base.
virtio-blk-driver failed its single attempt with the structural E0152
in §W30-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error.
`git diff --stat 694fe2c95..dc9482e2b` shows
`shared/src/vb_decide.rs` +662 lines, `crates/veridian-vfs-core/src/server.rs`
changes, `kernel/src/cap/space.rs` and `kernel/src/sched/scheduler.rs`
changes, the r01a-host test files (lane8 wave28 pins plus
linux-boot-payload, shell-filecmds, spawn-validation suites, with
usercopy-plan expanded across the wave-29 line), and
`tools/s10_matrix.sh` / `tools/test_s10_matrix.sh` expanded; the
`#[test]` counts in this worktree (vfs-core 1385, `vb_decide.rs`
105) match the first-attempt runs.

Kernel-build note: the kernel command was run from the worktree root,
as in `tools/run-phase4-virtio.sh` `build_disk`. Running it from `/tmp`
with `--manifest-path` misses the worktree `.cargo/config.toml`
rustflags (kernel linker script); the from-root invocation above is
rc 0. `touch kernel/src/main.rs` (mtime only; `git status` stayed
clean) forced a genuine recompile (`Compiling veridian-kernel
v0.1.0 (/home/leonardo/wt/lane9w10/kernel)`, `Finished dev profile` in
2.67s) which reported `generated 556 warnings` for the
`veridian-kernel` bin — identical to wave-29; the ELF is 12,487,416
bytes. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, with debug_info, not stripped`.

## W30-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- **virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL):** `cargo test` still fails with rc
  101: `error[E0152]: found duplicate lang item panic_impl` at
  `crates/virtio-blk-driver/src/main.rs:619` (the `fn panic` under the
  `#[panic_handler]` at line 618), plus
  "the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std"; `could not compile virtio-blk-driver
  (bin "virtio-blk-driver" test) due to 2 previous errors`. Verbatim
  head of the error block: "error: the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std", then
  `error[E0152]: found duplicate lang item panic_impl`, then
  `--> crates/virtio-blk-driver/src/main.rs:619:1`. Zero tests ran. The
  crate is bin-only (`src/main.rs` only), so there is no host-testable
  target at all. Do not read this as a pass.
- **microtensor-kv-cache — covered (unchanged on this base):** the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- **microtensor-core** remains with real host tests: 45 passed,
  doc-tests 0 passed.
- **shared `vb_decide`** remains with real host tests, filtered this
  wave: 105 passed, 45 filtered out (the rest of `veridian-shared`),
  confirmed on first attempt with no clean spent (§W30-1 attempt
  record).

## W30-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on `dc9482e2b` this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the `--check-pin` run returns rc 0 with
`pin=match (tools/esp-sha256.pin)` (§W30-3 below, verbatim). No agent
payload was rebuilt for either check.

**D1 disk image (`tools/build-image.sh`): pin match, fresh double-build.**
`bash tools/build-image.sh /tmp/lane9ci28-d1.img` from this worktree:
rc 0, `bytes=8388608`,
`sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`,
`reproducible=twice-byte-identical`, `python=Python 3.12.3`,
`rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`,
`host=x86_64-unknown-linux-gnu`, `source_date_epoch=0`. The digest and
byte count match `tools/image-sha256.pin` exactly, and an independent
`sha256sum /tmp/lane9ci28-d1.img` agreed (8388608 bytes). The temporary
image was deleted after capture.

**ESP `initramfs.tar` (`tools/build-esp.sh --check-pin`): pin MATCH
from staged payloads, canonical MAIN-checkout path only.** The pin on
this base (`tools/esp-sha256.pin`) records `bytes=15677440` and
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
with payload digests registry
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
llm_agent `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771`,
vision_agent `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec`,
dummy `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526`.
The four payloads present in `/home/leonardo/veridian-os/target`
(`x86_64-unknown-none/debug/registry`, `llm_agent`, `vision_agent`, plus
`dummy.safetensors` at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
`/tmp/lane9ci28-espstage` under their `.elf` names (`registry.elf`,
`llm_agent.elf`, `vision_agent.elf`) with `dummy.safetensors` copied
from `target/dummy.safetensors`, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
`/home/leonardo/veridian-os` (canonical path only) with
`bash tools/build-esp.sh --check-pin /tmp/lane9ci28-initramfs.tar
/tmp/lane9ci28-espstage`: rc 0, `bytes=15677440`,
`sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
`sha256_build2` identical, `reproducible=twice-byte-identical`, then
verbatim: `pin=match (tools/esp-sha256.pin)`, with all four
`payload.*` lines equal to the pin. The temporary tar and stage
directory were deleted after capture. This proves archive construction
from these staged bytes is twice-byte-identical and matches the pin on
this base. Generation reproducibility (byte-identical payload rebuild)
remains as proven in wave 4 and stated in
`docs/validation/reproducible-esp-lane9w10.md` §3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (`BOOTX64.EFI`, `kernel.bin`, `init.elf`) remain
unpinned by design.

## W30-4. Init link with FORCED relink on dc9482e2b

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
expected wave-29 baseline: 336192 bytes, sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
(mtime `2026-12-09 19:44:32Z`). The first forced relink from this
worktree returned rc 0 with `Compiling init v0.1.0` and `Finished
release` profile in 1.88s (11 warnings in the init bin); a second
`touch` + relink returned rc 0 identically (`Compiling init v0.1.0`,
`Finished release` profile in 0.68s). Both links produced a
**336192-byte ELF with sha256
`edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`**,
byte-identical to each other and to the artifact present before the
touch, so the release link is byte-deterministic on this host within
this base. `file` reports `ELF 64-bit LSB executable, x86-64, version 1
(SYSV), statically linked, not stripped`. `size` reports text 269608,
data 408, bss 2097272, dec 2367288. Compile/link evidence only: guest
execution remains unverified without QEMU (§W30-6).

### Init ELF sections: wave-30 baseline table for the next wave

Section sizes of the freshly linked wave-30 ELF (`readelf -S`, sizes in
bytes; hex sizes from the headers converted): `.text` 181516
(`0x2c50c`), `.echo_srv.text` 780 (`0x30c`), `.registry_srv.text` 1005
(`0x3ed`), `.shmem_srv.text` 386 (`0x182`), `.console_srv.text` 3291
(`0xcdb`), `.shell.text` 5374 (`0x14fe`) (executable text total 192352),
`.rodata` 77256 (`0x12dc8`), `.data` 408 (`0x198`), `.bss` 2097272
(`0x200078`, NOBITS, no file bytes), `.symtab` 16512 (`0x4080`),
`.shstrtab` 132 (`0x84`), `.strtab` 28056 (`0x6d98`) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-29
section above recorded its table for comparison.

Against wave-29 (336192 bytes): **delta 0 in total size and in every
section** — `.text`, all five service/shell text sections, `.rodata`,
`.data`, `.bss`, `.symtab`, `.shstrtab`, and `.strtab` are byte-size
identical to the wave-29 table, and the total SHA-256 is identical
before the touch, across both wave-30 forced relinks, and to the
wave-27/wave-28/wave-29 artifact. No further attribution is claimed.

## W30-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- **first-boot harness (`tools/test_first_boot_harness.sh`):** rc 0 —
  `first-boot harness self-tests: 16 passed, 0 failed` (16 passed;
  unchanged from wave-29).
- **phase4 ESP migration (`tools/test_run_phase4_esp.sh`):** rc 0 —
  `RESULT pass=42 fail=0` (42 passed, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 42 this wave
  and 42 on wave-29.
- **serial log markers (`python3 tools/test_serial_log_markers.py`):** rc 0 —
  `Ran 33 tests`, `OK` (33 this wave and 33 on wave-29).
- **s10 matrix self-tests (`bash tools/test_s10_matrix.sh`):** rc 0 —
  `s10 matrix self-tests: 26 passed, 0 failed` (26 passed; expanded
  this wave — the `694fe2c95..dc9482e2b` diff expands
  `tools/test_s10_matrix.sh` from 5 to 26 checks).

All four use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for `dc9482e2b`.

## W30-6. QEMU-blocked E2E state (precise)

- **No QEMU on this host:** `qemu-system-x86_64`, `qemu-system-i386`,
  and `qemu-system-aarch64` are all absent (`not found`, rc 127 each;
  freshly checked this run, at start and again after the ESP check).
  No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. **BOOTED: not
  validated anywhere in this addendum.**
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at `dc9482e2b`'s parent line — including AGENTS.md RUN-01 items
  (`F-E2E-SOAK-2`, `F-E2E-SVC-4`, `F-E2E-VFS-5`), the D1 boot gate
  described in `docs/validation/reproducible-image-lane9w9.md` §5
  (command line verified by reading `tools/run-phase4-virtio.sh`,
  UNVALIDATED BY BOOT), and the init guest step (§W30-4,
  compile/link evidence only).
- Evidence ceiling of this lane: **TESTED only** — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W30-5) + host-side pin
  re-verification (§W30-3; D1 fresh double-build match, ESP
  `--check-pin` match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W30-1) + the forced init
  release links (§W30-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W30-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  `orch2/lane9-ci28`. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel `touch`es changed mtimes only). No
  mismatch against the expected wave-30 values was found; nothing was
  fixed.
- TESTED: yes — full gate matrix in §W30-1 plus lane6 fixtures in
  §W30-5, executed on `dc9482e2b` this run. r01a (2024), vfs-core
  (1385), shared `vb_decide` (105), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts; no
  phantom first attempt occurred and no clean was spent (§W30-1
  attempt record).
- vb_decide spot: **105 passed** filtered (§W30-1, §W30-2) — delta +6
  vs wave-29 baseline of 99, matching source.
- D1 pin: **match, re-verified fresh this wave** (§W30-3) by fresh
  double-build (8388608 bytes,
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`).
  ESP pin: **MATCH this wave** (§W30-3) — `--check-pin` rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  `fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8`,
  all four payload digests match); no payload was rebuilt.
- Init link: **two forced relinks** rc 0, ELF 336192 bytes, sha256
  `edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e`
  identical before the touch and across both relinks (§W30-4); delta 0
  against the wave-29 baseline in total size and in every section,
  with the wave-30 section table recorded as the next wave's baseline
  (§W30-4 section subsection).
- Kernel build: rc 0 from the worktree root (§W30-1 note); ELF
  12,487,416 bytes, 556 warnings (warnings delta 0 vs wave-29; size
  +328 vs wave-29; both match the expected wave-30 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W30-2,
  unchanged; panic site recorded at `main.rs:619`).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W30-8. Disk state and temp cleanup (dc9482e2b)

`df -B1 /` before: 80G filesystem, 73,239,400,448 bytes used,
**8,047,558,656 bytes free (91%)**. No per-package clean was spent
this wave (§W30-1 attempt record); gate rebuilds consumed shared-target
space. `df -B1 /` after temp cleanup: 73,272,131,584 bytes used,
**8,014,827,520 bytes free (91%)**.

This lane's own temp artifacts, all deleted after capture:
`/tmp/lane9ci28-d1.img` (8,388,608 bytes),
`/tmp/lane9ci28-espstage/` and `/tmp/lane9ci28-initramfs.tar`
(15,677,440 bytes), and the gate logs `/tmp/lane9ci28-*.log` (absence of
`/tmp/lane9ci28-*` verified after deletion, `ls` rc 2). No image over
20MB was built, no new target directory was created, and nothing under
`/home/leonardo/wt` was deleted by this lane (the init and kernel
`touch`es in §W30-1/§W30-4 changed source mtimes only).

## Wave 31 addendum (base 912014c44)

Base 912014c44 ("Dashboard: wave-30 section (tip 778b20e07, TESTED
only)"). This addendum is append-only on orch2/lane9-ci29; nothing
above was edited. Lineage note: the wave-30 lane9 commit 09844fc70 is
already an ancestor of this base, via the wave-30 integration, so this
wave branches directly from 912014c44. Evidence ceiling is TESTED only
(no QEMU on this host).

## W31-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | First attempt rc 101 PHANTOM (see attempt record); after the one sanctioned clean, rc 0 — 2040 passed; 0 failed; 19 ignored (2059 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2040/0/19 plus 19 doctests; delta +16 passed vs wave-30 baseline of 2024 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1388 passed; 0 failed; 0 ignored. Matches expected 1388 and the 1388 test attributes in crates/veridian-vfs-core/src/; delta +3 vs wave-30 baseline of 1385 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | First attempt rc 0 ran a stale shared-target binary: 115 passed (see attempt record); after a touch-forced recompile from this worktree, rc 0 — 108 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 108 and the 108 test functions in shared/src/vb_decide.rs; delta +3 vs wave-30 baseline of 105 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12502456 bytes. Matches expected 12502456; warnings delta 0 vs wave-30, size +37040 vs wave-30 (12487416) |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see §W31-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 16 passed, 0 failed (16 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed; expanded from 42 in wave-30) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-30; see §W31-5) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 26 passed, 0 failed (26 passed) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on 912014c44. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W31-5, §W31-6).

Attempt record (honest): TWO phantom first attempts occurred this wave,
in two different packages, and they were resolved differently.

1. r01a-host FIRST attempt: rc 101 with 2021 passed; 19 failed; 19
   ignored. Exactly one real assertion failed —
   sysarg_matrix_tests::insufficient_rights_rejected_without_mutation
   at src/sysarg_matrix_tests.rs:278 (left 0, right 3 on a CDT count) —
   and the other 18 failures were lock-poison follow-ons
   (PoisonError on the matrix lock and the harness test lock in
   sysarg_matrix_tests and lib tests). Per the phantom protocol,
   exactly ONE clean was spent this wave: cargo clean -p
   r01a-host-invariants (Removed 6344 files, 6.1GiB total). The rerun
   passed rc 0 with 2040 passed; 0 failed; 19 ignored plus 19 doctests,
   and the count total (2021+19=2040 non-ignored) matches the first
   attempt, confirming the phantom reading. No other package was
   cleaned.
2. shared vb_decide FIRST attempt: rc 0 but 115 passed; 45 filtered
   out, against 108 test functions in this worktree's
   shared/src/vb_decide.rs. Name-level diff showed 7 extra tests in the
   run (bye_ack_confirm_lands_closed_exact_counter_per_origin,
   bye_ack_dispatch_wrong_state_cells,
   bye_dispatch_outside_ready_pure_by_state_rule,
   bye_from_dirty_ready_erases_beside_states_holds_negotiation_and_counter,
   bye_then_detach_pair_pure_then_confirm_sequence,
   close_during_awaiting_bye_ack_counter_literals,
   hello_racing_bye_refused_bad_state_pure) that do not exist in this
   worktree source — a stale shared-target binary built from another
   checkout. A touch on shared/src/vb_decide.rs (mtime only; git status
   stayed clean) forced a genuine recompile (Compiling veridian-shared
   from this worktree) and the rerun reported the confirmed 108 passed.
   No clean was spent for veridian-shared; the single sanctioned clean
   above is the only clean of this wave.

veridian-vfs-core, microtensor-core, and microtensor-kv-cache each
passed on their FIRST attempts (rc 0, exactly one attempt each), with
counts exactly matching the source test totals in this worktree
(vfs-core 1388 run vs 1388 test attributes; vb_decide 108 confirmed run
vs 108 test functions). virtio-blk-driver failed its single attempt
with the structural E0152 in §W31-2, as expected; no clean was spent
there, since a clean cannot change a duplicate-lang-item error.
git diff --stat dc9482e2b..912014c44 shows 19 files (3226 insertions,
37 deletions): shared/src/vb_decide.rs +351 (wave-30 lane5 detach
matrix), crates/veridian-vfs-core/src/server.rs +389 with
block_transport.rs changes, kernel/src/cap/space.rs changes, the
r01a-host suites (lane8 wave29 pins, linux-boot-payload,
spawn-validation, usercopy-plan), init/src/main.rs changes (the init
digest change in §W31-4), and tools/test_run_phase4_esp.sh expanded
(phase4 fixtures 42 to 62); the test counts in this worktree (vfs-core
1388, vb_decide.rs 108) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root,
as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp
with --manifest-path misses the worktree .cargo/config.toml
rustflags (kernel linker script); the from-root invocation above is
rc 0. touch kernel/src/main.rs (mtime only; git status stayed
clean) forced a genuine recompile (Compiling veridian-kernel
v0.1.0 in this worktree, Finished dev profile in 3.24s) which reported
556 warnings for the veridian-kernel bin — identical to wave-30; the
ELF is 12502456 bytes. file reports ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped.

## W31-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc
  101: error[E0152]: found duplicate lang item panic_impl at
  crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the
  #[panic_handler] at line 618), plus the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std;
  could not compile virtio-blk-driver (bin "virtio-blk-driver" test)
  due to 2 previous errors. Verbatim head of the error block: "error:
  the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std", then error[E0152]: found duplicate lang item
  panic_impl, then the location line for
  crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The
  crate is bin-only (src/main.rs only), so there is no host-testable
  target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed,
  doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this
  wave at 108 passed, 45 filtered out (the rest of veridian-shared);
  the stale-binary first attempt and its touch-forced recompile are
  recorded in §W31-1.

## W31-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 912014c44 this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the --check-pin run returns rc 0 with pin=match
(tools/esp-sha256.pin) (§W31-3 below, verbatim). No agent payload was
rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build.
bash tools/build-image.sh /tmp/lane9ci29-d1.img from this worktree:
rc 0, bytes=8388608,
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a,
reproducible=twice-byte-identical, python=Python 3.12.3,
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01),
host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and
byte count match tools/image-sha256.pin exactly, and an independent
sha256sum agreed (8388608 bytes). The temporary image was deleted
after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH
from staged payloads, canonical MAIN-checkout path only. The pin on
this base (tools/esp-sha256.pin) records bytes=15677440 and
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
with payload digests registry
4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca,
llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771,
vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec,
dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526.
The four payloads present in /home/leonardo/veridian-os/target
(x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus
dummy.safetensors at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
/tmp/lane9ci29-espstage under their .elf names (registry.elf,
llm_agent.elf, vision_agent.elf) with dummy.safetensors copied
from target/dummy.safetensors, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
/home/leonardo/veridian-os (canonical path only) with
bash tools/build-esp.sh --check-pin /tmp/lane9ci29-initramfs.tar
/tmp/lane9ci29-espstage: rc 0, bytes=15677440,
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
sha256_build2 identical, reproducible=twice-byte-identical, then
verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines
equal to the pin. The temporary tar and stage directory were deleted
after capture. This proves archive construction from these staged
bytes is twice-byte-identical and matches the pin on this base.
Generation reproducibility (byte-identical payload rebuild) remains as
proven in wave 4 and stated in
docs/validation/reproducible-esp-lane9w10.md section 3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain
unpinned by design.

## W31-4. Init link with FORCED relink on 912014c44

touch init/src/main.rs (mtime only; git status stayed clean, no
content change), then the canonical release link verbatim from
tools/run-phase4-virtio.sh build_disk (init build with the
-Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml
(run from the worktree root so -Tinit/linker.ld resolves)

Before the touch the shared-target release ELF (mtime 2026-12-09
19:52:58Z) already stood at the NEW wave-30 pin: 336192 bytes, sha256
c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a
(this replaces the wave-27 through wave-30 digest
edde5e0f01c4883d4dc1de57d5e83211fb76f7518da6a11c6992ff6364f1b16e).
The first forced relink from this worktree returned rc 0 with
Compiling init v0.1.0 and Finished release profile in 1.89s; a second
touch + relink returned rc 0 identically (Compiling init v0.1.0,
Finished release profile in 0.66s, 11 warnings in the init bin). Both
links produced a 336192-byte ELF with sha256
c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a,
byte-identical to each other and to the artifact present before the
touch, so the release link is byte-deterministic on this host within
this base and the NEW wave-30 pin verifies. file reports ELF 64-bit
LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped. size reports text 270072, data 408, bss 2097272, dec
2367752. Compile/link evidence only: guest execution remains
unverified without QEMU (§W31-6).

### Init ELF sections: wave-31 baseline table for the next wave

Section sizes of the freshly linked wave-31 ELF (readelf -S, sizes in
bytes; hex sizes from the headers converted): .text 181516
(0x2c50c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005
(0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291
(0xcdb), .shell.text 5838 (0x16ce) (executable text total 192816),
.rodata 77256 (0x12dc8), .data 408 (0x198), .bss 2097272
(0x200078, NOBITS, no file bytes), .symtab 16512 (0x4080),
.shstrtab 132 (0x84), .strtab 28056 (0x6d98) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-30
section above recorded its table for comparison.

Against wave-30 (336192 bytes): total size delta 0. The only section
delta is .shell.text, 5374 to 5838 (+464 bytes, matching the size
text delta 269608 to 270072); .text, the other four service text
sections, .rodata, .data, .bss, .symtab, .shstrtab, and .strtab are
byte-size identical to the wave-30 table. The total SHA-256 therefore
differs from wave-30 (new pin c12c151b... above) while the file size
is unchanged, the growth being absorbed within the same file size.
No further attribution is claimed.

## W31-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 —
  first-boot harness self-tests: 16 passed, 0 failed (16 passed;
  unchanged from wave-30).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 —
  RESULT pass=62 fail=0 (62 passed, including the bash -n, tar-site,
  member-set, and tail checks enumerated in §5 above) — 62 this wave,
  expanded from 42 on wave-30 (the dc9482e2b..912014c44 diff expands
  tools/test_run_phase4_esp.sh by 115 lines).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 —
  Ran 33 tests, OK (33 this wave and 33 on wave-30).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 —
  s10 matrix self-tests: 26 passed, 0 failed (26 passed; unchanged
  from wave-30).

All four use fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for 912014c44.

## W31-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386,
  and qemu-system-aarch64 are all absent (not found, rc 127 each;
  freshly checked this run, at start and again after the ESP check).
  No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. BOOTED: not
  validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at 912014c44's parent line — including AGENTS.md RUN-01 items
  (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate
  described in docs/validation/reproducible-image-lane9w9.md section 5
  (command line verified by reading tools/run-phase4-virtio.sh,
  UNVALIDATED BY BOOT), and the init guest step (§W31-4,
  compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W31-5) + host-side pin
  re-verification (§W31-3; D1 fresh double-build match, ESP
  --check-pin match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W31-1) + the forced init
  release links (§W31-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W31-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  orch2/lane9-ci29. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init, kernel, and vb_decide touches changed mtimes
  only). No mismatch against the expected wave-31 values was found in
  any confirmed run; nothing was fixed.
- TESTED: yes — full gate matrix in §W31-1 plus lane6 fixtures in
  §W31-5, executed on 912014c44 this run. vfs-core (1388),
  microtensor-core (45), and microtensor-kv-cache (78) each passed on
  their FIRST attempts. r01a-host (2040) passed after the one
  sanctioned phantom clean; shared vb_decide (108) passed after a
  touch-forced recompile past a stale binary (§W31-1 attempt record).
  Exactly one clean -p was spent this wave (r01a-host-invariants);
  no other package was cleaned.
- vb_decide spot: 108 passed filtered (§W31-1, §W31-2) — delta +3
  vs wave-30 baseline of 105, matching source.
- D1 pin: match, re-verified fresh this wave (§W31-3) by fresh
  double-build (8388608 bytes,
  e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a).
  ESP pin: MATCH this wave (§W31-3) — --check-pin rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
  all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 336192 bytes, sha256
  c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a
  identical before the touches and across both relinks (§W31-4) —
  the NEW wave-30 pin verifies; delta vs wave-30 is 0 in total size
  with the sole section delta .shell.text +464 (5374 to 5838), and
  the wave-31 section table is recorded as the next wave's baseline
  (§W31-4 section subsection).
- Kernel build: rc 0 from the worktree root (§W31-1 note); ELF
  12502456 bytes, 556 warnings (warnings delta 0 vs wave-30; size
  +37040 vs wave-30; both match the expected wave-31 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W31-2,
  unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W31-8. Disk state and temp cleanup (912014c44)

df -B1 / before: 80G filesystem, 73,225,105,408 bytes used,
8,061,853,696 bytes free (91%). The one sanctioned phantom clean
(§W31-1) removed 6344 files / 6.1GiB of r01a-host-invariants artifacts
from the shared target; the gate rebuilds that followed consumed part
of that space. df -B1 / after temp cleanup: 70,324,477,952 bytes used,
10,962,481,152 bytes free (87%).

This lane's own temp artifacts, all deleted after capture:
/tmp/lane9ci29-d1.img (8,388,608 bytes),
/tmp/lane9ci29-espstage/ and /tmp/lane9ci29-initramfs.tar
(15,677,440 bytes), and the gate logs /tmp/lane9ci29-*.log (absence of
/tmp/lane9ci29-* verified after deletion, ls rc 2). No image over
20MB was built, no new target directory was created, and nothing under
/home/leonardo/wt was deleted by this lane (the init, kernel, and
vb_decide touches in §W31-1/§W31-4 changed source mtimes only).

## Wave 32 addendum (base 1b2cc7566)

Base 1b2cc7566 ("Dashboard: wave-31 section (tip 3d1306339, TESTED
only)"). This addendum is append-only on orch2/lane9-ci30; nothing
above was edited. This branch was created directly from 1b2cc7566
before any editing, per task. Evidence ceiling is TESTED only
(no QEMU on this host).

## W32-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2063 passed; 0 failed; 19 ignored (2082 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2063/0/19 plus 19 doctests; delta +23 passed vs wave-31 baseline of 2040 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1391 passed; 0 failed; 0 ignored. Matches expected 1391 and the 1391 test attributes in crates/veridian-vfs-core/src/; delta +3 vs wave-31 baseline of 1388 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 115 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 115 and the 115 test attributes in shared/src/vb_decide.rs; delta +7 vs wave-31 baseline of 108 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12507472 bytes. Matches expected 12507472; warnings delta 0 vs wave-31, size +5016 vs wave-31 (12502456) |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see §W32-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 24 passed, 0 failed (24 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-31; see §W32-5) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 26 passed, 0 failed (26 passed) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on 1b2cc7566. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W32-5, §W32-6).

Attempt record (honest): NO phantom first attempt occurred this wave.
r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and
microtensor-kv-cache each passed on their FIRST attempts (rc 0, exactly
one attempt each), with counts exactly matching the source test totals
in this worktree (vfs-core 1391 run vs 1391 test attributes; vb_decide
115 confirmed run vs 115 test attributes) and with Compiling lines
from this worktree where a recompile was needed. virtio-blk-driver
failed its single attempt with the structural E0152 in §W32-2, as
expected; no clean was spent there, since a clean cannot change a
duplicate-lang-item error. Phantom protocol total this wave: ZERO
clean -p commands spent (maximum allowed was one; none was needed).
This is recorded explicitly so the absence is not read as an omission.

git diff --stat 912014c44..1b2cc7566 shows 19 files (3922 insertions,
15 deletions): shared/src/vb_decide.rs +542, crates/veridian-vfs-core/
src/server.rs +293 with block transport changes, kernel/src/cap/
space.rs and kernel/src/sched/scheduler.rs changes, the r01a-host
suites (lane8 wave30 pins, linux-boot-payload, spawn-validation,
usercopy-plan, shell-filecmds-vfs), tools/test_first_boot_harness.sh
+40 (first-boot fixtures 16 to 24), and the integrated wave-31 lane9
matrix doc itself; the test counts in this worktree (vfs-core 1391,
vb_decide.rs 115) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root,
as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp
with --manifest-path misses the worktree .cargo/config.toml
rustflags (kernel linker script); the from-root invocation above is
rc 0. touch kernel/src/main.rs (mtime only; git status stayed
clean) forced a genuine recompile (Compiling veridian-kernel
v0.1.0 in this worktree, Finished dev profile in 4.66s) which reported
556 warnings for the veridian-kernel bin — identical to wave-31; the
ELF is 12507472 bytes. file reports ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped.

## W32-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc
  101: error[E0152]: found duplicate lang item panic_impl at
  crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the
  #[panic_handler] at line 618), plus the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std;
  could not compile virtio-blk-driver (bin "virtio-blk-driver" test)
  due to 2 previous errors. Verbatim head of the error block: "error:
  the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std", then error[E0152]: found duplicate lang item
  panic_impl, then the location line for
  crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The
  crate is bin-only (src/main.rs only in this worktree, verified by
  listing), so there is no host-testable target at all. Do not read
  this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed,
  doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this
  wave at 115 passed, 45 filtered out (the rest of veridian-shared),
  on its first attempt with a genuine Compiling line from this
  worktree (§W32-1 attempt record).

## W32-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 1b2cc7566 this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the --check-pin run returns rc 0 with pin=match
(tools/esp-sha256.pin) (§W32-3 below, verbatim). No agent payload was
rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build.
bash tools/build-image.sh /tmp/lane9ci30-d1.img from this worktree:
rc 0, bytes=8388608,
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a,
reproducible=twice-byte-identical, python=Python 3.12.3,
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01),
host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and
byte count match tools/image-sha256.pin exactly, and an independent
sha256sum agreed (8388608 bytes). The temporary image was deleted
after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH
from staged payloads, canonical MAIN-checkout path only. The pin on
this base (tools/esp-sha256.pin) records bytes=15677440 and
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
with payload digests registry
4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca,
llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771,
vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec,
dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526.
The four payloads present in /home/leonardo/veridian-os/target
(x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus
dummy.safetensors at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
/tmp/lane9ci30-espstage under their .elf names (registry.elf,
llm_agent.elf, vision_agent.elf) with dummy.safetensors copied
from target/dummy.safetensors, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
/home/leonardo/veridian-os (canonical path only) with
bash tools/build-esp.sh --check-pin /tmp/lane9ci30-initramfs.tar
/tmp/lane9ci30-espstage: rc 0, bytes=15677440,
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
sha256_build2 identical, reproducible=twice-byte-identical, then
verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines
equal to the pin. The temporary tar and stage directory were deleted
after capture. This proves archive construction from these staged
bytes is twice-byte-identical and matches the pin on this base.
Generation reproducibility (byte-identical payload rebuild) remains as
proven in wave 4 and stated in
docs/validation/reproducible-esp-lane9w10.md section 3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain
unpinned by design.

## W32-4. Init link with FORCED relink on 1b2cc7566

touch init/src/main.rs (mtime only; git status stayed clean, no
content change), then the canonical release link verbatim from
tools/run-phase4-virtio.sh build_disk (init build with the
-Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml
(run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF (mtime 2026-12-09
20:01:27Z) already stood at the wave-31 pin: 336192 bytes, sha256
c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a.
The first forced relink from this worktree returned rc 0 with
Compiling init v0.1.0 and Finished release profile in 2.05s; a second
touch + relink returned rc 0 identically (Compiling init v0.1.0,
Finished release profile in 0.73s). Both links produced a 336192-byte
ELF with sha256
c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a,
byte-identical to each other and to the artifact present before the
touches, so the release link is byte-deterministic on this host within
this base and the wave-31 pin verifies again. file reports ELF 64-bit
LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped. size reports text 270072, data 408, bss 2097272, dec
2367752. Compile/link evidence only: guest execution remains
unverified without QEMU (§W32-6).

### Init ELF sections: wave-32 baseline table for the next wave

Section sizes of the freshly linked wave-32 ELF (readelf -S, sizes in
bytes; hex sizes from the headers converted): .text 181516
(0x2c50c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005
(0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291
(0xcdb), .shell.text 5838 (0x16ce) (executable text total 192816),
.rodata 77256 (0x12dc8), .data 408 (0x198), .bss 2097272
(0x200078, NOBITS, no file bytes), .symtab 16512 (0x4080),
.shstrtab 132 (0x84), .strtab 28056 (0x6d98) (the ELF is not
stripped, so symbol/string tables are part of the 336192 file bytes).
This table is the baseline the next wave diffs against; the wave-31
section above recorded its table for comparison.

Against wave-31 (336192 bytes): total size delta 0 and SHA-256
identical (c12c151b...). Every section size is byte-size identical
to the wave-31 table: .text, all five service text sections,
.rodata, .data, .bss, .symtab, .shstrtab, and .strtab all match with
zero delta in each. No further attribution is claimed.

## W32-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 —
  first-boot harness self-tests: 24 passed, 0 failed (24 passed;
  expanded from 16 on wave-31, matching the +40 line harness diff).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 —
  RESULT pass=62 fail=0 (62 passed; unchanged from wave-31).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 —
  Ran 33 tests, OK (33 this wave and 33 on wave-31).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 —
  s10 matrix self-tests: 26 passed, 0 failed (26 passed; unchanged
  from wave-31).

Fixture total this wave: 24 + 26 + 62 + 33, as expected. All four use
fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for 1b2cc7566.

## W32-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386,
  and qemu-system-aarch64 are all absent (not found, rc 127 each;
  freshly checked this run, at start and again after the r01a-host
  run). No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. BOOTED: not
  validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at 1b2cc7566's parent line — including AGENTS.md RUN-01 items
  (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate
  described in docs/validation/reproducible-image-lane9w9.md section 5
  (command line verified by reading tools/run-phase4-virtio.sh,
  UNVALIDATED BY BOOT), and the init guest step (§W32-4,
  compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W32-5) + host-side pin
  re-verification (§W32-3; D1 fresh double-build match, ESP
  --check-pin match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W32-1) + the forced init
  release links (§W32-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W32-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  orch2/lane9-ci30. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel touches changed mtimes only). No
  mismatch against the expected wave-32 values was found in any
  confirmed run; nothing was fixed.
- TESTED: yes — full gate matrix in §W32-1 plus lane6 fixtures in
  §W32-5, executed on 1b2cc7566 this run. r01a-host (2063), vfs-core
  (1391), shared vb_decide (115), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts.
  ZERO clean -p commands were spent this wave (phantom protocol
  maximum was one; no phantom occurred, so none was needed); no
  package was cleaned.
- vb_decide spot: 115 passed filtered (§W32-1, §W32-2) — delta +7
  vs wave-31 baseline of 108, matching the 115 test attributes in
  shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (§W32-3) by fresh
  double-build (8388608 bytes,
  e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a).
  ESP pin: MATCH this wave (§W32-3) — --check-pin rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
  all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 336192 bytes, sha256
  c12c151bdc633cdcc998941ae0b9cc5c8c48acd07f19aefc2d5a62455d78817a
  identical before the touches and across both relinks (§W32-4) —
  the wave-31 pin verifies; delta vs wave-31 is 0 in total size,
  SHA-256, and every recorded section size, and the wave-32 section
  table is recorded as the next wave's baseline (§W32-4 subsection).
- Kernel build: rc 0 from the worktree root (§W32-1 note); ELF
  12507472 bytes, 556 warnings (warnings delta 0 vs wave-31; size
  +5016 vs wave-31; both match the expected wave-32 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W32-2,
  unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W32-8. Disk state and temp cleanup (1b2cc7566)

df -B1 / before: 80G filesystem, 71,082,438,656 bytes used,
10,204,520,448 bytes free (88%). No phantom clean was spent this
wave (§W32-1), so no clean freed space; the gate rebuilds in the
shared target consumed part of the free space. df -B1 / after temp
cleanup: 72,124,125,184 bytes used, 9,162,833,920 bytes free (89%).

This lane's own temp artifacts, all deleted after capture:
/tmp/lane9ci30-d1.img (8,388,608 bytes),
/tmp/lane9ci30-espstage/ and /tmp/lane9ci30-initramfs.tar
(15,677,440 bytes), and the gate logs /tmp/lane9ci30-*.log (absence of
/tmp/lane9ci30-* verified after deletion, ls rc 2). No image over
20MB was built, no new target directory was created, and nothing under
/home/leonardo/wt was deleted by this lane (the init and kernel
touches in §W32-1/§W32-4 changed source mtimes only).

## Wave 33 addendum (base 90f415121)

Base 90f415121 ("Dashboard: wave-32 section (tip 06ab2602c, TESTED
only)"). This addendum is append-only on orch2/lane9-ci31; nothing
above was edited. This branch was created directly from 90f415121
before any editing, per task. Evidence ceiling is TESTED only
(no QEMU on this host).

## W33-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2079 passed; 0 failed; 19 ignored (2098 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2079/0/19 plus 19 doctests; delta +16 passed vs wave-32 baseline of 2063 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1393 passed; 0 failed; 0 ignored. Matches expected 1393 and the 1393 test attributes in crates/veridian-vfs-core/src/; delta +2 vs wave-32 baseline of 1391 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 119 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 119 and the 119 test attributes in shared/src/vb_decide.rs; delta +4 vs wave-32 baseline of 115 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12507496 bytes. Matches expected 12507496; warnings delta 0 vs wave-32, size +24 vs wave-32 (12507472) |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see §W33-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 50 passed, 0 failed (50 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-32; see §W33-5) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 26 passed, 0 failed (26 passed) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on 90f415121. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W33-5, §W33-6).

Attempt record (honest): NO phantom first attempt occurred this wave.
r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and
microtensor-kv-cache each passed on their FIRST attempts (rc 0, exactly
one attempt each), with counts exactly matching the source test totals
in this worktree (vfs-core 1393 run vs 1393 test attributes; vb_decide
119 confirmed run vs 119 test attributes) and with Compiling lines
from this worktree where a recompile was needed. virtio-blk-driver
failed its single attempt with the structural E0152 in §W33-2, as
expected; no clean was spent there, since a clean cannot change a
duplicate-lang-item error. Phantom protocol total this wave: ZERO
clean -p commands spent (maximum allowed was one; none was needed).
This is recorded explicitly so the absence is not read as an omission.

git diff --stat 1b2cc7566..90f415121 shows 19 files (2952 insertions,
27 deletions): shared/src/vb_decide.rs +620, crates/veridian-vfs-core/
src/wire_transport.rs +113, init/src/main.rs changes, the r01a-host
suites, tools/test_first_boot_harness.sh +113 (first-boot fixtures
24 to 50), and the integrated wave-32 lane9 matrix doc itself; the
test counts in this worktree (vfs-core 1393, vb_decide.rs 119) match
the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root,
as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp
with --manifest-path misses the worktree .cargo/config.toml
rustflags (kernel linker script); the from-root invocation above is
rc 0. touch kernel/src/main.rs (mtime only; git status stayed
clean) forced a genuine recompile (Compiling veridian-kernel
v0.1.0 in this worktree, Finished dev profile in 5.17s) which reported
556 warnings for the veridian-kernel bin — identical to wave-32; the
ELF is 12507496 bytes. file reports ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped.

## W33-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc
  101: error[E0152]: found duplicate lang item panic_impl at
  crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the
  #[panic_handler] at line 618), plus the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std;
  could not compile virtio-blk-driver (bin "virtio-blk-driver" test)
  due to 2 previous errors. Verbatim head of the error block: "error:
  the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std", then error[E0152]: found duplicate lang item
  panic_impl, then the location line for
  crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The
  crate is bin-only (src/main.rs only in this worktree, verified by
  listing), so there is no host-testable target at all. Do not read
  this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed,
  doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this
  wave at 119 passed, 45 filtered out (the rest of veridian-shared),
  on its first attempt with a genuine Compiling line from this
  worktree (§W33-1 attempt record).

## W33-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 90f415121 this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the --check-pin run returns rc 0 with pin=match
(tools/esp-sha256.pin) (§W33-3 below, verbatim). No agent payload was
rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build.
bash tools/build-image.sh /tmp/lane9ci31-d1.img from this worktree:
rc 0, bytes=8388608,
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a,
reproducible=twice-byte-identical, python=Python 3.12.3,
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01),
host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and
byte count match tools/image-sha256.pin exactly, and an independent
sha256sum agreed (8388608 bytes). The temporary image was deleted
after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH
from staged payloads, canonical MAIN-checkout path only. The pin on
this base (tools/esp-sha256.pin) records bytes=15677440 and
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
with payload digests registry
4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca,
llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771,
vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec,
dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526.
The four payloads present in /home/leonardo/veridian-os/target
(x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus
dummy.safetensors at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
/tmp/lane9ci31-espstage under their .elf names (registry.elf,
llm_agent.elf, vision_agent.elf) with dummy.safetensors copied
from target/dummy.safetensors, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
/home/leonardo/veridian-os (canonical path only) with
bash tools/build-esp.sh --check-pin /tmp/lane9ci31-initramfs.tar
/tmp/lane9ci31-espstage: rc 0, bytes=15677440,
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
sha256_build2 identical, reproducible=twice-byte-identical, then
verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines
equal to the pin. The temporary tar and stage directory were deleted
after capture. This proves archive construction from these staged
bytes is twice-byte-identical and matches the pin on this base.
Generation reproducibility (byte-identical payload rebuild) remains as
proven in wave 4 and stated in
docs/validation/reproducible-esp-lane9w10.md section 3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain
unpinned by design.

## W33-4. Init link with FORCED relink on 90f415121

touch init/src/main.rs (mtime only; git status stayed clean, no
content change), then the canonical release link verbatim from
tools/run-phase4-virtio.sh build_disk (init build with the
-Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml
(run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF (mtime 2026-12-09
20:10:53Z) already stood at the NEW wave-32 canonical pin: 338216
bytes, sha256
868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc.
The first forced relink from this worktree returned rc 0 with
Compiling init v0.1.0 and Finished release profile in 1.93s; a second
touch + relink returned rc 0 identically (Compiling init v0.1.0,
Finished release profile in 0.68s). Both links produced a 338216-byte
ELF with sha256
868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc,
byte-identical to each other and to the artifact present before the
touches, so the release link is byte-deterministic on this host within
this base and the NEW wave-32 canonical pin verifies (the wave-32
dashboard section records canonical flags as authority; the lane's
lto-disabled build differed). file reports ELF 64-bit
LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped. size reports text 270520, data 2024, bss 2097272, dec
2369816. Compile/link evidence only: guest execution remains
unverified without QEMU (§W33-6).

### Init ELF sections: wave-33 baseline table for the next wave

Section sizes of the freshly linked wave-33 ELF (readelf -S, sizes in
bytes; hex sizes from the headers converted): .text 181836
(0x2c64c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005
(0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291
(0xcdb), .shell.text 5838 (0x16ce) (executable text total 193136),
.rodata 77384 (0x12e48), .data 2024 (0x7e8), .bss 2097272
(0x200078, NOBITS, no file bytes), .symtab 16584 (0x40c8),
.shstrtab 132 (0x84), .strtab 28266 (0x6e6a) (the ELF is not
stripped, so symbol/string tables are part of the 338216 file bytes).
This table is the baseline the next wave diffs against; the wave-32
section above recorded its table for comparison.

Against wave-32 (336192 bytes, sha256 c12c151b...): total size delta
+2024 and SHA-256 differs (new canonical pin 868ca2ad...). Section
deltas: .text +320, .rodata +128, .data +1616, .symtab +72, and
.strtab +210; the five service/shell text sections, .bss, and
.shstrtab are unchanged with zero delta in each. No further
attribution is claimed.

## W33-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 —
  first-boot harness self-tests: 50 passed, 0 failed (50 passed;
  expanded from 24 on wave-32, matching the +113 line harness diff).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 —
  RESULT pass=62 fail=0 (62 passed; unchanged from wave-32).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 —
  Ran 33 tests, OK (33 this wave and 33 on wave-32).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 —
  s10 matrix self-tests: 26 passed, 0 failed (26 passed; unchanged
  from wave-32).

Fixture total this wave: 50 + 26 + 62 + 33, as expected. All four use
fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for 90f415121.

## W33-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386,
  and qemu-system-aarch64 are all absent (not found, rc 127 each;
  freshly checked this run, at start and again after the lane6
  fixtures). No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. BOOTED: not
  validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at 90f415121's parent line — including AGENTS.md RUN-01 items
  (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate
  described in docs/validation/reproducible-image-lane9w9.md section 5
  (command line verified by reading tools/run-phase4-virtio.sh,
  UNVALIDATED BY BOOT), and the init guest step (§W33-4,
  compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W33-5) + host-side pin
  re-verification (§W33-3; D1 fresh double-build match, ESP
  --check-pin match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W33-1) + the forced init
  release links (§W33-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W33-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  orch2/lane9-ci31. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel touches changed mtimes only). No
  mismatch against the expected wave-33 values was found in any
  confirmed run; nothing was fixed.
- TESTED: yes — full gate matrix in §W33-1 plus lane6 fixtures in
  §W33-5, executed on 90f415121 this run. r01a-host (2079), vfs-core
  (1393), shared vb_decide (119), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts.
  ZERO clean -p commands were spent this wave (phantom protocol
  maximum was one; no phantom occurred, so none was needed); no
  package was cleaned.
- vb_decide spot: 119 passed filtered (§W33-1, §W33-2) — delta +4
  vs wave-32 baseline of 115, matching the 119 test attributes in
  shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (§W33-3) by fresh
  double-build (8388608 bytes,
  e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a).
  ESP pin: MATCH this wave (§W33-3) — --check-pin rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
  all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 338216 bytes, sha256
  868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc
  identical before the touches and across both relinks (§W33-4) —
  the NEW wave-32 canonical pin verifies; delta vs wave-32 is +2024
  in total size with section deltas recorded, and the wave-33 section
  table is recorded as the next wave's baseline (§W33-4 subsection).
- Kernel build: rc 0 from the worktree root (§W33-1 note); ELF
  12507496 bytes, 556 warnings (warnings delta 0 vs wave-32; size
  +24 vs wave-32; both match the expected wave-33 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W33-2,
  unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W33-8. Disk state and temp cleanup (90f415121)

df -B1 / before: 80G filesystem, 72,564,977,664 bytes used,
8,721,981,440 bytes free (90%). No phantom clean was spent this
wave (§W33-1), so no clean freed space; the gate rebuilds in the
shared target consumed part of the free space. df -B1 / after temp
cleanup: 72,313,253,888 bytes used, 8,973,705,216 bytes free (89%).

This lane's own temp artifacts, all deleted after capture:
/tmp/lane9ci31-d1.img (8,388,608 bytes),
/tmp/lane9ci31-espstage/ and /tmp/lane9ci31-initramfs.tar
(15,677,440 bytes), and the gate logs /tmp/lane9ci31-*.log (absence of
/tmp/lane9ci31-* verified after deletion, ls rc 2). No image over
20MB was built, no new target directory was created, and nothing under
/home/leonardo/wt was deleted by this lane (the init and kernel
touches in §W33-1/§W33-4 changed source mtimes only).

## Wave 34 addendum (base 75d735801)

Base 75d7358017083ea6fcd770c389ea56e2aac3b9ec ("Dashboard: wave-33
section (tip 9057ede91, TESTED only)"). This addendum is append-only
on orch2/lane9-ci32; nothing above was edited. This branch was created
directly from 75d735801 before any editing, per task. Evidence ceiling
is TESTED only (no QEMU on this host).

## W34-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2097 passed; 0 failed; 19 ignored (2116 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2097/0/19 plus 19 doctests; delta +18 passed vs wave-33 baseline of 2079 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1397 passed; 0 failed; 0 ignored. Matches expected 1397 and the 1397 test attributes in crates/veridian-vfs-core/src/; delta +4 vs wave-33 baseline of 1393 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 122 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 122 and the 122 test attributes in shared/src/vb_decide.rs; delta +3 vs wave-33 baseline of 119 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12507496 bytes. Matches expected 12507496; warnings delta 0 vs wave-33, size delta 0 vs wave-33 (12507496) |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see §W34-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-33; see §W34-5) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 26 passed, 0 failed (26 passed) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on 75d735801. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W34-5, §W34-6).

Attempt record (honest): NO phantom first attempt occurred this wave.
r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and
microtensor-kv-cache each passed on their FIRST attempts (rc 0, exactly
one attempt each), with counts exactly matching the source test totals
in this worktree (vfs-core 1397 run vs 1397 test attributes; vb_decide
122 confirmed run vs 122 test attributes) and with Compiling lines
from this worktree where a recompile was needed. virtio-blk-driver
failed its single attempt with the structural E0152 in §W34-2, as
expected; no clean was spent there, since a clean cannot change a
duplicate-lang-item error. Phantom protocol total this wave: ZERO
clean -p commands spent (maximum allowed was one; none was needed).
This is recorded explicitly so the absence is not read as an omission.

git diff --stat 90f415121..75d735801 shows 16 files (3126 insertions,
14 deletions): shared/src/vb_decide.rs +617, crates/veridian-vfs-core/
src/wire_transport.rs +340, the r01a-host wave-32 pin and payload
suites (lane8_wave32_pins.rs +527, linux_boot_payload_tests.rs +278,
spawn_validation_tests.rs +205, usercopy_plan_tests.rs +196,
shell_filecmds_vfs_tests.rs +102), tools/test_first_boot_harness.sh
+161 (first-boot fixtures 50 to 62), and the integrated wave-33 lane9
matrix doc itself (+300); the test counts in this worktree (vfs-core
1397, vb_decide.rs 122) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root,
as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp
with --manifest-path misses the worktree .cargo/config.toml
rustflags (kernel linker script); the from-root invocation above is
rc 0. touch kernel/src/main.rs (mtime only; git status stayed
clean) forced a genuine recompile (Compiling veridian-kernel
v0.1.0 in this worktree, Finished dev profile in 2.91s) which reported
556 warnings for the veridian-kernel bin — identical to wave-33; the
ELF is 12507496 bytes. file reports ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped.

## W34-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc
  101: error[E0152]: found duplicate lang item panic_impl at
  crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the
  #[panic_handler] at line 618), plus the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std;
  could not compile virtio-blk-driver (bin "virtio-blk-driver" test)
  due to 2 previous errors. Verbatim head of the error block: "error:
  the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std", then error[E0152]: found duplicate lang item
  panic_impl, then the location line for
  crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The
  crate is bin-only (src/main.rs only in this worktree, verified by
  listing), so there is no host-testable target at all. Do not read
  this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed,
  doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this
  wave at 122 passed, 45 filtered out (the rest of veridian-shared),
  on its first attempt with a genuine Compiling line from this
  worktree (§W34-1 attempt record).

## W34-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 75d735801 this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the --check-pin run returns rc 0 with pin=match
(tools/esp-sha256.pin) (§W34-3 below, verbatim). No agent payload was
rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build.
bash tools/build-image.sh /tmp/lane9ci32-d1.img from this worktree:
rc 0, bytes=8388608,
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a,
reproducible=twice-byte-identical, python=Python 3.12.3,
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01),
host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and
byte count match tools/image-sha256.pin exactly, and an independent
sha256sum agreed (8388608 bytes). The temporary image was deleted
after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH
from staged payloads, canonical MAIN-checkout path only. The pin on
this base (tools/esp-sha256.pin) records bytes=15677440 and
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
with payload digests registry
4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca,
llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771,
vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec,
dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526.
The four payloads present in /home/leonardo/veridian-os/target
(x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus
dummy.safetensors at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
/tmp/lane9ci32-espstage under their .elf names (registry.elf,
llm_agent.elf, vision_agent.elf) with dummy.safetensors copied
from target/dummy.safetensors, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
/home/leonardo/veridian-os (canonical path only) with
bash tools/build-esp.sh --check-pin /tmp/lane9ci32-initramfs.tar
/tmp/lane9ci32-espstage: rc 0, bytes=15677440,
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
sha256_build2 identical, reproducible=twice-byte-identical, then
verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines
equal to the pin. The temporary tar and stage directory were deleted
after capture. This proves archive construction from these staged
bytes is twice-byte-identical and matches the pin on this base.
Generation reproducibility (byte-identical payload rebuild) remains as
proven in wave 4 and stated in
docs/validation/reproducible-esp-lane9w10.md section 3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain
unpinned by design.

## W34-4. Init link with FORCED relink on 75d735801

touch init/src/main.rs (mtime only; git status stayed clean, no
content change), then the canonical release link verbatim from
tools/run-phase4-virtio.sh build_disk (init build with the
-Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml
(run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF (mtime 2026-12-09
20:18:33Z) already stood at the wave-32 canonical pin: 338216
bytes, sha256
868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc.
The first forced relink from this worktree returned rc 0 with
Compiling init v0.1.0 and Finished release profile in 2.26s; a second
touch + relink returned rc 0 identically (Compiling init v0.1.0,
Finished release profile in 0.76s). Both links produced a 338216-byte
ELF with sha256
868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc,
byte-identical to each other and to the artifact present before the
touches, so the release link is byte-deterministic on this host within
this base and the wave-32 canonical pin verifies (the wave-32
dashboard section records canonical flags as authority; the lane's
lto-disabled build differed). file reports ELF 64-bit
LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped. size reports text 270520, data 2024, bss 2097272, dec
2369816. Compile/link evidence only: guest execution remains
unverified without QEMU (§W34-6).

### Init ELF sections: wave-34 baseline table for the next wave

Section sizes of the freshly linked wave-34 ELF (readelf -S, sizes in
bytes; hex sizes from the headers converted): .text 181836
(0x2c64c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005
(0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291
(0xcdb), .shell.text 5838 (0x16ce) (executable text total 193136),
.rodata 77384 (0x12e48), .data 2024 (0x7e8), .bss 2097272
(0x200078, NOBITS, no file bytes), .symtab 16584 (0x40c8),
.shstrtab 132 (0x84), .strtab 28266 (0x6e6a) (the ELF is not
stripped, so symbol/string tables are part of the 338216 file bytes).
This table is the baseline the next wave diffs against; the wave-33
section above recorded its table for comparison.

Against wave-33 (338216 bytes, sha256 868ca2ad...): total size delta
0 and SHA-256 identical. Every section above is unchanged from the
wave-33 baseline table with zero delta in each. No further
attribution is claimed.

## W34-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 —
  first-boot harness self-tests: 62 passed, 0 failed (62 passed;
  expanded from 50 on wave-33, matching the +161 line harness diff).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 —
  RESULT pass=62 fail=0 (62 passed; unchanged from wave-33).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 —
  Ran 33 tests, OK (33 this wave and 33 on wave-33).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 —
  s10 matrix self-tests: 26 passed, 0 failed (26 passed; unchanged
  from wave-33).

Fixture total this wave: 62 + 62 + 33 + 26, as expected. All four use
fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for 75d735801.

## W34-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386,
  and qemu-system-aarch64 are all absent (not found, rc 127 each;
  freshly checked this run, at start and again after the init links).
  No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. BOOTED: not
  validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at 75d735801's parent line — including AGENTS.md RUN-01 items
  (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate
  described in docs/validation/reproducible-image-lane9w9.md section 5
  (command line verified by reading tools/run-phase4-virtio.sh,
  UNVALIDATED BY BOOT), and the init guest step (§W34-4,
  compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W34-5) + host-side pin
  re-verification (§W34-3; D1 fresh double-build match, ESP
  --check-pin match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W34-1) + the forced init
  release links (§W34-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W34-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  orch2/lane9-ci32. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel touches changed mtimes only). No
  mismatch against the expected wave-34 values was found in any
  confirmed run; nothing was fixed.
- TESTED: yes — full gate matrix in §W34-1 plus lane6 fixtures in
  §W34-5, executed on 75d735801 this run. r01a-host (2097), vfs-core
  (1397), shared vb_decide (122), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts.
  ZERO clean -p commands were spent this wave (phantom protocol
  maximum was one; no phantom occurred, so none was needed); no
  package was cleaned.
- vb_decide spot: 122 passed filtered (§W34-1, §W34-2) — delta +3
  vs wave-33 baseline of 119, matching the 122 test attributes in
  shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (§W34-3) by fresh
  double-build (8388608 bytes,
  e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a).
  ESP pin: MATCH this wave (§W34-3) — --check-pin rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
  all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 338216 bytes, sha256
  868ca2ad3407240de82732d4d6c078c626fc4d7e4eb53868e98e5003566585cc
  identical before the touches and across both relinks (§W34-4) —
  the wave-32 canonical pin verifies; delta vs wave-33 is 0 in total
  size with every section unchanged, and the wave-34 section table is
  recorded as the next wave's baseline (§W34-4 subsection).
- Kernel build: rc 0 from the worktree root (§W34-1 note); ELF
  12507496 bytes, 556 warnings (warnings delta 0 vs wave-33; size
  delta 0 vs wave-33; both match the expected wave-34 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W34-2,
  unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W34-8. Disk state and temp cleanup (75d735801)

df -B1 / before: 80G filesystem, 72,802,689,024 bytes used,
8,484,270,080 bytes free (90%). No phantom clean was spent this
wave (§W34-1), so no clean freed space; the gate rebuilds in the
shared target consumed part of the free space. df -B1 / after temp
cleanup: 72,644,415,488 bytes used, 8,642,543,616 bytes free (90%).

This lane's own temp artifacts, all deleted after capture:
/tmp/lane9ci32-d1.img (8,388,608 bytes),
/tmp/lane9ci32-espstage/ and /tmp/lane9ci32-initramfs.tar
(15,677,440 bytes), and the gate logs /tmp/lane9ci32-*.log (absence of
/tmp/lane9ci32-* verified after deletion, ls rc 2). No image over
20MB was built, no new target directory was created, and nothing under
/home/leonardo/wt was deleted by this lane (the init and kernel
touches in §W34-1/§W34-4 changed source mtimes only).

## Wave 35 addendum (base 1ecaa5a73)

Base 1ecaa5a7361269f50813f83ba25792e2fdafaf76 ("Dashboard: wave-34
section (tip ac3463489, TESTED only)"). This addendum is append-only
on orch2/lane9-ci33; nothing above was edited. This branch was created
directly from 1ecaa5a73 before any editing, per task. Evidence ceiling
is TESTED only (no QEMU on this host).

## W35-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2111 passed; 0 failed; 19 ignored (2130 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2111/0/19 plus 19 doctests; delta +14 passed vs wave-34 baseline of 2097 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1401 passed; 0 failed; 0 ignored. Matches expected 1401 and the 1401 test attributes summed over crates/veridian-vfs-core/src/; delta +4 vs wave-34 baseline of 1397 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 124 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 124 and the 124 test attributes in shared/src/vb_decide.rs; delta +2 vs wave-34 baseline of 122 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12511640 bytes. Matches expected 12511640; warnings delta 0 vs wave-34; size delta +4144 vs wave-34 (12507496) |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see §W35-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-34; see §W35-5) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity
checker's own cargo tests) and pass verbatim on 1ecaa5a73. The lane6
fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked
and no boot evidence is claimed by any of them (§W35-5, §W35-6).

Attempt record (honest): NO phantom first attempt occurred this wave.
r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and
microtensor-kv-cache each passed on their FIRST attempts (rc 0, exactly
one attempt each), with counts exactly matching the source test totals
in this worktree (vfs-core 1401 run vs 1401 test attributes summed over
src/; vb_decide 124 confirmed run vs 124 test attributes) and with
Compiling lines from this worktree where a recompile was needed.
virtio-blk-driver failed its single attempt with the structural E0152
in §W35-2, as expected; no clean was spent there, since a clean cannot
change a duplicate-lang-item error. Phantom protocol total this wave:
ZERO clean -p commands spent (maximum allowed was one; none was
needed). This is recorded explicitly so the absence is not read as an
omission.

git diff --stat 75d735801..1ecaa5a73 shows 18 files (3873 insertions,
184 deletions): crates/veridian-vfs-core/src/wire_transport.rs +1365
(net stat), shared/src/vb_decide.rs +342, the r01a-host wave-33 pin and
payload suites (lane8_wave33_pins.rs +875, linux_boot_payload_tests.rs
+226, spawn_validation_tests.rs +221, usercopy_plan_tests.rs +225,
shell_filecmds_vfs_tests.rs +108 net stat), init/src/main.rs and
kernel/src/sched/scheduler.rs small changes, tools/test_s10_matrix.sh
+10 and tools/s10_matrix.sh (s10 fixtures 26 to 29), and the integrated
wave-34 lane9 matrix doc itself (+300) plus dashboard and audit docs;
the test counts in this worktree (vfs-core 1401, vb_decide.rs 124)
match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root,
as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp
with --manifest-path misses the worktree .cargo/config.toml
rustflags (kernel linker script); the from-root invocation above is
rc 0. touch kernel/src/main.rs (mtime only; git status stayed
clean) forced a genuine recompile (Compiling veridian-kernel
v0.1.0 in this worktree, Finished dev profile in 2.84s) which reported
556 warnings for the veridian-kernel bin — identical to wave-34; the
ELF is 12511640 bytes. file reports ELF 64-bit LSB executable, x86-64,
version 1 (SYSV), statically linked, with debug_info, not stripped.

## W35-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure
  (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc
  101: error[E0152]: found duplicate lang item panic_impl at
  crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the
  #[panic_handler] at line 618), plus the #[alloc_error_handler] in
  libveridian conflicts with allocation error handler in: std;
  could not compile virtio-blk-driver (bin "virtio-blk-driver" test)
  due to 2 previous errors. Verbatim head of the error block: "error:
  the #[alloc_error_handler] in libveridian conflicts with allocation
  error handler in: std", then error[E0152]: found duplicate lang item
  panic_impl, then the location line for
  crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The
  crate is bin-only (src/main.rs only in this worktree, verified by
  listing), so there is no host-testable target at all. Do not read
  this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the
  suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed
  (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed,
  doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this
  wave at 124 passed, 45 filtered out (the rest of veridian-shared),
  on its first attempt with a genuine Compiling line from this
  worktree (§W35-1 attempt record).

## W35-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 1ecaa5a73 this wave and
matches. The ESP pin was re-checked from the payloads already staged in
the shared target (no payload rebuilt, per task) and MATCHES the pin on
this base: the --check-pin run returns rc 0 with pin=match
(tools/esp-sha256.pin) (§W35-3 below, verbatim). No agent payload was
rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build.
bash tools/build-image.sh /tmp/lane9ci33-d1.img from this worktree:
rc 0, bytes=8388608,
sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a,
reproducible=twice-byte-identical, python=Python 3.12.3,
rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01),
host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and
byte count match tools/image-sha256.pin exactly, and an independent
sha256sum agreed (8388608 bytes). The temporary image was deleted
after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH
from staged payloads, canonical MAIN-checkout path only. The pin on
this base (tools/esp-sha256.pin) records bytes=15677440 and
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
with payload digests registry
4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca,
llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771,
vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec,
dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526.
The four payloads present in /home/leonardo/veridian-os/target
(x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus
dummy.safetensors at the target root) hash exactly to those pinned
digests (all four match). The staged files were copied (not rebuilt) to
/tmp/lane9ci33-espstage under their .elf names (registry.elf,
llm_agent.elf, vision_agent.elf) with dummy.safetensors copied
from target/dummy.safetensors, re-hashed there with the same four
matching digests, and checked from the MAIN checkout
/home/leonardo/veridian-os (canonical path only) with
bash tools/build-esp.sh --check-pin /tmp/lane9ci33-initramfs.tar
/tmp/lane9ci33-espstage: rc 0, bytes=15677440,
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
sha256_build2 identical, reproducible=twice-byte-identical, then
verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines
equal to the pin. The temporary tar and stage directory were deleted
after capture. This proves archive construction from these staged
bytes is twice-byte-identical and matches the pin on this base.
Generation reproducibility (byte-identical payload rebuild) remains as
proven in wave 4 and stated in
docs/validation/reproducible-esp-lane9w10.md section 3, with the same
ceiling: this checkout path, host, and pinned toolchain only; cross-path
rustc path embedding is not claimed, and the pin detects such drift.
The optional release/feature-dependent virtio driver payload and the
non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain
unpinned by design.

## W35-4. Init link with FORCED relink on 1ecaa5a73

touch init/src/main.rs (mtime only; git status stayed clean, no
content change), then the canonical release link verbatim from
tools/run-phase4-virtio.sh build_disk (init build with the
-Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start
-C link-arg=-z -C link-arg=max-page-size=4096
-C relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker" cargo build -p init
--target x86_64-unknown-none --release
--manifest-path /home/leonardo/wt/lane9w10/Cargo.toml
(run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF (mtime 2026-12-09
20:26:44Z) already stood at the expected wave-35 value: 338216
bytes, sha256
3e4903258c198b098adc0a77a769bd10c9e4dfcdd7c03e698b614405adc02d33.
The first forced relink from this worktree returned rc 0 with
Compiling init v0.1.0 and Finished release profile in 2.36s; a second
touch + relink returned rc 0 identically (Compiling init v0.1.0,
Finished release profile in 0.70s). Both links produced a 338216-byte
ELF with sha256
3e4903258c198b098adc0a77a769bd10c9e4dfcdd7c03e698b614405adc02d33,
byte-identical to each other and to the artifact present before the
touches, so the release link is byte-deterministic on this host within
this base. file reports ELF 64-bit
LSB executable, x86-64, version 1 (SYSV), statically linked, not
stripped. size reports text 270536, data 2024, bss 2097272, dec
2369832. Compile/link evidence only: guest execution remains
unverified without QEMU (§W35-6).

### Init ELF sections: wave-35 baseline table for the next wave

Section sizes of the freshly linked wave-35 ELF (readelf -S, sizes in
bytes; hex sizes from the headers converted): .text 181852
(0x2c65c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005
(0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291
(0xcdb), .shell.text 5838 (0x16ce) (executable text total 193152),
.rodata 77384 (0x12e48), .data 2024 (0x7e8), .bss 2097272
(0x200078, NOBITS, no file bytes), .symtab 16584 (0x40c8),
.shstrtab 132 (0x84), .strtab 28266 (0x6e6a) (the ELF is not
stripped, so symbol/string tables are part of the 338216 file bytes).
This table is the baseline the next wave diffs against; the wave-34
section above recorded its table for comparison.

Against wave-34 (338216 bytes, sha256 868ca2ad...): total size delta
0 and SHA-256 differs (new wave-35 value 3e490325...). Section
deltas: .text +16; every other section above is unchanged from the
wave-34 baseline table with zero delta in each. No further
attribution is claimed.

## W35-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 —
  first-boot harness self-tests: 62 passed, 0 failed (62 passed;
  unchanged from wave-34).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 —
  RESULT pass=62 fail=0 (62 passed; unchanged from wave-34).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 —
  Ran 33 tests, OK (33 this wave and 33 on wave-34).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 —
  s10 matrix self-tests: 29 passed, 0 failed (29 passed;
  expanded from 26 on wave-34, matching the +10 line
  tools/test_s10_matrix.sh change).

Fixture total this wave: 62 + 29 + 62 + 33, as expected (186 total;
wave-34 total was 183). All four use
fake binaries or synthetic logs; none invokes real QEMU
and none is boot evidence for 1ecaa5a73.

## W35-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386,
  and qemu-system-aarch64 are all absent (not found, rc 127 each;
  freshly checked this run by direct invocation after the ESP
  check-pin). No boot, TCG, or KVM campaign was run by this lane; no serial
  evidence exists for this base from this lane. BOOTED: not
  validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as
  it was at 1ecaa5a73's parent line — including AGENTS.md RUN-01 items
  (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate
  described in docs/validation/reproducible-image-lane9w9.md section 5
  (command line verified by reading tools/run-phase4-virtio.sh,
  UNVALIDATED BY BOOT), and the init guest step (§W35-4,
  compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant
  suites + shell gates + lane6 fake fixtures (§W35-5) + host-side pin
  re-verification (§W35-3; D1 fresh double-build match, ESP
  --check-pin match from staged payloads against the pin with no
  payload rebuild) + the kernel build (§W35-1) + the forced init
  release links (§W35-4). Anything requiring a booted guest remains
  environment-conditioned until a host with QEMU runs it. BOOTED and
  INTERACTIVELY-VALIDATED are not claimed.

## W35-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on
  orch2/lane9-ci33. The ESP/D1 builders, pins, and
  reproducible-image docs stand as merged in earlier waves; no code
  changed (the init and kernel touches changed mtimes only). No
  mismatch against the expected wave-35 values was found in any
  confirmed run; nothing was fixed.
- TESTED: yes — full gate matrix in §W35-1 plus lane6 fixtures in
  §W35-5, executed on 1ecaa5a73 this run. r01a-host (2111), vfs-core
  (1401), shared vb_decide (124), microtensor-core (45), and
  microtensor-kv-cache (78) each passed on their FIRST attempts.
  ZERO clean -p commands were spent this wave (phantom protocol
  maximum was one; no phantom occurred, so none was needed); no
  package was cleaned.
- vb_decide spot: 124 passed filtered (§W35-1, §W35-2) — delta +2
  vs wave-34 baseline of 122, matching the 124 test attributes in
  shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (§W35-3) by fresh
  double-build (8388608 bytes,
  e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a).
  ESP pin: MATCH this wave (§W35-3) — --check-pin rc 0 from
  staged payloads against the pin on this base (15677440 bytes,
  fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8,
  all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 338216 bytes, sha256
  3e4903258c198b098adc0a77a769bd10c9e4dfcdd7c03e698b614405adc02d33
  identical before the touches and across both relinks (§W35-4);
  delta vs wave-34 is 0 in total size with SHA-256 differing,
  .text +16 and every other section unchanged, and the wave-35
  section table is recorded as the next wave's baseline (§W35-4
  subsection).
- Kernel build: rc 0 from the worktree root (§W35-1 note); ELF
  12511640 bytes, 556 warnings (warnings delta 0 vs wave-34; size
  delta +4144 vs wave-34; both consistent with the expected
  wave-35 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, §W35-2,
  unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted).
  Evidence ceiling is TESTED only.

## W35-8. Disk state and temp cleanup (1ecaa5a73)

df -B1 / before: 80G filesystem, 72,926,552,064 bytes used,
8,360,407,040 bytes free (90%). No phantom clean was spent this
wave (§W35-1), so no clean freed space; the gate rebuilds in the
shared target consumed part of the free space. df -B1 / after temp
cleanup: 73,171,578,880 bytes used, 8,115,380,224 bytes free (91%).

This lane's own temp artifacts, all deleted after capture:
/tmp/lane9ci33-d1.img (8,388,608 bytes),
/tmp/lane9ci33-espstage/ and /tmp/lane9ci33-initramfs.tar
(15,677,440 bytes), and the gate logs /tmp/lane9ci33-*.log (absence of
/tmp/lane9ci33-* verified after deletion, ls rc 2). No image over
20MB was built, no new target directory was created, and nothing under
/home/leonardo/wt was deleted by this lane (the init and kernel
touches in §W35-1/§W35-4 changed source mtimes only).

## W36-1. Gate matrix (exact commands and results)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2130 passed; 0 failed; 19 ignored (2149 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Ignored and doctest counts match the expected 19 and 19; passed is +3 vs the task expectation of 2127 and +19 vs the wave-35 baseline of 2111 (observed verbatim; nothing fixed on this doc-only lane) |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1405 passed; 0 failed; 0 ignored. Matches expected 1405 and the 1405 test attributes summed over crates/veridian-vfs-core/src/; delta +4 vs wave-35 baseline of 1401 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 127 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 127 and the 127 test attributes in shared/src/vb_decide.rs; delta +3 vs wave-35 baseline of 124 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12511640 bytes. Matches expected 12511640; warnings delta 0 vs wave-35; size delta 0 vs wave-35 |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see W36-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=62 fail=0 (62 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-35) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity checker's own cargo tests) and pass verbatim on df9e12a78. The lane6 fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and no boot evidence is claimed by any of them (W36-5, W36-6).

Attempt record (honest): NO phantom first attempt occurred this wave. r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and microtensor-kv-cache each passed on their FIRST execution (rc 0, exactly one execution each), with counts exactly matching the source test totals where summed (vfs-core 1405 run vs 1405 test attributes summed over src/; vb_decide 127 confirmed run vs 127 test attributes) and with Compiling lines from this worktree where a recompile was needed. Three shell starts failed transiently with "No file descriptors available (os error 24)" before execution began (serial markers, s10, payload hashing); each gate then passed on its execution, so no gate result rests on a failed start. virtio-blk-driver failed its single attempt with the structural E0152 in W36-2, as expected; no clean was spent there, since a clean cannot change a duplicate-lang-item error. Phantom protocol total this wave: ZERO clean -p commands spent (maximum allowed was one clean -p/package total; none was needed). This is recorded explicitly so the absence is not read as an omission.

git diff --stat 1ecaa5a73..df9e12a78 shows 19 files (5327 insertions, 35 deletions): crates/veridian-vfs-core/src/wire_transport.rs (1671-line change), shared/src/vb_decide.rs +533, the r01a-host wave-34 pin suite lane8_wave34_pins.rs +1198 plus lib.rs +441, linux_boot_payload_tests.rs +317, usercopy_plan_tests.rs +194, shell_filecmds_vfs_tests.rs and small pin updates, init/src/main.rs changed, tools/test_first_boot_harness.sh small change (fixtures still 62), and the integrated wave-35 lane9 matrix doc itself (+306) plus dashboard and audit docs; the test counts in this worktree (vfs-core 1405, vb_decide.rs 127) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root, as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp with --manifest-path misses the worktree .cargo/config.toml rustflags (kernel linker script); the from-root invocation above is rc 0. touch kernel/src/main.rs (mtime only; git status stayed clean) forced a genuine recompile (Compiling veridian-kernel v0.1.0 in this worktree, Finished dev profile in 14.23s) which reported 556 warnings for the veridian-kernel bin — identical to wave-35; the ELF is 12511640 bytes. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, with debug_info, not stripped.

## W36-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc 101: error E0152 found duplicate lang item panic_impl at crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the panic_handler at line 618), plus the alloc_error_handler in libveridian conflicts with allocation error handler in std; could not compile virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous errors. Verbatim head of the error block: "error: the #[alloc_error_handler] in libveridian conflicts with allocation error handler in: std", then error E0152: found duplicate lang item panic_impl, then the location line for crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The crate is bin-only (src/main.rs only in this worktree, verified by listing), so there is no host-testable target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed, doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this wave at 127 passed, 45 filtered out (the rest of veridian-shared), on its first attempt with a genuine Compiling line from this worktree (W36-1 attempt record).

## W36-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on df9e12a78 this wave and matches. The ESP pin was re-checked from the payloads already staged in the shared target (no payload rebuilt, per task) and MATCHES the pin on this base: the --check-pin run returns rc 0 with pin=match (tools/esp-sha256.pin). No agent payload was rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build. bash tools/build-image.sh /tmp/lane9ci34-d1.img from this worktree: rc 0, bytes=8388608, sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a, reproducible=twice-byte-identical, python=Python 3.12.3, rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01), host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and byte count match tools/image-sha256.pin exactly, and an independent sha256sum agreed (8388608 bytes). The temporary image was deleted after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH from staged payloads, canonical MAIN-checkout path only. The pin on this base (tools/esp-sha256.pin) records bytes=15677440 and sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, with payload digests registry 4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca, llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771, vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec, dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526. The four payloads present in /home/leonardo/veridian-os/target (x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus dummy.safetensors at the target root) hash exactly to those pinned digests (all four match). The staged files were copied (not rebuilt) to /tmp/lane9ci34-espstage under their .elf names (registry.elf, llm_agent.elf, vision_agent.elf) with dummy.safetensors copied from target/dummy.safetensors, re-hashed there with the same four matching digests, and checked from the MAIN checkout /home/leonardo/veridian-os (canonical path only) with bash tools/build-esp.sh --check-pin /tmp/lane9ci34-initramfs.tar /tmp/lane9ci34-espstage: rc 0, bytes=15677440, sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, sha256_build2 identical, reproducible=twice-byte-identical, then verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines equal to the pin. The temporary tar and stage directory were deleted after capture. This proves archive construction from these staged bytes is twice-byte-identical and matches the pin on this base. Generation reproducibility (byte-identical payload rebuild) remains as proven in wave 4 and stated in docs/validation/reproducible-esp-lane9w10.md section 3, with the same ceiling: this checkout path, host, and pinned toolchain only; cross-path rustc path embedding is not claimed, and the pin detects such drift. The optional release/feature-dependent virtio driver payload and the non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain unpinned by design.

## W36-4. Init link with FORCED relink on df9e12a78

touch init/src/main.rs (mtime only; git status stayed clean, no content change), then the canonical release link verbatim from tools/run-phase4-virtio.sh build_disk (init build with the -Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --target x86_64-unknown-none --release --manifest-path /home/leonardo/wt/lane9w10/Cargo.toml (run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF already stood at the expected wave-36 value: 338416 bytes, sha256 a415eafad800b1daa96ba34a7eff2e54b7de921b4f59850928661349d5b95ada. The first forced relink from this worktree returned rc 0 with Compiling init v0.1.0 and Finished release profile in 2.08s; a second touch + relink returned rc 0 identically (Compiling init v0.1.0, Finished release profile in 1.57s). Both links produced a 338416-byte ELF with sha256 a415eafad800b1daa96ba34a7eff2e54b7de921b4f59850928661349d5b95ada, byte-identical to each other and to the artifact present before the touches, so the release link is byte-deterministic on this host within this base. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not stripped. size reports text 271032, data 2024, bss 2097272, dec 2370328. Compile/link evidence only: guest execution remains unverified without QEMU (W36-6).

### Init ELF sections: wave-36 baseline table for the next wave

Section sizes of the freshly linked wave-36 ELF (readelf -S, sizes in bytes; hex sizes from the headers converted): .text 181852 (0x2c65c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005 (0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291 (0xcdb), .shell.text 6334 (0x18be) (executable text total 193648), .rodata 77384 (0x12e48), .data 2024 (0x7e8), .bss 2097272 (0x200078, NOBITS, no file bytes), .symtab 16656 (0x4110), .shstrtab 132 (0x84), .strtab 28396 (0x6eec) (the ELF is not stripped, so symbol/string tables are part of the 338416 file bytes). This table is the baseline the next wave diffs against; the wave-35 section above recorded its table for comparison.

Against wave-35 (338216 bytes, sha256 3e490325...): total size delta +200 and SHA-256 differs (new wave-36 value a415eafa...). Section deltas: .shell.text +496 (executable text total +496, 193152 to 193648), .symtab +72, .strtab +130; every other section above is unchanged from the wave-35 baseline table with zero delta in each. No further attribution is claimed.

## W36-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed; unchanged from wave-35).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 — RESULT pass=62 fail=0 (62 passed; unchanged from wave-35).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-35).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed; unchanged from wave-35).

Fixture total this wave: 62 + 29 + 62 + 33, as expected (186 total; wave-35 total was also 186). All four use fake binaries or synthetic logs; none invokes real QEMU and none is boot evidence for df9e12a78.

## W36-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386, and qemu-system-aarch64 are all absent (not found, rc 127 each; freshly checked this run by direct invocation after the init relinks). No boot, TCG, or KVM campaign was run by this lane; no serial evidence exists for this base from this lane. BOOTED: not validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as it was at df9e12a78's parent line — including AGENTS.md RUN-01 items (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate described in docs/validation/reproducible-image-lane9w9.md section 5 (command line verified by reading tools/run-phase4-virtio.sh, UNVALIDATED BY BOOT), and the init guest step (W36-4, compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant suites + shell gates + lane6 fake fixtures (W36-5) + host-side pin re-verification (W36-3; D1 fresh double-build match, ESP --check-pin match from staged payloads against the pin with no payload rebuild) + the kernel build (W36-1) + the forced init release links (W36-4). Anything requiring a booted guest remains environment-conditioned until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED are not claimed.

## W36-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on orch2/lane9-ci34 from df9e12a78. The ESP/D1 builders, pins, and reproducible-image docs stand as merged in earlier waves; no code changed (the init and kernel touches changed mtimes only). No gate failed; the only count differing from the task expectation is r01a-host passed at 2130 vs 2127 expected (+3, 0 failed, ignored and doctests exact) — recorded as observed in W36-1; nothing was fixed on this doc-only lane.
- TESTED: yes — full gate matrix in W36-1 plus lane6 fixtures in W36-5, executed on df9e12a78 this run. r01a-host (2130), vfs-core (1405), shared vb_decide (127), microtensor-core (45), and microtensor-kv-cache (78) each passed on their FIRST execution. ZERO clean -p commands were spent this wave (phantom protocol maximum was one clean -p/package total; no phantom occurred, so none was needed); no package was cleaned.
- vb_decide spot: 127 passed filtered (W36-1, W36-2) — delta +3 vs wave-35 baseline of 124, matching the 127 test attributes in shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (W36-3) by fresh double-build (8388608 bytes, e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a). ESP pin: MATCH this wave (W36-3) — --check-pin rc 0 from staged payloads against the pin on this base (15677440 bytes, fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 338416 bytes, sha256 a415eafad800b1daa96ba34a7eff2e54b7de921b4f59850928661349d5b95ada identical before the touches and across both relinks (W36-4); delta vs wave-35 is +200 in total size with SHA-256 differing, .shell.text +496, .symtab +72, .strtab +130 and every other section unchanged, and the wave-36 section table is recorded as the next wave's baseline (W36-4 subsection).
- Kernel build: rc 0 from the worktree root (W36-1 note); ELF 12511640 bytes, 556 warnings (warnings delta 0 vs wave-35; size delta 0 vs wave-35; both consistent with the expected wave-36 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, W36-2, unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; no boot attempted). Evidence ceiling is TESTED only.

## W36-8. Disk state and temp cleanup (df9e12a78)

df -B1 / before: 80G filesystem, 73,224,228,864 bytes used, 8,062,730,240 bytes free (91%). No phantom clean was spent this wave (W36-1), so no clean freed space; the shared target churned under the gate rebuilds. df -B1 / after temp cleanup: 72,974,479,360 bytes used, 8,312,479,744 bytes free (90%).

This lane's own temp artifacts, all deleted after capture: /tmp/lane9ci34-d1.img (8,388,608 bytes), /tmp/lane9ci34-espstage/ and /tmp/lane9ci34-initramfs.tar (15,677,440 bytes), and the gate logs /tmp/lane9ci34-*.log (absence of /tmp/lane9ci34-* verified after deletion, ls rc 2). No image over 20MB was built, no new target directory was created, and nothing under /home/leonardo/wt was deleted by this lane (the init and kernel touches in W36-1/W36-4 changed source mtimes only).

## W37-1. Gate matrix (exact commands and results, base 9f2fa3c3f)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2148 passed; 0 failed; 19 ignored (2167 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2148/0/19 and 19 doctests exactly; delta +18 vs wave-36 baseline of 2130 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1407 passed; 0 failed; 0 ignored. Matches expected 1407 and the 1407 test attributes summed over crates/veridian-vfs-core/src/; delta +2 vs wave-36 baseline of 1405 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 129 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 129 and the 129 test attributes in shared/src/vb_decide.rs; delta +2 vs wave-36 baseline of 127 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12520864 bytes. Matches expected 12520864; warnings delta 0 vs wave-36; size delta +9224 vs wave-36 |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see W37-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=76 fail=0 (76 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-36) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity checker's own cargo tests) and pass verbatim on 9f2fa3c3f. The lane6 fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and no boot evidence is claimed by any of them (W37-5, W37-6).

Attempt record (honest): NO phantom first attempt occurred this wave. r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and microtensor-kv-cache each passed on their FIRST execution (rc 0, exactly one execution each), with counts exactly matching the source test totals where summed (vfs-core 1407 run vs 1407 test attributes summed over src/; vb_decide 129 confirmed run vs 129 test attributes) and with Compiling lines from this worktree where a recompile was needed. Two shell starts failed transiently with "No file descriptors available (os error 24)" before execution began (ESP staging, temp deletion verify); each affected step then passed on its execution, so no gate result rests on a failed start. virtio-blk-driver failed its single attempt with the structural E0152 in W37-2, as expected; no clean was spent there, since a clean cannot change a duplicate-lang-item error. Phantom protocol total this wave: ZERO clean -p commands spent (maximum allowed was one clean -p/package total; none was needed). This is recorded explicitly so the absence is not read as an omission.

git diff --stat df9e12a78..9f2fa3c3f shows 25 files (3238 insertions, 62 deletions): crates/veridian-vfs-core/src/wire_transport.rs (+448), shared/src/vb_decide.rs (+323), the r01a-host wave-35 pin suite lane8_wave35_pins.rs (+713) plus lib.rs and linux_boot_payload_tests.rs (+507) and usercopy_plan_tests.rs (+309) and small pin updates, init/src/main.rs changed (+105) with init/src/vfs_boot.rs (+12), kernel/src/syscall/mod.rs (+103), tools/test_run_phase4_esp.sh (+144; fixtures now 76), and the wave-36 lane9 matrix doc itself (+88) plus dashboard and audit docs; the test counts in this worktree (vfs-core 1407, vb_decide.rs 129) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root, as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp with --manifest-path misses the worktree .cargo/config.toml rustflags (kernel linker script); the from-root invocation above is rc 0. touch kernel/src/main.rs (mtime only; git status stayed clean) forced a genuine recompile (Compiling veridian-kernel v0.1.0 in this worktree, Finished dev profile in 2.70s) which reported 556 warnings for the veridian-kernel bin — identical to wave-36; the ELF is 12520864 bytes. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, with debug_info, not stripped.

## W37-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc 101: error E0152 found duplicate lang item panic_impl at crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the panic_handler at line 618), plus the alloc_error_handler in libveridian conflicts with allocation error handler in std; could not compile virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous errors. Verbatim head of the error block: "error: the #[alloc_error_handler] in libveridian conflicts with allocation error handler in: std", then error E0152: found duplicate lang item panic_impl, then the location line for crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The crate is bin-only (src/main.rs only in this worktree, verified by listing), so there is no host-testable target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed, doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this wave at 129 passed, 45 filtered out (the rest of veridian-shared), on its first attempt with a genuine Compiling line from this worktree (W37-1 attempt record).

## W37-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 9f2fa3c3f this wave and matches. The ESP pin was re-checked from the payloads already staged in the shared target (no payload rebuilt, per task) and MATCHES the pin on this base: the --check-pin run returns rc 0 with pin=match (tools/esp-sha256.pin). No agent payload was rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build. bash tools/build-image.sh /tmp/lane9ci35-d1.img from this worktree: rc 0, bytes=8388608, sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a, reproducible=twice-byte-identical, python=Python 3.12.3, rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01), host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and byte count match tools/image-sha256.pin exactly, and an independent sha256sum agreed (8388608 bytes). The temporary image was deleted after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH from staged payloads, canonical MAIN-checkout path only. The pin on this base (tools/esp-sha256.pin) records bytes=15677440 and sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, with payload digests registry 4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca, llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771, vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec, dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526. The four payloads present in /home/leonardo/veridian-os/target (x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus dummy.safetensors at the target root) hash exactly to those pinned digests (all four match). The staged files were copied (not rebuilt) to /tmp/lane9ci35-espstage under their .elf names (registry.elf, llm_agent.elf, vision_agent.elf) with dummy.safetensors copied from target/dummy.safetensors, re-hashed there with the same four matching digests, and checked from the MAIN checkout /home/leonardo/veridian-os (canonical path only) with bash tools/build-esp.sh --check-pin /tmp/lane9ci35-initramfs.tar /tmp/lane9ci35-espstage: rc 0, bytes=15677440, sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, sha256_build2 identical, reproducible=twice-byte-identical, then verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines equal to the pin. The temporary tar and stage directory were deleted after capture. This proves archive construction from these staged bytes is twice-byte-identical and matches the pin on this base. Generation reproducibility (byte-identical payload rebuild) remains as proven in wave 4 and stated in docs/validation/reproducible-esp-lane9w10.md section 3, with the same ceiling: this checkout path, host, and pinned toolchain only; cross-path rustc path embedding is not claimed, and the pin detects such drift. The optional release/feature-dependent virtio driver payload and the non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain unpinned by design.

## W37-4. Init link with FORCED relink on 9f2fa3c3f

touch init/src/main.rs (mtime only; git status stayed clean, no content change), then the canonical release link verbatim from tools/run-phase4-virtio.sh build_disk (init build with the -Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --target x86_64-unknown-none --release --manifest-path /home/leonardo/wt/lane9w10/Cargo.toml (run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF already stood at the expected wave-37 value: 338488 bytes, sha256 46b2a93c7774c31353966a93bd5152a3cfab490230f762f340cb6842f1849cdf. The first forced relink from this worktree returned rc 0 with Compiling init v0.1.0 and Finished release profile in 1.99s; a second touch + relink returned rc 0 identically (Compiling init v0.1.0, Finished release profile in 0.72s). Both links produced a 338488-byte ELF with sha256 46b2a93c7774c31353966a93bd5152a3cfab490230f762f340cb6842f1849cdf, byte-identical to each other and to the artifact present before the touches, so the release link is byte-deterministic on this host within this base. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not stripped. size reports text 271224, data 2024, bss 2097272, dec 2370520. Compile/link evidence only: guest execution remains unverified without QEMU (W37-6).

### Init ELF sections: wave-37 baseline table for the next wave

Section sizes of the freshly linked wave-37 ELF (readelf -S, sizes in bytes; hex sizes from the headers converted): .text 181852 (0x2c65c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005 (0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291 (0xcdb), .shell.text 6526 (0x197e) (executable text total 193840), .rodata 77384 (0x12e48), .data 2024 (0x7e8), .bss 2097272 (0x200078, NOBITS, no file bytes), .symtab 16680 (0x4128), .shstrtab 132 (0x84), .strtab 28440 (0x6f18) (the ELF is not stripped, so symbol/string tables are part of the 338488 file bytes). This table is the baseline the next wave diffs against; the wave-36 section above recorded its table for comparison.

Against wave-36 (338416 bytes, sha256 a415eafa...): total size delta +72 and SHA-256 differs (new wave-37 value 46b2a93c...). Section deltas: .shell.text +192 (executable text total +192, 193648 to 193840), .symtab +24, .strtab +44; every other section above is unchanged from the wave-36 baseline table with zero delta in each. The .shell.text growth is absorbed by its page padding, so the file-size delta is the symtab/strtab growth plus header alignment. No further attribution is claimed.

## W37-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed; unchanged from wave-36).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 — RESULT pass=76 fail=0 (76 passed; +14 vs wave-36 baseline of 62, matching the +144-line growth of tools/test_run_phase4_esp.sh in this wave's diff).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 — Ran 33 tests, OK (33 this wave and 33 on wave-36).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed; unchanged from wave-36).

Fixture total this wave: 62 + 29 + 76 + 33, as expected (200 total; wave-36 total was 186). All four use fake binaries or synthetic logs; none invokes real QEMU and none is boot evidence for 9f2fa3c3f.

## W37-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64 invoked directly returns "not found" with rc 127 (freshly checked this run after the init relinks). No boot, TCG, or KVM campaign was run by this lane; no serial evidence exists for this base from this lane. BOOTED: not validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as it was at 9f2fa3c3f's parent line — including AGENTS.md RUN-01 items (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate described in docs/validation/reproducible-image-lane9w9.md section 5 (command line verified by reading tools/run-phase4-virtio.sh, UNVALIDATED BY BOOT), and the init guest step (W37-4, compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant suites + shell gates + lane6 fake fixtures (W37-5) + host-side pin re-verification (W37-3; D1 fresh double-build match, ESP --check-pin match from staged payloads against the pin with no payload rebuild) + the kernel build (W37-1) + the forced init release links (W37-4). Anything requiring a booted guest remains environment-conditioned until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED are not claimed.

## W37-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on orch2/lane9-ci35 from 9f2fa3c3f. The ESP/D1 builders, pins, and reproducible-image docs stand as merged in earlier waves; no code changed (the init and kernel touches changed mtimes only). No gate failed and no count differed from the task expectation: r01a-host 2148/0/19 plus 19 doctests, vfs-core 1407, shared vb_decide 129, microtensor-core 45, microtensor-kv-cache 78, fixtures 62+29+76+33, kernel ELF 12520864 bytes, and init 338488 bytes at sha256 46b2a93c7774c31353966a93bd5152a3cfab490230f762f340cb6842f1849cdf all match the expected values verbatim.
- TESTED: yes — full gate matrix in W37-1 plus lane6 fixtures in W37-5, executed on 9f2fa3c3f this run. r01a-host (2148), vfs-core (1407), shared vb_decide (129), microtensor-core (45), and microtensor-kv-cache (78) each passed on their FIRST execution. ZERO clean -p commands were spent this wave (phantom protocol maximum was one clean -p/package total; no phantom occurred, so none was needed); no package was cleaned.
- vb_decide spot: 129 passed filtered (W37-1, W37-2) — delta +2 vs wave-36 baseline of 127, matching the 129 test attributes in shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (W37-3) by fresh double-build (8388608 bytes, e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a). ESP pin: MATCH this wave (W37-3) — --check-pin rc 0 from staged payloads against the pin on this base (15677440 bytes, fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 338488 bytes, sha256 46b2a93c7774c31353966a93bd5152a3cfab490230f762f340cb6842f1849cdf identical before the touches and across both relinks (W37-4); delta vs wave-36 is +72 in total size with SHA-256 differing, .shell.text +192, .symtab +24, .strtab +44 and every other section unchanged, and the wave-37 section table is recorded as the next wave's baseline (W37-4 subsection).
- Kernel build: rc 0 from the worktree root (W37-1 note); ELF 12520864 bytes, 556 warnings (warnings delta 0 vs wave-36; size delta +9224 vs wave-36; both consistent with the expected wave-37 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, W37-2, unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; rc 127 verified this run; no boot attempted). Evidence ceiling is TESTED only.

## W37-8. Disk state and temp cleanup (9f2fa3c3f)

df -B1 / before: 80G filesystem, 73,487,208,448 bytes used, 7,799,750,656 bytes free (91%). No phantom clean was spent this wave (W37-1), so no clean freed space; the shared target churned under the gate rebuilds. df -B1 / after temp cleanup: 73,485,471,744 bytes used, 7,801,487,360 bytes free (91%).

This lane's own temp artifacts, all deleted after capture: /tmp/lane9ci35-d1.img (8,388,608 bytes), /tmp/lane9ci35-espstage/ and /tmp/lane9ci35-initramfs.tar (15,677,440 bytes), and the gate logs /tmp/lane9ci35-*.log (absence verified after deletion, ls rc 2 on the probed paths). No image over 20MB was built, no new target directory was created, and nothing under /home/leonardo/wt was deleted by this lane (the init and kernel touches in W37-1/W37-4 changed source mtimes only).

## W38-1. Gate matrix (exact commands and results, base 6931e434b)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2165 passed; 0 failed; 19 ignored (2184 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2165/0/19 and 19 doctests exactly; delta +17 vs wave-37 baseline of 2148 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1412 passed; 0 failed; 0 ignored. Matches expected 1412 and the 1412 test attributes summed over crates/veridian-vfs-core/src/; delta +5 vs wave-37 baseline of 1407 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 130 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 130 and the 130 test attributes in shared/src/vb_decide.rs; delta +1 vs wave-37 baseline of 129 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12520864 bytes. Matches expected 12520864; warnings delta 0 vs wave-37; size delta 0 vs wave-37 |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see W38-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=76 fail=0 (76 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 42 tests, OK (42 this wave and 33 on wave-37) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity checker's own cargo tests) and pass verbatim on 6931e434b. The lane6 fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and no boot evidence is claimed by any of them (W38-5, W38-6).

Attempt record (honest): NO phantom first attempt occurred this wave. r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and microtensor-kv-cache each passed on their FIRST execution (rc 0, exactly one execution each), with counts exactly matching the source test totals where summed (vfs-core 1412 run vs 1412 test attributes summed over src/; vb_decide 130 confirmed run vs 130 test attributes) and with Compiling lines from this worktree where a recompile was needed. virtio-blk-driver failed its single attempt with the structural E0152 in W38-2, as expected; no clean was spent there, since a clean cannot change a duplicate-lang-item error. Phantom protocol total this wave: ZERO clean -p commands spent (maximum allowed was one clean -p/package total; none was needed). This is recorded explicitly so the absence is not read as an omission.

git diff --stat 9f2fa3c3f..6931e434b shows 18 files (3167 insertions, 98 deletions): crates/veridian-vfs-core/src/wire_transport.rs (+471), shared/src/vb_decide.rs (+294), the r01a-host wave-36 pin suite lane8_wave36_pins.rs (+272) plus lib.rs (+613) and linux_boot_payload_tests.rs (+255) and shell_filecmds_vfs_tests.rs (+297) and usercopy_plan_tests.rs (+162) and small pin updates, init/src/main.rs (+169) with init/src/vfs_boot.rs (+89), tools/test_serial_log_markers.py (+249; serial fixtures now 42), and the wave-37 lane9 matrix doc itself (+88) plus dashboard and audit docs; the test counts in this worktree (vfs-core 1412, vb_decide.rs 130) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root, as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp with --manifest-path misses the worktree .cargo/config.toml rustflags (kernel linker script); the from-root invocation above is rc 0. touch kernel/src/main.rs (mtime only; git status stayed clean) forced a genuine recompile (Compiling veridian-kernel v0.1.0 in this worktree, Finished dev profile in 2.68s) which reported 556 warnings for the veridian-kernel bin — identical to wave-37; the ELF is 12520864 bytes. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, with debug_info, not stripped.

## W38-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc 101: error E0152 found duplicate lang item panic_impl at crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the panic_handler at line 618), plus the alloc_error_handler in libveridian conflicts with allocation error handler in std; could not compile virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous errors. Verbatim head of the error block: "error: the #[alloc_error_handler] in libveridian conflicts with allocation error handler in: std", then error E0152: found duplicate lang item panic_impl, then the location line for crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The crate is bin-only (src/main.rs only in this worktree, verified by listing), so there is no host-testable target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed, doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this wave at 130 passed, 45 filtered out (the rest of veridian-shared), on its first attempt with a genuine Compiling line from this worktree (W38-1 attempt record).

## W38-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 6931e434b this wave and matches. The ESP pin was re-checked from the payloads already staged in the shared target (no payload rebuilt, per task) and MATCHES the pin on this base: the --check-pin run returns rc 0 with pin=match (tools/esp-sha256.pin). No agent payload was rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build. bash tools/build-image.sh /tmp/lane9ci36-d1.img from this worktree: rc 0, bytes=8388608, sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a, reproducible=twice-byte-identical, python=Python 3.12.3, rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01), host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and byte count match tools/image-sha256.pin exactly, and an independent sha256sum agreed (8388608 bytes). The temporary image was deleted after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH from staged payloads, canonical MAIN-checkout path only. The pin on this base (tools/esp-sha256.pin) records bytes=15677440 and sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, with payload digests registry 4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca, llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771, vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec, dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526. The four payloads present in /home/leonardo/veridian-os/target (x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus dummy.safetensors at the target root) hash exactly to those pinned digests (all four match). The staged files were copied (not rebuilt) to /tmp/lane9ci36-espstage under their .elf names (registry.elf, llm_agent.elf, vision_agent.elf) with dummy.safetensors copied from target/dummy.safetensors, re-hashed there with the same four matching digests, and checked from the MAIN checkout /home/leonardo/veridian-os (canonical path only) with bash tools/build-esp.sh --check-pin /tmp/lane9ci36-initramfs.tar /tmp/lane9ci36-espstage: rc 0, bytes=15677440, sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, sha256_build2 identical, reproducible=twice-byte-identical, then verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines equal to the pin. The temporary tar and stage directory were deleted after capture. This proves archive construction from these staged bytes is twice-byte-identical and matches the pin on this base. Generation reproducibility (byte-identical payload rebuild) remains as proven in wave 4 and stated in docs/validation/reproducible-esp-lane9w10.md section 3, with the same ceiling: this checkout path, host, and pinned toolchain only; cross-path rustc path embedding is not claimed, and the pin detects such drift. The optional release/feature-dependent virtio driver payload and the non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain unpinned by design.

## W38-4. Init link with FORCED relink on 6931e434b

touch init/src/main.rs (mtime only; git status stayed clean, no content change), then the canonical release link verbatim from tools/run-phase4-virtio.sh build_disk (init build with the -Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --target x86_64-unknown-none --release --manifest-path /home/leonardo/wt/lane9w10/Cargo.toml (run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF already stood at the expected wave-38 value: 404328 bytes, sha256 7b16d800049afcb8953fb3a0a57b29f18688ce9e31df77b9dc6935d807bd48e9. The first forced relink from this worktree returned rc 0 with Compiling init v0.1.0 and Finished release profile in 2.30s; a second touch + relink returned rc 0 identically (Compiling init v0.1.0, Finished release profile in 0.98s). Both links produced a 404328-byte ELF with sha256 7b16d800049afcb8953fb3a0a57b29f18688ce9e31df77b9dc6935d807bd48e9, byte-identical to each other and to the artifact present before the touches, so the release link is byte-deterministic on this host within this base. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not stripped. size reports text 330528, data 2024, bss 2105912, dec 2438464. Compile/link evidence only: guest execution remains unverified without QEMU (W38-6).

### Init ELF sections: wave-38 baseline table for the next wave

Section sizes of the freshly linked wave-38 ELF (readelf -S, sizes in bytes; hex sizes from the headers converted): .text 240764 (0x3ac7c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005 (0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291 (0xcdb), .shell.text 6526 (0x197e) (executable text total 252752), .rodata 77776 (0x12fd0), .data 2024 (0x7e8), .bss 2105912 (0x202238, NOBITS, no file bytes), .symtab 18480 (0x4830), .shstrtab 132 (0x84), .strtab 34745 (0x87b9) (the ELF is not stripped, so symbol/string tables are part of the 404328 file bytes). This table is the baseline the next wave diffs against; the wave-37 section above recorded its table for comparison.

Against wave-37 (338488 bytes, sha256 46b2a93c...): total size delta +65840 and SHA-256 differs (new wave-38 value 7b16d800...). Section deltas: .text +58912 (executable text total +58912, 193840 to 252752), .rodata +392, .bss +8640, .symtab +1800, .strtab +6305; every other section above is unchanged from the wave-37 baseline table with zero delta in each. No further attribution is claimed.

## W38-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed; unchanged from wave-37).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 — RESULT pass=76 fail=0 (76 passed; unchanged from wave-37).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 — Ran 42 tests, OK (42 this wave and 33 on wave-37; +9, matching the +249-line growth of tools/test_serial_log_markers.py in this wave's diff).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed; unchanged from wave-37).

Fixture total this wave: 62 + 29 + 76 + 42, as expected (209 total; wave-37 total was 200). All four use fake binaries or synthetic logs; none invokes real QEMU and none is boot evidence for 6931e434b.

## W38-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386, and qemu-system-aarch64 are all absent (not found, rc 127 each; freshly checked this run by direct invocation after the init relinks). No boot, TCG, or KVM campaign was run by this lane; no serial evidence exists for this base from this lane. BOOTED: not validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as it was at 6931e434b's parent line — including AGENTS.md RUN-01 items (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate described in docs/validation/reproducible-image-lane9w9.md section 5 (command line verified by reading tools/run-phase4-virtio.sh, UNVALIDATED BY BOOT), and the init guest step (W38-4, compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant suites + shell gates + lane6 fake fixtures (W38-5) + host-side pin re-verification (W38-3; D1 fresh double-build match, ESP --check-pin match from staged payloads against the pin with no payload rebuild) + the kernel build (W38-1) + the forced init release links (W38-4). Anything requiring a booted guest remains environment-conditioned until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED are not claimed.

## W38-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on orch2/lane9-ci36 from 6931e434b. The ESP/D1 builders, pins, and reproducible-image docs stand as merged in earlier waves; no code changed (the init and kernel touches changed mtimes only). No gate failed and no count differed from the task expectation: r01a-host 2165/0/19 plus 19 doctests, vfs-core 1412, shared vb_decide 130, microtensor-core 45, microtensor-kv-cache 78, fixtures 62+29+76+42, kernel ELF 12520864 bytes, and init 404328 bytes at sha256 7b16d800049afcb8953fb3a0a57b29f18688ce9e31df77b9dc6935d807bd48e9 all match the expected values verbatim.
- TESTED: yes — full gate matrix in W38-1 plus lane6 fixtures in W38-5, executed on 6931e434b this run. r01a-host (2165), vfs-core (1412), shared vb_decide (130), microtensor-core (45), and microtensor-kv-cache (78) each passed on their FIRST execution. ZERO clean -p commands were spent this wave (phantom protocol maximum was one clean -p/package total; no phantom occurred, so none was needed); no package was cleaned.
- vb_decide spot: 130 passed filtered (W38-1, W38-2) — delta +1 vs wave-37 baseline of 129, matching the 130 test attributes in shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (W38-3) by fresh double-build (8388608 bytes, e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a). ESP pin: MATCH this wave (W38-3) — --check-pin rc 0 from staged payloads against the pin on this base (15677440 bytes, fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 404328 bytes, sha256 7b16d800049afcb8953fb3a0a57b29f18688ce9e31df77b9dc6935d807bd48e9 identical before the touches and across both relinks (W38-4); delta vs wave-37 is +65840 in total size with SHA-256 differing, .text +58912, .rodata +392, .bss +8640, .symtab +1800, .strtab +6305 and every other section unchanged, and the wave-38 section table is recorded as the next wave's baseline (W38-4 subsection).
- Kernel build: rc 0 from the worktree root (W38-1 note); ELF 12520864 bytes, 556 warnings (warnings delta 0 vs wave-37; size delta 0 vs wave-37; both consistent with the expected wave-38 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, W38-2, unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; rc 127 verified this run; no boot attempted). Evidence ceiling is TESTED only.

## W38-8. Disk state and temp cleanup (6931e434b)

df -B1 / before: 80G filesystem, 73,969,033,216 bytes used, 7,317,925,888 bytes free (91%). No phantom clean was spent this wave (W38-1), so no clean freed space; the shared target churned under the gate rebuilds. df -B1 / after temp cleanup: 73,692,135,424 bytes used, 7,594,823,680 bytes free (91%).

This lane's own temp artifacts, all deleted after capture: /tmp/lane9ci36-d1.img (8,388,608 bytes), /tmp/lane9ci36-espstage/ and /tmp/lane9ci36-initramfs.tar (15,677,440 bytes), and the gate logs /tmp/lane9ci36-*.log (absence verified after deletion, ls rc 2 on the probed paths). No image over 20MB was built, no new target directory was created, and nothing under /home/leonardo/wt was deleted by this lane (the init and kernel touches in W38-1/W38-4 changed source mtimes only).

## W39-1. Gate matrix (exact commands and results, base b63778288)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2177 passed; 0 failed; 19 ignored (2196 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2177/0/19 and 19 doctests exactly; delta +12 vs wave-38 baseline of 2165 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1415 passed; 0 failed; 0 ignored. Matches expected 1415 and the 1415 test attributes summed over crates/veridian-vfs-core/src/; delta +3 vs wave-38 baseline of 1412 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 132 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 132 and the 132 test attributes in shared/src/vb_decide.rs; delta +2 vs wave-38 baseline of 130 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12520864 bytes. Matches expected 12520864; warnings delta 0 vs wave-38; size delta 0 vs wave-38 |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see W39-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=76 fail=0 (76 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 45 tests, OK (45 this wave and 42 on wave-38) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity checker's own cargo tests) and pass verbatim on b63778288. The lane6 fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and no boot evidence is claimed by any of them (W39-5, W39-6).

Attempt record (honest): NO phantom first attempt occurred this wave. r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and microtensor-kv-cache each passed on their FIRST execution (rc 0, exactly one execution each), with counts exactly matching the source test totals where summed (vfs-core 1415 run vs 1415 test attributes summed over src/; vb_decide 132 confirmed run vs 132 test attributes) and with Compiling lines from this worktree where a recompile was needed. Several shell starts failed transiently with "No file descriptors available (os error 24)" before execution began (init relink step, ESP check-pin step, QEMU probe step); each affected step then passed on its execution, so no gate result rests on a failed start. virtio-blk-driver failed its single attempt with the structural E0152 in W39-2, as expected; no clean was spent there, since a clean cannot change a duplicate-lang-item error. Phantom protocol total this wave: ZERO clean -p commands spent (maximum allowed was one clean -p/package total; none was needed). This is recorded explicitly so the absence is not read as an omission.

git diff --stat 6931e434b..b63778288 shows 16 files (2038 insertions, 41 deletions): crates/veridian-vfs-core/src/wire_transport.rs (+423), shared/src/vb_decide.rs (+156), the r01a-host wave-37 pin suite lane8_wave37_pins.rs (+155) plus lib.rs (+162) and linux_boot_payload_tests.rs (+278) and usercopy_plan_tests.rs (+186) and shell_filecmds_vfs_tests.rs (+40) and small pin updates to lane8_wave35_pins.rs and lane8_wave36_pins.rs, init/src/main.rs (+179), tools/test_serial_log_markers.py (+181; serial fixtures now 45), and the wave-38 lane9 matrix doc itself (+88) plus dashboard and audit docs; the test counts in this worktree (vfs-core 1415, vb_decide.rs 132) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root, as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp with --manifest-path misses the worktree .cargo/config.toml rustflags (kernel linker script); the from-root invocation above is rc 0. touch kernel/src/main.rs (mtime only; git status stayed clean) forced a genuine recompile (Compiling veridian-kernel v0.1.0 in this worktree, Finished dev profile in 2.77s) which reported 556 warnings for the veridian-kernel bin — identical to wave-38; the ELF is 12520864 bytes. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, with debug_info, not stripped.

## W39-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc 101: error E0152 found duplicate lang item panic_impl at crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the panic_handler at line 618), plus the alloc_error_handler in libveridian conflicts with allocation error handler in std; could not compile virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous errors. Verbatim head of the error block: "error: the #[alloc_error_handler] in libveridian conflicts with allocation error handler in: std", then error E0152: found duplicate lang item panic_impl, then the location line for crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The crate is bin-only (src/main.rs only in this worktree, verified by listing), so there is no host-testable target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed, doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this wave at 132 passed, 45 filtered out (the rest of veridian-shared), on its first attempt with a genuine Compiling line from this worktree (W39-1 attempt record).

## W39-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on b63778288 this wave and matches. The ESP pin was re-checked from the payloads already staged in the shared target (no payload rebuilt, per task) and MATCHES the pin on this base: the --check-pin run returns rc 0 with pin=match (tools/esp-sha256.pin). No agent payload was rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build. bash tools/build-image.sh /tmp/lane9ci37-d1.img from this worktree: rc 0, bytes=8388608, sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a, reproducible=twice-byte-identical, python=Python 3.12.3, rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01), host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and byte count match tools/image-sha256.pin exactly, and an independent sha256sum agreed (8388608 bytes). The temporary image was deleted after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH from staged payloads, canonical MAIN-checkout path only. The pin on this base (tools/esp-sha256.pin) records bytes=15677440 and sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, with payload digests registry 4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca, llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771, vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec, dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526. The four payloads present in /home/leonardo/veridian-os/target (x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus dummy.safetensors at the target root) hash exactly to those pinned digests (all four match). The staged files were copied (not rebuilt) to /tmp/lane9ci37-espstage under their .elf names (registry.elf, llm_agent.elf, vision_agent.elf) with dummy.safetensors copied from target/dummy.safetensors, re-hashed there with the same four matching digests, and checked from the MAIN checkout /home/leonardo/veridian-os (canonical path only) with bash tools/build-esp.sh --check-pin /tmp/lane9ci37-initramfs.tar /tmp/lane9ci37-espstage: rc 0, bytes=15677440, sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, sha256_build2 identical, reproducible=twice-byte-identical, then verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines equal to the pin. The temporary tar and stage directory were deleted after capture. This proves archive construction from these staged bytes is twice-byte-identical and matches the pin on this base. Generation reproducibility (byte-identical payload rebuild) remains as proven in wave 4 and stated in docs/validation/reproducible-esp-lane9w10.md section 3, with the same ceiling: this checkout path, host, and pinned toolchain only; cross-path rustc path embedding is not claimed, and the pin detects such drift. The optional release/feature-dependent virtio driver payload and the non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain unpinned by design.

## W39-4. Init link with FORCED relink on b63778288

touch init/src/main.rs (mtime only; git status stayed clean, no content change), then the canonical release link verbatim from tools/run-phase4-virtio.sh build_disk (init build with the -Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --target x86_64-unknown-none --release --manifest-path /home/leonardo/wt/lane9w10/Cargo.toml (run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF already stood at the expected wave-39 value: 404400 bytes, sha256 450ac8d63898bbb2db9d97de404c382f1a79d5d550ee56b33cd61aa81ce71408. The first forced relink from this worktree returned rc 0 with Compiling init v0.1.0 and Finished release profile in 2.26s; a second touch + relink returned rc 0 identically (Compiling init v0.1.0, Finished release profile in 1.00s). Both links produced a 404400-byte ELF with sha256 450ac8d63898bbb2db9d97de404c382f1a79d5d550ee56b33cd61aa81ce71408, byte-identical to each other and to the artifact present before the touches, so the release link is byte-deterministic on this host within this base. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not stripped. size reports text 331920, data 2024, bss 2105912, dec 2439856. Compile/link evidence only: guest execution remains unverified without QEMU (W39-6).

### Init ELF sections: wave-39 baseline table for the next wave

Section sizes of the freshly linked wave-39 ELF (readelf -S, sizes in bytes; hex sizes from the headers converted): .text 240764 (0x3ac7c), .echo_srv.text 780 (0x30c), .registry_srv.text 1005 (0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291 (0xcdb), .shell.text 7918 (0x1eee) (executable text total 254144), .rodata 77776 (0x12fd0), .data 2024 (0x7e8), .bss 2105912 (0x202238, NOBITS, no file bytes), .symtab 18504 (0x4848), .shstrtab 132 (0x84), .strtab 34791 (0x87e7) (the ELF is not stripped, so symbol/string tables are part of the 404400 file bytes). This table is the baseline the next wave diffs against; the wave-38 section above recorded its table for comparison.

Against wave-38 (404328 bytes, sha256 7b16d800...): total size delta +72 and SHA-256 differs (new wave-39 value 450ac8d6...). Section deltas: .shell.text +1392 (executable text total +1392, 252752 to 254144), .symtab +24, .strtab +46; every other section above is unchanged from the wave-38 baseline table with zero delta in each. The .shell.text growth is absorbed by its page padding, so the file-size delta is the symtab/strtab growth plus header alignment. No further attribution is claimed.

## W39-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed; unchanged from wave-38).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 — RESULT pass=76 fail=0 (76 passed; unchanged from wave-38).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 — Ran 45 tests, OK (45 this wave and 42 on wave-38; +3, matching the +181-line growth of tools/test_serial_log_markers.py in this wave's diff).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed; unchanged from wave-38).

Fixture total this wave: 62 + 29 + 76 + 45, as expected (212 total; wave-38 total was 209). All four use fake binaries or synthetic logs; none invokes real QEMU and none is boot evidence for b63778288.

## W39-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386, and qemu-system-aarch64 are all absent (not found, rc 127 each; freshly checked this run by direct invocation after the init relinks). No boot, TCG, or KVM campaign was run by this lane; no serial evidence exists for this base from this lane. BOOTED: not validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as it was at b63778288's parent line — including AGENTS.md RUN-01 items (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate described in docs/validation/reproducible-image-lane9w9.md section 5 (command line verified by reading tools/run-phase4-virtio.sh, UNVALIDATED BY BOOT), and the init guest step (W39-4, compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant suites + shell gates + lane6 fake fixtures (W39-5) + host-side pin re-verification (W39-3; D1 fresh double-build match, ESP --check-pin match from staged payloads against the pin with no payload rebuild) + the kernel build (W39-1) + the forced init release links (W39-4). Anything requiring a booted guest remains environment-conditioned until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED are not claimed.

## W39-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on orch2/lane9-ci37 from b63778288. The ESP/D1 builders, pins, and reproducible-image docs stand as merged in earlier waves; no code changed (the init and kernel touches changed mtimes only). No gate failed and no count differed from the task expectation: r01a-host 2177/0/19 plus 19 doctests, vfs-core 1415, shared vb_decide 132, microtensor-core 45, microtensor-kv-cache 78, fixtures 62+29+76+45, kernel ELF 12520864 bytes, and init 404400 bytes at sha256 450ac8d63898bbb2db9d97de404c382f1a79d5d550ee56b33cd61aa81ce71408 all match the expected values verbatim.
- TESTED: yes — full gate matrix in W39-1 plus lane6 fixtures in W39-5, executed on b63778288 this run. r01a-host (2177), vfs-core (1415), shared vb_decide (132), microtensor-core (45), and microtensor-kv-cache (78) each passed on their FIRST execution. ZERO clean -p commands were spent this wave (phantom protocol maximum was one clean -p/package total; no phantom occurred, so none was needed); no package was cleaned.
- vb_decide spot: 132 passed filtered (W39-1, W39-2) — delta +2 vs wave-38 baseline of 130, matching the 132 test attributes in shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (W39-3) by fresh double-build (8388608 bytes, e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a). ESP pin: MATCH this wave (W39-3) — --check-pin rc 0 from staged payloads against the pin on this base (15677440 bytes, fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 404400 bytes, sha256 450ac8d63898bbb2db9d97de404c382f1a79d5d550ee56b33cd61aa81ce71408 identical before the touches and across both relinks (W39-4); delta vs wave-38 is +72 in total size with SHA-256 differing, .shell.text +1392, .symtab +24, .strtab +46 and every other section unchanged, and the wave-39 section table is recorded as the next wave's baseline (W39-4 subsection).
- Kernel build: rc 0 from the worktree root (W39-1 note); ELF 12520864 bytes, 556 warnings (warnings delta 0 vs wave-38; size delta 0 vs wave-38; both consistent with the expected wave-39 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, W39-2, unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; rc 127 verified this run; no boot attempted). Evidence ceiling is TESTED only.

## W39-8. Disk state and temp cleanup (b63778288)

df -B1 / before: 80G filesystem, 74,072,260,608 bytes used, 7,214,698,496 bytes free (92%). No phantom clean was spent this wave (W39-1), so no clean freed space; the shared target churned under the gate rebuilds. df -B1 / after temp cleanup: 74,074,664,960 bytes used, 7,212,294,144 bytes free (92%).

This lane's own temp artifacts, all deleted after capture: /tmp/lane9ci37-d1.img (8,388,608 bytes), /tmp/lane9ci37-espstage/ and /tmp/lane9ci37-initramfs.tar (15,677,440 bytes), and the gate logs /tmp/lane9ci37-*.log (absence verified after deletion, ls rc 2 on the probed paths). No image over 20MB was built, no new target directory was created, and nothing under /home/leonardo/wt was deleted by this lane (the init and kernel touches in W39-1/W39-4 changed source mtimes only).

## W40-1. Gate matrix (exact commands and results, base 9d8933df8)

| Gate | Command | Result |
|---|---|---|
| r01a-host full | RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/kernel/tests/r01a-host/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 2190 passed; 0 failed; 19 ignored (2209 run); doc-tests 19 passed plus harness 0 passed; 0 failed; 1 ignored. Matches expected 2190/0/19 and 19 doctests exactly; delta +13 vs wave-39 baseline of 2177 |
| veridian-vfs-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/veridian-vfs-core/Cargo.toml --lib (from /tmp) | rc 0 FIRST attempt — lib 1417 passed; 0 failed; 0 ignored. Matches expected 1417 and the 1417 test attributes summed over crates/veridian-vfs-core/src/; delta +2 vs wave-39 baseline of 1415 |
| shared vb_decide (filtered) | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/shared/Cargo.toml vb_decide (from /tmp) | rc 0 FIRST attempt — Compiling veridian-shared from this worktree, then 135 passed; 0 failed; 0 ignored; 45 filtered out. Matches expected 135 and the 135 test attributes in shared/src/vb_decide.rs; delta +3 vs wave-39 baseline of 132 |
| ABI freeze | bash tools/check-abi-freeze.sh (repo root) | rc 0 — PASS: ABI twin in sync (53 SYS_* rows, numbering dense 0..50, INV-POSIX clean; 26 wrapper SYS_* refs resolve in twin) |
| CPtr slots | bash tools/check-cspace-slots.sh (repo root) | rc 0 — PASS: CPtr slot convention in sync (5 CSPACE + pool[24, 25, 26, 27, 28] mirrored in kernel; 8 CHILD_CSPACE pinned; 34 CHILD refs resolve; worker ranges disjoint; S3 wait/signal x6/x6 symbolic, no raw 10/11 in slot positions) |
| INV-SYM parity | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target bash tools/check-inv-sym-parity.sh (repo root) | rc 0 — checker tests 21 passed; blk IDENTICAL cases=28 excluded=0; PASS: INV-SYM parity identical across 1 function(s) (blk; timing rows exempt-and-counted) |
| veridian-kernel build | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo build -p veridian-kernel --target x86_64-unknown-none (from worktree root; see note below) | rc 0 — Compiling veridian-kernel, Finished dev profile, 556 warnings (kernel bin); ELF 12520864 bytes. Matches expected 12520864; warnings delta 0 vs wave-39; size delta 0 vs wave-39 |
| microtensor-core | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-core/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 45 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| microtensor-kv-cache | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/microtensor-kv-cache/Cargo.toml (from /tmp) | rc 0 FIRST attempt — 78 passed; 0 failed; 0 ignored; doc-tests 0 passed. Delta 0 |
| virtio-blk-driver | CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target cargo test --manifest-path /home/leonardo/wt/lane9w10/crates/virtio-blk-driver/Cargo.toml (from /tmp) | rc 101 — structural E0152, 0 tests run (see W40-2) |
| lane6 first-boot fixtures | bash tools/test_first_boot_harness.sh | rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed) |
| lane6 phase4-esp fixtures | bash tools/test_run_phase4_esp.sh | rc 0 — RESULT pass=76 fail=0 (76 passed) |
| lane6 serial markers | python3 tools/test_serial_log_markers.py | rc 0 — Ran 50 tests, OK (50 this wave and 45 on wave-39) |
| s10 matrix self-tests | bash tools/test_s10_matrix.sh | rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed) |

All shell gates are host-only (bash + python3, plus the parity checker's own cargo tests) and pass verbatim on 9d8933df8. The lane6 fixtures are fake-QEMU / synthetic-log fixtures: no real QEMU is invoked and no boot evidence is claimed by any of them (W40-5, W40-6).

Attempt record (honest): NO phantom first attempt occurred this wave. r01a-host, veridian-vfs-core, shared vb_decide, microtensor-core, and microtensor-kv-cache each passed on their FIRST execution (rc 0, exactly one execution each), with counts exactly matching the source test totals where summed (vfs-core 1417 run vs 1417 test attributes summed over src/; vb_decide 135 confirmed run vs 135 test attributes) and with Compiling lines from this worktree where a recompile was needed (r01a-host, veridian-vfs-core, and shared vb_decide each recompiled from this worktree; the microtensor suites needed no recompile). virtio-blk-driver failed its single attempt with the structural E0152 in W40-2, as expected; no clean was spent there, since a clean cannot change a duplicate-lang-item error. Phantom protocol total this wave: ZERO clean -p commands spent (maximum allowed was one clean -p/package total; none was needed). This is recorded explicitly so the absence is not read as an omission.

git diff --stat b63778288..9d8933df8 shows 23 files (2041 insertions, 170 deletions): crates/veridian-vfs-core/src/wire_transport.rs (+196), shared/src/vb_decide.rs (+232), the r01a-host wave-38 pin suite lane8_wave38_pins.rs (+182) plus lib.rs (+157) and linux_boot_payload_tests.rs (+292) and usercopy_plan_tests.rs (+172) and shell_filecmds_vfs_tests.rs (95 changed lines) and vfs_boot_wiring_tests.rs (+90) and small pin updates to lane8_wave31_pins.rs, lane8_wave32_pins.rs, lane8_wave35_pins.rs, lane8_wave36_pins.rs, lane8_wave37_pins.rs, and lane8_wave6_pins.rs, init/src/main.rs (103 changed lines) with init/src/vfs_boot.rs (84 changed lines), tools/test_serial_log_markers.py (+189; serial fixtures now 50), and the wave-39 lane9 matrix doc itself (+88) plus dashboard, audit, and verify docs; the test counts in this worktree (vfs-core 1417, vb_decide.rs 135) match the confirmed runs.

Kernel-build note: the kernel command was run from the worktree root, as in tools/run-phase4-virtio.sh build_disk. Running it from /tmp with --manifest-path misses the worktree .cargo/config.toml rustflags (kernel linker script); the from-root invocation above is rc 0. touch kernel/src/main.rs (mtime only; git status stayed clean) forced a genuine recompile (Compiling veridian-kernel v0.1.0 in this worktree, Finished dev profile in 2.71s) which reported 556 warnings for the veridian-kernel bin — identical to wave-39; the ELF is 12520864 bytes. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, with debug_info, not stripped.

## W40-2. Honest limits (E0152), rechecked verbatim; kv-cache covered

- virtio-blk-driver — structural host-test block, not a test failure (unchanged BLOCKED-STRUCTURAL): cargo test still fails with rc 101: error E0152 found duplicate lang item panic_impl at crates/virtio-blk-driver/src/main.rs:619 (the fn panic under the panic_handler at line 618), plus the alloc_error_handler in libveridian conflicts with allocation error handler in std; could not compile virtio-blk-driver (bin "virtio-blk-driver" test) due to 2 previous errors. Verbatim head of the error block: "error: the #[alloc_error_handler] in libveridian conflicts with allocation error handler in: std", then error E0152: found duplicate lang item panic_impl, then the location line for crates/virtio-blk-driver/src/main.rs:619. Zero tests ran. The crate is bin-only (src/main.rs only in this worktree, verified by listing), so there is no host-testable target at all. Do not read this as a pass.
- microtensor-kv-cache — covered (unchanged on this base): the suite is nonzero — 78 passed, 0 failed, 0 ignored, doc-tests 0 passed (table above). Delta 0.
- microtensor-core remains with real host tests: 45 passed, doc-tests 0 passed.
- shared vb_decide remains with real host tests, confirmed this wave at 135 passed, 45 filtered out (the rest of veridian-shared), on its first attempt with a genuine Compiling line from this worktree (W40-1 attempt record).

## W40-3. Reproducible-image disposition — D1 matches fresh; ESP pin MATCHES

The D1 pin was re-executed from scratch on 9d8933df8 this wave and matches. The ESP pin was re-checked from the payloads already staged in the shared target (no payload rebuilt, per task) and MATCHES the pin on this base: the --check-pin run returns rc 0 with pin=match (tools/esp-sha256.pin). No agent payload was rebuilt for either check.

D1 disk image (tools/build-image.sh): pin match, fresh double-build. bash tools/build-image.sh /tmp/lane9ci38-d1.img from this worktree: rc 0, bytes=8388608, sha256=e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a, reproducible=twice-byte-identical, python=Python 3.12.3, rustc=rustc 1.100.0-nightly (5db7f4be8 2026-09-01), host=x86_64-unknown-linux-gnu, source_date_epoch=0. The digest and byte count match tools/image-sha256.pin exactly, and an independent sha256sum agreed (8388608 bytes). The temporary image was deleted after capture.

ESP initramfs.tar (tools/build-esp.sh --check-pin): pin MATCH from staged payloads, canonical MAIN-checkout path only. The pin on this base (tools/esp-sha256.pin) records bytes=15677440 and sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, with payload digests registry 4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca, llm_agent 78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771, vision_agent d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec, dummy 155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526. The four payloads present in /home/leonardo/veridian-os/target (x86_64-unknown-none/debug/registry, llm_agent, vision_agent, plus dummy.safetensors at the target root) hash exactly to those pinned digests (all four match). The staged files were copied (not rebuilt) to /tmp/lane9ci38-espstage under their .elf names (registry.elf, llm_agent.elf, vision_agent.elf) with dummy.safetensors copied from target/dummy.safetensors, re-hashed there with the same four matching digests, and checked from the MAIN checkout /home/leonardo/veridian-os (canonical path only) with bash tools/build-esp.sh --check-pin /tmp/lane9ci38-initramfs.tar /tmp/lane9ci38-espstage: rc 0, bytes=15677440, sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, sha256_build2 identical, reproducible=twice-byte-identical, then verbatim: pin=match (tools/esp-sha256.pin), with all four payload lines equal to the pin. The temporary tar and stage directory were deleted after capture. This proves archive construction from these staged bytes is twice-byte-identical and matches the pin on this base. Generation reproducibility (byte-identical payload rebuild) remains as proven in wave 4 and stated in docs/validation/reproducible-esp-lane9w10.md section 3, with the same ceiling: this checkout path, host, and pinned toolchain only; cross-path rustc path embedding is not claimed, and the pin detects such drift. The optional release/feature-dependent virtio driver payload and the non-tar ESP files (BOOTX64.EFI, kernel.bin, init.elf) remain unpinned by design.

## W40-4. Init link with FORCED relink on 9d8933df8

touch init/src/main.rs (mtime only; git status stayed clean, no content change), then the canonical release link verbatim from tools/run-phase4-virtio.sh build_disk (init build with the -Tinit/linker.ld rustflags):

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p init --target x86_64-unknown-none --release --manifest-path /home/leonardo/wt/lane9w10/Cargo.toml (run from the worktree root so -Tinit/linker.ld resolves)

Before the touches the shared-target release ELF already stood at the expected wave-40 value: 404520 bytes, sha256 c1d5b64e7cf742d5be4468438fc852d838448825fd7699040be4348ea3f6b463. The first forced relink from this worktree returned rc 0 with Compiling init v0.1.0 and Finished release profile in 2.21s; a second touch + relink returned rc 0 identically (Compiling init v0.1.0, Finished release profile in 0.96s). Both links produced a 404520-byte ELF with sha256 c1d5b64e7cf742d5be4468438fc852d838448825fd7699040be4348ea3f6b463, byte-identical to each other and to the artifact present before the touches, so the release link is byte-deterministic on this host within this base. file reports ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, not stripped. size reports text 332248, data 2024, bss 2105912, dec 2440184. Compile/link evidence only: guest execution remains unverified without QEMU (W40-6).

### Init ELF sections: wave-40 baseline table for the next wave

Section sizes of the freshly linked wave-40 ELF (readelf -S, sizes in bytes; hex sizes from the headers converted): .text 241084 (0x3adbc), .echo_srv.text 780 (0x30c), .registry_srv.text 1005 (0x3ed), .shmem_srv.text 386 (0x182), .console_srv.text 3291 (0xcdb), .shell.text 7918 (0x1eee) (executable text total 254464), .rodata 77784 (0x12fd8), .data 2024 (0x7e8), .bss 2105912 (0x202238, NOBITS, no file bytes), .symtab 18528 (0x4860), .shstrtab 132 (0x84), .strtab 34884 (0x8844) (the ELF is not stripped, so symbol/string tables are part of the 404520 file bytes). This table is the baseline the next wave diffs against; the wave-39 section above recorded its table for comparison.

Against wave-39 (404400 bytes, sha256 450ac8d6...): total size delta +120 and SHA-256 differs (new wave-40 value c1d5b64e...). Section deltas: .text +320 (executable text total +320, 254144 to 254464), .rodata +8, .symtab +24, .strtab +93; every other section above is unchanged from the wave-39 baseline table with zero delta in each. No further attribution is claimed.

## W40-5. Lane6 fixtures (fake-QEMU / synthetic logs, no boot evidence)

- first-boot harness (tools/test_first_boot_harness.sh): rc 0 — first-boot harness self-tests: 62 passed, 0 failed (62 passed; unchanged from wave-39).
- phase4 ESP migration (tools/test_run_phase4_esp.sh): rc 0 — RESULT pass=76 fail=0 (76 passed; unchanged from wave-39).
- serial log markers (python3 tools/test_serial_log_markers.py): rc 0 — Ran 50 tests, OK (50 this wave and 45 on wave-39; +5, matching the +189-line growth of tools/test_serial_log_markers.py in this wave's diff).
- s10 matrix self-tests (bash tools/test_s10_matrix.sh): rc 0 — s10 matrix self-tests: 29 passed, 0 failed (29 passed; unchanged from wave-39).

Fixture total this wave: 62 + 29 + 76 + 50, as expected (217 total; wave-39 total was 212). All four use fake binaries or synthetic logs; none invokes real QEMU and none is boot evidence for 9d8933df8.

## W40-6. QEMU-blocked E2E state (precise)

- No QEMU on this host: qemu-system-x86_64, qemu-system-i386, and qemu-system-aarch64 are all absent (not found, rc 127 each; freshly checked this run by direct invocation after the init relinks). No boot, TCG, or KVM campaign was run by this lane; no serial evidence exists for this base from this lane. BOOTED: not validated anywhere in this addendum.
- Consequence: every E2E/boot-dependent item stays exactly as open as it was at 9d8933df8's parent line — including AGENTS.md RUN-01 items (F-E2E-SOAK-2, F-E2E-SVC-4, F-E2E-VFS-5), the D1 boot gate described in docs/validation/reproducible-image-lane9w9.md section 5 (command line verified by reading tools/run-phase4-virtio.sh, UNVALIDATED BY BOOT), and the init guest step (W40-4, compile/link evidence only).
- Evidence ceiling of this lane: TESTED only — host unit/invariant suites + shell gates + lane6 fake fixtures (W40-5) + host-side pin re-verification (W40-3; D1 fresh double-build match, ESP --check-pin match from staged payloads against the pin with no payload rebuild) + the kernel build (W40-1) + the forced init release links (W40-4). Anything requiring a booted guest remains environment-conditioned until a host with QEMU runs it. BOOTED and INTERACTIVELY-VALIDATED are not claimed.

## W40-7. Status

- IMPLEMENTED: doc-only this wave — this addendum on orch2/lane9-ci38 from 9d8933df8. The ESP/D1 builders, pins, and reproducible-image docs stand as merged in earlier waves; no code changed (the init and kernel touches changed mtimes only). No gate failed and no count differed from the task expectation: r01a-host 2190/0/19 plus 19 doctests, vfs-core 1417, shared vb_decide 135, microtensor-core 45, microtensor-kv-cache 78, fixtures 62+29+76+50, kernel ELF 12520864 bytes, and init 404520 bytes at sha256 c1d5b64e7cf742d5be4468438fc852d838448825fd7699040be4348ea3f6b463 all match the expected values verbatim.
- TESTED: yes — full gate matrix in W40-1 plus lane6 fixtures in W40-5, executed on 9d8933df8 this run. r01a-host (2190), vfs-core (1417), shared vb_decide (135), microtensor-core (45), and microtensor-kv-cache (78) each passed on their FIRST execution. ZERO clean -p commands were spent this wave (phantom protocol maximum was one clean -p/package total; no phantom occurred, so none was needed); no package was cleaned.
- vb_decide spot: 135 passed filtered (W40-1, W40-2) — delta +3 vs wave-39 baseline of 132, matching the 135 test attributes in shared/src/vb_decide.rs.
- D1 pin: match, re-verified fresh this wave (W40-3) by fresh double-build (8388608 bytes, e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a). ESP pin: MATCH this wave (W40-3) — --check-pin rc 0 from staged payloads against the pin on this base (15677440 bytes, fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8, all four payload digests match); no payload was rebuilt.
- Init link: two forced relinks rc 0, ELF 404520 bytes, sha256 c1d5b64e7cf742d5be4468438fc852d838448825fd7699040be4348ea3f6b463 identical before the touches and across both relinks (W40-4); delta vs wave-39 is +120 in total size with SHA-256 differing, .text +320, .rodata +8, .symtab +24, .strtab +93 and every other section unchanged, and the wave-40 section table is recorded as the next wave's baseline (W40-4 subsection).
- Kernel build: rc 0 from the worktree root (W40-1 note); ELF 12520864 bytes, 556 warnings (warnings delta 0 vs wave-39; size delta 0 vs wave-39; both consistent with the expected wave-40 values).
- virtio-blk-driver host tests: BLOCKED-STRUCTURAL (E0152, W40-2, unchanged; panic site recorded at main.rs:619).
- BOOTED: unvalidated (no QEMU on this machine; rc 127 verified this run; no boot attempted). Evidence ceiling is TESTED only.

## W40-8. Disk state and temp cleanup (9d8933df8)

df -B1 / before: 80G filesystem, 74,189,783,040 bytes used, 7,097,176,064 bytes free (92%). No phantom clean was spent this wave (W40-1), so no clean freed space; the shared target churned under the gate rebuilds. df -B1 / after temp cleanup: 74,254,123,008 bytes used, 7,032,836,096 bytes free (92%).

This lane's own temp artifacts, all deleted after capture: /tmp/lane9ci38-d1.img (8,388,608 bytes), /tmp/lane9ci38-espstage/ and /tmp/lane9ci38-initramfs.tar (15,677,440 bytes), and the gate logs /tmp/lane9ci38-*.log (absence verified after deletion, ls rc 2 on the probed paths). No image over 20MB was built, no new target directory was created, and nothing under /home/leonardo/wt was deleted by this lane (the init and kernel touches in W40-1/W40-4 changed source mtimes only).
