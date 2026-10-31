# REVIEW-CLASS3-R2 — adversarial review of the class3-r2 corrective

Date: 2026-09-27. Branch `rev/class-3-r2` off `hoplite/parion-f1e092d0`
tip `e8b13956` (the corrective under review is merged: range
`a672c18a..42cd8536` on its own base, then merge `e8b13956` — the
merged tree additionally carries the exit-status-1 kill-stamp gate).
Review lane — read-only: findings filed, no code fixed (pin module +
this report + ledger row + sidecar only; zero kernel/src bytes moved).
Commit `class3-r2-rev-1: ×N`; pins module `r_class3_r2_rev1`
(`kernel/tests/r01a-host/src/r_class3_r2_rev1.rs`).

Under review: `docs/corr/CLASS3-R2-CORRECTIVE.md` — the corrective for
`docs/reviews/REVIEW-CLASS3-R1.md` (REVISE `0c/0M/1m/1n`), claiming
closure of R-CLASS3-R1-1 (m; unguarded `None`-incumbent re-drive arm
destroy-drove speculative records across the erase→release gap) and
R-CLASS3-R1-2 (n; idx-scoped committed restore poisoned recycled
occupants).

Verdict: **REVISE** — `0c/0M/1m/2n` (0 critical / 0 major / 1 minor /
2 note). Both claimed closures verify at mechanism level on the
merged tip and every attack probe comes back clean. **The committed
guard stops one probe arm short**: the sweep's first arm,
`dying && Inactive`, does not consult `*committed`, and a deleter's
mark plus the victim's own tick-park manufactures exactly that
incumbent shape over a still-speculative record — the same defect
class as R-CLASS3-R1-1 survives through a wider, pre-erase window.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|--------------------------|------------------|
| R-CLASS3-R2-1 | m | `kernel/src/sched/scheduler.rs:5079,4063-4069,1960-1961,4095-4227,4844-4851` | RESIDUAL of R-CLASS3-R1-1: the `*committed` gate covers the `!dying` and `None` probes (:5082-5083) but NOT the `dying && Inactive` arm (:5079) — a door/internal deleter's T2 mark (:4069) on an exiting thread still mid-record→commit (:1369→:1404 window, which spans `destroy_cspace`), followed by the victim's own reschedule parking it Inactive (:1960-1961 — the arm that exists precisely to park marked-Running currents), produces `dying && Inactive` over an UNCOMMITTED record inside the mark→erase span (:4069→:4275, which includes the IPC-queue purge :4075 and the CAP_SPACE bound-object scan :4090 — wider than the post-erase gap the fix closed); a racing sweep destroy-drives the speculative record, refused only while some CPU holds that vspace CR3 — once the last sibling blocks/deschedules, the shared VSpace is torn down under live blockers | same defect class, wider window, different arm — fix incomplete |
| R-CLASS3-R2-2 | n | `kernel/src/sched/scheduler.rs:4275,4318,4735-4742` | the door erase's `release_pending_exit` is unconditional and idx-scoped — a recycled occupant's fresh record minted inside the erase→release gap is eaten by the stale release, leaving its committed exit record-less (vspace leak + permanent Inactive wedge); practically unreachable (full create→configure→start→run-to-record inside ~5 lock ops), pre-existing shape, and the rejected atomic erase+release variant would have closed it too | pre-existing, surfaced by the rejected-alternative analysis |
| R-CLASS3-R2-3 | n | `kernel/src/sched/scheduler.rs:4340-4346,4878-4883,1410` | merge-composition residue with exit-status-1: when the reaper erase wins the R2-1 race, `if !reaping` skips the door's `KILLED` stamp (:4341) and the victim's own `EXITED` (:1410) never ran — a killed-mid-exit thread is exit-status-silent where the door path would have stamped; informational divergence, no allocator harm | latent under R2-1's window only |

## Verified closures (mechanism level)

**R-CLASS3-R1-1 — CLOSED** (with residual R-CLASS3-R2-1 through the
ungated sibling arm).

The bare `None => Some(None)` arm is gone; the erased-incumbent arm is
`None if *committed => Some(None)` (:5083), symmetric with the
`!dying && *committed` drain arm (:5082). Attack enumerated:

