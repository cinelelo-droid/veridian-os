# Host-side unit-test baseline (Lane B, 2026-10-23)

Base: `integration/native-alpha` @ `c3073c126`, branch `hark/host-test-baseline`.
Toolchain: `nightly-2026-09-02` (from `rust-toolchain.toml`). Machine: Linux
**aarch64**, 2 vCPU (shared with other lanes).

One command runs everything:

```
tools/host-tests.sh            # all suites, per-suite table at the end
tools/host-tests.sh --list     # suite names
tools/host-tests.sh r01a-host  # one or more named suites
tools/host-tests.sh --setup    # apt build-essential; non-x86_64 machine also qemu-user + x86_64 cross gcc, rustup target
tools/host-tests.sh phase2-fuzz-replay   # build a cargo-fuzz sub-crate + replay its committed corpus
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

## Results (round 1 on c3073c126; round 2 rows for the revived suites on 63744580d + `hark/fuzz-harness-revival`)

| Suite | Manifest | Target (how) | Passed | Failed | Ignored | Status |
|---|---|---|---:|---:|---:|---|
| shared | `-p veridian-shared` | aarch64 (native) | 9 | 0 | 0 | ok |
| microtensor-core | `-p microtensor-core` | x86_64 (qemu-user) | 45 | 0 | 0 | ok |
| microtensor-kv-cache | `-p microtensor-kv-cache` | aarch64 | 0 | 0 | 0 | ok (no tests) |
| veridian-vfs-core | `-p veridian-vfs-proto` | aarch64 | 1199 (1198 + 1 doc) | 0 | 0 | ok |
| r01a-host | `kernel/tests/r01a-host` | x86_64 (qemu-user) | 2294 (2275 + 19 doc) | **1** | 20 (19 + 1 doc) | **FAIL (documented below)** |
| phase5-component-manifest | `kernel/tests/phase5-component-manifest` | aarch64 | 725 (272 lib + 453 integ.) | 0 | 0 | ok |
| phase5-gcp-adapter | `kernel/tests/phase5-gcp-adapter` | aarch64 | 102 (83 + 19 integ.) | 0 | 0 | ok (**fixed**, didn't build before) |
| phase5-platform-adapters | `kernel/tests/phase5-platform-adapters` | aarch64 | 1113 | 0 | 0 | ok (**revived, round 2**) |
| phase2-fuzz | `kernel/tests/phase2-fuzz` | aarch64 | 86 | 0 | 0 | ok (**revived, round 2**) |
| phase3-fuzz | `kernel/tests/phase3-fuzz` | aarch64 | 4 | 0 | 0 | ok (**revived, round 2**) |
| phase4-fuzz | `kernel/tests/phase4-fuzz` | aarch64 | 146 (127 + 19 doc) | 0 | 1 (doc) | ok (revived round 2; +2 net.rs regression tests round 3) |
| phase5-fuzz | `kernel/tests/phase5-fuzz` | aarch64 | 93 | 0 | 0 | ok (**fixed**, didn't build before) |
| phase5-vfs-fuzz | `kernel/tests/phase5-vfs-fuzz` | aarch64 | 0 | 0 | 0 | ok (fuzz facade, no tests) |
| r02bi3ar2-fuzz | `kernel/tests/r02bi3ar2-fuzz` | aarch64 | 35 | 0 | 0 | ok (**fixed**, didn't build before) |
| init-exec-loader-host | `init/tests/exec-loader-host` | aarch64 | 105 | 0 | 0 | ok |
| phase2-fuzz-replay | `kernel/tests/phase2-fuzz/fuzz` | aarch64 (corpus replay) | 3 targets (401 inputs) | 0 | 0 | ok (new, round 2) |
| phase3-fuzz-replay | `kernel/tests/phase3-fuzz/fuzz` | aarch64 (corpus replay) | 2 targets (317 inputs) | 0 | 0 | ok (new, round 2) |
| phase4-fuzz-replay | `kernel/tests/phase4-fuzz/fuzz` | aarch64 (corpus replay) | 3 targets (669 inputs) | 0 | 0 | ok (**rewritten, round 3**: real kernel virtio code) |
| **Total** | | | **5964** (5956 tests + 8 replay targets; round 3) | **1** | **21** | 17 ok, 1 FAIL, 0 BUILD-FAIL |

Wall time was about 40 minutes on this machine (2 vCPU, juicefs workspace).
Most of it went to the r01a-host x86 link (around 10 minutes, I/O-bound on the
FUSE target dir) and the phase5-component-manifest debug campaigns (about
10 minutes).

**Before this branch** (same base, same invocation): r01a-host had 2272
passed, **4 failed**, 19 ignored. phase5-gcp-adapter, phase5-fuzz and
r02bi3ar2-fuzz did not compile. The other suites matched the table.

Not covered, by design: cargo-fuzz *campaigns* (the phase2/3/4 `fuzz/`
sub-crates are built and their corpora replayed by the `*-fuzz-replay`
suites, see round 2; the phase5/r02bi3ar2/vfs `fuzz/` sub-crates are not); the kernel binary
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

### Round 2: harness rot fixed (branch `hark/fuzz-harness-revival`, test code only)

The four facades that didn't compile in round 1 build and pass again. No
production code changed, and no assertion was removed or weakened. All counts
come from `tools/host-tests.sh <suite>` on aarch64 (2 vCPU), 2026-10-24.

| Suite | Kernel code it exercises (value) | Root cause | Fix | Result |
|---|---|---|---|---|
| phase5-platform-adapters | The whole Phase-5 platform model plus the ACPI/DTB/PCI adapter campaign: 64 test files, ~45k lines. Biggest suite by far, and it is not mounted anywhere else. | `2591d498a` (phase19 19.17): `broker.rs` needs `crate::dma_domain`. Separately, the harness broker `mod.rs` mounted every child *and* the production `mod.rs` as `broker_root`, so there were two `authority` modules, and their tokens no longer unified. | Mount the production `platform/broker/mod.rs` directly (one copy of each child, `policy` included). Mount the real `dma_domain.rs` and `cap/capability.rs`. Restate the two `crate::syscall` DMA error constants and pin them to `syscall/abi.rs` with a drift-guard test. | **1113 / 0 / 0** |
| phase4-fuzz | `virtio/*` (core, queue split+packed, transport, net, queue_gate, device), `pci/device.rs`, `cap/cnode.rs`. The same files are in r01a-host, but only for x86_64 under qemu-user. This runs them natively. | IrqMutex sweep `fc3b4b391`, phase17/19 broker types (`device_tree`, `broker::resource`), `entropy`, `mm::address`, `cap::space`, `veridian_shared`. | Mount the real `platform::{attributes,device_tree,error,interrupt,topology}`, `broker::resource` and `entropy.rs`. Make `veridian-shared` a path dependency. Shims: an `IrqMutex` over `spin::Mutex` (same as r01a-host), and `DIRECT_MAP_OFFSET` pinned to `mm/address.rs` by a drift guard. `cap::space::cspace_root_live` **panics** if called, because the owner-death sweep is only covered by r01a-host `sec13_virtio_owner` against the real `space.rs`, and nothing here reaches it. | **144 / 0 / 1** (125 unit + 19 doc; 1 doc test ignored) |
| phase2-fuzz | Platform model + broker. As unit tests, a subset of phase5-platform-adapters. Its value is the 3 broker/manifest libFuzzer targets. | `9a7f03fe6` (phase17) added `broker::policy`, which the hand-listed harness `mod.rs` lacked. `2591d498a` added `dma_domain`. Also the per-file `#[path]` inside inline `mod platform` (the POSIX issue from round 1). | Mount the production broker `mod.rs`, put a directory-level `#[path]` on `platform`, add `iommu_wiring`. Same `dma_domain`/`capability`/syscall-constant shims as phase5-platform-adapters, plus a `heapless` dependency. | **86 / 0 / 0**; fuzz bins build again |
| phase3-fuzz | DMAR/IVRS ACPI parsers + `DmaDomainAuthority`. None of these files has `#[cfg(test)]`, so the value is the 2 libFuzzer targets. | `4c4527a20` (phase17 17.1): `authority.rs` names `crate::platform::device_tree::DeviceId`. The fuzz target called `DmaDomainAuthority::new`, which `19520a4d7` (phase7 7.1/S6) made crate-private. | Mount the real platform slice. The fuzz target now uses the production host-only door `new_for_test` (added by the same `19520a4d7` for exactly this purpose). It forwards to `new`, and every fuzz assertion is unchanged. | **4 / 0 / 0** (the mounted platform files' own tests); fuzz bins build again |

**Shim budget:** about 40 lines per harness, every one a constant or a
one-line forwarder. All the logic under test is the production file mounted by
`#[path]`, and nothing needed a whole subsystem stubbed.

**Fuzz targets: corpus replay (new suites) and a short campaign.**
`tools/host-tests.sh` now also has `phase{2,3,4}-fuzz-replay`. Each one
builds the cargo-fuzz sub-crate with plain cargo and replays every committed
corpus once, with 7/7 targets clean (808 inputs). Separately, and not part of
the script, I ran a short coverage-guided campaign (sancov flags as
cargo-fuzz sets them, no ASan, debug-assertions + overflow-checks on):
domain_authority 23.2M execs/45 s, dmar_ivrs 31.6M/45 s, broker_lifecycle
1.77M/32 s, broker_provisioning 0.61M/32 s, platform_manifest 7.4M/32 s. It
found no crashes and wrote no artifacts. That rules out shallow bugs only;
it is not a real fuzzing budget.

**Bugs uncovered by the revived suites: none.** Every revived test passes
against current production code. Things noticed that are not bugs:
- The phase4-fuzz libFuzzer targets (`virtio_queue_fuzz`,
  `virtio_transport_fuzz`) don't link the `phase4-fuzz` lib. They carry their
  own copies of the structs, so they fuzz a model and not the kernel's virtio
  code. **Fixed in round 3** (below).
- `acpi/sdt.rs` wraps `phys_slice` calls in `unsafe {}`. The phase3 shim's
  `phys_slice` is a safe fn, so the build warns "unnecessary unsafe". That is
  cosmetic.

### Round 3: phase4 virtio fuzz targets on real kernel code (branch `hark/virtio-fuzz-real`)

Base `integration/native-alpha` @ `189e83495`. aarch64, 2 vCPU shared with
other lanes, 2026-10-24.

**What changed.** Both phase4 libFuzzer targets now call production code
through the `phase4-fuzz` lib's existing `#[path]` mounts (no new shims), and
one target was added:

| Target | Kernel code driven | Untrusted input | Oracles (beyond "no panic") |
|---|---|---|---|
| `virtio_queue_fuzz` (rewritten) | `virtio/queue/{chain,ring,state}.rs`: `parse_descriptor_chain` on every head, `acquire_next`, `AcquiredChain::{for_each_*,complete,abort}`, `ReadableBuffer::read` | guest memory image (desc table, indirect tables, avail ring idx + heads), INDIRECT/EVENT_IDX negotiation, queue size 1..256, chain limits, region permissions | validated chain within limits; readable-before-writable; byte sums; **every validated descriptor inside guest memory with the right access**; direct index < q; over-capacity `used_len` refused and lease kept; used.id/len/idx published exactly; failed acquire/complete never advance indices or leave a lease in flight; `AvailOverrun` when pending > q |
| `virtio_transport_fuzz` (rewritten) | `virtio/transport.rs` `parse_capabilities`, `mmio_bar`, `compute_notify_offset`, `checked_mmio_addr`; `virtio/msix.rs` `table_grant_len`, `table_entry_in_grant`; `virtio/queue_gate.rs` `mmio_within_grant`, `index_selectable`, `validate_queue_setup` (real `DmaDomainAuthority`), `notify_target` | 256-byte config dump (what `ecam::read_config_dump` returns), device-reported num_queues / queue max / queue_notify_off, BAR grant length, SETUP_QUEUE / NOTIFY syscall registers | parse deterministic; non-virtio vendor and short buffer refused; status bit clear => `InvalidCapList`; recorded caps name BAR <= 5 and the right type; MSI-X decode consistent; `mmio_bar` Ok => all caps share the BAR; every accepted queue setup has index < num_queues and < 16, power-of-two size <= device max, aligned rings each authorized with the right permission; accepted doorbell inside the BAR grant; `notify_target` only returns armed queues; MSI-X grant/entry math |
| `virtio_net_rx_fuzz` (new) | `virtio/net.rs` `rx_used_buffer`, `rx_frame_ethertype`, `frame_ethertype`, `parse_arp`, `parse_dhcp_offer`, `parse_icmp_echo_reply`, `parse_dns_response`, `dns_name_decode`, `ip_checksum` | device-written used-ring id/len + the rx buffer (network frame) | accepted used id < RX_POSTED and frame inside its buffer and the DMA window; every accepted IPv4 reply has a valid header checksum; DNS answer name printable and <= 128 B; our own ARP reply round-trips; checksum algebra |

The glue in `virtio_transport_fuzz` copies `syscall/mod.rs`
SYS_VIRTIO_SETUP_QUEUE (pci-program arm) step by step with the MMIO reads
replaced by fuzzed device facts. `handoff::register_device` and the stateful
handoff verbs (`record_window`/`retire_window`/`mark_queue_armed`/...) are
**not** covered: they need a broker-issued `MMIOGrant` (constructor is
`pub(super)` to the broker), and the broker is not mounted in phase4-fuzz.
The packed-queue path (`queue/packed/*`) is not covered yet either.

**Corpora.** The old queue corpus (55 raw descriptor blobs) is kept,
converted by prepending the 16-byte zero control block, so each blob is now
a real descriptor table (q=8, INDIRECT negotiated). The old transport corpus
(35 config blobs) is kept verbatim: it is a valid prefix of the new layout.
`fuzz/seeds/gen_seeds.py` writes deterministic well-formed seeds (two-desc,
indirect, multi-head, event-idx; a full virtio-net config with all 4 vendor
caps + MSI-X; ARP reply, DHCP offer, ICMP echo reply, DNS answer with
CNAME + compression, and the id=0x1_0000 regression). After the campaign the
committed corpus got the libFuzzer `-merge=1` additions only.

**Campaign** (`-Zsanitizer=address`, sancov inline-8bit + trace-compares,
debug-assertions, overflow-checks, release; 95 s each; same flags as
`tools/fuzz-phase4.sh` minus stack-depth):

| Target | Execs | exec/s | cov / ft at end | Corpus committed | Crashes |
|---|---:|---:|---|---:|---:|
| virtio_queue_fuzz | 2,848,550 | 29.7k | 636 / 2404 | 293 | 0 |
| virtio_transport_fuzz | 11,456,987 | 119k | 543 / 830 | 163 | 0 |
| virtio_net_rx_fuzz | 6,494,241 | 67.6k | 444 / 862 | 213 | 0 |

`tools/host-tests.sh phase4-fuzz-replay` replays all 669 inputs: 3/3 ok
(31 s). The only crash during development was a harness oracle bug (my flat
memory refused zero-length ranges at out-of-range addresses, which the kernel
and r01a-host `ByteMemory` legitimately accept); fixed in the harness.

**Bug found and fixed (kernel, small): virtio-net rx used-ring id truncation.**
`kernel/src/virtio/net_boot.rs:1150-1154` (base `189e83495`):
`buf_off = RX_BUF_BASE + (id as u64) * RX_BUF_LEN` was computed from the
device-written u32 `id`, but the bounds check was `(id as u16) < RX_POSTED`.
`id = 0x0001_0000` passes the check, and the frame copy (up to 1024 `r8`
reads) then starts ~128 MiB past the 16 KiB DMA window: a kernel
out-of-bounds read, and a #PF if that address is unmapped. The device (or
anything that can write the shared window) controls `id`. Found by code
review while writing `virtio_net_rx_fuzz` (the rx loop itself is MMIO code
and can't run on the host). Input: used elem `{id: 0x00010000, len: >= 26}`,
`corpus/virtio_net_rx_fuzz/seed-rx-id-0x10000.bin`. Fix (`3764d6cc9`): pure
`net::rx_used_buffer(id, len, cap)` checks `u16::try_from(id)` and
`< RX_POSTED` before scaling, and clamps flen to the copy buffer and the
buffer's room. net_boot uses it and reposts the validated id. Regression
tests: `virtio::net::tests::rx_used_buffer_*` (phase4-fuzz + r01a-host). The
fuzz target pins the contract, and with the old expression restored it fails
on the seed ("accepted id 0x10000"). `cargo check -p veridian-kernel
--features virtio-net` (x86_64-unknown-none) is clean. **Not boot-tested**
(this lane runs no QEMU). The virtio-net boot profile should be re-gated
before the merge.

**Noticed, not fixed (low):** `bar_base_from_dump` (`virtio/boot_selftest.rs:418`,
`net_boot.rs:149`, `rng_boot.rs:90`) treats a 64-bit memory BAR at index 5
as valid and reads dword 6 (config offset 0x28, the CardBus CIS pointer) as
the high half. A 64-bit BAR5 is malformed per PCI. The device controls the
BAR contents anyway, so the impact is spec non-compliance, not an
escalation. The suggested fix is to refuse `want_bar == 5` with a 64-bit
type. It is not fuzzable here because these are private fns behind
`pci-program`.

## Other things noticed

- **The environment is ephemeral below `/workspace`.** The sandbox restarted
  mid-session (uptime reset). That wiped the apt packages (qemu-user,
  gcc-x86-64-linux-gnu) and the rustup `x86_64-unknown-linux-gnu` std.
  `tools/host-tests.sh` reports this as `SKIP-ENV` (non-zero exit) and
  points to `--setup`. In round 2 (2026-10-24 ~00:43 WEST) a restart wiped
  *all* of `~/.cargo`/`~/.rustup` and build-essential as well. Recovery:
  install rustup (`sh.rustup.rs -y --default-toolchain none`), then
  `tools/host-tests.sh --setup`; the pinned toolchain installs itself on first
  use.
- Building on the juicefs workspace is slow for big links. If speed matters
  more than keeping artifacts in the worktree, set
  `HOST_TEST_TARGET_DIR=/tmp/...`.
- `lane07` EVIDENCE.md reports "Full suite: 2082 passed; 0 failed". The suite
  now has 2295 lib tests. Its counts predate `6dff71055`'s require_registry
  change, which is consistent with failure 3 going unnoticed.
