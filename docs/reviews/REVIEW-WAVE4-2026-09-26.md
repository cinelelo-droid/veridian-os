# REVIEW-WAVE4 — 2026-09-26

Lane: **wave-4-rev** — adversarial review of the wave-4 batch merged
onto `hoplite/parion-f1e092d0` since `ef139f7c`, four lanes newest
first: **U-4** (`86a6866` — claimed-UART kernel print gate:
`UART_CLAIMED` re-derived at 7 poll sites, gated writes into the
`UART_HELD` 8192-byte overwrite-oldest ring + `UART_HELD_SEQ`,
transition markers on the emergency path, `dump_held_ring()` on panic),
**U-2** (`543bd698` — registry sweep: `sweep_bounded` lazy leg
`SWEEP_BUDGET=4`/OP_REGISTER + persistent `sweep_cursor`, `sweep_dead`
capacity leg, consult leg, all probing `tcb_bind_thread(
REGISTRY_PROBE_TCB_SLOT=11, owner_tid)`, `release(i)` = cnode_revoke +
swap-remove), **m-38-2** (`f4260c71` — A-M38-2 DDENV amendment:
`ddenv::CLAIM_IOMEM_MINT_BUDGET=192` single-sources
`MAX_CLAIM_IOMEM_MINTS`, `ddenv::window_mintable`,
`ddenv::mint_precondition` consulted by `InventoryPage::resolve` and the
mint loop, deferred `has_dma_scope` declared-vs-effective cell),
**U-5** (`3aae4a28` — ASSIST sid epoch tag:
`sid = (epoch << ASSIST_SID_EPOCH_SHIFT) | (slot+1)`, `SLOT_EPOCH`
replaces `NEXT_SID`, `find_sid` direct-index + full-word compare,
`TurnOut.drain_lapsed` + `ASK_STALE_MAX` + one ABORT, conformance model
re-aimed). Review lane: findings are reported, never fixed — the only
edits are this lane's own `r_wave4_rev` pins, this report, one
`## U-ledger` row, and the sidecar. Branch `rev/wave-4`; base
`hoplite/parion-f1e092d0` @ `da2f0a44` (all four merges landed).