*Every `None`-incumbent producer:* `THREADS[i] = None` is written at
exactly two sites — the erase :4275 (door and reaping paths converge
through `delete_thread_impl`) and the feature-gated alloc-storm probe
:1016 (placeholder slots that can never hold exit records). For a
`None` incumbent to coexist with an UNCOMMITTED record, the record's
owner must have been erased while its record was still speculative —
the door path is the unique producer, and the only window is
erase→release. Commit-indivisibility closes the pre-erase routes: a
committed record is refused at :4044 (preflight) and :4138
(authoritative, under the same THREADS hold that proceeds to :4275),
and a commit cannot land *after* the mark — the committer is the
exiting thread itself, and once marked it is never re-picked
(`pick_next_inner`'s `!dying` :1895; a marked Running parks Inactive at
:1960-1961 rather than re-entering Ready). The gap's uncommitted record
is drained by the unconditional post-erase `release_pending_exit`
(:4318, straight-line from :4277 — no early return between erase and
release). Verified: no leak, no destroy-drive on speculative records
through the `None` probe.

*`*committed` provenance:* `due` is a snapshot of all 8 slots copied
under `PENDING_EXIT_VSPACES.lock()` at :5034-5045; the loop
destructures `(idx, vspace, vspace_gen, committed)` per row (:5046),
so `*committed` is in scope at the arm and reads the record's state at
snapshot time. Staleness is bounded to a one-pass delay: `committed`
is monotone (rows are cleared or committed, never un-committed), so a
stale `false` on a row that committed post-snapshot skips one sweep and
re-reads `true` next pass — no starvation. A stale-false on a `None`
incumbent cannot strand anything: `None` means the owner is already
erased, so a committed row seen as false in the snapshot was
committed pre-erase and will be re-driven next pass while it still
stands — the record's fate is owned by the consume leg, not by any
single pass.

*Ordering after the fix:* committed refusals (:4044, :4138) precede
`*thread = None` (:4275); the door-only release gate sits after
(:4317-4318); the merged tree's kill-stamp gate (`if !reaping` at
:4340) appends after the release without disturbing the order. No new
erase→consume window was introduced — the consume remains keyed on the
record's full `(idx, vspace, gen)` (:4911), and the `still-active`
refusal returns pre-erase (:4845-4851) so the record survives for the
next pass.

*Rejection of atomic erase+release — justified, with one caveat.*
Ground 1's load-bearing argument is right but its parenthetical
mis-locates the hazard: there is no refusal "downstream of the free"
(the path :4275→:4318 is straight-line). The real reason pre-erase
release is unsound: a gate refusal AFTER a dropped record leaves the
uncommitted incumbent record-less, and its resumed exit cannot
re-record — `record_pending_exit` runs once at :1369 — so its commit
promotes nothing and the exit wedges record-less. Ground 2's "zero
benefit" understates: atomicity would have closed the R2-2 residual —
but the core claim stands, because the race flows through the
pre-snapshot `due` copy: atomicity on the live table does nothing for a
stale row already captured, so the committed-bit gate on the snapshot
is the *necessary* fix regardless. The rejection conclusion holds.

**R-CLASS3-R1-2 — CLOSED**, airtight.

All six restore sites (:4122, :4139, :4155, :4191, :4206, :4221) write
the occupant-keyed form
`(entry.tcb.generation == dead_generation && was_dying) ||
pending_exit_committed_for(idx, vspace, vspace_gen)`. `dead_generation`
is bound at :4063/:4068 in the same function scope — checkable at every
site. It cannot alias a recycled occupant: `tcb.generation` is minted
from the global monotone `NEXT_GENERATION` (tcb.rs:473), so a fresh
occupant's generation is never equal to the marked incarnation's —
the `was_dying` disjunct is dead for recycled occupants, and the second
disjunct keys the CURRENT occupant's own `(vspace, vspace_generation)`
(captured live under the same probe hold), which only matches a record
THAT occupant's exit committed — correct restore of its own dying
state, not poisoning. `pending_exit_committed_for` (:4796-4805) keys
the full triple `*idx == thread_idx && *vs == vspace && *gen ==
vspace_generation && *committed`. And the occupant's vspace identity is
immutable mid-exit: `configure_user_thread` requires `state ==
Inactive` (:3647), so an exiting thread's recorded-vs-actual vspace
can't drift between record and restore. The idx-scoped
`pending_exit_committed` (:4778) is correctly retained only for the two
refusal gates where the mark is taken under the same hold.

## Pins — verification against the merged tree

