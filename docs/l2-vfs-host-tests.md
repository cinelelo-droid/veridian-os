# L2 — the VFS wire surface becomes host-testable

Lane `alpha/l2-vfs`, worktree `n2-vfs`, cut from `alpha/integration`.
Predecessor: `e38edd233` (D1 image producer/consumer guard, merged as
`5a8ed5fcd`).

## The structural blocker, and what removed it

`tmpfs`, `vfs_server` and `virtio-blk-driver` are `#![no_main]` binaries.
A `bin` target that defines `#[panic_handler]` cannot be a test target —
the std harness brings its own:

```
error[E0152]: found duplicate lang item `panic_impl`
   = note: the lang item is first defined in crate `std` (which `test` depends on)
   = note: second definition in the local crate (`virtio_blk_driver`)
```

So the whole `D3_VFS_*` alphabet those two providers serve had exactly one
validator: a scripted TCG boot. The fix is a crate split, not a harness
knob — the arms and their state move into `#![no_std]` library crates, the
entry/panic/door stay in the binaries.

Two details forced the exact shape:

1. **The libraries cannot depend on `userland_rt`/`libveridian`.** Those
   crates define `#[alloc_error_handler]`, which collides with std in a
   test build (`error: the #[alloc_error_handler] in std conflicts with
   allocation error handler in: libveridian`). Keeping the core crates'
   dependencies to `veridian-shared` (+ `veridian-vfs-proto`) is what makes
   `cargo test` link at all.
2. **The diagnostic narration had to leave the arms.** Every refusal
   printed `[D3] ERR op=… reason=…` through `print` (a `syscall`, which a
   host test cannot execute). The cores now call a `DiagSink` function
   pointer; the binaries install the print-based sink at entry, and the
   tests install a recorder. The text and call order are unchanged.

The one wire predicate that could not follow the move is the length-word
bound (`d3_wire_len_ok`, `userland_rt::d3_len`): `userland_rt` is exactly
the dependency that cannot be linked. Its home is a §7 freeze amendment,
so it is *not* mutated and `shared/` is untouched. Each core crate carries
a private copy — the same three-term derivation from the same frozen
constants (`D3_OP_DONE`, `D3_OP_ERR`, `is_lapse_word`), never literals —
pinned by `the_length_bound_refuses_the_sentinel_set` in that crate.
Promoting one copy into `shared/src/d3_contract.rs` (and retiring the
others) is the architect's amendment call.

## Layout

| before | after |
|---|---|
| `tmpfs/src/main.rs` (820 lines: entry + door + arms) | `crates/tmpfs-core/src/lib.rs` (arms, arena, session/fd tables) + `tmpfs/src/main.rs` (entry, DDENV, registry publish, receive/reply loop, dead-oracle reap) |
| `vfs_server/src/main.rs` (1 289 lines) | `crates/vfs-server-core/src/lib.rs` (arms, session/stage tables) + `vfs_server/src/main.rs` (entry, registry lookup/register, mount, `blk` transport, door loop) |
| `d3_wire_len_ok` only in `userland_rt` | one private copy per core crate (same derivation, host-tested) |

The op-arm bodies were copied by a line-range generator that asserted
every anchor (function signature, the read-only trio arm, the name field
decode), so the wire text is byte-identical to the pre-split source. The
only textual edits inside the arms are the `DiagSink` indirection in
`err_marker` and `pub` on the entry points.

`vfs_server_core::serve_op` spells its generics out
(`F: FnMut(u64,u64,&mut [u8]) -> VfsResult<()>`) instead of `impl Trait` in
argument position, because the arms are now called across a crate
boundary; the binary still reaches it through `mount_and_serve`'s
`&mut dyn` parameters, so the single-instantiation property the ELF-size
note relies on is preserved.

## Host tests now covering what needed the boot

`cargo test -p tmpfs-core` and `cargo test -p vfs-server-core` run in
well under a second; each case would previously have required a
~25-minute TCG boot (and most of them could not be produced at all —
they need a crafted wire frame or disk image).

### `tmpfs-core` (`crates/tmpfs-core/src/lib.rs`)