Verdict: SOUND — 0 critical / 0 major / 3 minor / 2 notes (compact `0c/0M/3m/2n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| m-WAVE4-1 | minor | `userland_rt/src/toolcall.rs:339-347` (the mid-drain BAD_SID classify sits BEFORE the `if !armed` gate at :349, inside the bound check at :330); contract rule at :317-323; armed window set at `bound = out.staged` :324 | **The BAD_SID early-classify fires on staged TOKEN data words inside an armed pull.** The drain loop tests `w & 0xffff_ffff == ASSIST_OP_ERR && assist_reply_split(w).1 == ASSIST_ERR_BAD_SID` on every word while `pulled < bound`, BEFORE the `!armed` gate that scopes DONE/err classification to the sentinel-bound recovery drain. A TOKEN emission whose staged word is exactly `0x0000_0004_0000_005c` (LE bytes `5c 00 00 00 04 00 00 00`) inside the armed window types `drain_lapsed`, truncates the emission mid-stream, and prints `session-lapsed sid=` on a live, healthy session — the DONE-tail rule the same comment cites ("inside the armed length a staged word that happens to equal DONE or an ERR word is data, never a status") is violated for exactly this one (class, payload). The lane's own comment concedes the trade ("the DONE-tail rule's residual ambiguity is traded for the epoch-exact truth"). Reachability is narrow — the emission must carry that NUL-bearing octet at a word boundary (arbitrary-byte tool output or file bytes staged through TOKEN can produce it; ASCII model prose cannot) — hence minor, not major. | corrective owner: gate the BAD_SID classify on `!armed` (or on `pulled >= staged` position) so armed-window words stay data; the unarmed recovery drain keeps the check verbatim. |
| m-WAVE4-2 | minor | `kernel/src/serial.rs` `ioport_range_covers_com1(start,end) = start <= COM1_PORT_FIRST && end >= COM1_PORT_LAST`; poll scan `uart_claim_poll` :285-300 | **The claim test is single-range-superset; split or partial grants leave `UART_CLAIMED` false while the owner drives COM1.** (a) A grant of a proper sub-span — e.g. `0x3F8..=0x3FB` (data reg + friends, not LSR), or `0x3F8` alone — lets the owner transceive on the wire while kernel `serial_print` keeps writing to the wire (the exact interleave hazard the lane exists to remove). (b) `MAX_IO_RANGES=4` per thread, so two adjacent ranges `0x3F8..=0x3FB` + `0x3FC..=0x3FF` on one thread cover the full UART span in union but neither range is a superset — no claim, kernel prints interleave on a fully owner-driven wire. The pinned invariant ("at least one live thread holds a COM1-covering range") is per-range; the hazard is per-wire. Reachability needs a deliberately split/partial grant — the natural grant is the whole span — hence minor. | corrective owner: union coverage (`collect the thread's ranges, merge, test span membership`) or file the partial-span grant as an accepted gap in the `serial.rs` contract comment. |
| m-WAVE4-3 | minor | `kernel/src/syscall/mod.rs:1674-1690` (bind success → `set_thread_priority(target_idx, tcb_obj.priority(), Some(bound_gen))`); `kernel/src/cap/space.rs:2375` (retype TCB default `priority: 128`); `init/src/loader.rs:1007` (probe TCB is a fresh `retype_tcb`); `kernel/src/sched/scheduler.rs:3079-3120` (`set_thread_priority` unconditionally writes `entry.tcb.priority = new_priority` + ready-queue requeue + PI recompute when `!=`); probe call sites `registry/src/main.rs:105,129,148,173` | **The registry's liveness probe is not read-only: a probe on a live owner rewrites that owner's base priority to the scratch TCB's 128.** `SYS_TCB_BIND_THREAD`'s success arm binds the scratch object AND applies `tcb_obj.priority()` — 128 for a retype-default TCB — via `set_thread_priority`, which moves the live target between ready-queue bands and recomputes PI. U-2 multiplies probe frequency (≤4 per OP_REGISTER + 1 per consult hit + a full pass at capacity), so any future registered service running at ≠128 is silently demoted by unrelated registry traffic. In-tree it is unreachable: every registered-service owner is a spawned domain at `SPAWNED_DOMAIN_PRIORITY = 128` (`init/src/spawn_door.rs:123`), so the apply is `priority == new_priority` → early `Ok` — the sweep doc comment's "same-priority no-op" is an accident of the fleet, not an enforced invariant (nothing constrains a service owner to 128). The one ≠128 probe target in-tree (the registry agent thread itself at 60 during init's reply-failure leg) is never probed — the probe targets REGISTERED owner tids. Latent, hence minor. | corrective owner: a read-only liveness leg (e.g. `thread_idx_by_tid` + dying check under THREADS, or a probe syscall that skips the priority apply when the probe TCB is the known scratch), or pin the 128-priority constraint on service owners in `loader.rs` where the probe TCB is minted. |
| n-WAVE4-1 | note | `kernel/src/serial.rs:~299` (`holder = Some(idx)` binds the THREADS slot index; `match holder { Some(tid) => ... emergency_write_dec(tid as u64)` prints idx) | **`[uart] claimed by <N>` prints the slot index labeled as `<tid>`.** `tcb.tid` (monotonic, `thread_idx_by_tid` exists precisely because idx ≠ tid) diverges from the slot index once slots recycle — the marker names a slot while the doc header, r_u4 pin text, and the wire bytes all call it a tid. Cosmetic mislabel on a transition marker; a postmortem reader resolving "claimed by 12" as a tid gets the wrong thread after reuse. | print `tcb.tid` (read it inside the `with_tcb_mut` probe) or rename the marker `<idx>` — either kills the lie. |
| n-WAVE4-2 | note | `assistant/src/main.rs:561-563` (`SLOT_EPOCH` doc: "Wraps at ASSIST_SID_EPOCH_MASK"); `shared/src/assist_contract.rs` (`ASSIST_SID_EPOCH_MASK = 0xFFFFFF`); commit message prose "a stale sid can never resolve the re-minted twin" | **The epoch-wrap claim is honest in the doc, absolute in the prose.** `sid = (epoch << 8) \| (slot+1)` with a 24-bit per-slot epoch wraps at 2^24 mints on that slot — a sid minted at epoch E resolves a twin minted at E after the wrap. The amendment's own wording ("bounded-wrap at 2^24 mints/slot, the same posture the bare u32 counter had") is accurate; the commit message's "never" is not. Security posture unchanged (a wrapped collision is same-slot, and 2^24 HELLOs is a deliberate adversary), but the absolute phrasing should not outlive the bounded mechanism. | prose-only: qualify "never" as "never inside the slot's epoch horizon (2^24 mints)" wherever the claim is repeated. |

## Axis dispositions (verified, not findings)

