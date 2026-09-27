# REVIEW-CLASS3-R1 — adversarial review of the class3-r1 corrective

Date: 2026-09-27. Branch `rev/class-3-r1` off `hoplite/parion-f1e092d0`
tip `bbc9a93d` (the corrective is merged: content commit `a06165bf`
`class3-r1-corr: ×1` at merges `869172d9`/`bbc9a93d`). Review lane —
read-only: findings filed, no code fixed (pin module + this report +
ledger row + sidecar only; zero kernel/src bytes moved). Commit
`class3-r1-rev-1: ×N`; pins module `r_class3_r1_rev1`
(`kernel/tests/r01a-host/src/r_class3_r1_rev1.rs`).

Under review: `docs/corr/CLASS3-R1-CORRECTIVE.md` — the corrective for
`docs/reviews/REVIEW-CLASS3.md` (`rev/class-3`, REVISE 0c/0M/1m/3n),
claiming closure of R-CLASS3-1 (m; pending-exit retention dead code)
plus R-CLASS3-2/3/4 (n; tmpfs CREATE-existing remanence, unchecked
int4 group count, idx-scoped consume race).

Verdict: **REVISE** — `0c/0M/1m/1n` (0 critical / 0 major / 1 minor /
1 note). All four claimed closures verify at mechanism level on the
merged tip, and probes (a)–(e) mostly come back clean. **The fix for
R-CLASS3-1 introduces a new race**: the sweep's erased-incumbent
re-drive arm (`None => Some(None)`, scheduler.rs:4830) does not
discriminate committed from *speculative* records, and the door
erase's release runs AFTER the slot is freed (:4188 erase → :4231
release) — a concurrent sweep inside that gap destroy-drives a pending
exit that was still abortable.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|--------------------------|------------------|
| R-CLASS3-R1-1 | m | `kernel/src/sched/scheduler.rs:4188,4230-4231,4792-4835`; `kernel/src/syscall/mod.rs:1369-1404` | NEW: `None`-incumbent destroy-only arm fires on UNCOMMITTED records — a door erase's `release_pending_exit` is post-`None` (uart poll + 4×CORE_QUEUES in between), so a racing `clear_last_switched_out` whose `due` snapshot caught the record and whose incumbent probe lands post-erase sees `None => Some(None)` and runs `destroy_vspace` on a speculative (still-abortable) teardown; `mark_dying_commit_pending_exit`'s idx-scoped commit loop (:4541-4545) additionally promotes a surviving stale record via the recycled occupant's own commit | regression in R-CLASS3-1's fix |
| R-CLASS3-R1-2 | n | `kernel/src/sched/scheduler.rs:4073,4085,4096,4119,4129,4139 vs 4829` | the new stale-drain arm (`!dying && *committed`) composes badly with the pre-existing fail-closed mark restore `was_dying ‖ pending_exit_committed`: a door delete refused inside the stale-committed window leaves `dying=true` on the innocent recycled occupant, which then fails the `!dying` probe — the record stops being drain-eligible and keeps refusing+re-poisoning door deletes until the occupant reaches Inactive (which `dying` itself may prevent) | composition residue, latent-dependent |

## Verified closures (mechanism level)

**R-CLASS3-1 (both holes) — CLOSED**, with new residual
R-CLASS3-R1-1/-2.

*Release precedes the gate:* the `release_pending_exit(thread_idx)`
call site census is exactly 1 and sits inside
`if !reaping` at scheduler.rs:4230-4232 — the reaper's own erase
(`delete_thread_reaping` → `delete_thread_impl(.., true)`, :3946-3951)
no longer drops the record mid-reap, so `resolved` (:4651-4673) is the
sole owner of its fate. Both log arms are now honest — `RETAINED`
prints only on a record that actually survived (non-resolved destroy),
`dropped — destroy settled` on terminal-complete refusals.

*Retained records are re-driven:* the sweep collects full
`(idx, vspace, vspace_gen, committed)` records (:4792-4803) and maps
the incumbent probe (:4823-4833): dying+Inactive → `Some(Some(gen))`
full reap; slot `None` or `!dying`-and-committed → `Some(None)`
destroy-only; anything else → `None` skip. Within `reap_exited_thread`
(:4588-4720) the leg order is destroy → still-active early return →
conditional erase → resolved classify → keyed consume behind
`if resolved` — a still-active VSpace returns before the erase so the
record stays for the next sweep, `Err("thread not found")` on the
erase is treated as already-erased so the gate still runs, and the
identity-pinned destroy (`vspace, vspace_gen` — F-MEM-REV-1-1) means a
retried destroy on an erased-record pass hits the committed tombstone
(`vspace already destroyed` ∈ the resolved list) and converges. On the
exact path the prior review flagged — partial destroy with a committed
tombstone — pass N retains the record (erase landed, `resolved=false`),
pass N+1 sees `None` incumbent, retries destroy, gets the tombstone
refusal, resolves, consumes. **The retention is now live code.**

