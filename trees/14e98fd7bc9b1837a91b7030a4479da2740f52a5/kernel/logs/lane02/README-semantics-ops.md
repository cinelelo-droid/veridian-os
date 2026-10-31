# Lane-02 evidence — filesystem semantics on the D3 wire

Scope: pin the real filesystem semantics the fixed-length D1 format
actually implements, end-to-end over the production path
(virtio-blk-driver → D3 wire → vfs_server → `BlockVfsTransport` →
block image), not a model. Five semantic answers, each byte-pinned:

1. **Write ceiling = declared `byte_len`, byte-exact.** A 513 B commit
   on a 512 B entry refuses `D3_OP_ERR` and lands *nothing* (the extent
   is still the create's zero-fill — readback verified byte-for-byte
   with an 0xFF overrun canary past the streamed 528). Exactly 512 B
   commits whole. There is no grow: the format has no length-mutation
   metadata.
2. **Reopen(WRITE) is write-in-place at offset 0 — never a truncate.**
   `WRITE|TRUNC`, `WRITE|APPEND`, `WRITE|CREATE` opens all refuse ERR at
   the format level, so no truncate path exists. A 32 B rewrite leaves
   `byte_len` at 512 and bytes [32..512) READABLE as the retained prior
   fill — verified position-exact (`b[i] = i ^ 0xA5`). "Stale tail" is
   inside the declared length, so it is legitimately readable content;
   nothing past `byte_len` can ever be exposed because the read path
   clamps at `byte_len`.
