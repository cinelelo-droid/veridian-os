# REVIEW: IPC-FASE6 -- hostile independent review

Lane reviewed: `feat/ipc-fase6` (PR #178) -- IPC Fase 6, the
doc-heavy/code-light phase: `pi-inheritance-order` documented as
best-effort plus the `CAP_SPACE` no-decomposition decision record.
Reviewed at head `b2f830bfe` (the lane tip already contains the
`origin/wave1/integration` tip -- merge-base `8331c706f` is inside
the head; content commit `494a671e5`). Read-only on production +
sibling lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 1M / 2m / 2n

Every mechanism claim re-derives against committed artifacts: the
abort-all-on-contention ordered scan, the FIFO tie-break, the
per-node instant reads, the CAP_SPACE record (single global mutex,
SYS_SEND's two holds, the `CORE_QUEUE_COUNT = 4` rationale, the
model-first revisit gate), the hard-RT absence sweep, the feature
gates staying off the default profile, and the docstring-only
kernel diff. The findings are: the best-effort record understates
the abort consequence -- a contended scan is indistinguishable from
an empty queue at every consult, so already-queued live peers are
stranded while the caller parks (M, with the REPLY_RECV leg
described as a fallback when its miss arm actually parks); the
would-block error name misspelled on four surfaces and pinned
verbatim (m); the model doc overclaims the abort mechanics add no
new state (m); the two peek docstrings missed the requalification
(n); the ADR cites the wrong faithfulness-map line (n).

## Re-derivations (zero trust, against committed artifacts)

### Ordered-select mechanism -- SOUND (record understates the
### consequence: F-1)

`endpoint.rs`'s `select_max_effective` is a single
`for _ in 0..MAX_THREADS` walk that `try_lock`s every queued node:
`let g = THREADS[idx].try_lock()?;` -- the `?` aborts the WHOLE
selection on the first contended node, before the dying/bound
filters run, so even a node the walk would itself skip aborts it.
The tie-break `Some((_, b_eff)) if b_eff >= eff => {}` keeps the
earliest index among equals -- FIFO among equals, exactly as the
dispositions record. `effective_priority` is read per-node at
different instants inside each lock -- the docstring's bounded-
staleness wording is accurate (writes re-derive at the closed D4
set: donation 1416/1453, SET_PRIORITY recompute 3466, create-init
1751/1809 in scheduler.rs). `select_recv_ordered` /
`select_send_ordered` route the fastpath consults through it; the
leg-1 miss arm is `None => return 0` -- a genuine slowpath
fallback. The leg-2 miss arm is NOT a fallback: it parks the
caller (`BlockedOnReceive` + `push_recv` + context switch +
`return 1`) -- the empty-queue arm verbatim. See F-1.

### CAP_SPACE no-decomposition record -- SOUND

`space.rs:872`: `pub static CAP_SPACE: Mutex<CapabilitySpace>` --
one global mutex; every capability op and IPC-with-caps door runs
under it. SYS_SEND's two holds re-derive verbatim: the consult-pop
hold (`CAP_SPACE.lock().ipc_endpoint_send_window_checked` at
~mod.rs:710) and the combined commit hold
(`CAP_SPACE.lock().ipc_deposit_and_commit` at ~mod.rs:795) --
"CAP_SPACE -> THREADS[receiver]" ordering named correctly. The
Fase-1 window-veto / refused-sender sweep plumbing is present
(`ipc_endpoint_pop_send_window_checked` :12826,
`ipc_skip_refused_senders` :12763, the NB window-checked twins
:12699/:12812). The `CORE_QUEUE_COUNT = 4` rationale and the
model-first decomposition gate (the Fase-0 model's lock topology
reproduces `CAP_SPACE -> THREADS[i]`) are recorded honestly;
MCS-style scheduling contexts are named for a separate ADR, not
written. No overclaim found.

### Hard-RT sweep -- SOUND

Re-ran the sweep against contract, ADR, lane doc, and kernel
docstrings for real-time/worst-case/guaranteed-delivery/deadline-
ordering phrasing: none found. The contract adds the explicit "No
real-time guarantee exists anywhere in this contract" sentence and
scopes R15 to bounding the WAIT, never wake order, delivery order,
or service time. `effective_priority` is consistently called a
scheduling hint. No missed overclaim.

### Model "deliberately unmodelled" note -- SOUND in the
### faithfulness map; OVERCLAIM in model.rs (F-3)

`ipc-model/src/lib.rs` carries the new faithfulness-map row
"| ordered delivery under `pi-inheritance-order` (Fase 6) |
unmodelled -- see below |" plus the prose note -- both scoped to
the selection index, which is honest: the model's bind arms fire
only when `first_live_recv`/`first_live_send_recv` return `None`
(e.g. model.rs:1560/:1687), and every invariant is stated over the
wait lifecycle, so the ordered PICK genuinely adds no enumerated
state. But `model.rs`'s `## Selection order` note extends the
claim to "its try_lock-abort best-effort mechanics add no new
state or transition" -- false: the abort outcome (park-despite-
live-peer) IS a production state the model never reaches (F-3).
The header's Fase-0..6 repair re-derives (Fase 4 was already in
the map).

