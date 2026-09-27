# EXIT-STATUS-R2-CORRECTIVE — closing REVIEW-EXIT-STATUS-R1

Corrective on `hoplite/parion-f1e092d0` tip `65bf5966` (exit-status-1 +
r1 corrective merged), branch `corr/exit-status-1-r2`, closing
`docs/reviews/REVIEW-EXIT-STATUS-R1.md` (verdict REVISE —
0c/0M/1m/2n). Report + pin lane name `exit-status-r2-corr`.

## Findings → closures

### F-ES1R1-1 (m) — the erase tail stamped AFTER the entry erase

The review's window claim verified at `65bf5966`: in
`delete_thread_impl` the `if !reaping` `record_exit_status` stamp ran
after `*thread = None`, with the uart poll, the per-core FPU-owner
sweep, `release_pending_exit`, and `unbind_all_tcb_objects_bound_to`
between erase and stamp. A `band_dead_status` probe landing in the
window took the dead leg (`set_priority` fails on the missing entry),
`take_exit_status` returned `None`, and init published `exited(0)` for
a kill; the late KILLED record then orphaned.

**Fix — stamp-then-erase.** The `KILLED<<32 | kill_reason` write moved
inside the erase's own CQ+THREADS hold, ahead of `*thread = None`,
gated `match reaping` (the reaper still stamps nothing). Soundness of
the choice, enumerated:

- *Stamp inside the hold vs. after the entry drop:* `take_exit_status`
  takes no scheduler lock, so a post-`None` stamp inside the same hold
  would still leave a real-time window where the index reads erased
  and the record absent — "indivisible under THREADS" alone does not
  close it. Ordering the EXIT_STATUS write *before* the THREADS slot
  write does: every observer sees `record present ⇒ index absent`
  never `index absent ⇒ record absent`. A bound-leg read racing the
  hold either precedes the stamp (entry resolves live; the probe's
  record leg re-checks next sweep) or follows it (KILLED pops on the
  bound leg, later on the `dead_thread` leg after the unbind sweep).
- *Early visibility:* the stamp sits past every fail point (the last
  `return Err` is the Running/Ready arm), so the record can only ever
  exist for a delete that is already committed to succeed — publishing
  KILLED microseconds before the slot clears is truthful, and
  first-terminal-wins keeps an earlier record authoritative.
- *Lock order:* EXIT_STATUS is leaf-ordered; taking it under
  CQ+THREADS adds a `THREADS → EXIT_STATUS` edge with no cycle back —
  the fault-reply action-0 park already stamps under CQ+THREADS
  (precedent, review-sanctioned).

### Note 1 (F-ES1R1-2, n) — bound-terminal live-forever

**Admitted, documented in ADR-0013.** A bound parked-Faulted (or
fault-reply-parked-Inactive) thread whose record was dropped at a full
table probes `live` forever: neither park sets `dying` (the reaper's
`dying && Inactive` never fires), nothing erases it while bound, and
init's delete path goes through the probe. Bound: 8 slots of
full-table pressure, itself rare; a state-read upgrade on the probe
(`SYS_TCB_*` state evidence) is the eventual close if the residual
ever bites.

### Note 2 (F-ES1R1-3, n) — post-pop re-stamp enumeration

Every `record_exit_status`/`mark_killed` writer and its pop-safety
(now enumerated in ADR-0013 as well):

1. `syscall/mod.rs` PROCESS_EXIT arm — EXITED, post-commit; the
   exiting thread cannot syscall again after a pop → no re-stamp.
2. `scheduler.rs` in-erase stamp — KILLED|reason; can re-stamp
   post-pop on an already-consumed terminal thread
   (`reap_dead_band`'s tolerated `tcb_delete`, `spawn_unwind`'s
   never-started-TCB delete). Reachable while the `dead_thread`
   breadcrumb lives; table-only orphan once the cap is revoked —
   bounded (8 slots), evicted by the next same-index supersede.
   Admitted, not closed (the review's own "admit the orphan class"
   alternative).
3. `syscall/mod.rs` SYS_TCB_DELETE arm refresh — same-word same-key
   no-op under first-terminal-wins while the record stands; a post-pop
   republish (not misreport) while the breadcrumb lives. The ADR's
   write-site list now names it — the fifth site.
4. `scheduler.rs` fault-reply action-0 park — KILLED|FAULT_REPLY_PARK
   at the transition; a later same-key stamp is first-wins-blocked; a
   post-pop in-erase re-stamp is covered by (2).
5. `interrupts.rs` `park_faulted` — FAULTED|vector|ec<<8 pre-park.
   The two handler-delivered Faulted parks (interrupts.rs:744/757)
   write NO record on purpose: a live fault handler may still reply —
   the park is not terminal evidence. Documented, unchanged.
6. init `mark_exited`/`mark_killed` write the proc table, a separate
   store with no pop semantics — outside the pop-on-READ domain.

## Amendment bookkeeping

ADR-0013 updated (write-site list now enumerates the arm's own
refresh — five sites; stamp-then-erase ordering paragraph; orphan +
live-forever residual classes; §8 surface row for this amendment).
`kernel/src/syscall/mod.rs` SYS_TCB_DELETE arm comment re-pointed at
the in-erase stamp (comment-only — dispatch `body` sha256 unchanged;
bodies hash comment-stripped). §13 row
`exit-status-r2-corr (REVIEW-EXIT-STATUS-R1 corrective, F-ES1R1-1..3)`
appended to `docs/ring0/ABI-FREEZE-1.0.md`; manifest re-baked via
`python3 tools/freeze_manifest.py --amend` — 1 drifted row
(`ADR-0013` doc sha `3b4c64c3..` → `631a63f2..`) covered by the new
marker. `check-abi-freeze.sh` PASS (regen provenance verified).

## Pin re-aims

- `r_class3_r1_rev1`: `if !reaping {` census 2 → 1 (`Re-aim
  (exit-status-r2-corr)`); the `none_free < gate < rel` ordering still
  binds the R-CLASS3-R1-1 defect shape (erase < release).
- `r_exit_status_r1_corr::delete_tail_records_killed`: re-derived to
  the stamp-then-erase shape — `match reaping` stamp precedes
  `*thread = None`, and no `record_exit_status(` survives post-erase
  inside `delete_thread_impl` (`Re-aim (exit-status-r2-corr)`).
- `r_exit_status1`: comment-only accuracy updates (KILLED census is
  still 3 — the site moved, the count is unchanged).
- `r_exit_status_r1_rev1`: presence pins only — no ordering pin to
  tighten; unchanged.
- kernel/src recount unchanged: `(246, 149_448, 574, 138)` — the fix
  is net-zero-LoC, so every pinned recount cell holds at merged truth.

## Gates

Full gate tails in
`kernel/logs/solo-integration/exit-status-r2-corr.cmd.txt`.

## Residuals

- The 8-slot table can still drop a bound-terminal record under
  pressure (drop-new) — live-forever probe residual, admitted above.
- Post-pop re-stamps occupy orphan slots until same-index supersede
  eviction — bounded, self-healing, admitted above.
- Denial-of-evidence via pop-on-READ remains admitted (F-ES1-6).
