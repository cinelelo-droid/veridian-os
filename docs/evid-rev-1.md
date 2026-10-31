# EVID-REV-1 — adversarial review of corr/evid-1 (a-evid-corr)

Lane: `evid-rev-1` · branch `rev/evid-1` · one commit `evid rev-1: ×1` ·
cut from `hoplite/parion-f1e092d0` tip `8ffac4b8` (includes the
a-evid-corr merge `e6598ddf` → corrective commit `8855d0f3`, the
g21 merge `8ffac4b8`, and the audit-fp-1 merge `e1479046`). Subject
under review: the a-evid-corr corrective for the 29th external audit
(`docs/audits/AUDIT-REPORT-EVID-1.md`, 0c/2M/5m/5n) — claims F-EVID-1-1
(the presence-only amendment gate) and F-EVID-1-2 (the consts-only
manifest) FIXED, plus ten minors. The prompt's `docs/a-evid-corr.md`
does not exist; the corrective's evidence lives in
`kernel/logs/solo-integration/a-evid-corr.cmd.txt` +
`docs/ring0/ABI-FREEZE-1.0.md` §8/§13.

Verdict: **REVISE** — **0c/1M/1m/7n**. The corrective's architecture is
real (marker↔drift scope check, content-hashed decisions, uniform
seven-section census, dispatch arm-body sha256, ordered self-test
markers) and most claims verify at the mechanism level — but the fix's
own new parser reintroduces F-EVID-1-2's escape class at scale, and the
scope check under-binds the doc side it was built to protect.