### Kernel diff docstring-only -- SOUND

The lane's `kernel/src` diff touches exactly two files
(`ipc/endpoint.rs`, `arch/x86_64/syscall.rs`) and every changed
line is a comment: the three `Best-effort (IPC Fase 6)` docstring
blocks + the two C2-D5 fastpath comments. Zero behavioral code;
the pre-existing `try_lock`-abort mechanics are untouched
(mechanism anchors verified verbatim). `pi-inheritance` and
`pi-inheritance-order` stay off the default profile
(`kernel/Cargo.toml` -- `pi-inheritance-order = ["pi-inheritance"]`,
"the default profile carries no PI code").

### Pin battery needles -- SOUND in shape; two needles pin the
### defects verbatim (F-1's leg-2 wording, F-2)

`r_ipc_fase6.rs` carries 8 `#[test]`s pinning dispositions /
feature-list split / RT-sweep absence / best-effort comments /
gates-off-default / model note / bookkeeping -- the audit surface
the lane claimed. Two needles assert the defective text verbatim:
`"SYS_ERR_IPC_WOULDBLOCK"` (the misspelling, F-2) and
`"O(n)scanandthelegfallsbacklikeeveryfastpathmiss"` (the leg-2
misstatement, F-1) -- both must be re-aimed by the corr lane. The
battery is otherwise sound and carries zero census strings.

## Findings

### F-IPC6-REV-1 (M) -- the record understates the abort
### consequence; the REPLY_RECV leg is described as a fallback

Every ordered consult conflates "contention-aborted scan" with
"empty queue": `pop_send`/`pop_recv` propagate the abort as `None`,
and every caller's `None` arm is the empty-queue arm --
`send()`'s else arm parks the sender (`push_send` + `Blocked`),
`receive()`'s else arm parks the receiver (`push_recv` +
`Blocked`), `send_nb`/`receive_nb` return `WouldBlock`, the
fastpath leg-1 returns 0, the REPLY_RECV chained leg parks the
server, and the `peek_*` consults return `None` (veto silently
skipped). A live deliverable peer stays queued while the caller
parks: `push_send`/`push_recv` enqueue only -- neither drains the
opposite queue -- so an endpoint can hold LIVE waiters on both
queues at once, a state the FIFO path cannot produce and the
Fase-0 model never enumerates. Nothing re-drives the stranded
rendezvous: progress requires an unrelated NEW arrival on the
endpoint (a fresh consult that wins the scan) or a parked waiter's
own R15 deadline firing (take_ipc_timeout dequeues it). The
contract's dispositions name only caller-side outcomes ("the
blocking caller queues itself ... the fastpath falls back to the
slowpath") and never name the peer-side consequence -- and "the
fastpath falls back to the slowpath" is flat wrong for leg 2 (the
leg-2 kernel comment repeats it: "the leg falls back like every
fastpath miss", syscall.rs:~835).

