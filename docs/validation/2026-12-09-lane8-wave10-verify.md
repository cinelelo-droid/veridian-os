# Lane 8 Wave-10 verification — integrated tip `57765c2ca`

Fresh verification (this lane changed no Wave-10 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify10` from `57765c2ca` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify9` at `362ca704b`, checked out to the new
branch from `57765c2ca`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`.

Scope: the four Wave-10 changes named in the lane task over base
`feece76d7` — Lane 3 EDIT-before-THREADS funnel (commit `7486174dc`,
merge `31c997dd6`, integration pin updates `9af82df72`), Lane 7
kv-cache test suite + fixes (commit `8ee13827c`, merge
`c9844f0f1`), Lane 2 server reply-validate parity (commits
`d49ce2067`, `d40dfdb24`, merge `26a9602fc`), and Lane 1 codec-native
second path (commit `321f4e315`, merge `9baaa94b7`). New machine
pins live in `kernel/tests/r01a-host/src/lane8_wave10_pins.rs`
(12 tests), registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) EDIT-before-THREADS funnel (proc9) | **APPROVE** |
| (2) kv-cache fixes + 78 tests (sec8) | **APPROVE** |
| (3) Server reply-validate parity (vfs8) | **APPROVE** |
| (4) Two-path codec, trailer deleted (shell8) | **APPROVE** |

No production defect found in any target; no production edits made.
Two test-only defects in this lane's own pins were found on first
run and fixed (a window end-anchor that does not exist after
`new_internal`, and `//!` doc markers breaking multi-line phrase
matching); production code was not touched. Rerun: 12/12 pass.

## (1) EDIT-before-THREADS funnel — APPROVE

The accessor `with_page_table_edit_locked` is the ONLY new take of
the private edit lock and stays crate-private
(`kernel/src/mm/vmm.rs:229-232`: `pub(crate) fn`, single
`PAGE_TABLE_EDIT_LOCK.lock()`). Exactly three takes exist —
`map_page` (`vmm.rs:506`), `unmap_page` (`vmm.rs:566`), and the
accessor (`vmm.rs:230`) — verified by count and by the pre-wave
tree (two takes at `feece76d7`). No try-lock path exists.

Funnel order is admission -> EDIT -> THREADS with inspect+commit
inside the edit closure
(`kernel/src/sched/scheduler.rs:3213` admission begin, `:3227`
accessor, `:3228` `THREADS[thread_idx].lock()`, `:3251-3252`
`inspect_page` re-walk, `:3300-3312` first commit assignment and
field writes). A single hoisted `vspace_thread_admission_end`
(`scheduler.rs:3316`) balances the begin: every in-closure
`return Err(...)` returns from the closure into `result`, then
flows through the one end call after the guard drops; tracing
runs only on success after the end. Begin failure returns before
any end, which is correct.

No EDIT -> CORE/CAP/VMM edge is added: the funnel window
(`scheduler.rs:3227-3315`) contains exactly one `.lock()` (the
target THREADS slot). The callees inside are lock-free —
`inspect_page` is raw table reads (`vmm.rs:638`), the spawn
helpers are pure (`spawn.rs:280`, `:309`, `:325`), and
`set_cspace` is a plain field write (`tcb.rs:418`). The closure
calls no map/unmap funnel, so the non-reentrant edit lock is
never re-entered.

Spawn docs' closed-window claim is accurate for the funnel-editor
class (`kernel/src/sched/spawn.rs:122-139`): holding EDIT across
inspect+commit excludes `map_page`/`unmap_page` editors (the same
lock) between the read and the first commit assignment; bypass
editors map kernel VAs only and destroy stays excluded by
admission; arm walks remain lock-free but the funnel re-walk then
refuses fail-closed with zero identity change. The proc8 STOPPED
text ("window remains open", "No accessor was added") is gone.

Pinned by `lane8_wave10_funnel_order_hoisted_admission_end_pin`,
`lane8_wave10_edit_accessor_only_new_take_pin`, and
`lane8_wave10_spawn_closed_window_doc_pin`; the wave-9 AB-BA pins
(updated by integration `9af82df72`) pass unchanged in the
`lane8_` filter.

## (2) kv-cache fixes — APPROVE

Each of the four production fixes verified independently at its
cited site:

- `multi.rs` per-token multiply: `new_internal` now computes
  `per_token_len` with chained `checked_mul` ->
  `MemoryPlanOverflow` (`crates/microtensor-kv-cache/src/multi.rs:136-141`),
  before any buffer use. The residual unchecked `per_token_len()`
  helper (`multi.rs:428-430`) is unreachable-overflow: it reads a
  config already gated by the checked construction.
- `layout.rs` offset/vector_range: strides, parts, and sums are
  all `checked_mul`/`checked_add` -> `OffsetOverflow`
  (`layout.rs:65-89`), and `vector_range` end is
  `checked_add(head_dim)` (`layout.rs:100-102`). Reachable via
  forged pub-field `KvLayout` bypassing `new` — refusal, never
  panic/wrap.
- `planner.rs` KiB/MiB helpers: both plan types saturate —
  `saturating_add(1023)` and `saturating_add(1024*1024-1)` at
  `planner.rs:98`, `:102`, `:279`, `:283`; no unchecked
  `total_bytes + ...` remains.
- `multi.rs` fork: the full-source mid-block-head guard
  (`prefix_tokens > 0 && src_is_full && src_head % block_size != 0`
  -> `PrefixLengthNotBlockAligned`, `multi.rs:358-360`) sits
  BEFORE the validation pass (`:362`), the mutation pass
  (`:383`), and the target activation (`:400`), so refusal is
  transactional — target unchanged. The `prefix_tokens > 0`
  conjunct keeps the zero-length fork accepted.

The 78 tests are real, not vacuous — spot-read bodies:
`layout_forged_huge_shape_offset_no_panic` (`tests.rs:215`,
two forged shapes, exact `OffsetOverflow`, in-range corner
computes 0), `multi_new_overflow_shape_no_panic`
(`tests.rs:1336`, asserts `validate()` passes first, then both
overflow stages refuse `MemoryPlanOverflow`),
`plan_total_kib_mib_huge_no_overflow` (`tests.rs:467`, asserts
`total_bytes` past both overflow thresholds, exact saturated
quotients), `multiseq_plan_total_kib_mib_huge_no_overflow`
(`tests.rs:626`, same through a valid config), and
`multi_fork_from_sliding_full_source_midblock_head_refused`
(`tests.rs:2302`, exact error, target still inactive, refcounts
unchanged, invariants hold, zero-length fork then accepted).
Suite count is exactly 78 `#[test]`s, registered under
`#[cfg(test)] mod tests;` (`lib.rs`). The dependent `llm_agent`
still checks clean (see Gates).

Pinned by `lane8_wave10_kv_overflow_sites_pin`,
`lane8_wave10_kv_fork_guard_transactional_pin`, and
`lane8_wave10_kv_test_suite_real_pin`.

## (3) Server parity — APPROVE

18 success ops validate before returning: 19 `rsp.validate()`
gates (grep count over `crates/veridian-vfs-core/src/server.rs`)
cover the 12 plain ops plus readdir's two shapes (entry `:4390`,
EOF `:4416`) and the 6 delivery ops (`:5142`, `:5174`, `:5203`,
`:5243`, `:5274`, `:5304`). Each gate downgrades to the op's
`mk_err_*` carrying the validate error; no bare success `rsp`
returns ahead of its gate. Producing-side field bounds mirror
wave-9: open INVALID-handle refusal (`server.rs:4062`), read
overrun `bytes > dest.len()` (`:4171`), write overrun
(`:4226`), seek negative after the `u64 as i64` cast (`:4268-4272`).
Readdir keeps walker-owns-names: `validate()` bounds structure
only, EOF routes through `validate_eof` dispatch (`:4414-4418`).

All 18 `mk_err_*` helpers (12 plain + 6 delivery) build headers
via `checked_err_header` (`server.rs:4920-4932`): header
`validate()` gate with `InternalError` fallback — 18 gate calls,
and the only two direct `VfsReplyHeader::err(` constructions in
the file are the gate's own try + fallback pair. Error bodies
stay zeroed by construction, preserving the wire error shape
(payload 0) the client expects; the gate is header-only for plain
ops because typed `validate()` encodes the success payload shape
(documented at `server.rs:4912-4919`).