**F-EVID-REV-1-1 (major)** — `tools/freeze_manifest.py`'s `collect_items`
FN_RE branch underflows `depth` on multi-line `pub fn` signatures: the
signature accumulator advances `i` through the signature lines, then
`depth += bd(raw)` (line 430) counts only the FIRST line's braces — `raw`
was bound at loop top, before `i` advanced. A `{` landing on a later
signature line is never counted, so the fn's closing `}` drives `depth`
to −1 and every `pub` item below is silently unenumerated — permanently
(each skipped item's `{` transiently restores 0, its `}` re-lowers).
**Live victims at HEAD — 8 items**: `kernel/src/syscall/abi.rs` below
`unbind_irq_lines_for_claim` (multi-line sig, line 640): `pub fn
reap_dead_bound_interrupts` (691), `pub fn msi_rearm` (733), `pub fn
irq_ack_allowed` (755), **`pub struct SyscallFrame`** (780 — `#[repr(C)]`,
the 16-register syscall frame the ABI is *for*), **`pub(crate) struct
RecvOutput`** (801 — `#[repr(C)]` IPC copyout layout, the exact struct
F-FP-1-1's fastpath finding was about); `kernel/src/syscall/mod.rs`
below `validate_dma_window` (multi-line sig, line 6850): `pub fn
deferred_proofs_self_test` (6883), `pub(crate) fn
cspace_dispatch_self_test` (7265), `pub fn trigger_hardware_interrupt`
(7407). PROVEN on a byte-identical shadow tree: `pub escape_field: u64`
added inside `SyscallFrame` plus a trailing `pub const REV_PROBE_BELOW`
produces a byte-identical manifest — the audit's original escape
reproduces verbatim, relocated inside the fix. A control const above
line 640 is detected normally. The repair pattern already exists in the
same file: the `#[` attribute branch counts every consumed line
(`for k in range(i, j+1): depth += bd(lines[k])`); the FN branch needs
the same accounting over the accumulated signature span.

**F-EVID-REV-1-2 (minor)** — `tools/check_abi_scope.py` under-binds the
doc side it was built to guard. `where_alts(ref)` (line 66) extracts the
`§N` alternatives from the section *ref*, but `[doc-hashes
docs/ring0/ABI-FREEZE-1.0.md]` carries no §N — so for every `§N
sha256:` row the § is optional and the corpus needs only a
`abi-freeze`/`ABI-FREEZE-1.0.md`/`freeze doc` substring. `what_keys`
(line 90) then returns `None` for `DOC_HASH_RE` rows under the false
comment "the §N is already in `where`" — it is not. Result: EVERY
doc-hash drift — including **§8, the amendment contract itself** — is
covered by any marker whose surface cell merely mentions the freeze
doc, e.g. the conventional `conformance/abi-freeze-1.0.manifest.txt`
bookkeeping line every guard amendment writes. PROVEN: §8 prose
rewritten "additive-only"→"free-form" plus such a marker → **PASS (2
drifted rows covered)**. Same under-binding class reaches every doc-side
row: `[rows §3]`/`[reserved §4]`/`[feature-matrix §5]`/`[wires §7]` where
the §N is likewise optional and the key is a word-boundary hit on
first-cell tokens (row numbers like `74`, or weak words like
`virtio`/`absent`/`contract`); `marker_surface_amendment` (line 141)
drops to the whole row as corpus when the row has <3 ` | ` cells —
PROVEN: a one-cell row `| malformed-…d3_contract.rs-D3_OP_HELLO |`
self-covers a `D3_OP_HELLO` drift → PASS. §8's documented contract —
"a marker must reference both the drifted row's source (path/§N) and
its key" — is enforced for `.rs` rows and `arm`/`body` rows but not
for the doc-hash rows.

## Findings (severity-graded)

| finding | severity | verdict | site | what the review found |
| --- | --- | --- | --- | --- |
| F-EVID-REV-1-1 | **M** | **FILED — the fix reintroduces the escape** | `tools/freeze_manifest.py` `collect_items` FN_RE branch :415-431 (`depth += bd(raw)` :430 counts the stale first line) + live census | See above. Five multi-line `pub fn` signatures exist in the watched set (abi.rs:640, abi.rs:755, mod.rs:6850, ddenv.rs:296 `impl Ddenv`, inventory.rs:226 `impl InventoryPage`); all five end the `{` on a late line so all five underflow. Inside an impl the same bug un-qualifies later members (emitted without `Self::`) and eats items after the impl's `}` — ddenv/inventory today have nothing below, so only abi.rs/mod.rs bleed. The manifest is derived, not asserted — the derivation just silently stops mid-file. |
| F-EVID-REV-1-2 | **m** | **FILED — under-bound doc side** | `tools/check_abi_scope.py` `where_alts` :62-79, `what_keys` :81-111, `marker_surface_amendment` :140-142 | See above. The contract §8 states (path/§N AND row key) holds for source rows; for the 14 doc-hash rows + every doc table row the §N is never required and the key is either absent (hash rows) or a common word (row number/`virtio`/`absent`/`contract`). A malformed (<3-cell) §13 row falls back to whole-row corpus — naming in the wrong column legitimizes drift anyway. The escape needs a colliding marker — which any amendment already lands — so doc-contract rewrites ride free on unrelated amendments. |
| F-EVID-REV-1-3 | **n** | **FILED — honest-bounds statement incomplete** | `docs/ring0/ABI-FREEZE-1.0.md` §8 + manifest bounds comment | The manifest's declared unenumerated bound (no-pub-marker, macro-generated, `use`, fn-local, derive/doc attrs, comment bodies) does not list the other unenumerated classes found this lane: `pub union`, lowercase `pub const`/`pub static` names (regex `[A-Z0-9_]+`), `pub extern` blocks, impls with multi-line/generic heads (impl never registers → members skipped wholesale), and `pub struct/enum` heads whose `{` lands on a later line (emitted as `NAME ;` unit rows — fields invisible). None is live in the watched set today — the bound is under-stated, not unsafe. |
| F-EVID-REV-1-4 | **n** | **FILED — left-unanchored mask check** | `tools/verify-r02b-ilc-log.sh` :103-110 | `mask=${expected_mask}([[:space:]]|$)` anchors only the right boundary — `premask=0x3` contains `mask=0x3` as a trailing substring and rides. Symmetric with the finding it fixed (prefix extension); the left boundary needs the same anchor. |
| F-EVID-REV-1-5 | **n** | **FILED — over-strict arm keys** | `tools/check_abi_scope.py` `what_keys` :97-99 | `arm`/`body`/`stub`/`tail`/`cfg-block` rows key on `SYS_*` tokens; a dispatch arm with no SYS_ token (wildcard `_`, literal numbers, const-gated names) produces `what=[]` → uncoverable → any legit amendment touching such an arm wedges permanently. Fail-closed in the wrong direction — a future-work bound, not an escape. |
| F-EVID-REV-1-6 | **n** | **FILED — non-recursive decisions census** | `tools/freeze_manifest.py` `[decisions]` + `tools/check_abi_scope.py` DECISIONS_DIR alts | `iterdir()` lists only direct files — `docs/ring0/decisions/<subdir>/X.md` is invisible to both the hash census and the marker scan. Harmless today (subdir files have no legitimation power — a new decision file is a marker only via its own visible row) but the unlisted subtree is dead weight the gate ignores. |
| F-EVID-REV-1-7 | **n** | **FILED — match-sites counts comments** | `tools/freeze_manifest.py` `collect_dispatch` | `match-sites = N` counts every line containing `match syscall_num` including `//`-comment mentions — inflates only (over-strict, drift must still be named), but the census is not source-exact. |
| F-EVID-REV-1-8 | **n** | **FILED — slicer under-slice bound is theoretical** | the 14 `lead <= indent` slicers | The hardened terminator can under-slice if a body contains a dedented `//`-comment/item line at column ≤ the signature's indent — rustfmt/this codebase's style prevents it in practice (verified: all 14 sites terminate at the real fn end; spot-checked 3 by hand — r_iommu_audit1's `nth_fn_body`, r_cnode_corr's, r34_4's — each terminates exactly at the next col-4 `}`/`pub`/`#`). The bound is named so a future pin can't silently ride it. |
| F-EVID-REV-1-9 | **n** | **FILED — self-attestation is the inherent bound** | `check_abi_scope.py` decision corpus | A NEW decision file's surface section is the file's own text — it can claim a surface it never touched. The check binds naming, not truth; the semantic gate remains human review. Documented bound, consistent with §8's "with the change" requirement. |

## Per-claim fidelity table

| corrective claim | verdict | evidence at HEAD |
| --- | --- | --- |
| F-EVID-1-1 fixed — marker↔drift scope check, fail-closed both directions | **PARTIALLY VERIFIED** | No-marker → FAIL, non-covering marker → FAIL, lost committed markers → FAIL — all proven on the shadow tree. Naming lands in the wrong §13 column → FAIL (leg A). But doc-hash rows carry no key and need no §N (F-EVID-REV-1-2), and malformed rows widen their own corpus — the contract is weaker than §8 documents for exactly the rows that guard the doc itself. |
| F-EVID-1-2 fixed — manifest enumerates the full structural surface | **NOT VERIFIED** | The seven sections are real and derived, but the deriver's own parser underflow leaves 8 live items invisible — including `SyscallFrame`, the `#[repr(C)]` register frame the ABI exists to describe (F-EVID-REV-1-1). The audit's escape (`pub escape_field: u64` in a watched struct → identical manifest) reproduces verbatim. |
| F-EVID-1-3 census-text correction | **VERIFIED** | conformance/fuzz README+FINDINGS match the real corpus census. |
| F-EVID-1-4 Report.orphans reverse census | **VERIFIED** | `conformance/fuzz/src/corpus.rs:147-151` computes `expected − cases` (files declared but absent from corpus), asserted `rep.orphans.is_empty()` in all 5 harnesses + `ORPHAN`/`orphans={}` rows in `fuzz_run`. Real reversal, not a rename. |
| F-EVID-1-5 whole-token mask | **VERIFIED, with laxity** | Right-anchored `[[:space:]]|$` rejects `mask=0xff` under `0xf` — verified. Left boundary unanchored (F-EVID-REV-1-4). |
| F-EVID-1-6 self-tests 7-of-7 | **VERIFIED** | All four new legs ran green on the live tree (bi3a 12/12, f0e 12/12, f0w 11/11, production 12/12) and each fixture is genuinely adversarial — shuffled-order, missing-marker, forbidden-marker `expect_fail` cases, not tautologies. |
| F-EVID-1-7 admit-breadth recorded bound | **VERIFIED** | The 344/287/97 census stays pinned verbatim as a recorded bound — honest deferral, not a fix. |
| F-EVID-1-8 u17 gates | **VERIFIED** | `run-u17-tcg.sh` emits `iter${i}_fail_pattern_gate=`/`iter${i}_detail_gate=` `clean|tripped count=N` and each trip drives `overall_status=1` — corroboration now gated, not just journaled. |
| F-EVID-1-9 d3_wire real msgs metric | **VERIFIED** | `msgs += (bytes.len() / 64) as u64` counts decoded 64-byte messages and is asserted `>0`; the `:`-counting line is gone. |
| F-EVID-1-10 indent-aware slicers + nth_fn_body | **VERIFIED** | All 14 slicer sites carry `lead <= indent` + the item/attr/comment prefix set; `slicers == 0` bare and `hardened == 14`. The four r_iommu_audit1 asserts slice `nth_fn_body(sig, 1)` — the `iommu-program` cfg-armed twin — implemented correctly (occurrence-walk + indent terminator). Under-slice bound is theoretical only (F-EVID-REV-1-8). |
| F-EVID-1-11/1-12 nits | **VERIFIED** | TCG self-attestation census + verifier nits recorded in the sidecar as bounds. |
| `[decisions]` content-hash binding | **VERIFIED** | Post-hash edit to a decision file → `[decisions]` row drifts → must be named by a new marker; deleted decision → `lost_markers` → FAIL; empty fabricated file names nothing → FAIL. |
| `[dispatch]` arm-body sha256 + `arms =`/`members =` exemption | **VERIFIED** | 76 arm rows + 76 `body sha256:` + the derived counters; exempt counters can't drift without their arm rows drifting. An arm-body edit flips the body hash → must name the `SYS_*` token. |

## Adversarial legs (all on `/tmp/evid-shadow`, byte-identical baseline verified first)

1. **Invisible field** — `pub escape_field: u64` inserted into
   `SyscallFrame` (abi.rs:780, below the underflowing sig) → derived
   manifest byte-identical → committed diff empty → gate PASSes by
   short-circuit. The original F-EVID-1-2 escape reproduces.
2. **Invisible trailing const** — `pub const REV_PROBE_BELOW: u64 =
   0xdead;` appended to abi.rs → identical manifest. A control const
   placed ABOVE line 640 → detected → FAIL (as designed).
3. **§8 contract rewrite** — `docs/ring0/ABI-FREEZE-1.0.md` §8 prose
   weakened (additive-only→free-form) + a §13 row whose surface cell
   says `conformance/abi-freeze-1.0.manifest.txt bookkeeping` →
   **PASS (2 drifted rows covered)** — the drifted `§8 sha256` row was
   covered without naming §8.
4. **Wrong-column naming** — marker names
   `shared/src/d3_contract.rs D3_OP_HELLO` in the Disposition cell
   (cell 3), drifted `D3_OP_HELLO` → **FAIL** (surface corpus is
   cell 2 only — fail-closed as designed).
5. **Malformed-row fallback** — one-cell §13 row
   `| malformed-…-D3_OP_HELLO |` → whole row becomes corpus →
   **PASS** — the fallback legitimizes drift a well-formed row would
   reject.

## Honest bounds of this review

TCG/qemu legs not run (host-side guard surfaces only — audit-evid-1
precedent); the shadow tree proves parser behavior, the live tree's
manifest was re-derived identical. The underflow's fix is out of scope
(read-only on `tools/`) — the report names the repair: count the
accumulated signature span's braces (`bd` over `parts`), exactly as the
`#[` branch already does over `lines[i..j+1]`.
