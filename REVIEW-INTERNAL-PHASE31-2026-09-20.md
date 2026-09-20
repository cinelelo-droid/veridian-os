# REVIEW-INTERNAL-PHASE31 — 2026-09-20 — 31-rev (P31-R10 exit gate)

Internal adversarial + fidelity review of Phase 31 (paravirtual
transport) on `hoplite/parion-f1e092d0` @ `0187b18` (all lanes merged),
base `d58a0ac`. Read-only review — findings only, no fixes. 24.7 /
30-rev precedent shape.

## Verdict: **REVISE** — 0 critical / 2 major / 6 minor / 6 notes

Both majors live in `vmm_smoke/src/virtio/vsock.rs` (the 31.4 model)
and are reachable on spec-legal, negotiated input — the dormant-compiled
model affirmatively offers `VIRTIO_F_INDIRECT_DESC` (in
`TRANSPORT_FEATURES`, pci.rs:215) and its pins negotiate it
(r31_4.rs:155 et al.), but no vsock consumer honors the engine's
indirect scratch shape, and a saturated internal FIFO wedges a popped
chain without `NEEDS_RESET`. K leg 31-K2 would trip M-31-1 on the first
real Linux `AF_VSOCK` packet. Everything else audited honest: ledger
claims match evidence classes, K legs recorded-pending never claimed,
all five 31-rev attention items rule accept-as-documented, the grep
gate is clean, and the two cargo checks + 1940/0/19 host suite + 13/0
blk-conf suite re-verified locally at `0187b18`.

## Evidence base re-verified (this review, at 0187b18)

