# W18-STARVE-BOUND CORR -- corrective lane

Closes all four findings of the hostile review
`rev-w18-starve-bound`
(`kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md`,
verdict REVISE -- 0c/0M/4m/0n). This branch
(`corr/w18-starve-bound`) is based on the `wave1/integration`
tip carrying the review's merge. All edits are doc/sidecar/
row honesty corrections -- zero `kernel/src`/`shared/`/
`vmm_smoke` bytes (the mechanical truth was already SOUND),
zero edits to the review pin file, and zero edits to the
review doc's findings (the addendum is append-only).

## F-W18SB-REV-1 (m) -- stale verbatim census literals corrected

Finding: the doc claimed the census void was checked "across
84k+ lines" -- the w17-clean-reboot canonical is 39,719 lines
(the stale figure transposed the sibling w17-inject-starvation
log's 84,141-line size), and doc/sidecar/TRACK-U row cited the
pre-fix run at a stale exits figure where the committed log's
`w4 run done` reads `exits=5090` (:39696).

Closure: every propagation surface corrected in place and
marked `corr (w18-starve-bound):` -- `docs/tracku/
W18_STARVE_BOUND.md` (census-void span + closing bullet), the
`| w18-starve-bound |` TRACK-U row cell, the lib.rs
`r_w18_starve_bound` END comment, and the lane sidecar's
evidence bullet (plus a CORRECTIONS section appended there).
The corr pin re-derives both figures from the artifact itself
(line count computed, `w4 run done` line parsed). The merge
commit message's stale figure stands as history -- commit
messages are immutable.
`defect_m_w18sb_rev1_stale_verbatim_figures` -> green.

## F-W18SB-REV-2 (m) -- residual refuse enumeration completed

Finding: "the only refuse class left is >=32-over->=32" was
false on the very formula the lane verified -- the occupied
pre-pass `occupied && !demotable` rejects every occupied shape
except `vector<32`-over-`staged>=32` and
`vector<32`-over-`pv>=32`.

Closure: the residual-boundary paragraph now enumerates the
complete list vm.rs's own `inject_demotable` comment names:
vector<32 over staged<32 (exception behind a staged exception
or NMI -- the doc's own piece-2 case), >=32 over staged<32,
>=32 over staged>=32 (the class the text used to call the
whole residual), the non-demotable pending-latch shapes (any
vector over `pv<32`; `>=32` over `pv>=32`), and any commit
over an SVM `V_IRQ` still armed. The same complete list rides
the sidecar and the TRACK-U row cell; the impl pin file's
stale phrasings are re-aimed with
`Re-aim (corr-w18-starve-bound)` tags.
`defect_m_w18sb_rev2_refuse_enumeration_incomplete` -> green.

## F-W18SB-REV-3 (m) -- F-DA-1 tail starvation disclosed

Finding: the residual boundary presented ">=32 commits may
wait" as a transient cost and never disclosed the deep-audit's
proven unbounded tail starvation of admitted >=32 commits.

Closure: the corrected paragraph now names it explicitly --
F-DA-1 (`kernel/logs/deep-interrupt-audit/
DEEP-AUDIT-INTERRUPT-DELIVERY.md` L133-163; pin
`defect_da1_older_tail_cannot_starve_behind_new_commits`,
still expected-red on this tree): once an admitted >=32
commit is queued in `staged_inject_tail`, the door never
inspects the tail and `T[0]` promotion only fires when
consume finds `head=None`, so fresh commits can out-compete
an older tail element indefinitely. The exception-scoped
invariant stands (exceptions never enter that tail); the
async residual is now bounded refusal at the door plus
disclosed-unbounded starvation inside the tail channel, and
the sidecar's CORRECTIONS section cites F-DA-1.
`defect_m_w18sb_rev3_tail_starve_residual_unscoped` -> green.

## F-W18SB-REV-4 (m) -- demote print's `exc=` read correctly

Finding: "carrying the exception code into the tail" misread
all three of field, payload, and destination.

Closure: the closing narrative (probe bullet + canonical
bullet) now reads `exc=` as the COMMITTING vector -- the
print's args are `(staged, vector)`, so `exc=0xe` is vector
14 itself -- states that the tail element carries the demoted
head's own `staged_inject_code` (`None` for the ext-int
0xec), and that the committing exception's code rides the
new staged head's `staged_inject_code`. The sidecar evidence
bullet and the impl pin file's stale comment carry the same
correction.
`defect_m_w18sb_rev4_demote_exc_field_misread` -> green.

## Discipline kept

- Zero `kernel/src`/`shared/`/`vmm_smoke`/`tools` bytes --
  every finding was boundary text, not mechanism.
- Zero edits to `r_rev_w18_starve_bound.rs` and zero edits to
  the review doc's findings -- the addendum is append-only.
- Corrections marked `corr (w18-starve-bound):` inline in the
  doc/sidecar/TRACK-U cell and as `Re-aim
  (corr-w18-starve-bound)` tags on the impl pin file's stale
  comments -- history is corrected, not falsified.
- No census-table strings in the corr pin file (the
  `expected_count`/`current_value`/`expected_str_len`/
  `SUCCESSORS_SIZES` tokens never appear), so the central
  users census does not recount -- zero sibling re-aims.
- US-ASCII on all authored text; em-dash written `--`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on the
  touched files (own file clean; pre-existing drift not
  reformatted).

Verbatim gate tails + EXPECTED-RED list live in the sidecar
`kernel/logs/solo-integration/corr-w18-starve-bound.cmd.txt`.
