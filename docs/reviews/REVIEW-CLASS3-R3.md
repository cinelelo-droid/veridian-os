# REVIEW-CLASS3-R3 — adversarial review of the class3-r3 corrective

Date: 2026-09-27. Branch `rev/class-3-r3` off `hoplite/parion-f1e092d0`
tip `1f1c19de` (the corrective under review is merged: range
`7a5712d4..63f5f09c` — a single `class3-r3-corr: ×1` — merge
`1f1c19de`). Review lane — read-only: findings filed, no code fixed
(pin module + this report + ledger row + sidecar only; zero
kernel/src bytes moved). Commit `class3-r3-rev-1: ×N`; pins module
`r_class3_r3_rev1`
(`kernel/tests/r01a-host/src/r_class3_r3_rev1.rs`).

Under review: `docs/corr/CLASS3-R3-CORRECTIVE.md` — the corrective for
`docs/reviews/REVIEW-CLASS3-R2.md` (REVISE `0c/0M/1m/2n`), claiming
in-kernel closure of R-CLASS3-R2-1 (m; ungated `dying && Inactive`
sweep arm reaped speculative records through the mark→erase window),
R-CLASS3-R2-2 (n; idx-scoped unconditional `release_pending_exit`
could eat a recycled occupant's fresh record), and R-CLASS3-R2-3 (n;
a reaper erase winning the R2-1 race left the victim
exit-status-silent).

