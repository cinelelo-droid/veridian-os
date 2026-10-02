# CORR-DEEP-AUDIT -- corrective lane

Closes the tail-shape cluster of the deep-interrupt-delivery
audit (`kernel/logs/deep-interrupt-audit/
DEEP-AUDIT-INTERRUPT-DELIVERY.md`, verdict REVISE --
0c/4M/2m/4n, merged @cb94c9f57): F-DA-1, F-DA-2, F-DA-5. This
branch (`corr/deep-interrupt-audit`) is based on
`wave1/integration` tip 2971f6f29 (the corr-w17-clean-reboot
merge). Edits live in `kernel/src/arch/x86_64/vmxrun.rs` (the
consume path) and `kernel/src/vm.rs` (the door-side demote on
both backend arms) plus docs/bookkeeping -- zero `vmm_smoke`/
`shared`/`space.rs` bytes, zero edits to the audit pin file
and zero edits to the report's findings (the addendum is
append-only). F-DA-3, F-DA-4, F-DA-6 are reserved for their
own lanes and stay expected-red.

## F-DA-1 (M) -- a fresh head rotates behind the tail

Finding: the reachable livelock T=[A]->door(B)->deliver(B)->
T=[A] -- a deliverable tail occupant starved forever while
doors kept admitting and delivering newcomers ahead of it.
Each fresh commit took the staged slot, delivered ahead of
the queue, and freed the slot for the next commit; the tail
never drained.

Closure: between the pending-latch restore and the
empty-head promote, the consume now rotates a *fresh* head
behind the queue. A head is fresh when it was taken from the
staged slot at age 0, or when it came from the pending latch
-- both are always the newest successful commit, since the
door refuses to commit behind an occupied slot, so nothing
already queued can postdate it. Such a head (when it is an
external vector, `h >= 32`) appends at the tail end -- its
true FIFO position -- while the tail's front element takes
this entry. A reparked head (`age > 0`) was already the
selected oldest and does not rotate; a `<32` head keeps its
class priority in the delivery block below as before. The
result is bounded starvation: a tail occupant can be
overtaken at most by the tail's own depth before the oldest
always wins the slot.
`defect_da1_older_tail_cannot_starve_behind_new_commits` ->
green (the model's starvation scenario drives 64 fresh
commits behind a parked deliverable 48 and the tail now
drains: the arm fires on the first pass).

## F-DA-2 (m) -- re-queue keeps the tail ordinal

Finding: a blocked retry re-pushed at the tail end, rotating
[A,B] -> [B,A] on every failed delivery -- FIFO violated on
the retry path.

Closure: three sites keep the ordinal.

* Consume requeue (`vmxrun.rs`): a head that fails the
  delivery gate re-inserts at index 0 -- the slot a
  tail-origin head just vacated on promotion. A reparked or
  pending head equally predates every queued element, so
  index 0 is its correct place. The push arm survives for
  the empty-tail case verbatim (it preserves the frozen
  review pin's needle). When the tail is full under requeue
  it can only hold the rotate path's own appended fresh
  commit -- the youngest element -- so the evict drops the
  *last* element with a `w17 tail drop` census line and the
  retry re-takes index 0.
* Consume starve demote (`vmxrun.rs`): a demoted parked head
  re-inserts at index 0 for the same reason -- the tail
  froze while it parked (doors refuse behind the occupied
  slot), so it is the selected oldest. An empty tail's
  index 0 is its end, so both arms collapse there.
* Door-side demote (`vm.rs`, ModelOnly and Vmx arms): the
  demoted occupant's own age picks the ordinal -- `age > 0`
  marks a reparked head (the selected oldest), which
  re-takes the tail front; a fresh commit at age 0 appends
  at the end, its true position.

`defect_da2_running_defer_preserves_tail_fifo` -> green
(the model's fifo scenario now sees [48,49] -> blocked ->
[48,49], and the promoted head is 48).

## F-DA-5 (m) -- ninth-and-later drops print

Finding: the ninth full-tail loss incremented a private
counter but emitted no census record -- the drop cap at 8
prints made later losses invisible.

Closure: every drop site now additionally emits the
aggregate census line `[HYP] w17 <kind> drop vec={:#x}
n={}` whenever the running drop count is a multiple of 8
(`n % 8 == 0`, printing `n + 1`) -- tail drops, starve
drops (vmxrun.rs), and demote drops (both vm.rs arms). Same
`w17 ... drop vec=` grammar as the existing per-drop lines,
so `drop_log`'s ninth drop produces a record and the
counters stay readable in the same channel.
`defect_da5_ninth_drop_is_census_visible` -> green.

## Evidence

The audit's own symbolic model re-runs the counterexample
traces on the fixed source: `rustc` compiles the verbatim
consume/door/relatch slices into the standalone transition
harness, and all ten scenarios exit clean -- the six green
mechanism probes (admit, symmetry, ownership,
priority_pending, age, gate_relatch), the three defect
drivers (starvation, fifo, drop_log), and the
reachable-graph closure, which now reports 3317 canonical
states / 802110 transitions / all 8 occupancy cells / tail
lengths 0..4. The starvation and FIFO-rotation traces are
unreachable under the model on this tree.
`kernel/logs/corr-deep-audit/scenarios.host.txt` records
the run.

Serial-suite delta vs the lane base: exactly the three
defect pins flip red->green; zero previously-green pins
regress (431-failure expected-red baseline minus the three
closures = 428).

## Bookkeeping

* pin file `kernel/tests/r01a-host/src/r_corr_deep_audit.rs`
  (8 tests) -- `pub mod r_corr_deep_audit;` at lib.rs END,
  sorted MODS/ROWS admits.
* TRACK-U END row `| corr-deep-audit |`.
* sidecar `kernel/logs/solo-integration/corr-deep-audit.cmd.txt`.
* `.gitignore` negation `!kernel/logs/corr-deep-audit/**/*.log`.
* audit doc: append-only `## Corrective addendum
  (corr-deep-audit)` with the CLOSED table and the
  defect-pins paragraph.
* US-ASCII throughout.
