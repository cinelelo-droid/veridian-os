# W5 lane: SharedFrame rights-narrowing for PROTECT'd parents (A-D1-8)

Lane `feat/w5-sharedframe-rights-narrowing`, base
`wave1/integration` @ `3340e4ad` (post A-D1-1..7: delegated windows +
DERIVE/MAP/UNMAP/PROTECT/DMA_BIND + UC/IoMem-backed pages + nested
delegation all merged).

## Problem

The `w5-sharedframe-nested-corr` errata (ABI-FREEZE-1.0 §13) names
the residual verbatim: *"PROTECT demotes installs, never `cap.rights`;
children of a PROTECT'd parent mint at the parent's full cap rights —
install-level demotion does not propagate to derived windows; a
rights-narrowing follow-on is named residual."* Concretely: a
`SYS_SHAREDFRAME_PROTECT` on a parent window demoted the parent's own
live installs, but windows derived under it went on minting installs
at the parent's pre-demote authority — the narrowed window's word
bounded nothing downstream. This lane is that follow-on.

Status: reviewed REVISE (0c/1M/1m/0n) at `rev/w5-sharedframe-rights-narrowing`
(docs/reviews/REVIEW_W5_SHAREDFRAME_RIGHTS_NARROWING.md); both findings
closed by the corrective lane `corr/w5-sharedframe-rights-narrowing` — see
docs/tracku/CORR_W5_SHAREDFRAME_RIGHTS_NARROWING.md. The statements below
describe the impl head; the corrected head carries the covering-leaf bound
consult and leaf-covering protect selection.

## Design choice

**Kernel-internal semantics** — no wire-surface change: row 78 keeps
its registers and `RAX` contract; no new door, flag bit, or refusal
class. Therefore no §8 amendment, no manifest rebake, and no §13 row
— `tools/freeze_manifest.py` does not watch `kernel/src/cap/space.rs`
beyond the public surface, and the whole change lives there.

The semantic is the narrowest honest reading of "narrowing a parent's
authority narrows live child/install rights transitively":