Fixed state: the dispositions disclose that a contended scan is
indistinguishable from an empty queue at every consult, name the
stranded-peer consequence (live waiters on both queues; progress
via external arrival or deadline only), and describe leg-2's miss
arm as the park it commits. Defect pin:
`defect_m_ipc6_rev1_abort_consequence_must_be_disclosed`.

### F-IPC6-REV-2 (m) -- `SYS_ERR_IPC_WOULDBLOCK` misspelling
### ratified on four surfaces

The ABI constant is `SYS_ERR_IPC_WOULD_BLOCK`
(`kernel/src/syscall/abi.rs:672` = `u64::MAX - 25`; the contract's
error table spells it correctly at :113 and the Fase-2
dispositions at :976/:987/:988/:992). The misspelled
`SYS_ERR_IPC_WOULDBLOCK` is carried at contract:1112, lane doc
:12, the TRACK-U impl row, and `r_ipc_fase6.rs` :10/:118 -- the
pin anchors the wrong name verbatim, so the battery ratifies it.

Fixed state: `SYS_ERR_IPC_WOULD_BLOCK` spelled correctly on every
surface; the impl pin's needle re-aimed. Defect pin:
`defect_m_ipc6_rev2_would_block_name_misspelled`.

### F-IPC6-REV-3 (m) -- model.rs overclaims the abort mechanics
### add no new state

`model.rs`'s `## Selection order` note: "`pi-inheritance-order`'s
highest-effective-priority pick and its try_lock-abort best-effort
mechanics add no new state or transition". The selection-index
part is honest (the lib.rs faithfulness map scopes it correctly);
the abort-mechanics part is false -- an aborted consult parks the
caller while live opposite-side peers stay queued, and the model's
bind arms fire only when no live peer exists, so the
park-despite-live-peer outcome is a production state
`Model::step` never enumerates. The ADR row repeats the "zero
estados novos" claim.

Fixed state: the note scopes the "no new state or transition"
claim to the selection index and names the abort outcome as the
additional unmodelled edge (or the model actually enumerates it).
Defect pin: `defect_m_ipc6_rev3_model_note_overclaims_no_new_state`.

### F-IPC6-REV-4 (n) -- the `peek_*` docstrings missed the
### best-effort requalification

`peek_recv_candidate`/`peek_send_candidate` still read "READ-ONLY
mirror of the candidate `pop_*` would choose next -- the first
deliverable receiver/sender" with no Fase-6 qualifier: under
`pi-inheritance-order` they call `select_*_ordered()` -- the same
abortable scan -- and return `None` despite live candidates (the
Fase-1 window-veto consult then silently skips for that attempt;
the commit-leg `DepositCommitError::WindowRefused` recheck
backstops the window rule, so this is wording, not a semantic
hole). "The first deliverable" is FIFO-frame wording for an
ordered pick. The ADR's sweep claims every observable site was
qualified -- this pair was missed.

Fixed state: the peek docstrings carry the qualifier, or the ADR
names the omission. Defect pin:
`defect_n_ipc6_rev4_peek_docstrings_unqualified`.

### F-IPC6-REV-5 (n) -- the ADR cites the wrong faithfulness-map
### line

