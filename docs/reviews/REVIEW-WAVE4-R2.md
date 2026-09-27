# REVIEW-WAVE4-R2 — adversarial review of `wave4-r2-corr`

- **Lane:** `wave4-r2-rev-1` (READ-ONLY on production code)
- **Target under review:** `corr/wave4-r2` `14630f95` as merged at `c566dea3`, reviewed at base `a214625a`
- **Prior artifacts:** `docs/corr/WAVE4-R2-CORRECTIVE.md`, `docs/reviews/REVIEW-WAVE4-CORR.md` (W4CR-1), `docs/audits/AUDIT-MERGE-1.md` (F-AM1-1)
- **Reviewer stance:** fresh — prior authorship context intentionally ignored; every claim re-derived at merged-head truth.

## Verdict

**REVISE — 0c / 0M / 1m / 2n**

The mechanism is complete and correctly placed: every kernel path that can change a live thread's effective I/O ranges or CSpace root reaches a post-hold `uart_claim_poll`, with no early-return escape, no lock inversion, and no reachable stuck-true/driven-unmarked state. The single defect found is in the *guard*, not the mechanism: `r_u4::hook_site_census` — the mechanical census written to prevent a re-loss — enumerates writers only in the four files where they live today and keys the erasure check to a single literal site, so it does not bind the full writer surface it claims to defend.

## Attack area 1 — writer-path census vs `uart_claim_poll` reachability

Full kernel-wide enumeration of every shape that can alter a live thread's `allowed_io_ranges`/`cspace_root` (performed independently of the pin's own list; this is the re-derived table):