Refusal arms:

* `open_missing_name_is_not_found` — OPEN of a name never created.
* `delete_absent_name_is_not_found` — DELETE of an absent name, and the
  refused delete claims no slot.
* `stat_missing_name_is_not_found` — the metadata leg's own marker site.
* `interior_nul_name_is_malformed` — `a\0b` refused at the bound, ahead
  of the slot scan (A-V1-6), with a live `a` in the table.
* `create_empty_name_is_malformed`
* `declared_short_send_is_malformed` — a 4-word OPEN declaration.
* `write_past_the_file_cap_is_file_too_large` — fills the 8 KiB slice to
  the last whole block, then the typed per-file refusal.
* `write_with_bad_length_word_is_malformed` — len 0 and len > 40.
* `unowned_fd_is_bad_handle`
* `attribute_write_from_a_badged_caller_is_permission` — plus the
  boot-class grant that follows it.
* `unknown_attribute_bits_are_malformed`
* `unknown_op_is_typed_and_marked`
* `ninth_create_is_too_many_files_once_an_fd_is_free` — pins the arm's
  *ordering*: with 8 live fds (`D3_VFS_MAX_FDS` == the 8-file roster) a
  ninth CREATE answers `too-many-fds`; release one fd and the same CREATE
  answers `too-many-files`. Both orderings observed at once.
* `fd_exhaustion_is_too_many_fds` — an OPEN with every fd spent, then the
  same OPEN succeeding after one CLOSE.

