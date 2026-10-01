# IPC_FASE6_CORR -- corrective for rev lane `ipc-fase6-rev`

Closes all **5** findings of hostile review `rev-ipc-fase6`
(`docs/reviews/REVIEW_IPC_FASE6.md` -- verdict **REVISE 0c/1M/2m/2n**,
review PR #182 of impl lane `ipc-fase6-pi-honesty` PR #178
@`b2f830bfe`, reviewed at the rev head already fused with
`wave1/integration`).

- Branch: `corr/ipc-fase6` -- branched off the rev head
  `202e32181`, fused with `origin/wave1/integration` tip
  `dc99d9c09` (union merge: TRACK-U + lib.rs conflicts kept both
  sides, incoming rows/decls first, the ipc-fase6 pair last).
- Zero edits to `kernel/tests/r01a-host/src/r_rev_ipc_fase6.rs`;
  zero edits to the review doc's findings (append-only corrective
  addendum, CLOSED count = 5).
- Pins `kernel/tests/r01a-host/src/r_corr_ipc_fase6.rs` (+`pub mod
  r_corr_ipc_fase6;` at lib.rs END, sorted MODS/ROWS admits).
- Sidecar `kernel/logs/solo-integration/corr-ipc-fase6.cmd.txt`.
- Doc-phase corr: the defect pins' asserted shapes were read before
  any edit -- F-4's pin accepts `qualified >= 5 || adr_names`, and
  the green pin `rev_ipc6_kernel_diff_docstring_only_rederived`
  pins the endpoint.rs `Best-effort (IPC Fase 6)` marker count at
  exactly 3, so the peek_* requalification is carried in docstring
  prose (no new marker) plus the ADR naming the pair -- the defect
  pin flips green without reddening the marker census.

## Findings closed

| id | sev | defect pin | fix |
|----|-----|------------|-----|
| F-IPC6-REV-1 | M | `defect_m_ipc6_rev1_abort_consequence_must_be_disclosed` | contract Fase-6 dispositions + ADR Decisao A now disclose that a contended scan is indistinguishable from an empty queue at EVERY consult and name the peer-side consequence verbatim -- already-queued live peers stranded while the caller parks, live waiters possible on both queues at once (`push_send`/`push_recv` enqueue only), progress only via a new arrival or a parked waiter's own R15 deadline (`take_ipc_timeout` dequeue). The REPLY_RECV leg-2 miss arm is described as the park it commits on every carrier: contract ("parks the server"), syscall.rs:834 ("the leg parks the server like an empty queue (BlockedOnReceive + push_recv + return 1) -- no slowpath fallback on this arm"), lane doc, impl pin header; the impl pin's defective leg-2 needle re-aimed to the parked wording. The model's `## Selection order` note enumerates the park-despite-live-peer state as the unmodelled edge (shared with F-3) |
| F-IPC6-REV-2 | m | `defect_m_ipc6_rev2_would_block_name_misspelled` | `SYS_ERR_IPC_WOULD_BLOCK` (abi.rs:672 = `u64::MAX - 25`) spelled correctly on all four surfaces: contract :1112 dispositions, lane doc :12, the TRACK-U `ipc-fase6-pi-honesty` impl row, impl pin `r_ipc_fase6.rs` :10 header + :118 contract anchor needle |
| F-IPC6-REV-3 | m | `defect_m_ipc6_rev3_model_note_overclaims_no_new_state` | `model.rs` `## Selection order` scopes "no new state or transition" to the SELECTION INDEX and names the abort outcome -- an aborted consult parks the caller while live opposite-side peers stay queued (both queues live), a production state `Model::step` never enumerates (bind arms fire only when `first_live_*` returns `None`), with progress via new arrival or R15. ADR Decisao C and the ipc-model `lib.rs` faithfulness note carry the same scoping; the impl pin's `mechanicsaddnonewstateor` needle re-aimed to the scoped wording |
| F-IPC6-REV-4 | n | `defect_n_ipc6_rev4_peek_docstrings_unqualified` | `peek_recv_candidate`/`peek_send_candidate` docstrings requalified -- under `pi-inheritance-order` the candidate is the ordered pick via the same abortable `select_*_ordered` scan; a contended node aborts the consult to `None` even with live peers queued (window veto silently skips; commit-leg `WindowRefused` recheck backstops). The ADR sweep table names the pair. Marker count kept at the pinned 3 -- the qualifier is prose, satisfying the pin's `adr_names` arm |
| F-IPC6-REV-5 | n | `defect_n_ipc6_rev5_adr_cites_wrong_map_line` | ADR Decisao C now cites the actual artifact: the dedicated faithfulness-map row `ordered delivery under pi-inheritance-order (Fase 6) \| unmodelled` plus the prose note below the table (the "pop arm" cite removed) |

## Discipline kept

- Doc-phase lane: production behavior unchanged -- `kernel/src`
  edits are comment-only (the leg-2 park wording + the two peek_*
  docstring qualifiers), matching the review's own doc-only class.
- The review file and the review doc's findings are untouched; the
  addendum is append-only and US-ASCII.
- The impl pin keeps its 8 `#[test]`s (the review's green pin counts
  them); only the three defective needles were re-aimed in place.
- No `Best-effort (IPC Fase 6)` marker added to `peek_*` -- the
  green pin's `== 3` census is preserved (see header note).
- No census strings in this file's pin (`current_value` /
  `expected_count` / `expected_str_len` / `SUCCESSORS_SIZES` all
  absent) -- the corr pin stays out of the central table.
- US-ASCII on every authored line (`--` for em-dash); pre-existing
  unicode on committed lines preserved verbatim.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- serial suite; verbatim tail + EXPECTED-RED classes in
  the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero ABI bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` -- zero
  vmm_smoke bytes on this lane; run as a compile gate.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the pin file --
  clean.