`r_class3_r2_corr`'s pins bind the fixed shape on `e8b13956`: the gated
arm, the absent bare form, the 6-site occupant-keyed census, the
triple-keyed `committed_for`, the post-erase ordering
(`*thread = None` < `if !reaping` < `release_pending_exit`), and the
mock-harness mirrors. The merge's re-aim of the `if !reaping` census
to 2 (release :4317 + kill-stamp :4340) holds on the merged tip. Two
bookkeeping asserts in `r_class3_r2_corr` are strict (`last` ledger row
== `| class3-r2-corr |`, END decl == `pub mod r_class3_r2_corr;`) —
this lane's ledger row and END decl append requires both to gain the
`|| successor_admits(...)` hatch other lanes already carry —
`Re-aim (class3-r2-rev-1)`, marked outside the assert bodies.

## R-CLASS3-R2-1 — the committed guard stops one arm short (minor)

The sweep maps three incumbent probes; only two consult `*committed`:

```
Some(e) if e.dying && e.state == Inactive => Some(Some(gen))  :5079 — UNGATED
Some(e) if !e.dying && *committed         => Some(None)       :5082
None     if *committed                    => Some(None)       :5083
_ => None                                                    :5084
```

The only producer of `dying && Inactive` over an UNCOMMITTED record is
a deleter: T runs `SYS_PROCESS_EXIT` with its record minted at :1369
and still uncommitted (the window spans `destroy_cspace` :1380 — a
process CSpace teardown, a long operation); a door/internal delete on
T's index passes the committed preflight (:4044 — uncommitted passes)
and sets `dying` at :4069 while T is still Running on its own CPU; a
timer IRQ on that CPU hits `reschedule_current_inner`'s
marked-current park (:1960-1961 — written for exactly this
"mark→block window" case per its own comment) and T is `dying &&
Inactive`; D meanwhile is in its mark→erase span (:4069→:4275 —
IPC-queue purge :4075, `tcb_objects_bound_to_thread` under CAP_SPACE
:4090, loop + all six gates). A `clear_last_switched_out` pass on any
other CPU inside that span snapshots the still-uncommitted row, probes
`dying && Inactive`, and runs `reap_exited_thread` — destroy
(:4844) → erase (:4878) → keyed consume. The `still-active` refusal
(:4845-4851) is the only thing standing between the race and the
teardown, and it only helps while some CPU holds the vspace CR3 — a
sibling set blocked in IPC keeps no CR3 loaded, so the destroy lands
and blocked siblings resume into freed page tables. Consequence class
matches R-CLASS3-R1-1; the window is *wider* (mark→erase ≫
erase→release) though more conjunctive (needs deleter mark + tick-park
+ sweep collision + CR3 quiescence).

The gating fix is strictly correct: `dying && Inactive && uncommitted`
is unreachable except via the deleter-mark transient (an uncommitted
record's owner slot-loss implies release or commit-promotion — the
record cannot be stale), and skipping the reap leaves the record to the
deleter's own erase+release or refusal+restore, which is the correct
drain for a speculative record. Suggested shape:
`Some(e) if e.dying && e.state == Inactive && *committed`.

## R-CLASS3-R2-2 — unconditional idx-scoped release vs recycled mint (note)

`release_pending_exit` (:4735-4742) clears every `slot.0 == thread_idx`
without consulting `committed` or generation. Between the free (:4275)
and the release (:4318) the index is live for reissue: a recycled
occupant that runs to `record_pending_exit` inside the gap has its
fresh record eaten by the stale release — its later commit promotes
nothing → committed exit with no record → VSpace leak + permanent
Inactive wedge. Practically unreachable (a full
create→configure→start→schedule→record chain must land inside ~5 lock
ops), and pre-existing — surfaced here because the rejected
atomic-erase+release alternative would have closed it; worth noting
that ground 2 of the rejection ("zero benefit") overstates.

## R-CLASS3-R2-3 — kill-stamp silence under the race (note)

The merged tree's exit-status-1 composition stamps `KILLED` on the
door-erase tail only (`if !reaping`, :4340-4346). When R2-1's reaper
erase wins the race, the stamp is skipped and the victim's own `EXITED`
(:1410) never ran (commit never reached) — a killed-mid-exit thread
leaves no exit-status word, where the door path would have left one.
No allocator or table harm; an exit-status reader sees "no record" for
an event that provably happened. Dies with R2-1's window.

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
- verbatim tails in `kernel/logs/solo-integration/class3-r2-rev-1.cmd.txt`