**Probe (a) — door release cannot leak a committed record: PROVEN.**
Two committed-refusal gates precede the release: the preflight
`if !reaping && pending_exit_committed(thread_idx)` at :3995 and the
authoritative re-check at :4084, the latter inside the same
CORE_QUEUES+THREADS hold that proceeds to `*thread = None` (:4188).
Commit is indivisible with the dying mark
(`mark_dying_commit_pending_exit` flips both under one THREADS hold,
:4535-4546) and the only committer is the exiting thread running its
own syscall — while it runs it is `q.current` on its CPU, refused at
:4118-4140 ("cannot delete running thread"); while preempted it cannot
execute the commit. A door delete on a `None` slot dies at :3965
("thread not found") before reaching the release; a door delete on a
recycled index carrying a stale committed record refuses at :3995/:4084.
So the release at :4231 only ever sees uncommitted leftovers — matching
the corrective doc's claim.

**Probe (d) — the original M-I1-1 leak does not regress: PROVEN both
directions.** Kill-in-unreaped-Inactive with a committed record: the
door erase hits the committed refusal (:3995/:4084) — the thread and
its record survive for the reaper (the release is no longer needed on
this path; the erase is refused outright). Uncommitted leftover on a
freed index: the door erase proceeds and the :4231 release drains it.
The one nuance is R-CLASS3-R1-1 — inside the erase→release gap the
record is still sweep-visible.

**Probe (b) — the `Option<u64>` incumbent cannot skip a needed destroy
or consume: PROVEN.** Outer `None` skips are conservative: `dying` and
not-yet-Inactive (retry next pass) and a live occupant's own
uncommitted record (destroying its VSpace would be a live teardown —
correctly never driven). `Some(None)` skips ONLY the erase — destroy
and consume still run — and skipping the erase is right in both cases
it covers (slot already free; or a live non-dying occupant that must
not be erased by a stale record). `Some(Some(gen))` is safe even when
the probed incumbent is a recycled occupant that is itself
dying+Inactive: such a thread is terminal regardless of which record
triggered the reap, the erase revalidates the incarnation inside, and
its own pending record still converges destroy-only next pass.

**Probe (c) — the keyed consume cannot collide: PROVEN.** The consume
(:4667-4672) requires `slot.0 == thread_idx && slot.1 == vspace &&
slot.2 == vspace_gen`. A recycled index's fresh record differs in the
vspace phys, or — for a re-issued phys — in the generation (incarnation
minted fresh on re-issue, `next_vspace_generation` monotone). A record
sharing all three fields IS the same record. Records are immutable once
written (only cleared), so under-consume is impossible; and every
`slot.0 == thread_idx` site is fully keyed (exactly one consume site).

**R-CLASS3-2 — CLOSED** (probe e). The CREATE-existing arm runs
`arena[f][..files[f].len as usize].fill(0)` (tmpfs/src/main.rs:457)
BEFORE `files[f].len = 0` (:458) — the scrub covers the pre-truncate
extent, not the post-truncate one. Zero-`len` makes the fill a no-op
(nothing resident — correct); `len <= TMPFS_FILE_CAP` is enforced on
every write (:570), so `[..len]` never overruns the 8 KiB row; the
`fill(0)` census is exactly 2 (CREATE-existing + DELETE). The invariant
"arena bytes beyond `len` are zero" now holds inductively: the only
shrink path scrubs first, writes only grow `len`.

**R-CLASS3-3 — CLOSED.** `from_int4_parts` computes
`let padded = k.checked_add(group_size - 1)?` (microtensor.rs:182-185) —
a wrapping add refuses `None` instead of silently yielding `groups = 0`;
zero `k + group_size - 1` forms survive.

**R-CLASS3-4 — CLOSED** (was real). The consume keys on the full
identity — see probe (c); a fresh record minted for the recycled
index's occupant inside the erase→consume window is never consumed by
the stale reap.

## R-CLASS3-R1-1 — the `None` re-drive arm ignores the record's commit bit (minor)

The corrective added two destroy-only re-drive arms to the sweep. The
recycled-occupant arm correctly requires `*committed`
(`Some(entry) if !entry.tcb.dying && *committed => Some(None)`, :4829).
The erased-incumbent arm does not: `None => Some(None)` (:4830) fires
for ANY record whose slot reads `None` — committed or speculative.