- Host suite: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml` → **1940 passed /
  0 failed / 19 ignored + 19 doctests** — matches the 31.9 ledger claim.
- `cargo test --manifest-path conformance/blk/Cargo.toml` → **13/0**.
- `conformance/blk/expected/native-tcg.txt` — 28 PASS rows, summary
  `pass=28 fail=0`; `device-err-recovery` re-pinned PASS with the
  r30-5 FAIL preserved in `kernel/logs/r30-5/intremap-*/` (honest
  before/after).
- `kernel/logs/r31-8/r31-8-tcg.log` — committed, carries the claimed
  markers (`window frames=974`, `intervals=2`, overlap refused,
  teardown masks `0x0`, `[A3] process exit`).
- `kernel/logs/r31-k/NOTES.md` — every leg K-pending labeled,
  executable-shaped, "Nothing in this file is evidence"; r30-k legs
  carried verbatim with per-leg 31.9 deltas.
- `git diff d58a0ac..0187b18 --stat` — every touched file inside a
  lane's declared scope (incl. the 31.9 hygiene absorbs and the
  docs/ring0 status-tail appends — additive tails only, normative rows
  untouched).

## Findings

### Major

**M-31-1 — vsock model negotiates `VIRTIO_F_INDIRECT_DESC` but no
consumer honors the indirect scratch shape — spec-legal chains wedge
or corrupt.**
`vmm_smoke/src/virtio/vsock.rs` `on_tx_chain` (1278–1383),
`on_rx_chain`/`on_ev_chain` (1190–1254), `park_buf` (1099),
`gather_read` (1028), `scatter_write` (1011) — none inspect
`ValidatedDesc.table`.
The queue engine pushes the indirect outer shell into scratch as
`table: TableKind::Direct` (`queue.rs` `walk_indirect`, ~846/898) and
the table entries as `TableKind::Indirect`; the device accepts the
feature (`pci.rs:1092`, `features.indirect`) and `TRANSPORT_FEATURES`
offers it on every device (pci.rs:215).
- TX: a canonical indirect chain (`[INDIRECT shell] → table`) has the
  shell's `addr` = table GPA, `len` = table bytes. `gather_read` fills
  the 44-byte header from the descriptor table itself → deterministic
  named error (`ShortPacket`/`LenMismatch`/`*Cid`/`BadOp`…) +
  `NEEDS_RESET` on a legal negotiated chain. A real Linux
  `virtio_vsock` TX (virtqueue indirect for multi-sg packets) hits
  this immediately.
- RX/event: an indirect buffer post's shell lacks `WRITE` →
  `RxDescNotWritable` + `NEEDS_RESET` on a legal posting. If a driver
  sets `WRITE` on the shell (spec does not forbid it), the table parks
  as a data buffer and `scatter_write` writes packet bytes over the
  guest's own descriptor table — guest-visible corruption.
- Corrective shape: mark the shell distinctly (e.g. an `is_shell` bit
  on `ValidatedDesc`, or have `walk_indirect` push it as its own
  `TableKind`), consume only `Indirect` descs when any exist; add
  r31_4 pins — indirect TX packet, indirect RX/event buffer posts.
  (Console already filters shells — but over-filters: m-31-3.)

**M-31-2 — `CtrlBackpressure` propagates as a bare `Err` (no
`NEEDS_RESET`), leaving a consumed-never-completed TX chain — a silent
queue wedge on non-malicious input.**
`vsock.rs` `emit_hdr`/`emit_rst` (989–1007), `sync_conns`
(1707/1713/1730/1746), `flush` (1566+): `self.pending.push(..)?`
returns `Err(VsockError::CtrlBackpressure)` WITHOUT `self.fail(..)` —
inconsistent with `on_conn_pkt`'s identical error, which does `fail()`
(1464/1480/1501/1521/1529/1538). Path: `dispatch` dead-tuple arm calls
`emit_rst` (1412) → `on_tx_chain`'s `self.dispatch(&hdr, ep)?` (1381)
propagates before `complete_irq` (1382) → the chain was popped by
`pop_avail` (`last_avail` advanced) but never lands in the used ring;
the device stays clean, so the guest waits forever and the driver has
no recovery signal. Reachable: zero RX buffers posted + 17 packets
naming dead tuples (pend FIFO = `MAX_PENDING` 16).
- Corrective shape (any one): `fail()` it for consistent disposition;
  or drop the dead-tuple RST (it is a courtesy packet) and complete
  the chain; or gate `pop` on pending-FIFO headroom. Add a pin:
  pend-saturation then recovery.

### Minor

**m-31-3 — console `data_descs` drops every `Direct` entry when any
`Indirect` exists — legal mixed chains lose real descriptors.**
`vmm_smoke/src/virtio/console.rs` 497–509: `has_indirect &&
d.table == Direct → None`. On a spec-legal mixed chain `[direct data
d0 NEXT→ indirect shell]`, d0 is dropped: TX under-sends (bytes never
emitted, `used.len` short), and on RX d0's `writable` gate is skipped
(missed `RxDescNotWritable`) and its buffer never filled. Corrective:
drop only the shell descriptor (identify it at push time — see
M-31-1's `ValidatedDesc` marking), keep preceding `Direct` data descs.

**m-31-4 — vsock credit arithmetic uses u64-widened subtraction on
wrapping u32 spec counters.**
`vsock.rs` `our_credit` (539–542): `u64(peer_tx_cnt) - u64(fwd_cnt)`
underflows when `peer_tx_cnt` has wrapped below `fwd_cnt` (a legal
state once ~4 GiB has crossed a conn — the u32 counters are spec and
wrap by design) → panic under debug overflow checks / giant `inflight`
→ saturating window → spurious `CreditExceeded` + `NEEDS_RESET` in
release (the 1490 compare shares the shape). Corrective: u32
`wrapping_sub` semantics (`peer_tx_cnt.wrapping_sub(fwd_cnt)`), ditto
the `peer_credit`/`tx_cnt` arm (535 — clamped by `min`, benign but
equally non-modular).

**m-31-5 — stale `Pending::Data(slot)` marker head-of-line wedges the
outbound FIFO when its conn slot is freed and reused.**
`vsock.rs` 1594–1620 + `sync_conns` 1689–1715: a `Data(i)` marker
pushed for a conn that later dies (rst/drop) survives in the FIFO
(`has_data(i)` also blocks re-push); the slot is reused by a fresh
conn with empty `tx` → `n == 0` → `break` — every entry behind it
(SHUTDOWNs, CREDIT_UPDATEs, RSTs for other conns) stalls until the
reusing conn stages data or dies. Self-resolving but unbounded-time;
a dead-slot marker could instead be dropped at free time or skipped
(not `break`) when the conn has nothing staged.

**m-31-6 — 31.7's T-class claim commits no raw TCG iteration logs —
deviation from the phase's own evidence convention.**
Sidecar `kernel/logs/solo-integration/r31-7-blkfix.cmd.txt` honestly
narrates the 6/6 ARBVCP iterations (incl. the iter-2 reconcile-after-
notify failure it caught and fixed), and `expected/native-tcg.txt` is
re-pinned to observed — but `git ls-files` shows no committed
`kernel/logs/r31-7/` artifacts, where the 30.5 precedent force-added
`kernel/logs/r30-5/intremap-{0,1}/logs/*.log` + per-run tables and
31.8 committed `r31-8-tcg.log`. The claim is plausible and
self-disclosed; it is just not independently re-checkable from the
tree (`*.log` is gitignored — absence ≠ absence of runs). Corrective:
keep force-adding the raw iteration logs per lane.

**m-31-7 — committed diff3 merge-conflict base marker inside the
ledger table.** `PLAN-PHASE31.md:277` carries a literal
`||||||| parent of b153deb (phase31 31.7: …)` row — introduced by
`cdc7b51` (verified via `git show cdc7b51 -- PLAN-PHASE31.md` and
`git blame`). Cosmetic but committed inside the phase's own ledger.

**m-31-8 — RX/event chains longer than `MAX_BUF_DESCS` (8) are
completed `len=0` forever — a repost livelock on legal input.**
`vsock.rs` `park_buf` 1099–1117 + the 1214/1249 empty-completion arms:
`qsize` may be up to `VSOCK_QMAX` 128 and a driver may legally chain
>8 descs (or a modest indirect chain — shell+entries counts against
`chain.len`); such chains are never parked, get an honest empty
completion, and the guest reposts the same shape forever. Bounded-
memory design is fine; the surface wants a named error or a pinned
documented bound.

### Notes (ruled / observed / adjacent)

- **n-31-1..5 — the 31-rev attention list rules.** (i) Doorbell not
  status-gated (post-`NEEDS_RESET` doorbells still service live
  queues): **accept-as-documented** — the model is pure mechanism, the
  VMM dispatcher owns gating; record the dispatcher-side expectation
  in the K-leg notes. (ii) FOK|DOK combined write latches
  `features_ok_accepted` before the DOK ordering check fails:
  **accept-as-documented** — ordered partial commit, device lands
  `NEEDS_RESET` anyway, no usable skew. (iii) MSI-X BAR3 unassigned →
  table read at GPA 0 → `Inject{0,0}`: **accept-as-documented** —
  injection sanity is the door's; model records the literal read.
  (iv) `driver_features_beyond` sticky until reset:
  **accept-as-documented** — conservative-correct (a tainted
  negotiation survives until reset; the FOK check consumes it).
  (v) 31.3's RX-doorbell consume-on-post note (chain=None while input
  stays staged): **accept-as-documented** — correct consume-on-post
  semantics.
- **n-31-6 — `STORE_CHUNK` bounds check is overflow-fragile
  (pre-existing, adjacent surface).** `crates/virtio-blk-driver/
  src/main.rs` door loop: `off + D3_CHUNK_BYTES > 2048` on a caller
  u64→usize `off` wraps past the guard for `off > usize::MAX − 56`,
  then `stage[off..]` panics → provider wedge on one crafted word.
  Present identically at phase base `d58a0ac` — not a phase
  regression; flagged as a door surface no hostile pin covers.
- **n-31-7 — blk driver Notify-failure ghost avail entry.** On
  `virtio_notify` failure the request is already published;
  `request_failed` restores + reconciles but the avail entry can still
  complete under the next request's chain — benign by construction
  (shared single chain ⇒ identical params; `reconcile_used` keeps the
  consumed cursor coherent). No defect.
- **n-31-8 — `VsockOutcome.injects` truncation at `MAX_FX` 16** —
  bounded counters are `saturating_add`ed; the ISR bit still latches.
  Acceptable bound.
- **n-31-9 — avail.idx u16 full-wrap blindness** — spec-inherent
  (2^16 posts indistinguishable from 0); `pop_avail`'s `adv > qsize`
  gate is the strongest legal check. Noted, no action.
- **n-31-10 — console redundant status-0 write doesn't drain staged
  RX** (`was != 0 && status() == 0` gate, console.rs `io_write`):
  only reachable if input is staged while already at status 0
  (protocol-violating sequence). Recorded, no action.

## Axis ledger (the 9 review axes)

1. **Evidence-class fidelity** — clean except m-31-6. K legs
   recorded-pending and self-labeled, never claimed. Suite counts
   re-verified by direct re-run. Sidecars per lane present.
2. **Hostile-suite coverage** — strong on transport/console/blk/d3;
   enumerated gaps: vsock indirect chains (M-31-1), pend-FIFO
   saturation (M-31-2), stale-slot Data marker (m-31-5), >8-desc
   buffer chains (m-31-8), mixed direct+indirect console chains
   (m-31-3), >4 GiB credit counters (m-31-4), STORE_CHUNK craft
   (n-31-6).
3. **VB1 pins vs VBRIDGE-CONTRACT.md** — verified: PORT=1024, CIDs
   2/3, `VB_MAX_INFLIGHT`=64, `VB_HDR_LEN`=16, ERR closed 1..=11,
   MAGIC `VB1\0`, epoch-on-wire; r31_5 pins bind doc table cells to
   consts literally. No divergence.
4. **A-31-BLK text vs consts + 31.7 implementation** — the driver
   satisfies every normative MUST: `reconcile_used` at both request
   tops (drain-before-submit, so `expected_used` is never stale) and
   inside `request_failed` on all ten error exits; chain restored on
   every exit incl. success; lapse-on-arrival (`w0 != NEXT` zeroes
   cursor) covers non-NEXT/ERR/CLOSE/epoch-end; lapsed cursor serves
   DONE forever; CLOSE bound-sender ACK + clears, dead-epoch ACK,
   foreign-tid busy — all verified in code (`main.rs` 316–528,
   2033–2184). `D3_OP_CLOSE=0x39` contiguous in the provider band,
   RATIFIED text present.
5. **Corrective-lane honesty** — verified: r30-5 pinned-FAIL records
   preserved verbatim in committed logs; `r31-8-tcg.log` carries the
   claimed markers byte-for-byte; `image_byte` widen + the two
   observed-cell re-pins disclosed.
6. **P31-R9 grep gate** — clean; every diff file inside declared lane
   scope; docs/ring0 changes are status-tail appends only.
7. **K-record** — clean; executable-shaped, labeled, r30-k carried
   verbatim where unchanged.
8. **Attention list** — all five items accept-as-documented (see
   notes n-31-1..5).
9. **Adversarial hunt** — produced M-31-1, M-31-2, m-31-3..5, m-31-8;
   reconcile_used ordering vs in-flight Notify (n-31-7) and avail-wrap
   (n-31-9) audited clean.

## Dead axes (audited, no findings)

- Transport engine surface beyond the enumerated gaps (queue.rs
  walk/visited/pop/complete/event math — `vring_need_event` wrap rule
  verified against spec form `(new−event−1) < (new−old)`).
- `kernel/src/vm.rs` coalescing + `unmap_4k` semantics — merge
  requires both-axes abut + same perms, bridge frees a slot, capacity
  preflight before backend walk, interior-on-full refuse is
  pre-backend + transient, frame-death consult retains fail-closed and
  the orphan sweep re-drives — all verified in code + r31_8 pins.
- `cap/space.rs` DESTROY_CANDIDATES sizing/dedup/lock order.
- `vmm_smoke/src/vb1/` — contract coherence, session ordering, tag
  bounds, connector double.
- `d3_contract.rs` v1.1 consts vs amendment text.

## Exit recommendation

REVISE — one corrective lane before phase close: fix M-31-1 + M-31-2
in `vsock.rs` (shell-aware consumption + consistent or non-wedging
backpressure), extend r31_4 pins to cover negotiated indirect chains
and pend saturation, absorb m-31-3 while touching `ValidatedDesc`
marking; minors m-31-4/5/8 and n-31-6 are the same-lane cheap adds;
m-31-6's log-commit convention and m-31-7's ledger hygiene land as
doc-only fixes. Nothing found contradicts the phase's H/T/K claims or
the rulings — the transport engine, console model, VB1 harness, the
A-31-BLK amendment + provider corrective, and the 31.8 bounded-
resource changes are sound as evidenced.