ADR Decisao C says the selection-unmodelled assumption "passa a
estar escrito no mapa de fidelidade de `lib.rs` (a linha "pop
arm")" -- it actually landed as a NEW dedicated row ("| ordered
delivery under `pi-inheritance-order` (Fase 6) | unmodelled -- see
below |") plus the prose note below the table; the pop-arm row
itself is unchanged.

Fixed state: the cite names the actual artifact (the dedicated
row + note). Defect pin: `defect_n_ipc6_rev5_adr_cites_wrong_map_line`.

## Verified-not-findings

Every other claim re-derived clean: the abort-all-on-contention
scan and FIFO tie-break (mechanism verbatim), per-node instant
reads + closed D4 staleness set + D6 `SchedContext` CPU-time
authority (write sites 1416/1453/3466/1751/1809), both PI gates
off the default profile, the contract feature-list split, the
"head"-as-selection-candidate redefinition, the hard-RT audit
sentence (sweep re-run -- zero hits), the CAP_SPACE record (mutex,
two SYS_SEND holds, `CORE_QUEUE_COUNT = 4`, `MAX_THREADS = 256`
bound, model-first gate, MCS named-not-written), the Fase-0 model
header repair, the docstring-only kernel diff (two files, comments
only), `WindowRefused` commit-leg backstop + `push_recv_front`
restore + `SYS_ERR_IPC_NO_RECV_SLOTS` on veto-miss, the sidecar's
honest 8007-pass/400-fail classification + abi-freeze PASS tail +
post-merge fuse note, and TRACK-U/row/bookkeeping claims (8 tests
in `r_ipc_fase6.rs`).

## Corrective addendum (corr-ipc-fase6)

All five findings are resolved on `corr/ipc-fase6` by the
corrective lane -- ledger `docs/tracku/IPC_FASE6_CORR.md`.

| id | status | closure |
|----|--------|---------|
| F-IPC6-REV-1 | CLOSED | The Fase-6 dispositions and ADR Decisao A now disclose that a contended scan is indistinguishable from an empty queue at every consult and name the peer-side consequence -- already-queued live peers stay stranded while the caller parks (both endpoint queues can hold live waiters at once; `push_send`/`push_recv` enqueue only, neither drains the opposite queue); progress requires a new arrival on the endpoint or a parked waiter's own R15 deadline. The REPLY_RECV chained leg's miss arm is described as the park it commits (`BlockedOnReceive` + `push_recv` + `return 1`) on every carrier -- contract, ADR, lane doc, impl pin header, and the syscall.rs leg-2 comment (the impl pin's leg-2 needle re-aimed to the parked wording). |
| F-IPC6-REV-2 | CLOSED | `SYS_ERR_IPC_WOULD_BLOCK` (abi.rs:672 = `u64::MAX - 25`) is spelled correctly on all four surfaces -- the contract dispositions, the lane doc, the TRACK-U impl row, and the impl pin's header + contract anchor needle (re-aimed to the correct spelling). |
| F-IPC6-REV-3 | CLOSED | `model.rs`'s `## Selection order` scopes the "no new state or transition" claim to the selection index and names the abort outcome -- park-despite-live-peer, both queues holding live waiters -- as the production state `Model::step` never enumerates; the ADR's Decisao C and the ipc-model `lib.rs` faithfulness note carry the same scoping. |
| F-IPC6-REV-4 | CLOSED | `peek_recv_candidate`/`peek_send_candidate` docstrings carry the qualifier -- under `pi-inheritance-order` they run the same abortable ordered scan and return `None` despite live candidates (the window veto silently skips; the commit-leg `WindowRefused` recheck backstops the window rule) -- and the ADR sweep table now names the pair. |
| F-IPC6-REV-5 | CLOSED | ADR Decisao C cites the actual artifact -- the dedicated faithfulness-map row `ordered delivery under pi-inheritance-order (Fase 6) | unmodelled` plus the prose note below the table. |

Defect pins: `defect_m_ipc6_rev1_abort_consequence_must_be_disclosed`,
`defect_m_ipc6_rev2_would_block_name_misspelled`,
`defect_m_ipc6_rev3_model_note_overclaims_no_new_state`,
`defect_n_ipc6_rev4_peek_docstrings_unqualified`,
`defect_n_ipc6_rev5_adr_cites_wrong_map_line` -- all assert the
correct post-fix state and flip green on this lane with zero
edits to this file's findings. Verdict carried: REVISE resolved,
0c/1M/2m/2n all dispositioned.