Verdict: **SOUND** — `0c/0M/0m/2n` (0 critical / 0 major / 0 minor /
2 note). All three claimed closures verify at mechanism level on the
merged tip and every attack probe comes back clean. Two notes file
residuals: the corrective's drain claim overstates on the refuse arm
(a refusal's restore never touches the table — a parked-then-refused
victim's speculative row has no kernel-side drain), and the committed
gate inherits the pre-existing snapshot-vs-live split in the sweep
probe (a stale `due` row can pair its `committed` bit with a recycled
incumbent — bounded by the erase's generation revalidation, and able
to skip the recycled occupant's own keyed release).

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|--------------------------|------------------|
| R-CLASS3-R3-1 | n | `kernel/src/sched/scheduler.rs:4127-4231,5133,1948-1955,5067-5085` | the corrective's "skipping is always correct … a refusal's occupant-keyed restore drains the speculative row" is wrong on the refuse arm: the restores write only `dying`; a deleter marking inside record→commit (:1369→:1404, spanning `destroy_cspace`) whose victim tick-parks Inactive (:1952) BEFORE the deleter's erase reaches the authoritative gates can refuse there (`switch_out_pending`/`q.current`, is_migrating, vCPU) — the restore leaves an Inactive thread that never resumes and a speculative row no path drains (every sweep arm now requires `*committed`; no `release_pending_exit` runs before `*thread = None`); bounded — one 8-slot row plus the half-exited corpse, healed by a retried door delete or by index-recycle+exit (the idx-scoped commit promotes the stale row for the reaper); strictly better than the speculative destroy it replaced | residual of R2-1's own defect window, one ordering deeper |
| R-CLASS3-R3-2 | n | `kernel/src/sched/scheduler.rs:5067-5085,5128-5133,4911-4916` | snapshot-vs-live split: `*committed` is read off the `due` snapshot while the incumbent probe and its generation are read live — a row consumed inside the snapshot→probe window leaves a stale committed=true pairing with whatever now occupies the index; a recycled `dying && Inactive` occupant minted inside ~two lock ops takes the reaper-erase leg (generation revalidation passes — it IS the incumbent), gets stamped `KILLED | TEARDOWN` over its deleter's reason, and — via the reaping path — skips the keyed release of its own speculative record; requires consume + recycle + configure + mark + park inside the probe latency: practically unreachable, pre-existing shape the gate did not create and cannot filter | pre-existing, surfaced by the provenance analysis |

## Verified closures (mechanism level)

**R-CLASS3-R2-1 — CLOSED.** The arm is
`Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive && *committed =>`
(:5128); the ungated form is gone, and the `!dying && *committed`
drain arm, the `None if *committed` erased-incumbent arm, and the
`_ => None` skip are untouched.

*`*committed` binding provenance — the attack's due-snapshot question
resolves clean.* `due` is copied under `PENDING_EXIT_VSPACES.lock()`
(:5067-5077) and destructured per row
(`for (idx, vspace, vspace_gen, committed) in due.iter()` :5079), so
the gate reads the record's state at snapshot time — identical
provenance to the `None` arm the R2 review already cleared. Staleness
is bounded to a one-pass delay: `committed` is monotone —
`mark_dying_commit_pending_exit` writes only `slot.3 = true`
(:4804) under the same THREADS hold as the dying mark, and the only
`false` writers are whole-row clears (release :4781, consume :4950,
init) — so a stale-false skip on a row that committed post-snapshot
re-reads `true` next pass. No starvation.

*The "consumed record → never reap → leak" probe fails.* For a
committed incumbent to be skipped forever, `committed` must read
false permanently — but a live committed row reads true on the next
snapshot (the loop re-snapshots every `clear_last_switched_out`
pass), and a cleared row means the record was already consumed or
released — i.e. its destroy already ran or was correctly abandoned.
Consume is resolve-gated (the `resolved` arm :4937-4954 only drops
the row after the destroy fully settles), so a consumed row implies
the VSpace leg already converged — nothing left to reap. A
concurrent erase+recreate between snapshot and probe does not strand
a *committed* incumbent either: the incumbent probe is live — if the
record's owner was erased mid-window the probe reads `None` or the
new occupant, and the reap legs are still keyed on the snapshot
triple (consume :4950, destroy args) so they hit only the stale
incarnation. The one residual the provenance split leaves open is
R-CLASS3-R3-2 above.

*Skip-is-correct claim — mostly verified, one hole.* Producers of
`dying && Inactive` over a speculative record: the exit's own mark is
indivisible with commit (`mark_dying_commit_pending_exit` under one
THREADS hold), so a self-marked thread's record is never speculative
— only a deleter's T2 mark (:4068) plus the victim's tick-park
(:1952-1955, the arm that exists to park marked-Running currents)
manufactures the shape. If the deleter's erase then SUCCEEDS, its
keyed release (:4357-4361) drains the row — the claimed drain holds.
If the erase is REFUSED after the victim parked, the restore
(:4127-4231 ×6) undoes only the mark and the speculative row strands
— that sub-case is the R-CLASS3-R3-1 filing, not a reopening of
R2-1's hazard class (no live VSpace is destroyed).

**R-CLASS3-R2-2 — CLOSED.** `release_pending_exit(thread_idx,
vspace, vspace_generation)` (:4772-4785) clears only rows matching
the full triple — the same identity the reaper's consume (:4950) and
the fail-closed restores key on. Both call sites pass a recorded
identity: the door erase captures `erased_vspace` /
`erased_vspace_gen` inside the CQ+THREADS hold BEFORE `*thread =
None` (:4283-4286 → :4310 → :4357-4361), so the release hits exactly
the record minted for the erased incarnation; the SYS_PROCESS_EXIT
`destroy_cspace`-failure rollback passes its own `(self_idx,
own_vspace, own_vspace_generation)` (mod.rs:1393-1397) — the identity
`record_pending_exit` minted at :1369. A stale committed record
cannot be eaten either: `pending_exit_committed` refuses door erases
while one stands, so the post-erase release only ever drains
speculative leftovers of the SAME incarnation. Call-site census:
exactly two `release_pending_exit(` invocations kernel-wide
(scheduler :4361, mod.rs :1393) — no third caller missed; the
reaper's consume is a separate keyed clear, not a release, matching
the documented split. The release remains reachable for
genuinely-dead incumbents unchanged — the erased occupant's own
speculative record always matches the captured triple
(`configure_user_thread` requires `Inactive`, so an exiting thread's
vspace identity cannot drift between record and erase).

**R-CLASS3-R2-3 — CLOSED.** `match reaping`'s `true` arm stamps
`record_exit_status(thread_idx, dead_generation,
(EXIT_CLASS_KILLED << 32) | EXIT_REASON_KERNEL_TEARDOWN)` inside the
same CQ+THREADS hold ahead of `*thread = None` (:4303-4310) —
stamp-then-erase intact, symmetric with the `false` arm's
`KILLED | kill_reason`. `dead_generation` is bound with the T2 mark
(:4068) and re-validated by the gates, so the stamp keys the erased
incarnation.

*First-terminal-wins ordering — the status-lying probe fails.* The
KILLED|TEARDOWN stamp can only land where the victim's own terminal
record never did. For the reaper erase to fire, the sweep must have
probed `dying && Inactive && committed`; the victim's own
`record_exit_status` (mod.rs:1412-1415) runs while it is still
Running on its own CPU, strictly between commit (:1404) and
`block_current(Inactive)` (:1419). Two sub-cases exhaust the window:
(a) the victim ran its EXITED write then parked — the record stands
and the reaper stamp is a same-key no-op (`First-terminal-wins —
the standing record is final` :4653-4656, serialized on the
EXIT_STATUS leaf lock); (b) the victim's tick-park beat its own write
(the defect window) — an Inactive thread never re-runs, so the EXITED
write never executes and the reaper stamp is the only record the
death gets. There is no schedule where the victim's EXITED write
races the reaper stamp and loses truthfully: the write requires the
victim Running while the erase requires it probed Inactive — mutually
exclusive states on one thread. A standing FAULTED record survives
the same rule. `delete_thread_reaping` still passes `true, 0` — the
unused `kill_reason` and the TEARDOWN reason are both correct: the
reaper path authors the kernel's own teardown record.

*Ordering after the fix:* both committed refusals (:4048, :4142)
still precede the erase; the `!reaping`-gated keyed release still
follows it; the stamp sits inside the hold before the slot clear.
`if !reaping {` census is 1, `match reaping {` census is 1 — the
stamp-then-erase shape is singular. `EXIT_STATUS` stays leaf-ordered
(taken under CQ+THREADS, same as the `false` arm the merged tree
already shipped) — no new lock edge.

## Cross-checks

**kernel/src +62 — no dead scaffolding.** The growth decomposes to
sched +54 / syscall +8 (R0_14 cells 7,714→7,768 / 9,363→9,371, total
149,520→149,582): the `*committed` gate + its comment, the
`erased_vspace`/`erased_vspace_gen` captures, the re-signatured
release body, the `true` stamp arm, and doc rewrites. No new pub
items, no uncalled helpers — `delete_thread_reaping`'s `0`
`kill_reason` argument is documented-unused by signature, not dead
code.

**Merged-truth cells bind:** `recount:kernel_loc` ⇒ `149_582` in both
central-table rows; u64::MAX census cell 1219 (`r_class_audit2`);
`record_exit_status` write-site census 12 (scheduler 9 / mod.rs 2 /
interrupts.rs 1 — the reaper arm is the +1 both the corr pin and the
re-aimed r_exit_status_r2_corr pin record); disjunct-admission census
held at 17 and central-table users at 61 (this pin file uses neither
helper and adds no `||`-joined admission).

**ABI §13 row — wire unchanged.** The manifest drift is exactly the
`SYS_PROCESS_EXIT` dispatch `body` sha256 (`e8ee9c8a…` →
`cde72e1a…`) — the keyed `release_pending_exit` rollback call inside
the arm body — plus the `class3-r3-corr` amendment row itself. The
syscall diff is that call + comments; no door's args, return, or
refusal shape changed. The `SYS_TCB_EXIT_STATUS` row's wire shape is
untouched — the reaper stamp is a value in the KILLED class's
already-amended low-32 code space, not a contract change. §8
record-class classification is correct.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (default + `virtio` + `bringup-self-tests` + `iommu-program`) +
  `cargo check` for veridian-shared, shell, userland_rt, assistant,
  init, registry, bootcheck
- crate tests: `cargo test --manifest-path
  crates/veridian-vfs-core/Cargo.toml` (+ microtensor-core,
  microtensor-kv-cache) from /tmp
- verbatim tails in
  `kernel/logs/solo-integration/class3-r3-rev-1.cmd.txt`