Acceptance paths (the boot's `write`/`cat` cycle, without a boot):

* `write_then_cat_round_trip` — CREATE → WRITE ×2 → SEEK_END (12) →
  SEEK_SET (0) → READ stages `AABBCCDDEFGH`.
* `delete_invalidates_open_fds` — the stale fd is `bad-handle`, and a
  re-created slot cannot be aliased by it (generation bump).
* `ls_stages_a_row_per_live_file`
* `stat_reports_the_byte_length`

### `vfs-server-core` (`crates/vfs-server-core/src/lib.rs`)

* `open_missing_path_is_not_found`
* `write_path_ops_are_read_only` — CREATE, WRITE and DELETE each answer
  the typed `read-only` refusal (R-U-4): the arm the shell's
  `write blk:…` leg lands on.
* `interior_nul_name_is_malformed`
* `declared_short_send_is_malformed` — OPEN and READ shapes.
* `stat_missing_path_is_not_found`
* `unknown_op_is_typed`
* `ls_refuses_a_sentinel_name_word` — a mounted entry named `\x35`
  (`D3_OP_DONE`) refuses the listing with typed `io`
  (`wire-ambiguous-name`). Previously reachable only by hand-crafting a
  disk image.
* `ls_refuses_a_sentinel_length_word` — an entry whose `byte_len` is 53
  (`D3_OP_DONE`) refuses with typed `io` (`wire-ambiguous-len`).
* `ls_stages_the_root_row`
* `cat_reads_the_payload_off_the_mount` — OPEN → READ → the per-word
  `D3_OP_NEXT` pull to DONE, payload byte-identical, then CLOSE.
* `stat_reports_size_and_type`
* `seek_end_reports_the_length`
* `session_table_admission_is_bounded` — `D3_VFS_MAX_SESSIONS` admission,
  release frees exactly one slot.

Both cores also pin the length bound itself
(`the_length_bound_refuses_the_sentinel_set`: the two bare sentinels and
the lapse band refused, `53`/`55` refused as sentinels, ordinary sizes and
a masked-ERR-shaped word admitted).

## What the refactor could not make testable

The two door loops' *transport* still needs IPC: `recv_out`/`reply_one`,
the registry lookups, and the `OP_PROBE_DEATH` reap oracle live in the
binaries behind the `Door` trait (second pass, below, makes the loop body
itself testable). The `blk` provider transport
(`domain_read_range`/`domain_write_range`) is likewise IPC; what it feeds
— `BlockVfsTransport` — is already covered by `veridian-vfs-proto`'s suite
and by `tests/d1_image.rs`. The `blk` provider's admission rules are the
third pass, below.

## Verification (observed)

Host suites, from a neutral cwd (the repo-root `build-std` config makes an
in-tree host build fail with `E0152`; see `docs/l2-vfs-runtime-evidence.md`
for the invocation):

```
cargo test --manifest-path crates/tmpfs-core/Cargo.toml
  test result: ok. 19 passed; 0 failed; 0 ignored
cargo test --manifest-path crates/vfs-server-core/Cargo.toml
  test result: ok. 14 passed; 0 failed; 0 ignored
```

Target build + boot (the TCG path the split must not disturb):

```
[BUILD] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (20 members)
BUILD_ONLY_DONE tar_members=20
tmpfs      115736 bytes     vfs_server  64248 bytes
```

Boot capture `target/lane2/boot/serial-l2c.log` (session A of
`tools/run-userland-com1-socket.py`): 7 prompt markers, all six commands
injected, and the userland markers byte-identical to the pre-split run
(`target/lane2/boot/serial-l2.txt`):

```
[TMPFS] arena bytes=65536 files=8 cap=8192     (unchanged)
[VFS] VFS_DOMAIN_ARM slots=domain-service      (unchanged)
veridian> [SHELL] prompt up

vfs:  hello.txt 49 / about.txt 57 / multisector.bin 768 / scratch.bin 513
[SHELL] ls ns=vfs entries=4      [SHELL] ls ns=tmpfs entries=0
VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
[SHELL] cat name=hello.txt approx-bytes=56
wrote 8 bytes to tmp:hello.tmp   AABBCCDD
[SHELL] cat name=tmp:hello.tmp approx-bytes=8
cat: err not-found / [SHELL] cat err code=5 tag=not-found
```

Marker-by-marker old-vs-new counts are equal (1/1 for each of the five
scenario markers above), so the refactor changed no observed behaviour on
the boot path.

## Door loops (second pass): the state machine, host-tested

The loop body lived in each binary, so HELLO/CLOSE/no-session/
sessions-full and the reap oracle were still boot-only. It is now
`dispatch_one(door, ..)` in each core crate over a `Door` trait:

```rust
pub trait Door {
    fn exchange(&mut self, reply: Option<u64>, out: &mut [u64; 16]) -> u64;
    fn probe_dead(&mut self, tid: u64) -> bool;
    fn reaped(&mut self, tid: u64) {}            // journal hook
}
```

`tmpfs_core::dispatch_one<D: Door>(door, op, out)` and
`vfs_server_core::dispatch_one(client, door, op, out)`; each binary
implements `Door` with `recv_out`/`reply_one` + the registry
`OP_PROBE_DEATH` consult, and its `serve` is now `exchange` + one call.
The vfs reap's provider-side `client.close` stays inside the dispatch
(where it always was), so the trait needs no client.

New cases (5 per crate, 10 total):

* `hello_binds_a_session_and_acks`
* `op_before_hello_is_no_session` — unbound op is typed `no-session`;
  a declared-short HELLO is `malformed` before any bind
* `close_is_idempotent_and_releases_the_slot` (vfs: `... and closes
  provider handles` — the test reads the closed handle back and gets
  `InvalidFd`)
* `sessions_full_without_a_dead_oracle` — four binds, every holder
  probed, none dead, the fifth HELLO is the typed `sessions-full`
* `reap_hands_a_proven_dead_slot_back` (vfs: `... slot and its provider
  handles`) — the oracle proves tid 1 dead, its slot (and provider
  handle) is released and journalled, and the waiting HELLO binds

Total host cases now: **24 (tmpfs-core) + 19 (vfs-server-core)**.

## Third pass: the `virtio-blk` provider's admission rules

`virtio-blk-driver` was the last `E0152`-blocked provider. Its device,
vector queues and doors stay in the binary; the *verdicts* it passes on a
request's words move to `crates/virtio-blk-core` (lib `virtio_blk_core`,
dependency `veridian-shared` only, 12 host cases):