| Shape | Sites | Disposition |
|---|---|---|
| `.set_cspace(` on a live TCB | 6 — scheduler.rs:1758, :1811 (ctors), :3670; sched/mod.rs:499; syscall/mod.rs:7420, :7523 | ctors write a not-yet-installed `Tcb::new` (install at :1764/:1815 *after* the call — empty→empty, exempt); all four live sites poll post-hold (:3676, :505, :7425, :7534) |
| `allowed_io_ranges = ` full write | 3 — tcb.rs:593 (inside `set_cspace`, covered by callers); mod.rs:6933 (recompute, poll :6953), :7526 (self-test restore, poll :7534) | covered |
| `allowed_io_ranges[i] = ` element write | mod.rs:6887 only (inside `grant_io_range`, sole call site :3179 in the polled ENABLE arm) | covered |
| `.cspace_root = ` direct field write | 2 — tcb.rs:595 (inside `set_cspace`), mod.rs:7525 (self-test else-branch, poll :7534) | covered |
| THREADS slot erasure | `*thread = None` scheduler.rs:4187 (poll :4193); `*thread = None` main.rs:1927 (self-test cleanup of slots 4–7 it installed with fresh `Tcb::new` — never configured); `*THREADS[idxs[i]].lock() = None` scheduler.rs:1016 (`AllocStorm::verify_and_release` releases storm-claimed slots — never `set_cspace`'d, empty→empty) | only :4187 can drop configured ranges; the two unpolled sites are proven empty→empty by construction |
| THREADS slot install (`= Some`) | main.rs:1890/:1910, scheduler.rs:1764/:1815, pi_selftest.rs:28 | all install a fresh `Tcb` into a reserved/`alloc_slot` slot — cannot carry stale ranges |
| `grant_io_range(` | definition + one call site :3179 (ENABLE fused arm, poll :3192) | covered |
| `recompute_ioport_ranges(` callers | mod.rs:1380 (PROCESS_EXIT destroy `removed_ioport`), :2348 (CNODE_MOVE `moved_ioport`), :2374 (CNODE_REVOKE `removed_ioport`), :7129/:7144 (T8b); component/consumer.rs:516/:689 | all funnel through the chokepoint poll inside the fn |
| cap-shape doors (MINT/COPY of IoPort caps, CNode retire, revoke internals) | cap/cnode.rs, cap/space.rs | **no TCB-field writes** — caps live in the capability space; the claim invariant binds the stored TCB field. A minted cap only matters when a thread *enables* a port, which goes through the polled ENABLE arm |
| early returns inside `recompute_ioport_ranges` | none — the body is one `for` loop with `let _ =` on `with_tcb_mut`, then `drop(space); uart_claim_poll();` at the single exit (:6952–6953); no `return`, no `?`, no `break` | no escape path |
| early `return Err` in callers before the chokepoint | every caller's early return happens *before* the mutation commits (door refused → no cap-space mutation → no range change → nothing to re-poll) | honest |
| TCB_CONFIGURE / `configure_user_thread` | scheduler.rs:3670 `set_cspace` → `drop(thread)` :3673 → poll :3676 | covered |
| PROCESS_EXIT | destroy door `removed_ioport` → recompute :1380 → poll; `delete_thread_impl` erasure → poll :4193 | covered twice, independently |
| self-test paths | sched/mod.rs probe :499→:505; mod.rs install :7420→:7425, restore :7523/:7525–26→:7534; pi_selftest/main.rs installs are fresh-TCB installs, storm clear is empty→empty | covered / proven-exempt |

**Result:** no uncovered mutation path found at merged head. The chokepoint design holds — a *future* caller of `recompute_ioport_ranges` inherits the poll for free, which is the right structure.

## Attack area 2 — SMP windows

- **Driven-unmarked window:** impossible by construction. COM1 becomes drivable only when the TSS I/O bitmap is written (`enable_io_port` loop in the ENABLE arm, or the context-switch rebuild reading `tcb.allowed_io_ranges` at scheduler.rs:2132). On the grant path the poll runs *before* the TSS loop (:3192 < :3196); a remote-target grant never touches TSS in the arm at all and the claim is already set before the target can be scheduled. The residual window (stored range set, flag not yet set) cannot produce wire bytes — nothing is drivable yet.
- **Stuck-true after last holder gone:** impossible. Every removal path terminates in a poll (chokepoint, delete erasure, live `set_cspace` sites). Two concurrent revokes serialize under `CAP_SPACE` — the loser's in-hold verdict observes the cap already gone (`removed_ioport=false`, no sweep) while the winner polls post-release; the *last* finisher's poll observes final state. The same argument covers exit-vs-revoke races: each writer polls after its own committed write, so the invariant converges to truth on the last poll. Residual: between strip and poll the claim reads true, so kernel output sits in the held ring for a bounded window — fail-safe direction (a stuck-*false* claim would corrupt user output; stuck-true only delays kernel bytes).
- **Poll internals:** serial.rs `uart_claim_poll` scans `THREADS` taking each slot lock in turn via `with_tcb_mut` — at most one slot lock held at a time, `UART_CLAIMED` updated by `compare_exchange` (AcqRel/Acquire) so transitions are atomic and once-per-edge.

## Attack area 3 — lock order

The poll contract ("callers must hold no `THREADS` slot lock") is honored at all 7 sites:

1. ENABLE arm — `drop(space)` :3181 before `match result`; the `with_tcb_mut` guard is scoped inside the closure and already released; poll :3192 runs with zero locks.
2. `recompute_ioport_ranges` — `drop(space)` :6952 before poll :6953; per-slot locks are transient inside the loop.
3. `configure_user_thread` — `drop(thread)` :3673 before poll :3676; no `CORE_QUEUES` lock held (only `THREADS[thread_idx]` was taken).
4. sched/mod.rs probe — slot-lock scope block :495–501 closes before poll :505.
5./6. Self-test install/restore — `with_tcb_mut(...).expect(...)` returns release the guard before polls :7425/:7534.
7. `delete_thread_impl` — `*thread = None` :4187 → `drop(thread)` :4188 → `drop(q)` :4189 → poll :4193; both scheduler locks explicitly released first.

No inversion: the poll never takes `CAP_SPACE`, so it cannot participate in the `CAP_SPACE → THREADS` cycle. The sweep's own nesting (CAP_SPACE outer, per-slot THREADS inner) is the ratified order documented at mod.rs:6896–6915. No poll caller holds `CAP_SPACE`/`THREADS`/`CORE_QUEUES`/SMOKE locks at the call — verified textually at each site.

## Attack area 4 — `r_u4::hook_site_census` mechanicality (scratch mutations, throwaway worktree `/tmp/w4r2-mut`, not committed)

| Mutation | Result |
|---|---|
| Delete the chokepoint poll in `recompute_ioport_ranges` | **fails** — `syscall/mod.rs poll-site count drifted: left: 3 right: 4` |
| New unpolled `tcb.allowed_io_ranges = [None; ...]` in a fresh fn far from any poll (sched/mod.rs EOF) | **fails** — `allowed_io_ranges write has no uart_claim_poll within 2200B` |
| New unpolled live `tcb.set_cspace(cap)` outside a constructor (scheduler.rs EOF) | **fails** — `live-thread set_cspace has no uart_claim_poll within 2200B` |
| Stray `crate::serial::uart_claim_poll()` in tcb.rs | **fails** — `uart_claim_poll outside the pinned files` |

The pin is genuinely mechanical for the surface it enumerates — a merge that drops a site or adds an in-file writer trips it.

### Findings

- **W4R2R-1 (minor):** the writer rules scan only the four files where writers live today (`sources: [mod.rs, scheduler.rs, sched/mod.rs, tcb.rs]`). A new `allowed_io_ranges`/`cspace_root`/`set_cspace` writer in any *other* `kernel/src` file bypasses every rule — the poll-site confinement census binds only *polls*, not *writers*; the erasure check is a single `sched.find("*thread = None")` (first match), so `main.rs:1927` and `scheduler.rs:1016` are already unenumerated (benign today: both erase never-configured slots, but the pin asserts a total-coverage property it does not have); and the `allowed_io_ranges[i] = ` element-write shape is covered only indirectly by the `grant_io_range` caller count. This is precisely the silent-loss class the pin exists to prevent — reachable only by a *new* writer landing outside the watched files, hence minor not major. Closing pin added in this lane: `r_wave4_r2_rev1::writer_census_kernel_wide` enumerates all eight write shapes across the whole of `kernel/src` with per-site dispositions (polled / proven-exempt fresh-TCB / in-`set_cspace` / never-configured-erasure).
- **W4R2R-2 (note):** `WINDOW: 2200` is forward textual proximity, not control-flow reachability — a writer whose 2200-byte forward window overlaps an unrelated poll in a different branch/function would pass while never executing it. All current sites are sequential with their polls, so the approximation is honest today; it is a fragile heuristic rather than a proof.
- **W4R2R-3 (note):** the fresh-`Tcb` exemption checks only that `Tcb::new` appears *somewhere earlier* in the enclosing fn — it does not verify the `set_cspace` receiver is that fresh object or that it isn't installed into `THREADS` before the call. Current ctor sites satisfy the real condition (install at :1764/:1815 after the call); a pathological edit inside a `create_*`-named fn could slip.

## Attack area 5 — §13/ABI honesty

`docs/ring0/ABI-FREEZE-1.0.md` §13 row for `wave4-r2-corr` is accurate prose: `dispatch body sha256` drift on `SYS_IOPORT_ENABLE` only, everything else documentation/commentary; the manifest regenerated via the gated `tools/freeze_manifest.py --amend` path carries `body SYS_IOPORT_ENABLE sha256:56100962b525ba82`. `tools/check-abi-freeze.sh` re-derives and passes (gate tail in the sidecar) — the recorded hash is the real arm body.

## Deliverables this lane

- `kernel/tests/r01a-host/src/r_wave4_r2_rev1.rs` — pins: kernel-wide writer census (all shapes, all files, per-site disposition), chokepoint single-exit shape (no `return`/`?`/`break` before the poll — mechanical proof of attack area 1's early-return arm), post-hold lock-free placement at all 7 sites, poll contract line, §13 row + manifest hash, scratch-mutation results documented, own bookkeeping (END mod/row, MODS/ROWS, sidecar).
- `docs/reviews/REVIEW-WAVE4-R2.md` (this file); ledger row at `## U-ledger` END; sidecar `kernel/logs/solo-integration/wave4_r2_rev1.cmd.txt`.
- `r_audit_merge2::lane_bookkeeping` strict END asserts hatched with `successor_admits` (`Re-aim (wave4-r2-rev-1)`) — this lane lands after it.