Block layer: `send_observe_handle_move` now zeroes
`delivery_id`/`source_handle` in its Unsupported error reply
(`crates/veridian-vfs-core/src/block_transport.rs:680-687`),
matching every other delivery error reply (offer `:641`, claim
`:652-656`); no delivery error body echoes request ids. Server
delivery error shapes are likewise zeroed (`mk_err_offer_handle`
`delivery_id: 0` at `server.rs:5325`, claim INVALID + reserved
zero `:5341-5345`, observe zeroed `:5376-5377`), and the block
crate tests re-run in the vfs-core gate below pin full typed
`validate()` acceptance incl. max-length name and EOF shape.

Pinned by `lane8_wave10_server_validate_before_return_pin`,
`lane8_wave10_server_checked_err_header_gate_pin`, and
`lane8_wave10_block_observe_zeroing_pin`.

## (4) Two-path codec — APPROVE

The v1 golden pin is genuine: hand-built literals from the
documented layout, never via the encoder (`wire_codec.rs:721-752`
in-crate; independently rebuilt in this lane's pin with different
field values — pid 7, aux0 99, path `/g`). Both directions hold:
the encoder reproduces the golden bytes exactly and the decoder
accepts them with `second_path == None`. Magic constants pin to
their documented values (`WIRE_MAGIC == 0x3153_4656` "VFS1",
`WIRE_SECOND_PATH_MAGIC == 0x3553_4656` "VFS5",
`wire_codec.rs:93`, `:101`).

Discriminating frame_count logic (`wire_codec.rs:339-393`):
`frame_count_for_path_len` derives the single-path count from
`path_len` alone; `wire_frames == single` decodes v1 (exact
length + zero padding), `wire_frames < single` refuses
`InvalidMessageSize`, and any excess must be exactly one
second-path section — magic, `second_len` cap, section
frame_count agreement, whole-message sum agreement, exact length,
reserved-zero, and padding-zero are all checked before slicing.
Hostile lengths (over-cap, disagreeing counts, consistent-but-
short, lying v1 count, garbage section header, every truncation)
are pinned in-crate (`wire_codec.rs:797-895`) and functionally
re-pinned here for the lying-count, short-count, over-cap, and
truncation cases.

The extension trailer is fully gone: repo grep for
`WIRE_RENAME_EXT_MAGIC`, `rename_ext_encoded_len`,
`decode_rename_ext`, and `ext_new_path` (excluding `.git` and
`target`) returns zero matches. The transport Rename path now
rides the codec (`wire_transport.rs:774`
`encode_request_two_path(...)`), and `frame_count_for_two_path`
(`wire_codec.rs:180-185`) gives 130 frames at max/max paths.

Pinned by `lane8_wave10_codec_v1_golden_pin`,
`lane8_wave10_codec_frame_count_discrimination_pin`, and
`lane8_wave10_ext_trailer_gone_pin`.

## Gates (exact commands, observed results)

All commands from `/tmp`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`--manifest-path` into this worktree; r01a-host runs also used
`RUST_MIN_STACK=67108864`. Filtered r01a only (Lane 9 owns the
full matrix); no QEMU.

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml lane8_wave10`
  — **12 passed, 0 failed** (first run 10/12; two pin defects
  fixed test-only, rerun 12/12).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml lane8_`
  — **83 passed, 0 failed** (71 pre-existing lane8 pins + 12 new;
  1504 filtered out).
- `cargo test --manifest-path …/crates/microtensor-kv-cache/Cargo.toml`
  — **78 passed, 0 failed** (baseline 78; delta 0).
- `cargo test --manifest-path …/crates/veridian-vfs-core/Cargo.toml`
  — **1315 passed, 0 failed**, +1 doctest. The lane ENV stated
  baseline 1311 on `57765c2ca`; observed on this branch's
  unmodified crate code is 1315 (delta +4 vs the stated
  baseline — the observed count is authoritative for `57765c2ca`).
- `cargo check --manifest-path …/llm_agent/Cargo.toml`
  — **passes** (4 pre-existing dead-code warnings in
  `llm_agent/src/microtensor.rs`, unrelated to kv-cache).

Totals vs baselines: r01a-host collected 1575 at base
(1556 passed / 19 ignored per ENV; filtered run corroborates
71 + 1504 = 1575) and 1587 with the 12 new pins (full run not
executed per filtered-only instruction; expected
1568 passed / 19 ignored). kv-cache 78 = baseline.
vfs-core 1315 observed vs 1311 stated (+4, see above).
