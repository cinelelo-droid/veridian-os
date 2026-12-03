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

The two door loops (`serve`) still need IPC: `recv_out`/`reply_one`, the
registry lookups, and the `OP_PROBE_DEATH` reap oracle. They stay in the
binaries, pinned by the boot. The `blk` provider transport
(`domain_read_range`/`domain_write_range`) is likewise IPC; what it feeds
— `BlockVfsTransport` — is already covered by `veridian-vfs-proto`'s suite
and by `tests/d1_image.rs`.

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
