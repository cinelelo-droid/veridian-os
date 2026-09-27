# REVIEW-WAVE4-CORR — wave4-corr-rev-1

Lane: **wave4-corr-rev-1** — read-only adversarial review of the
corrective **a-wave4-corr** (`5827844b`, merged `38e57139`) which
claimed to close all five findings of
`docs/reviews/REVIEW-WAVE4-2026-09-26.md` (wave-4-rev, SOUND
0c/0M/3m/2n). Reviewed at the current base tip
`hoplite/parion-f1e092d0` = `79b8b9ae` — the corrective's own commit
*and* the merged head it now lives under are both examined, because
two later merges (`5034c8e9` class-rrc fused-hold rework; `69e31910`
the carrying merge) touched the same subsystem. Review-lane
discipline: zero production-code bytes moved; the only edits are
this lane's pins (`r_wave4_corr_rev1`), this report, the ledger END
row, the sidecar, and marked `Re-aim (wave4-corr-rev1)` admits.

Verdict: **REVISE — 0 critical / 1 major / 0 minor / 0 notes**
(`0c/1M/0m/0n`).

## Findings

| id | class | file:line | summary — evidence | corrective scope |
|----|-------|-----------|--------------------|------------------|
| W4CR-1 | major | `kernel/src/syscall/mod.rs` (SYS_IOPORT_ENABLE arm ~:3081-3200; `recompute_ioport_ranges` ~:6920) + `kernel/src/serial.rs:293` | **The U-4 claim invariant's enforcement is absent at head: nothing re-polls `uart_claim_poll` on a grant or a revoke.** Call-site census at `79b8b9ae`: exactly 2 sites — `scheduler.rs:3676` (`configure_user_thread`, after `set_cspace` which just *cleared* `allowed_io_ranges` at tcb.rs:593, so it always reads an empty table) and `:4193` (`delete_thread_impl`). `SYS_IOPORT_ENABLE`'s success arm installs the range via `grant_io_range` and returns without re-polling; `recompute_ioport_ranges` (the revocation sweep) re-derives `allowed_io_ranges` and never re-polls either. Consequences, both directions: (a) **grant** — a live driver domain calls SYS_IOPORT_ENABLE for any COM1-intersecting range (the stock path, e.g. `0x3F8..=0x3FF`) and `UART_CLAIMED` stays false indefinitely — `serial_print` keeps interleaving kernel text on the wire the owner now drives, unmarked — the exact hazard U-4/m-WAVE4-2 exist to remove, now on the primary path rather than an adversarial split-grant edge; (b) **revoke** — a recompute that drops the last COM1 range leaves `UART_CLAIMED` stuck true, silently diverting kernel output into the 8KiB held ring after the wire is free. Provenance: not authored by a-wave4-corr — at `5827844b` mod.rs still carried all 5 sites and the closure was complete. The class-rrc branch was written against a pre-U4 base (0 sites at `8ecd871c`), and merge `5034c8e9` (first parent `e91e73c9` = 5 sites, second parent `c2d441b1` = 0) resolved `syscall/mod.rs` wholesale to the class-rrc side, discarding every poll site; the re-aimed `r_u4::hook_site_census`/`r_wave4_rev` census pins then ratified the loss with a justification — "the invariant is maintained inside the recompute hold" — that is **false**: no `uart_claim_poll` exists inside `recompute_ioport_ranges`'s hold. | corrective owner: re-poll `uart_claim_poll` on the fused IOPORT_ENABLE commit path (and at `recompute_ioport_ranges` exits), outside CAP_SPACE/THREADS holds per the documented nesting; or file the gate as vestigial. |

## Axis dispositions (verified, not findings)

- **m-WAVE4-1 closure: VERIFIED.** `userland_rt/src/toolcall.rs` now
  orders the drain as bound check (`pulled >= bound` → break) →
  `if !armed` gate → BAD_SID classify → DONE → `is_err_word`
  stale-count. Inside an armed pull window (`bound = out.staged`) no
  classify of any kind runs — the staged `0x000000040000005c` data
  word stays payload-opaque verbatim and cannot type `drain_lapsed`.
  The unarmed recovery drain keeps the full classify verbatim:
  BAD_SID → lapsed+break, DONE → break, err-words increment `stale`,
  `stale > ASK_STALE_MAX` → `drain_lapsed` + one `ASSIST_OP_ABORT` +
  break, and `stale` resets on each non-err word — termination is
  still bounded. `armed`-window termination is bounded by
  `out.staged` regardless of word content.
- **m-WAVE4-2 predicate: VERIFIED, enforcement REGRESSED (W4CR-1).**
  `ioport_range_intersects_com1(start,end) = start <= COM1_PORT_LAST
  && end >= COM1_PORT_FIRST` is correct interval intersection —
  sub-span `0x3F8..=0x3FB` claims, split unions claim per-entry,
  adjacent non-overlap (`0x3F0..=0x3F7`) and COM2 (`0x2F8..=0x2FF`)
  correctly do not; `ioport_range_covers_com1` is extinct tree-wide
  (kernel/src census 0, intersects 2). The poll itself carries the
  real tid. What fails is that no mutation path calls it anymore —
  see the finding.