- **A-D1-8 parent-scoped arm on `SYS_SHAREDFRAME_PROTECT`** — the
  in-scope install set widens from "the target window's installs at
  `gpa`" to "the target window's installs at `gpa` AND every live
  descendant window's installs at the same `gpa`". Descendant
  enumeration walks the `parent: Option<ObjectHandle>` edge each
  nested derive stamps (generation-exact — a recycled slot never
  inherits the dead parent's children). The protect's whole consult
  discipline is preserved per window in scope: classify → demote-only
  gate → stale drops → pending-shootdown re-drives → live
  `reprotect_page_expect` under `PAGE_TABLE_EDIT_LOCK`, records first.
- **`SharedNarrowBound` ledger** — the protect writes the narrowed
  word into the space's `shared_narrowed` ledger BEFORE any PTE or
  install record moves (records-first), keyed by the owner window's
  generation-exact handle — the record dies with the window. Entries
  persist past install teardown, and a repeat protect intersects onto
  the recorded bound — demote-only forever, never re-widened.
  Capacity: `MAX_SHARED_NARROWED_BOUNDS` (256 — four windows' worth
  of fully-bound pages) with the honest-bound verdict
  (`InvalidMapping`, "narrowed-bound record capacity") rather than
  demote silently.
- **Map-door consult** — `SYS_SHAREDFRAME_MAP` computes the install's
  effective bound by walking the chain minimum of bound ledgers from
  the window up through every live ancestor (a dead/recycled ancestor
  breaks the walk honestly); `map_flags & FRAME_MAP_KNOWN_BITS`
  exceeding the bound refuses `InvalidMapping`. This is what makes the
  demotion stick: an unmap+remap, a fresh child derive, or a narrower
  mint can never re-arm rights the ancestor gave up.
- **`cap.rights` stays mint-time only** — unchanged: narrowing at
  mint is the A-19-4 child mask; revocation is the CDT cascade. The
  door still never writes `cap.rights` — install-level narrowing is
  what propagates, exactly per the errata.

Scope boundary is the derive chain: a sibling window over the same
page (gmem-derived beside the target) is out of scope, and the bound
is per-page — a window's other pages are untouched.

## What landed

- `kernel/src/cap/space.rs` (only production file):
  - `SharedNarrowBound { owner, gpa, flags }` + `SharedFrameObject.
    parent: Option<ObjectHandle>` + the space-level `shared_narrowed`
    ledger (the `root_profiles` side-table shape — a per-window
    ledger would embed a second install-capacity table in every
    window object).
  - `sharedframe_derive` — the SharedFrame source leg stamps
    `parent` with the parent window's generation-exact handle.
  - `sharedframe_descendants` — transitive live-descendant
    enumeration (fixpoint over the shared-frame registry).
  - `sharedframe_effective_bound` — the chain-minimum bound walk the
    map door consults.
  - `sharedframe_page_installs` — per-window page-exact install
    gather, used by the chain-scoped empty-page refusal.
  - `sharedframe_protect` — chain scope: the demote-only gate and
    bound write run on the target; a descendant's installs demote to
    `map_flags & new_flags` (demote-only by construction, so the gate
    never applies to them); refusal classes verbatim.
  - `sharedframe_map` — `map_flags & KNOWN_BITS` exceeding the
    effective bound refuses `InvalidMapping`.
- Host pins `kernel/tests/r01a-host/src/
  r_w5_sharedframe_rights_narrowing.rs` + END `pub mod` + sorted
  MODS/ROWS admissions + the TRACK-U END row + the
  `w5-sharedframe-rights-narrowing.cmd.txt` sidecar.
- Census re-aim: kernel/src LoC cells `153_522 -> 153_823` (+301,
  space.rs) with `Re-aim (w5-sharedframe-rights-narrowing)` markers;
  R0_14 `cap/` cluster `14,929 -> 15,230` and the total
  `153,522 -> 153,823`. TRACK-U row census + lib.rs `current_value`
  arms are integrator-owned — left untouched (see the sidecar's
  merge-order disclosure).

## Before/after pins

| shape | before | after |
|---|---|---|
| protect(W, gpa, 0) with child installs at gpa | demotes W's installs only | demotes the whole chain; returns the chain count |
| bound vs teardown | narrowed word died with the install | bound persists; WRITE reinstall refuses `InvalidMapping`, RO admits |
| target's own fresh installs at bound gpa | unbound | bound-gated — `InvalidMapping` |
| sibling (non-descendant) window at same gpa | n/a | untouched — scope is the derive chain |
| narrowing propagation depth | n/a | transitive — W→C→GC under one call |
| dead ancestor's bound | n/a | dies with the object — consult breaks honestly |
| cap-rights narrowing | cap gate on the minted word | unchanged — composes with the bound (CapSpace vs InvalidMapping classes) |
| protect widening arg | `InvalidArgument`, nothing moved | identical — gate consults the target's live installs first |
| wire surface | rows 78–83 | byte-identical |

## Evidence class

**host-model only** — no hardware claim. The pins run the production
`CapabilitySpace` door bodies verbatim and drive the real CDT /
vspace-registry / page-table-model paths: chain-wide demotion
(parent+child+grandchild paired records and PTE words), sibling
out-of-scope isolation, page-exactness, bound persistence across
unmap+remap, narrower-mint composition, the unchanged demote-only and
refusal alphabet, and the honest dead-ancestor walk break. On metal
the same door bodies run.

## Out of scope

- **Cap-rights rewrite on live caps** — still none: a PROTECT'd cap's
  `cap.rights` is never rewritten (mint-time A-19-4 mask + CDT revoke
  cascade remain the only rights-narrowing paths).
- **Retroactive narrowing of a minted cap** — a wider child cap held
  by a delegatee keeps its `cap.rights`; only installs consult the
  bound. If a later lane wants cap-level demotion that is a CDT
  question, not a SharedFrame one.
- **Bound administration door** — there is no way to inspect or edit
  the ledger but protect; it is a record of demotions, not an
  authority knob (a protect with no in-scope installs still refuses —
  the empty-page leg consults the whole chain).
- **Bound-ledger capacity past `MAX_SHARED_NARROWED_BOUNDS` (256)
  entries space-wide** — honest refusal named above; a wider ledger
  is a resource question for a later lane.
