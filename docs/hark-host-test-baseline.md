# Host-side unit-test baseline (Lane B, 2026-10-23)

Base: `integration/native-alpha` @ `c3073c126`, branch `hark/host-test-baseline`.
Toolchain: `nightly-2026-09-02` (from `rust-toolchain.toml`). Machine: Linux
**aarch64**, 2 vCPU (shared with other lanes).

One command runs everything:

```
tools/host-tests.sh            # all suites, per-suite table at the end
tools/host-tests.sh --list     # suite names
tools/host-tests.sh r01a-host  # one or more named suites
tools/host-tests.sh --setup    # non-x86_64 machine: apt qemu-user + x86_64 cross gcc, rustup target
```

Exit status is 0 only when every selected suite builds and passes. Raw logs:
`target-host-tests/logs/<triple>/<suite>.log` (gitignored).

## How the tests have to be invoked (why the script looks the way it does)

- **Run cargo from `/` with `--manifest-path`.** cargo looks for
  `.cargo/config.toml` starting from the *current directory*. The repo root
  config turns on `-Z build-std` (host std plus a second `core` gives E0152),
  `init/.cargo` sets `build.target = x86_64-unknown-none`, and
  `kernel/tests/phase5-platform-adapters/.cargo` pins
  `x86_64-unknown-linux-gnu`. Running from `/` keeps all three out. This is
  the same approach `tools/validate_phase6.sh` uses. No global config was
  changed.
- **`RUSTUP_TOOLCHAIN` is read from `rust-toolchain.toml`.** Running from `/`
  also stops rustup from finding the pinned toolchain.
- **x86_64-only suites.** `r01a-host` mounts kernel sources that use
  `core::arch::x86_64` and `in("eax")` asm, so it only builds for x86_64. On
  this aarch64 machine the script cross-links it with `x86_64-linux-gnu-gcc`
  and runs the test binary under `qemu-x86_64` (qemu-user). Doctests
  cross-run too. `microtensor-core` is also run as x86_64 so its x86 and
  AVX2 backends are compiled (it has 45 tests on both arches). On an x86_64
  machine everything runs natively. `HOST_TEST_TRIPLE=native` forces the
  machine's own triple.
- `--test-threads=1` and `RUST_MIN_STACK=16777216` match
  `tools/validate_phase6.sh`. Several harnesses mount kernel statics through
  `#[path]`.
- Harnesses that have no committed `Cargo.lock` get a generated one, which
  the script deletes afterwards, so the tree stays clean.

## Results (final run: c3073c126 + this branch's two test-only commits)