- **U-5 sentinel/slot bounds: VERIFIED.** `find_sid`
  (`assistant/src/main.rs:701-710`) computes `key = sid &
  ASSIST_SID_SLOT_MASK`, refuses `key == 0 || key > MAX_LIVE` (a client
  supplying slot-bits 0 or 5..255 gets BAD_SID, never OOB — the
  sentinel `sid == 0` can't be minted since `slot+1` ranges 1..4), then
  compares the full 32-bit sid against the slot's live session. HELLO
  mints `sid = (epochs[si] << 8) | (si+1)` with `si < MAX_LIVE=4`, so
  `slot+1` can never reach 0xFF+1 territory or wrap into sid-0.
  `(w[1] >> 32) != 0` → MALFORMED runs before `find_sid` in dispatch,
  so no garbage high bits reach the compare.
- **U-5 drain census: VERIFIED.** `ASSIST_OP_NEXT` is issued in exactly
  one userland drain — `userland_rt/src/toolcall.rs:327` — consumed by
  `user/ask/src/main.rs:527` and `shell/src/main.rs:10116`, both of
  which type `drain_lapsed` once (`[ASK]`/`[SHELL] session-lapsed
  sid=`). `assistant`'s own NEXT drains (:2332 armed `n >= bound`
  sentinel-free, :2542+:2607+ self-test legs) run on freshly-minted
  in-boot sids where BAD_SID is unreachable — no untyped BAD_SID path
  exists on a user-facing ask. `stale > ASK_STALE_MAX(64)` is reachable
  in the `!armed` arm only, types `drain_lapsed`, sends one
  `ASSIST_OP_ABORT` on the stale sid (epoch-mismatched → BAD_SID, can
  never hit the twin), and `stale` resets on each staged word — the
  bound fires on ≥64 consecutive err/sentinel words.
- **U-5 model parity: VERIFIED.** `conformance/assist/src/model.rs`
  carries the same layout (`slot_epoch: [u32; MAX_LIVE]`, the same
  `find_sid` direct-index + full-word compare, the same mint formula);
  `cases.rs` `CASE_COUNT = 49`; `cd / && cargo run --manifest-path
  conformance/assist/Cargo.toml --bin assist-conf` prints 49 PASS / 0
  fail / 0 skip and `cargo test` (run from `/` — the crate is no_std
  and the repo-root `.cargo/config.toml` `build-std` breaks a repo-cwd
  build, which is how the lane ran it) is 7/7.
- **U-4 mutation-site census: VERIFIED.** `allowed_io_ranges` writers
  are exactly `tcb.rs:518` (init `[None; 4]`), `tcb.rs:593`
  (`set_cspace` clear on root swap), `mod.rs:3114`
  (SYS_IOPORT_ENABLE), `mod.rs:6911` (recompute Phase-3 stamp). Poll
  sites are 7 and cover every live-thread mutation: :3126 (ENABLE
  success arm), :6831/:6917/:6924 (all three recompute exits incl.
  `thread_count == 0` and attempts-exhausted), scheduler.rs:3676
  (`configure_user_thread` post-`set_cspace`, after `drop(thread)`),
  :4193 (`delete_thread_impl` slot erasure, after `drop(thread);
  drop(q)`), mod.rs:7395 (self-test). Fresh-install `set_cspace`
  callers (:1758/:1811) build `Tcb::new` (ranges `[None]`) so no claim
  state can be stranded. Every poll runs outside THREADS/CAP_SPACE/
  SERIAL holds; `uart_claim_poll` locks `THREADS[idx]` one slot at a
  time via `with_tcb_mut` — no lock-order inversion (SERIAL → UART_HELD
  on the write path; panic dump is `try_lock`-only).
- **U-4 unclaimed path byte-identical: VERIFIED.** `write_str`'s
  unclaimed arm is `self.write_string(s)` verbatim; `UART_CLAIMED`
  starts false; `dump_held_ring`'s `seq == 0 && !claimed` early-out
  keeps a never-claimed panic byte-identical; the `serial_print`/
  `serial_println` macro bodies are untouched (`UART_CLAIMED` absent
  from the macro text). Markers ride `emergency_write_*` (lock-free
  port I/O) so the announce is never gated by its own gate. Held bytes
  are panic-dump-only — a release does NOT replay the ring onto the
  wire (design: the release marker reports `<k> bytes held`); logged,
  not a finding.
- **U-2 sweep discipline: VERIFIED.** `sweep_bounded` holds
  `sweep_cursor` on a `release(cursor)` (swap-remove pulls a different
  row into position — holding probes the swapped-in row next rather
  than skipping it) and advances on live hits; `cursor >= count` clamps
  to 0 inside the loop so swap-shrink can't index stale; bounded at
  SWEEP_BUDGET=4 probes per OP_REGISTER — an all-dead 32-row table
  drains in 8 mutating ops, a live-heavy table costs ≤4 probes. Worst
  single REGISTER ≈ 4 lazy probes + ≤32 capacity-leg probes + 1 consult
  probe — finite, no starvation past that bound. `release(i)` =
  `cnode_revoke` of the deposit + swap-remove + print; `lookup`'s
  per-hit probe `release`+`return None` — no iterator invalidation
  (early return, `i < count` re-evaluated). `REGISTRY_PROBE_TCB_SLOT=11`
  holds an occupied WRITE|REVOKE TCB — kernel deposit placement can't
  land on an occupied slot, and registry never revokes its own slot 11
  — the probe slot is unclaimable by a service's exit path.