- **m-WAVE4-3 closure: VERIFIED.** `TcbObject` gains
  `priority_configured: bool` (false at retype, `cap/space.rs:2391`)
  set true only by `set_priority` (`:401`), and
  `configured_priority() -> Option<u8>` (`:407`). Both
  `SYS_TCB_BIND_{CURRENT,THREAD}` success arms forward the Option and
  apply `set_thread_priority` only on `Some` — a bare scratch probe
  binds read-only. `SYS_TCB_SET_PRIORITY` (mod.rs:1779) is the sole
  `set_priority` caller and applies the scheduler write *before*
  flagging the object, so the two never disagree. `SYS_TCB_CONFIGURE`
  carries no priority field; `SYS_TCB_CREATE` reading `.priority()`
  raw is correct-by-design (creating a thread at the TCB's stored
  default, not probing one). Liveness discrimination unchanged: bind
  still resolves `tid → (idx, generation)` and fails iff no live
  thread. **TOCTOU probe→release: SAFE** — `tid = NEXT_TID.fetch_add`
  is monotonic and never reused (tcb.rs:484), so a bind that fails on
  a dead owner can never later name a recycled live thread, and
  `release()` can only ever reap a row whose owner is dead-forever.
  Sweep cursor bounds unchanged (registry diff is comment-only).
- **n-WAVE4-1 closure: VERIFIED.** `uart_claim_poll` lifts
  `tcb.tid` out of `with_tcb_mut` via `.then_some(tcb.tid)` →
  `holding.flatten()` → `holder = Some(tid)`; the marker prints
  `tid as u64`. `holder = Some(idx)` is extinct.
- **n-WAVE4-2 closure: VERIFIED.** The bounded-wrap bound is named
  verbatim at every stale-sid claim site:
  `shared/src/assist_contract.rs` ("never addressable … within the
  epoch horizon … past that wrap the sid MAY collide — the recorded
  bound (16,777,216)"), `docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md`
  (:44/:60/:80), `assistant/src/main.rs` (:561 "within the
  `ASSIST_SID_EPOCH_MASK` wrap", :701, :1643), `user/ask/src/main.rs`
  (:670-671), `toolcall.rs` comment (:358). No unqualified
  "never resolves the twin" survives in the touched corpus.
- **Epoch-wrap window: VERIFIED bounded.** `sid = (epoch << 8) |
  (slot+1)` with a 24-bit per-slot epoch; `find_sid` refuses
  slot-bits 0/>MAX_LIVE and compares the full 32-bit word. A stale
  sid can alias a live twin only after 2^24 mints on that slot —
  outside any bounded window, and the prose now records exactly that.
- **m-38-2 DDENV: HOLDS.** `MAX_CLAIM_IOMEM_MINTS =
  ddenv::CLAIM_IOMEM_MINT_BUDGET` still single-sourced
  (cap/space.rs:1144); the mint consults `window_mintable` (:3108),
  cumulative `window_chunk_count` (:3216) and refuses
  `mmio_mints > MAX_CLAIM_IOMEM_MINTS` (:3123);
  `InventoryPage::resolve` consults `mint_precondition`
  (shared/src/inventory.rs:271) — resolve ⊆ mint intact. The
  deferred cell stays honest: fill publishes the *declared* bit
  (`has_dma_scope = dma_scope().is_some()`, inventory_fill.rs:85)
  while the mint additionally requires `dma_covered`
  (cap/space.rs:3148 — `resolve_protection` scope-exact for PCI;
  Platform declared-scope direct) — declared-vs-effective gap
  preserved verbatim.
- **Pin hygiene: VERIFIED.** `r_wave4_corr`'s 7 pins are
  non-vacuous (positional classify order + armed-window lapse-free
  bound; fn census 0/2; Option-forward + `None=>0` + per-site probe
  call census 5/1/1/2; real-tid marker + extinct idx form;
  verbatim-bound + overclaim census; §13 record row). The
  `Re-aim (a-wave4-corr)` admits on `r_wave4_rev` flip the
  truth-binding pins onto disjunctions that admit the fixed shape —
  equal-or-stronger jointly with the corr pins, which now assert the
  new ordering strictly. `pub mod r_wave4_corr;` declared in lib.rs
  (line 10077). §13 row `a-wave4-corr` accurately names only the two
  dispatch-arm bodies + the A-U5-1 doc sha.
- **Caveat (recorded under W4CR-1):** the class-rrc re-aim on the
  poll-site census pins asserts the regressed census as truth with a
  false mechanism claim — those pins now guard the hole, not the
  invariant.

## Pins

`kernel/tests/r01a-host/src/r_wave4_corr_rev1.rs` — asserted-truth
pins: the W4CR-1 evidence census (mod.rs 0 / scheduler 2 sites,
`recompute_ioport_ranges` and the fused ENABLE arm free of any poll —
a corrective fix must drift these and re-arm), per-closure
verification needles for m-WAVE4-1/-3, n-WAVE4-1/-2, the m-38-2
single-source/precondition/deferred-cell dispositions, the corr
pin-file presence + non-vacuity spot-needles, and lane discipline
(report exists, `pub mod r_wave4_corr_rev1;` at lib.rs END,
successor_admits MODS/ROWS sorted inserts, `| wave4-corr-rev-1 |` at
the `## U-ledger` END, sidecar fields, `Re-aim (wave4-corr-rev1)`
marker census).

Gates: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
--lib`; `bash tools/check-abi-freeze.sh`; `cargo check -p
veridian-kernel`; `cargo check -p veridian-kernel -p veridian-shared
-p shell -p userland_rt -p assistant -p registry`. Sidecar:
`kernel/logs/solo-integration/wave4_corr_rev1.cmd.txt`.