That distinction is load-bearing because slot-free and record-release
are not atomic on the door path. `delete_thread_impl` frees the slot at
:4188 (`*thread = None`), drops both scheduler locks, then runs
`uart_claim_poll` + a per-core FPU-owner sweep (four more lock
acquisitions, :4206-4211) before `release_pending_exit(thread_idx)`
finally clears the record at :4231. Inside that gap the index is free
while the record still stands. A `clear_last_switched_out` on another
CPU (the sweep runs on every switch tail, entry trampoline, and syscall
fastpath — the highest-frequency hook in the kernel) that snapshots
`due` (:4792-4803) while the record stands and probes `THREADS[idx]`
(:4824) after the erase sees `None` and calls
`reap_exited_thread(idx, None, vspace, vspace_gen)` → `destroy_vspace`
on the record.

Why the record can be speculative at that moment: `SYS_PROCESS_EXIT`
mints the record UNCOMMITTED (syscall/mod.rs:1369) and only commits at
:1404 — after `destroy_cspace`, whose failure is a documented abort
(`release_pending_exit`, process fully intact :1386-1392). The
record→commit window spans the whole CSpace teardown, so a preempted
exiting thread (Ready, `q.current` already vacated) passes every door
gate: `pending_exit_committed` is false for the speculative record, the
Ready arm proceeds, the erase frees the slot, and the door's own
release — the correct drain — has not run yet when the window is open.

Consequence when the sweep wins the window: `destroy_vspace` on a
VSpace whose exit never committed. The refusal lattice
(vmm.rs:1809-1878) covers the active-CR3 and live-on-a-CPU cases, an
incarnation mismatch, and the tombstone — but NOT "threads still
bound/blocked inside": a VSpace whose siblings are all blocked reads
not-live on every CPU and is destroyed outright, tables freed to the
PMM under a live (possibly refused-`destroy_cspace`, contract-intact)
process — blocked siblings resume into freed page tables. The flip
side — a still-active refusal — is safe only because the door's own
release then clears the record anyway.

Second-order promotion: `mark_dying_commit_pending_exit` flips
`slot.3 = true` on EVERY slot naming the idx (:4541-4545). A stale
uncommitted record that survives the window (e.g. the destroy refused
still-active and the release already ran? no — release clears it; the
survivor case is a record minted for idx's NEW occupant alongside a
lingering stale row — or a stale uncommitted row left by any future
producer) has its commit bit promoted by the occupant's own commit,
making it eligible for the `!dying && committed` drain arm — the same
speculative-destroy consequence on a slower fuse.

Classification minor rather than major: the window is real but narrow
(one sweep collision inside ~the FPU-sweep span per erase) and the
worst case additionally needs an exiting thread preempted inside the
record→commit span AND a concurrent door delete — R-CLASS2-CORR-1-1
calibration (narrow SMP race, m). The impact is worse than that
precedent's, which is why it is filed m rather than n.

Fix direction (either suffices): gate the arm —
`None if *committed => Some(None)` — an uncommitted record on a freed
slot is the door release's job, and a committed one is precisely the
retained-record case the arm exists for; OR make erase+release atomic
by running `release_pending_exit` before `*thread = None` (the table
lock is already provably nestable under THREADS — every
`pending_exit_committed` call does exactly that).

## R-CLASS3-R1-2 — the stale-drain arm can be defeated by the mark restore (note)

The drain arm requires `!entry.tcb.dying && *committed` (:4829). In the
stale-committed window it exists to serve (committed record standing,
index recycled, live `!dying` occupant), every refused door delete
restores `entry.tcb.dying = was_dying || pending_exit_committed(idx)`
— and the standing record makes that `true`. Six refusal arms
(:4073, :4085, :4096, :4119, :4129, :4139) each leave `dying` set on
the innocent occupant. From then on the probe reads `dying && Running`
→ `_ => None` — the record the refuse was protecting is no longer
drain-eligible, keeps refusing (and re-poisoning) each later door
delete on that index, and converges only when the occupant reaches
Inactive — which `dying` itself obstructs (the mark gates re-enqueue
at the IPC/endpoint sites). Reachable today only through the
retained-record path (the latent huge-leaf partial-destroy arm has no
in-tree mint), so note-class — but the corrective's drain design
assumed `!dying` discriminates "recycled occupant" from "record
owner", and its own sibling's restore breaks that assumption. The arm
should discriminate on record-vs-occupant identity (e.g. compare the
occupant's `vspace`/generation to the record's), not on `!dying`.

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
- verbatim tails in `kernel/logs/solo-integration/class3-r1-rev-1.cmd.txt`