| Suite | Manifest | Target (how) | Passed | Failed | Ignored | Status |
|---|---|---|---:|---:|---:|---|
| shared | `-p veridian-shared` | aarch64 (native) | 9 | 0 | 0 | ok |
| microtensor-core | `-p microtensor-core` | x86_64 (qemu-user) | 45 | 0 | 0 | ok |
| microtensor-kv-cache | `-p microtensor-kv-cache` | aarch64 | 0 | 0 | 0 | ok (no tests) |
| veridian-vfs-core | `-p veridian-vfs-proto` | aarch64 | 1199 (1198 + 1 doc) | 0 | 0 | ok |
| r01a-host | `kernel/tests/r01a-host` | x86_64 (qemu-user) | 2294 (2275 + 19 doc) | **1** | 20 (19 + 1 doc) | **FAIL (documented below)** |
| phase5-component-manifest | `kernel/tests/phase5-component-manifest` | aarch64 | 725 (272 lib + 453 integ.) | 0 | 0 | ok |
| phase5-gcp-adapter | `kernel/tests/phase5-gcp-adapter` | aarch64 | 102 (83 + 19 integ.) | 0 | 0 | ok (**fixed**, didn't build before) |
| phase5-platform-adapters | `kernel/tests/phase5-platform-adapters` | aarch64 | – | – | – | **BUILD-FAIL (harness rot)** |
| phase2-fuzz | `kernel/tests/phase2-fuzz` | aarch64 | – | – | – | **BUILD-FAIL (harness rot)** |
| phase3-fuzz | `kernel/tests/phase3-fuzz` | aarch64 | – | – | – | **BUILD-FAIL (harness rot)** |
| phase4-fuzz | `kernel/tests/phase4-fuzz` | aarch64 | – | – | – | **BUILD-FAIL (harness rot)** |
| phase5-fuzz | `kernel/tests/phase5-fuzz` | aarch64 | 93 | 0 | 0 | ok (**fixed**, didn't build before) |
| phase5-vfs-fuzz | `kernel/tests/phase5-vfs-fuzz` | aarch64 | 0 | 0 | 0 | ok (fuzz facade, no tests) |
| r02bi3ar2-fuzz | `kernel/tests/r02bi3ar2-fuzz` | aarch64 | 35 | 0 | 0 | ok (**fixed**, didn't build before) |
| init-exec-loader-host | `init/tests/exec-loader-host` | aarch64 | 105 | 0 | 0 | ok |
| **Total** | | | **4607** | **1** | **20** | 10 ok, 1 FAIL, 4 BUILD-FAIL |

Wall time was about 40 minutes on this machine (2 vCPU, juicefs workspace).
Most of it went to the r01a-host x86 link (around 10 minutes, I/O-bound on the
FUSE target dir) and the phase5-component-manifest debug campaigns (about
10 minutes).

**Before this branch** (same base, same invocation): r01a-host had 2272
passed, **4 failed**, 19 ignored. phase5-gcp-adapter, phase5-fuzz and
r02bi3ar2-fuzz did not compile. The other suites matched the table.

Not covered, by design: the `fuzz/` cargo-fuzz sub-crates (they need
cargo-fuzz and libFuzzer, and they are not unit tests); the kernel binary
(it has no lib target, and its `#[cfg(test)]` code is host-tested through
r01a-host's `#[path]` mounts); and the freestanding user binaries (init,
vfs_server, …), which only build for x86_64-unknown-none. Their
`#[cfg(test)]` modules (`vfs_server/src/chunk_receiver.rs`,
`init/src/spawn_report.rs`, `init/src/elfplan.rs`) are mounted by r01a-host
and exec-loader-host.

## Failures and how each one was handled

### Fixed: test-side defects (commit `50b2878f4`, test code only)

1. **`lane06_stallwatch::saved_frame_bytes_matches_syscall_frame`** failed
   with "end byte index 40529 is out of bounds for string of length 40497".
   *Root cause:* the test scanned a fixed window `abi[i..i+800]`, but
   `SyscallFrame` sits in the last ~770 bytes of `kernel/src/syscall/abi.rs`.
   It only passed on CRLF (Windows) checkouts, where each of the 799 lines is
   one byte longer. *Fix:* the scan now ends at the struct's closing brace.
   The `>= 16` u64-field assertion is unchanged and now only counts fields
   inside the struct.
2. **`lane09_sched_telemetry::reader_renders_rows_and_starved_flag`** failed
   on `src.contains("const SPAWN_OP_PRIO: u64 = 17;")`. *Root cause:* a
   merge miss. Lane 09 uses 17, but the integration merge `c3073c126`
   renumbered `SPAWN_OP_PRIO` to 22 in `init/src/main.rs`, because 17 is
   `SPAWN_OP_VFS_RENAME` in the merged table (16..=21 are all taken). The
   shell client already sends 22. *Fix:* the pin is now 22. (On
   `lane/09-memory-mm` both values are still 17, so re-merging lane 09 needs
   to keep 22.)
3. **`mm_agent_mem_ceiling::tests::require_registry_retries_transient_call_refusal`**
   failed with "timeout arm returns". *Root cause:* the test pinned the old
   rule that a timeout is terminal and never retried. `6dff71055` ("bound the
   remaining transient windows") deliberately changed `require_registry`:
   `SYS_ERR_IPC_TIMEOUT` is now retried up to 8 times on its own counter,
   because a timeout means "live but late" (a dead endpoint returns
   PEER_DEAD). The commit changed production code and EVIDENCE.md but not
   this pin. *Fix:* the test pins the new rule. The timeout arm must exist,
   count its retries, be bounded (`timeouts >= `), bail with
   `"registry lookup timed out"`, and not share the transient-refusal
   counter. The test is not weaker, since termination is still asserted.

### Fixed: harnesses that did not compile on POSIX (commit `e5439aa25`, test code only)

- **phase5-gcp-adapter.** It used per-file `#[path = "../../../../src/guest_control/X.rs"]`
  inside `mod guest_control`. rustc resolves those relative to the
  non-existent `src/guest_control/`. Likely cause: Windows normalises `..`
  lexically, so this worked for the lane-05 author, but Linux needs every
  directory on the path to exist. *Fix:* put the directory `#[path]` on the
  inline module itself.
- **phase5-fuzz.** Same pattern, and the paths were also one level short
  (they resolved to `kernel/tests/src/platform/...`), so it could not build
  on any host. *Fix:* directory-level `#[path]` on `mod platform`.
- **r02bi3ar2-fuzz.** The `#![no_std]` facade mounts `acpi/madt.rs`, whose
  `#[cfg(test)]` module uses `std::vec!`. *Fix:*
  `#![cfg_attr(not(test), no_std)]`, so the libFuzzer build is unchanged.
  The stale `Cargo.lock`, which predated the `heapless` dependency, was
  regenerated.

### NOT fixed: real production finding (documented, left failing)

**`syscall::sec15_syscall_ipc::no_narrowing_as_casts_anywhere_in_syscall_dir`**
reports a raw `as u8` narrowing in `kernel/src/syscall/telemetry.rs`.
`telemetry.rs:137` has
`let cpu = crate::mm::tlb::current_cpu_index() as u8;`. It sits inside a
`#[cfg(feature = "hypervisor-linux-smoke")]` DIAG heartbeat in
`record_syscall()`, added by `62ccc96f7` (lane04 "persistent guest session
proven live"). The sec15 gate bans every narrowing `as` in
`kernel/src/syscall/`. This is a real violation of the project's own rule
and not a test bug. The impact is low: the code is diagnostic-only and
feature-gated, and the value is masked with `& 0xf` before printing.
Fixing it touches production code that `lane/09-memory-mm` also changes
(`telemetry.rs` is in its diff), so it is left for the orchestrator or that
lane. Suggested fix: `let cpu = u8::try_from(crate::mm::tlb::current_cpu_index() & 0xf).unwrap_or(0);`. Masking first and then writing `(… & 0xf) as u8` would still trip the gate. A side note on the same line: for CPU indices ≥ 10, `b'0' + cpu`
prints `:`…`?`, which is cosmetic.

### NOT fixed: harness rot (four fuzz/adapter facades no longer compile)

These crates `#[path]`-mount slices of `kernel/src`. The mounted production
files have since gained `crate::` dependencies that the facades don't
provide. The failures are arch-independent (same errors on any host).
Fixing them means mounting or stubbing whole new subsystems, which is not a
small or obviously-correct change, so they are documented here and nothing
was changed. Most of the same production sources are still host-tested
through r01a-host.

| Harness | First errors | Introduced by (hypothesis from `git log -S`) |
|---|---|---|
| phase2-fuzz | `super::policy` unresolved; `crate::dma_domain` missing (broker.rs:11, :227) | `9a7f03fe6` phase17 17.2+17.3 (policy), `2591d498a` phase19 19.17 (dma_domain) |
| phase3-fuzz | `crate::platform` missing (broker/authority.rs:25) | `4c4527a20` phase17 17.1 (DeviceId→BDF identity) |
| phase4-fuzz | `crate::irqmutex`, `platform::device_tree`, `entropy`, `mm`, `broker::resource`, `cap::space`, `veridian_shared` missing (9 errors) | `fc3b4b391` lane04 IrqMutex sweep plus phase17/19 broker changes |
| phase5-platform-adapters | `crate::dma_domain` missing (broker.rs:227) | `2591d498a` phase19 19.17 |

Repair option, if wanted: give each facade the same `#[path]` plus stub
modules that r01a-host already carries for `dma_domain`, `irqmutex`,
`platform::device_tree`, and so on, or retire the facades in favour of
r01a-host.

## Other things noticed

- **The environment is ephemeral below `/workspace`.** The sandbox restarted
  mid-session (uptime reset). That wiped the apt packages (qemu-user,
  gcc-x86-64-linux-gnu) and the rustup `x86_64-unknown-linux-gnu` std.
  `tools/host-tests.sh` reports this as `SKIP-ENV` (non-zero exit) and
  points to `--setup`.
- Building on the juicefs workspace is slow for big links. If speed matters
  more than keeping artifacts in the worktree, set
  `HOST_TEST_TARGET_DIR=/tmp/...`.
- `lane07` EVIDENCE.md reports "Full suite: 2082 passed; 0 failed". The suite
  now has 2295 lib tests. Its counts predate `6dff71055`'s require_registry
  change, which is consistent with failure 3 going unnoticed.