- **m-38-2 predicate parity: VERIFIED.** `ddenv::mint_precondition`
  checks `mmio_count ≤ mmio.len()` ∧ `≤ DDENV_MAX_MMIO`, `irq_count ≤
  DDENV_MAX_IRQ`, per-window `window_mintable` (`len≠0`, `phys%4096==0`,
  `len%4096==0`, `phys+len` non-overflowing — verbatim the
  `MmioWindow::new` conjuncts at `kernel/src/platform/device_tree.rs:121-135`),
  and cumulative `window_chunk_count ≤ CLAIM_IOMEM_MINT_BUDGET`
  (replicating the mint's `iomem_chunk_size_bits` granule loop) —
  aligned with the mint's `mmio_mints > MAX_CLAIM_IOMEM_MINTS` refusal
  (`≤192` admits both sides). `MAX_CLAIM_IOMEM_MINTS` is now
  `ddenv::CLAIM_IOMEM_MINT_BUDGET as usize` (was literal 192 — equal);
  `MAX_CLAIM_WINDOW = 196` (`192 + MAX_IRQ_SOURCES(2) + 2`). The mint
  loop's added `!window_mintable` consult is redundant-but-consistent
  (all mint-side windows are `MmioWindow`-validated) — corroborate ⊆
  mint holds. `InventoryPage::resolve`'s device arm consults it after
  the overflow/class checks; `inventory_fill` publishes `InvMmio`s only
  from validated `MmioWindow`s, so no honest record is newly refused.
- **m-38-2 deferred cell: VERIFIED.** `has_dma_scope` publishes the
  declared bit while mint needs `dma_scope().is_some() && dma_covered`;
  `r_m38_2`'s `uncovered_scope_ddenv_slot_program_pinned` asserts the
  mislabel functionally (`has_dma_scope == 1` on an uncovered record,
  handle installed at the aliased slot, `handle_slot` naming an empty
  one) — a silent fill-side fix flips the asserted value and trips the
  pin. Honest-bound pin trips as designed.
- **Cross-lane pins: VERIFIED non-vacuous.** `r_u5`'s
  `mint_bump_and_direct_index_resolution` asserts `SLOT_EPOCH` exists
  AND `NEXT_SID` is gone; `r_u4`'s `hook_site_census` walks all of
  kernel/src and asserts exactly 7 poll sites confined to the two
  pinned files; `r_u2`'s `dead_owner_probe_reuse_census` counts 4 call
  sites all on `REGISTRY_PROBE_TCB_SLOT`; `r_m38_2`'s battery is
  functional end-to-end (over-budget refused by both sides). Re-aim
  admits audited equal-or-greater: sampled chains append
  `||`-disjunctions or named-file admits (e.g. r_evid_rev1's
  `any_section` bound now names only `A-U5-1-ASSIST-EPOCH-TAG.md`) — no
  census weakened to accept fewer sites, no `||` that drops a conjunct.
- **Process check — U-4 manifest claim: VERIFIED.** The
  `check-abi-freeze` watch set is `syscall_abi.rs`, `kernel abi.rs`,
  `syscall/mod.rs` (dispatch arms + fns-by-signature), and the
  shared/contract files only — `serial.rs`, `scheduler.rs`, `panic.rs`
  are unwatched, so U-4's only manifest drift is the
  `SYS_IOPORT_ENABLE` dispatch-body sha (51beb4a8→a54a8a77), and the
  §13 record row in `docs/ring0/ABI-FREEZE-1.0.md` names exactly that
  drift. "lone dispatch-body sha drift, record-class" is accurate.

Gates: `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml --lib` GREEN (5006 passed / 0 failed /
19 ignored at the merge head, re-run green after this lane's doc+pin
edits); `bash tools/check-abi-freeze.sh` PASS. Pins:
`kernel/tests/r01a-host/src/r_wave4_rev.rs` at lib.rs END; ledger row
`| wave-4-rev |` at `## U-ledger` END; sidecar
`kernel/logs/solo-integration/wave4_rev.cmd.txt`; re-aims
`// Re-aim (wave4-rev)` on every last-mod/last-row disjunction.