3. **Open-handle bound = `D1_MAX_OPEN_HANDLES` = 16.** Opens 1..16
   succeed, the 17th answers the clean ERR (not a crash, not a hang);
   closing one slot lets the next open succeed. (Client-side the FD
   table is 64 — the effective bound is the transport's 16.)
4. **Handles are independent streams.** Interleaved reads on two
   handles keep per-handle offsets (`r_a` second read serves [48..96),
   not [96..144)); two live write handles land in their own extents.
   The write stage is *global*: a commit that outruns staged coverage
   refuses (`staged 48 < len 96` → ERR, nothing lands — a stream
   switched mid-flight can never smear short bytes into the other
   handle's file), and the drained stage takes the next stream whole.
5. **DELETE refuses while a handle is live.** `delete_entry` answers
   Busy → ERR; the open handle still reads the entry's live bytes
   consistently (iso_a head + retained fill tail, position-exact);
   after close, the delete succeeds and LIST is back at the image's
   four entries.

## Driver phase (crates/virtio-blk-driver/src/main.rs, mod d3b)

`semantics_ops(vfs_ep)` runs after `created_persistence` as the
storage-d1 chain's last phase and dispatches five `#[inline(never)]`
sub-phases: `semantics_boundary`, `semantics_reopen`,
`semantics_handle_bound`, `semantics_isolation`,
`semantics_delete_busy`. Each carries only its own staging/readback
buffers (one reused `work[560]` plus ≤144 B of slice targets) — see
"Bug found" below for why the split matters.

New helper `vfs_write_commit` sends the `[D3_VFS_WRITE, handle, len]`
commit alone so phases can separate "the stream staged fine" from "the
commit refused" (the `send_wchunks`/`vfs_write_file` pair stays).

New ordered markers appended at the END of the storage-d2 list in
tools/ci-boot-smoke.ps1 (the existing 37-marker chain is byte-identical,
verified in the diff — the only prior-line change is a trailing comma):

- `[D3] client write-boundary: PASS len512=done len513=err`
- `[D3] client reopen-write: PASS bytes=512 tail=kept`
- `[D3] client handle-bound: PASS max=16 refill=ok`
- `[D3] client stream-isolation: PASS files=2 gate=err`
- `[D3] client delete-busy: PASS open=err closed=ok`

## Host coverage (kernel/tests/r01a-host/src/d3_mount_chain.rs)

Ten new tests (46 → 56), all driving the production
`BlockVfsTransport` over the shared in-memory `HostImage` (a fresh
`BlockVfsTransport::new` per mount — the real sector-0 re-probe), plus
wire-shape mirrors:

- `write_past_declared_byte_len_refuses_byte_exact` — 513-on-512
  refuses and lands nothing; exactly 512 commits; STAT still 512.
- `reopen_for_write_is_in_place_the_declared_tail_is_retained` —
  shorter rewrite keeps the prior tail readable, position-exact.
- `open_flag_bits_are_format_level_rejections` — WRITE|TRUNC /
  WRITE|APPEND / WRITE|CREATE opens all refuse `ReadOnly` on the real
  transport, for existing AND created entries alike.
- `the_handle_table_pins_at_sixteen_and_close_frees_the_slot` —
  16 open, 17th ERR (`TooManyOpenFiles`), close + refill succeeds.
- `interleaved_reads_on_two_handles_keep_independent_offsets` — the
  sharp pin: `hello.txt` is 49 B, so handle B's second 48 B read must
  return exactly 1 byte then EOF; a shared offset would answer 0 or 48.
- `writes_through_two_handles_land_in_their_own_extents` — interleaved
  staged writes commit per-handle; both extents byte-verified.
- `delete_with_live_handle_refuses_and_the_handle_stays_consistent` —
  Busy refusal, live readback still correct, post-close delete works.
- `delete_reindexes_handles_on_later_entries` — deletion compacts and
  live handles on later entries keep resolving.
- `serve_open_decodes_the_flags_word_only_at_full_length` — truncated
  OPEN fails the length gate; the flags word masks to 0x03FF (so
  `DIRECTORY` = 0x0400 is unreachable over the wire).
- `serve_write_commit_maps_every_refusal_to_err` — every commit
  refusal maps to ERR, never a partial land.
- plus the existing wire-shape gates covering WCHUNK/CLOSE/DONE/ACK.

## Verification

- `cargo check -p virtio-blk-driver --features storage-d1 --target
  x86_64-unknown-none` — clean (one pre-existing dead-code warning on
  unrelated driver methods).
- `cargo check -p vfs_server --target x86_64-unknown-none` — clean.
- `cargo +stable test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --release d3_mount_chain` —
  **56 passed, 0 failed** (transcript: `host-d3-mount-chain-semantics.txt`).
- `tools/ci-boot-smoke.ps1 -Profile storage-d2` — **PASS, all 42
  ordered markers** (37 prior + 5 new; transcript:
  `storage-d2-semantics-gate.txt`, serial excerpt:
  `semantics-ops.serial-excerpt.txt`). New markers observed at
  t≈28.7 s … 34.8 s after the persisted-recreate marker — causal order
  preserved.
- Checks transcript: `cargo-check-semantics.txt`.

## Bug found (test-side, caught by the gate)

The first `semantics_ops` draft held ~4.4 KiB of staging/readback/ truth
buffers in ONE frame (`over[513]` + `extent[560]`×3 + `fill[512]` +
`sextent[560]`×2 + `handles` + …). Auto-provisioned ring-3 thread
stacks are a single page plus a guard page (kernel/src/syscall/mod.rs
`SYS_TCB_CONFIGURE` stack path), so the deepest call inside the phase
faulted: `vector=14 fault_addr=0x7ffffffebfe8` — the guard page below
the stack. The gate caught it at marker 37/42 with no driver output.
Fix: split into the five sub-phase functions above and reuse a single
`work[560]` buffer; peak frame ≈ 1 KiB, chain overhead ≈ 0.7 KiB — well
inside the 4 KiB budget. `#[inline(never)]` keeps release/LTO builds
from re-merging the frames.

Two host-test expectation bugs were also fixed during bring-up (test
bugs, not product bugs): the seeded `HostImage` fills extents with tag
bytes, so `hello.txt` readback must assert 0x11 bytes/offset-EOF
behavior rather than literal content; and `DIRECTORY` (0x0400) sits
above the wire's 0x03FF flags mask so it can never be requested over
the wire — asserted accordingly.

## Production bugs found: none

All five semantics are intentional fixed-length-format behavior. The
only noteworthy design surface: a reopened shorter write leaves the
old tail readable — but that is correct here because `byte_len` never
shrinks, so those bytes are still *inside* the file, and reads can
never expose bytes beyond `byte_len`.