| helper | rule it owns | copies it replaced |
|---|---|---|
| `range_bytes(count)` | `1..=D3_MAX_SECTORS`, bound **before** the multiply, transfer must fit the stage | 6 (both doors' LOAD/STORE_RANGE, `check_range`) |
| `chunk_offset(off)` | `off.checked_add(D3_CHUNK_BYTES) <= STAGE_BYTES` (the F-39-2-B wrap class) | 2 (both doors' STORE_CHUNK) |
| `STAGE_BYTES` | the `2048` of the stage type and of every comparison | 7 literals |

No semantic change on the wire. Each call site keeps its own refusal
effect — a `mbx_reply_word(D3_OP_ERR)` + `continue` on the mailbox door,
a `D3_OP_ERR` arm value on the streaming door — and the tag string is
unchanged, so the `[D3] ERR op=… reason=oversized-range` COM1 marker text
cannot drift (`oversized_range_tag_is_unchanged`).

Behaviour pinned that the boot could not observe:

* **Unaligned chunk offsets are admissible.** The wire carries a byte
  offset and both arms index the stage directly; nothing requires word or
  chunk alignment. No boot frame ever sent an unaligned offset, so
  `chunk_offset_admits_unaligned_offsets` is the only place this is
  stated.
* **The stage is exactly one maximal transfer.** `D3_MAX_SECTORS × 512 ==
  STAGE_BYTES == 2048` — previously a comment plus three literals
  (`bounds_track_the_abi_constants`).
* **The stage is not a whole number of chunks.** A walk from zero covers
  it 42 times and leaves a 32-byte tail no whole chunk can start in
  (`chunk_walk_tiles_the_stage_without_overrunning_it`).
* **Both wrap classes.** `count >= 2^55` and `off` near `usize::MAX` are
  refused by the bound, not by a wrapped product/sum
  (`range_bytes_bounds_before_the_multiply`,
  `chunk_offset_rejects_wrapping_offsets`) — an overflow-checked build
  would panic there, a release build would admit the wrapped length.

### How much of the wire surface is now boot-free

Counted per named wire op per provider (`HELLO`, `CLOSE`, `NEXT`, `OPEN`,
`CREATE`, `READ`, `READ_BULK`, `WRITE`, `DELETE`, `LS`, `STAT`, `SEEK`,
`ATTR`, `unknown` = 14; the `blk` provider serves `HELLO`, `CLOSE`,
`LOAD_RANGE`, `NEXT`, `STORE_CHUNK`, `STORE_RANGE` = 6):

| provider | named ops | decision logic under `cargo test` | reply effects / device |
|---|---|---|---|
| `tmpfs` | 14 | 14 (12 serve arms + HELLO/CLOSE via `dispatch_one`) | boot |
| `vfs_server` | 14 | 14 | boot |
| `virtio-blk` | 6 | 3 (`LOAD_RANGE`, `STORE_RANGE`, `STORE_CHUNK` admission) | boot |

**28/28 of the two VFS providers' wire ops are host-tested end to end.**
Across all three providers 31/34 = 91% of the named op legs have their
decision logic under `cargo test`; the three that do not (`blk` `HELLO`,
`NEXT`, `CLOSE`) are session/stream bookkeeping with no pure predicate
worth extracting yet, and no arm's *effect* is host-tested for any of the
three providers — that needs the doorbell and the device.

## Verification, third pass (observed)

```
cargo test --manifest-path crates/virtio-blk-core/Cargo.toml
  test result: ok. 12 passed; 0 failed; 0 ignored
cargo test --manifest-path crates/tmpfs-core/Cargo.toml
  test result: ok. 24 passed; 0 failed; 0 ignored
cargo test --manifest-path crates/vfs-server-core/Cargo.toml
  test result: ok. 19 passed; 0 failed; 0 ignored
```

Target build (`crates/virtio-blk-driver` + both providers, the boot's own
feature sets):

```
BUILD_ONLY_DONE tar_members=20
[BUILD] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (20 members)
```

Boot capture `target/lane2/boot/serial-l2e.log`: 7 `veridian> ` prompts,
6/6 injected commands, and the `[SHELL]`/`[D3]`/`[VFS]`/`[TMPFS]` marker
multiset identical to the pre-third-pass run `serial-l2c.log` (43 distinct
marker lines; the only diffs are kernel-print interleaving, e.g.
`[loader] Spawning driver domain 'tmpfs.elf` landing mid-line):

```
[SHELL] cmd=ls            [SHELL] ls ns=vfs entries=4   [SHELL] ls ns=tmpfs entries=0
[SHELL] cmd=cat           VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
[SHELL] cmd=write         wrote 8 bytes to tmp:hello.tmp
[SHELL] cmd=cat           AABBCCDD   [SHELL] cat name=tmp:hello.tmp approx-bytes=8
[SHELL] cmd=cat           cat: err not-found
[SHELL] cmd=quit          [SHELL] parked
```

### One regression this cycle found (and fixed)

The warning prune that followed the first pass dropped `D3_OP_ACK` from
`vfs_server`'s `veridian_shared::d3_contract` import, and was committed
without the binary being compiled at all — the host suites build the
`*-core` libraries, not the members. The break surfaced only in a
20-minute image build: `error[E0425]: cannot find value `D3_OP_ACK` in
this scope` at `vfs_server/src/main.rs:232/287/627/805`. Restored in
`9d30076fc`.

**Correction to the first write-up.** It claimed the break was "invisible
to `cargo check` because the arm compiles out under the default feature
set". That is false, and it was re-tested: with `D3_OP_ACK` removed, a
plain `cargo check --release -p vfs_server --target x86_64-unknown-none`
reproduces all four errors in two seconds. The real lesson is duller —
nothing compiled the member between the edit and the image build. What was
missing was coverage, not feature-awareness, and that is what
`tools/check-manifest-features.sh` supplies.

## `tools/check-manifest-features.sh` — the compile gate the boot used to be

One command, every manifest member, in the configuration the image uses:

```
tools/check-manifest-features.sh --offline
[CHK] kernel                 check --release -p veridian-kernel --target x86_64-unknown-none \
                             --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,uart-claim-mirror
[CHK] init                   check --release -p init --target x86_64-unknown-none --features blk-conf-profile
[CHK] bootloader             check --release -p veridian-bootloader --target x86_64-unknown-uefi
[CHK] virtio_blk_driver      check --release -p virtio-blk-driver --target x86_64-unknown-none --features storage-d1
[CHK] vfs_server             check --release -p vfs_server --target x86_64-unknown-none
...
================ manifest feature check ================
  ok   kernel ... ok echo
  members checked: 20
RESULT: PASS -- every declared member compiles in its declared configuration
```

It reads `tools/manifest.py members` (the same roster the runner stages),
mirrors the runner's per-member `--features`, its `r01c2-runtime`
forwarding for `bootcheck`, and its UART-claim-mirror append for the
kernel. `cargo check`, so there is no linking: the link flags and the
image build stay with `tools/run-userland-tcg.sh`.

Fails loudly and by name — the `D3_OP_ACK` bug, re-introduced, observed:

```
$ tools/check-manifest-features.sh --offline ; echo $?
RESULT: FAIL -- 1 configuration(s) do not compile

---- vfs_server ----
  cargo check --release -p vfs_server --target x86_64-unknown-none --offline
  log: target/manifest-features/vfs_server.log
  error[E0425]: cannot find value `D3_OP_ACK` in this scope   (×4)
  error: could not compile `vfs_server` (bin "vfs_server") due to 4 previous errors
1
```

Observed timing on a warm tree: ~90 s for kernel + init + bootloader + 20
members. That is the gap between "host suites are green" and "an image can
be built", closed without booting anything.

`tools/check-all.sh` wraps it with the host suites, so a reviewer has one
command (observed: 1195 + 24 + 22 + 12 + 63 + 15 = 1331 host cases across six
crates, then the 20-member compile gate, `RESULT: PASS`). CI carries both:
`.github/workflows/host.yml` gained a `manifest-features` job and lists
`crates/tmpfs-core`, `crates/vfs-server-core` and `crates/virtio-blk-core` in
its `crate-tests` matrix.
