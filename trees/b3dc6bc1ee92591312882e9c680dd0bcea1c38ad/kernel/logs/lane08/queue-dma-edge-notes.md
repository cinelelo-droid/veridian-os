# Lane-08: VirtIO queue + DMA window stress/edge coverage

Host-test additions in `kernel/tests/r01a-host/src/virtio_queue_dma_edge.rs`
(registered in `lib.rs` next to `virtio_dma_unmap`). 22 tests.

## Coverage map

- (a) Descriptor-chain edges (`parse_descriptor_chain`):
  - 0-len descriptor: parses (1 desc, 0 bytes); mid-chain 0-len links
    preserve order/accounting; 0-len WRITE still latches the
    read->write direction rule; 0-len outer INDIRECT -> `IndirectLengthZero`;
    0-len chain commits with `writable_capacity == 0` (`complete(0)` ok,
    `complete(1)` -> `UsedLenExceedsWritable{capacity:0}`; non-empty I/O
    -> `EmptyDescriptor`, empty I/O ok).
  - max chain: all 8 descriptors of a q=8 queue traversed from head 5
    (5->6->7->0->1->2->3->4) — legal wrap around the descriptor table;
    all-0-len 8-desc chain parses (limits count descriptors, not bytes);
    work/byte limit boundaries (`WorkLimit{4}`, `ByteLimit{39}`,
    `InvalidLimits` on every bad bound).
  - wrap-around at queue size: revisiting a wrapped index is
    `DirectCycle` (not `WorkLimit`); `next == qsz` / `head == qsz` ->
    `NextOutOfBounds` / `HeadOutOfBounds`; `addr+len` u64 wrap ->
    `PayloadOverflow`; indirect-table cycle -> `IndirectCycle`.
  - avail overrun boundary: `pending == q` acquires, `pending == q+1` ->
    `AvailOverrun`.
- (c) Used-ring wrap:
  - slot wrap at queue size: 6 completions on q=4, distinct heads/lens —
    elements land at `idx % q`, `used.idx` counts monotonically;
  - u16 wrap: 65538 acquire/complete cycles — `next_used`, `next_avail`
    and guest `used.idx` wrap 0xFFFF -> 0, slots still land correctly;
  - `need_event`/`pending_avail` pure-function wrap seams pinned.
- (b) Map/unmap overlap contract:
  - `record_window`: double-map refused (`OrderingViolation`) for
    overlapping, disjoint, and identical second windows; first record
    never clobbered;
  - `unmap_window_exact` gate rejects partial overlaps (start-inside /
    end-inside / superset / adjacent-touching / prefix subrange);
  - `retire_window` intersect semantics: nonzero partial overlap retires,
    touching boundaries do not;
  - `authorize_range` overlapping add -> `AuthorityRangeOverlap`;
  - queue-gate ring extent u64 overflow -> `NotAuthorized(RangeOverflow)`.
- (d) Live-window vs post-retire ordering: gate `Ok` leaves the record
    live (second map still refused); only post-commit `retire_window`
    frees the slot; re-map after retire succeeds; the retired window no
    longer matches the gate.

## Bugs found and fixed (kernel/src/virtio/handoff.rs)

1. `record_window` admitted window shapes `retire_window` can never
   retire: `len == 0` records (`iova < window_end` never holds for an
   empty window) and `iova+len`/`hpa+len` overflow (`window_end` is
   `None`). Consequence: the exact-match `SYS_VIRTIO_DMA_UNMAP` arm would
   keep returning 0 while the record stayed wedged in the
   single-live-window slot, blocking all later maps — a silent lie of the
   kind the lane-08 closeout removed. Fix: reject at record time —
   `EmptyDescriptor` for `len == 0`, `RangeOverflow` for either end
   overflowing. Regression pin: `record_window_rejects_unretirable_shapes`.
2. `retire_window(handle, x, 0)` with `x` strictly inside the live
   window returned `true` and cleared the record — the half-open overlap
   test treats a zero-length point inside the window as "overlapping".
   An empty unmap range overlaps nothing. Fix: `len == 0` -> `false`.
   Regression pin: `retire_window_overlap_and_empty_unmap_semantics`.

## Evidence

`cd / && RUST_MIN_STACK=16777216 cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --no-fail-fast --
--test-threads=1`

- `virtio_queue_dma_edge` filter: 22 passed / 0 failed.
- Full suite: 1506 passed / 0 failed / 19 ignored (baseline 1484 + 22 new);
  19 doctests pass.
