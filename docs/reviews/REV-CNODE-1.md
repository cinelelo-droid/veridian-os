# REV-CNODE-1 — review of a-cnode-corr (audit-cnode-1 corrective)

Lane: **cnode-rev-1** — adversarial + fidelity review of merged
**a-cnode-corr** (`corr/cnode-1` — `231aeb60` "corr a-cnode-1: ×1",
merged `4013f953`, reviewed at `hoplite/parion-f1e092d0` tip
`498f6ebd` — the merge-fix recount commit) against
`docs/audits/AUDIT-REPORT-CNODE-1.md` (findings-filed 0c/1M/3m/10n +
5 notes). Review lane: findings are reported, never fixed — the only
edits are this lane's own `r_cnode_rev1` pins, this report, one
`## U-ledger` row, and the sidecar. Branch `review/cnode-1`; base
`hoplite/parion-f1e092d0` @ `498f6ebd`.

Verdict: **REVISE** — 0 critical / 0 major / 0 minor / 1 nit
(0c/0M/0m/1n)

The major semantic claim — retype products now DERIVE under the
carving untyped's `(cdt_node, cdt_gen)` edge — is verified landed and
TOTAL at merged source: every product path threads `source_edge`, no
product mints a root when an edge exists, dead-edge sources refuse
gen-exact, the revoke cascade is depth-free post-order, and clones
sharing an edge die with it under `is_valid_at` + the global sweep.
The `(CDT_NODE_NONE, GEN_NONE)` exemption is unreachable in
production. 13 of 14 findings verified FIXED at claimed shape or
stronger; all 5 notes dispositioned soundly; all 7 axes closed. One
nit: **F-CNODE-REV-1-1** — F-5's disposition is only partially
discharged (the `space.rs` registry twins' dead `checked_add` arms
kept the arms but never got the documented-dead comment the
corrective claims, and the re-aimed pin doesn't check for it).

| sev | count |
|---|---|
| critical | 0 |
| major | 0 |
| minor | 0 |
| nit | 1 |

## Axis 1 — derive-under-untyped totality

**(a) product-path census** — `retype_into_slot` (`space.rs:2010-2258`)
is the sole producer; `validate_retype_request` (:1759+) admits only
Endpoint/Notification/CNode/Tcb/Frame/IoMem, and `retype_alloc`
(:2309-2372) funnels all six type arms through one return into the
single derive arm :2177-2192 (`if source_edge.0 != CDT_NODE_NONE →
derive_cdt_node(source_edge.0, source_edge.1) → stamp`). `Capability::
for_object` births products edge-less (`CDT_NODE_NONE`), so no product
reaches install already-stamped; the only unconditional root-mint
helper call left is the covered arm's `ensure_root_cdt_node` (:2203),
which no-ops on a derived edge (`cap.cdt_node != CDT_NODE_NONE`,
:1418-1428) and fires only for edge-less sources. A stale/dead source
edge hits `derive_cdt_node`'s `is_valid_at(parent, parent_gen)`
(:1432-1438) → `Err` → `abort_retype` — never a root-mint fallback.
**No product path can mint a root while carrying edge-full provenance.**

**(b) cascade recursion** — `cdt.revoke` (:176-256) is iterative
post-order over `first_child`/`next_sibling` chains: it collects the
whole subtree into `post_order` (breadth-first worklist — depth is not
a factor, bounded only by `MAX_CDT_NODES` with both truncation bounds
serial-logged per F-6), then frees children before parents. A
product's own derived children — copies and mints made FROM a product
cap derive under the product's edge — are grandchildren and freed in
the same pass. The global sweep (`cap/space.rs` post-revoke walk over
`self.cnodes`) then removes every cap whose `!is_valid_at(node, gen)`.
**Recursive, no escape depth.**

**(c) clone fate** — verbatim copies/moves keep the source's
`(cdt_node, cdt_gen)` stamp: `move_cap_between_slots` carries the edge
verbatim (:6767 comment: "edge + generation verbatim"), and a clone's
`cap_edge_valid` consults the same `is_valid_at` — parent revoked →
clone inert on the next door call AND physically removed by the sweep
in the same hold. seL4-consistent: copies live and die with the edge's
generation. Fresh copies (`insert_derived_cap` :2811, IPC deposit
:7452-7453) derive NEW children instead — they die with their own
edges. The `r19_untyped_a1` re-aim proves a foreign `test_insert_cap`
clone of a product cap dies in the destroy cascade (frames=1,
untypeds=1, unpinned).

## Axis 2 — `(CDT_NODE_NONE, GEN_NONE)` exemption census

Every `retype_into_slot` pub-door caller passes a cap resolved from a
live cnode — installed caps always carry edges (`insert_cap_slot`'s
funnel stamps unconditionally at :1583):

| caller | file:line | source cap provenance | edge |
|--------|-----------|------------------------|------|
| SYS_RETYPE door | `syscall/mod.rs:788` → pub door `space.rs:8358-8385` | `lookup`/door-resolved cap, `cap_usable` re-verified | installed edge |
| self-test seam | `syscall/mod.rs:7295/:7304` | `lookup_cap(&root, ROOT_UNTYPED_CPTR)` on a process root | installed edge |
| cspace-destroy self-test | `space.rs:10682` | `cnode.get(ROOT_UNTYPED_SLOT)` inside the hold | installed edge |
| `test_untyped_cap_edge` | `space.rs:7713` | `#[cfg(test)]` — reads the live untyped's stamped edge | test seam |

No production caller synthesizes a cap out of thin air; the pub door
re-checks `cap_usable` on both caps under the same `CAP_SPACE` hold
before passing `(source_untyped.cdt_node, source_untyped.cdt_gen)`.
The edge-less arm is kept as the legit root-mint belt for
`#[cfg(test)]` fixtures and bootstrap shapes — **the exemption is
unreachable as an evasion door**: nothing reachable mints edge-less
sources, and even if one were forged the product would merely become
a CDT root (the pre-fix shape), never a child of a foreign subtree.

## Axis 3 — `ParentRef::Untyped` pin under re-parenting

The re-parenting is CDT-level; the `ParentRef::Untyped { index,
generation }` stamp on each carved registry object (`retype_alloc`
:2149-2152 → per-arm `slot.parent = parent_ref`) is unchanged. The
memory-safety argument it compensates — an untyped's freed backing
pages must not be reclaimed while carved objects still name it —
still holds: `reclaim_pins` (:9737-9749) reports
`PinReason::UntypedChildren` while `has_live_child_with_parent`
(:10138-10149) finds any registry object whose parent names the
untyped. `r_cnode_corr`'s behavioral pin drives it end-to-end
(`reclaim_pins == Some(UntypedChildren)` until the product's cap dies
and its object frees → `None`). Re-parenting never weakens it: the
CDT edge governs *authority revocation*, the ParentRef governs
*object liveness* — disjoint, both stamped per product.

## Axis 4 — minors F-2/F-3/F-4

- **F-2 (cdt.init gen-preserve)** — `cdt.rs:111-144`: `let generation =
  self.nodes[i].generation;` is read before `CdtEntry::empty()`
  overwrites the node, then restored — a re-init re-mints at gen+1 and
  a stale `(node, old_gen)` edge never re-validates (`r_cnode_corr`
  re-mint pin proves both directions).
- **F-3 (abort-unwind totality)** — `pre_watermark` captured :2124
  before `untyped.retype` :2125; every fallible arm after the carve
  routes through `abort_retype` (:2264-2278 → `clear_registry_object`
  :2284-2303 gen-guarded + watermark restore). Census of post-carve
  exits: alloc-Err :2169, derive-Err :2182, ensure_root-Err :2204,
  covered-insert-Err :2214 (+`revoke(node)`), covered-bind-Err :2232
  (+remove+unbind+revoke), generic-insert-Err :2250 (+revoke-if-
  stamped). The only non-abort exit is :2127 `untyped.retype`'s own
  failure — watermark never advanced, nothing minted; correct as a
  plain `Err`. CNode pool slots on the alloc arm are freed by
  `CNode::Drop → free_slots` (`cnode.rs:221`) and
  `clear_registry_object`'s drop — no pool burn, no object leak.
- **F-4 (alignment)** — `untyped.rs:181-183`: page-floor `base % PAGE
  != 0 → Err(AlignmentError)` (the enum variant is live at :64);
  foreign-base arm `size.checked_ilog2()` :1966-1969 — a non-power-of-
  two foreign size fails typed instead of `as u8` truncating. The
  retype-time check is where misalignment becomes dangerous;
  `new_foreign` construction stays unvalidated by design. r38_3 pins
  the belt (`phys` misaligned to the chosen granule → `InvalidGpa`).

## Axis 5 — the 10 nits

| fid | verdict | evidence |
|-----|---------|----------|
| F-CNODE-1-5 retype/registry dead `checked_add` arms | **PARTIAL → F-CNODE-REV-1-1** | `cdt.rs:334-337` got the `F-CNODE-1-5: documented-dead arm` comment; the `space.rs` twins `alloc_object` :1285, `alloc_dma_domain` :1393, `test_materialize_object::place` :7628 kept the same dead arm with NO comment — the corrective claims "(registry twins + cdt alloc_node)" documented, and the re-aimed `r_cnode_audit1::f_cnode_1_5` pin checks only arm ordering, so the gap is suite-invisible |
| F-CNODE-1-6 revoke truncation silent | **FIXED** | both bounds serial-log: `:205-213` `[CDT] revoke post-order worklist truncated at`, `:226-233` `[CDT] revoke visit stack truncated at`; `mark_orphan_work` channel stays space.rs-scoped per the audit's minimum |
| F-CNODE-1-7 `cnode.insert` Option-vs-typed | **FIXED** | `cnode.rs` `insert → Result<Option<Capability>, &'static str>` with `Err("cnode slot index out of range")`; all 4 callers updated: funnel :1584 `?`, move :6769 `?`, IPC deposit :7458 `?`, sweep reinsert `let _ =` :9026 (OOB impossible — index from live iteration); mod.rs test `.unwrap()` |
| F-CNODE-1-8 badge mask | **FIXED** | `capability.rs:489` IoPort mint `object_ref = badge & 0xFFFF_FFFF;` — flat mask, no truncation surprise |
| F-CNODE-1-9 move liveness | **FIXED** | `space.rs:6720-6725` gate `!cap_names_live_object \|\| !cap_edge_valid → Err` before the move; dead-edge caps can't be moved to launder them |
| F-CNODE-1-10 merge bound | **FIXED** | `cnode.rs:106` `while j + 1 < pool.blocks_count` — last-block overrun impossible |
| F-CNODE-1-11 link clears | **FIXED** | `cdt.rs:359-370` `free_node` clears `parent`/`first_child` (+`next_sibling` on the retired arm) — no stale sibling walks |
| F-CNODE-1-12 terminal refusal | **FIXED** | `lookup_slot_cap` :1704-1709: trailing-bits `!cptr_has_remaining_bits → Some(cap)`; else `cap.cap_type != CNode → None` — a non-CNode terminal refuses descent instead of being silently dereferenced |
| F-CNODE-1-13 orphan flags | **FIXED** | `note_swept_cap` flags `mark_orphan_work()` on BOTH failure arms (`!unbind_cap` :6958-6962, `anchor_dead.push(claim).is_err()` :6977-6981) — a bookkeeping-overflow can no longer drop work silently |
| F-CNODE-1-14 INVARIANT comment | **FIXED** | `cdt.rs:10-19` now names the exceptions verbatim ("Exceptions by design (F-CNODE-1-14): `cap::init` … `test_cdt` …") |

## Axis 6 — fidelity (pins guard behavior, not call-sites)

`r_cnode_corr.rs` (8 pins) verified behavioral: subtree membership is
proven by revoking the untyped node and asserting the product's edge
fails `is_valid_at` (not that a derive call exists); the door-level
cascade pin runs `revoke_cap_in_slot` and counts swept caps + freed
frame + freed untyped + non-empty PMM log; the ParentRef pin asserts
`reclaim_pins` transitions `Some(UntypedChildren) → None` across the
product's death; the cdt-init pin re-mints and checks stale never
re-validates; the dead-edge pin drives the refusal string + zero
watermark + no install. The re-aimed `r_cnode_audit1.rs` (15 re-aim
markers) and `r19_untyped_a1.rs` (2 markers, foreign-clone death) assert
post-fix truth at equal-or-greater strength — `pre_watermark`,
`abort_retype`, `clear_registry_object`, `checked_ilog2`,
`AlignmentError`, `PAGE_SIZE`, `j + 1 <`, typed Result + OOB Err,
flat badge mask, both move gates, `mark_orphan_work` ≥3 sites, census
cells 242/423/661/263/178/9/10721, `unsafe{` ×12, `CDT.lock()` ×27.
**No fidelity-fail: the cascade pins exercise the cascade.**

Recount re-derived mechanically at `498f6ebd`: **248 files / 145,828
LoC / 564 lexical unsafe / 133 `asm!`** — the merged-truth constants
(the corrective claimed 145,336 at its own lane tip; the merge added
vmm/tcb content — reviewed tree is authoritative). `kernel/src/cap/`
cluster: 12,530 LoC / 12 unsafe / 0 `asm!`. `space.rs` 10,721 LoC,
`CDT.lock()` ×27, `debug_assert!` ×3.

## Axis 7 — evasion census (`derive_cdt_node`/`ensure_root_cdt_node` callers)

| caller | file:line | shape | verdict |
|--------|-----------|-------|---------|
| `derive_cdt_node` | retype derive arm `space.rs:2178`; copy/mint :2615/:2660 (source cap's edge); `insert_derived_cap` :2811 (claim windows :2849/:2905, MSI mint :3698 — anchor's edge); authority anchors :3988/:4096; gmem doors :6030/:6119 (vm cap's edge); test seam :7977 | gen-exact `is_valid_at` then `cdt.derive` | all under a live parent edge |
| `ensure_root_cdt_node` | funnel `insert_cap_slot` :1583 (every install, edge-less only); covered arm `space.rs:2203` (no-op on derived edge); `SYS_VIRTIO_BIND` :2740 — broker handoff-minted device cap is edge-less BY CONSTRUCTION (no parent cap exists; the claim binding :2742 is its authority chain), root mint is the intended shape, and its fail-safe unwind :2746-2758 revokes the stamped node | `!= NONE → return` else `create_root` | legit root-mint sites only |
| `create_root` direct | `deposit_ipc_caps_leg` :7359 — one site: an edge-less IPC source mints the deposit as a root; edge-full sources derive (:7361); all-or-nothing unwind revokes every prepared node on mid-loop failure (:7363-7372). Production IPC sources are installed caps (edge-full) — the edge-less arm is the same unreachable exemption class as axis 2 | `cdt_node == NONE → create_root` else `derive` | legit, unwind-total |

`insert_derived_cap` derives before `insert_cap_slot` and does not
revoke the fresh edge on insert `?` (:2814) — verified bounded, not
filed: the claim door unwinds mid-install failures through the anchor's
own subtree cascade (`space.rs:3225-3252` — the anchor revoke frees
every derived child including an orphan edge), and the MSI-bind caller
pre-checks `destination_slot_is_empty` :3594 under the same `&mut`
hold while the minted cap clears every funnel gate, making that arm
unreachable in practice. `test_insert_cap`, `mint`, and IPC deposit all
route through derive or the funnel — **no mint/insert path creates CDT
nodes without edge plumbing**.

## Per-finding verdicts

| audit finding | verdict | evidence |
|---------------|---------|----------|
| F-CNODE-1-1 (M) — products edge-orphaned from the untyped | **FIXED** | `source_edge` param :2010-2258; single derive arm :2177-2192 covers all 6 product types; covered arm binds the derived edge :2211-2238; pub door passes the verified cap's edge :8373-8385; behavioral cascade proven by `r_cnode_corr` + `r19_untyped_a1` clone-death |
| F-CNODE-1-2 (m) — cdt.init wipes generations | **FIXED** | axis 4 — gen preserved across `CdtEntry::empty()` then restored |
| F-CNODE-1-3 (m) — pre_watermark absent / abort partial | **FIXED** | axis 4 — 6 of 6 post-carve Err arms route through `abort_retype`; `clear_registry_object` gen-guards 5 registry families; CNode Drop frees pool slots |
| F-CNODE-1-4 (m→n) — fb `as u8` + misaligned base | **FIXED** | axis 4 — `checked_ilog2`, `AlignmentError`, `PAGE_SIZE` floor |
| F-CNODE-1-5..1-14 (10 nits) | **9 FIXED + F-CNODE-1-5 PARTIAL** | axis 5 table — F-CNODE-1-5 → F-CNODE-REV-1-1 |
| A-1..A-5 notes | **dispositioned** | corrective names all 5: A-1 tombstone disambiguated by `allocated` (still true), A-2 flat indices declared, A-3 global sweep load-bearing (still true — now the F-1 collector), A-4 tombstone permanent class, A-5 self-test + BOOT_INFO unsafe — each carry is real code-side |

## Review findings

| fid | sev | finding |
|-----|-----|---------|
| F-CNODE-REV-1-1 | nit | F-5 partially discharged: the `space.rs` registry twins' dead `checked_add` else-arms (`alloc_object` :1285, `alloc_dma_domain` :1393, `test_materialize_object::place` :7628) kept the arms without the `F-CNODE-1-5`-style documented-dead comment the corrective claims for "(registry twins + cdt alloc_node)" — only `cdt.rs:334-337` carries it; the re-aimed audit pin asserts arm ordering only, so the gap is suite-invisible. Next corrective: either comment the twins or narrow the doc's claim |

## Whitelist fallout (expected)

`| cnode-rev-1 |` matches no successor-family prefix in any prior
lane's U-ledger END/whitelist pin (`| cap-`/`| corr`/`| comp-` admit
only their own families; `| cnode-` is a first-of-family prefix, the
same class `| vmm-` was). Every prior-lane END-position or
whitelist pin fails after this row lands — including
`r_cnode_corr`'s `| a-cnode-corr |-is-last` pin and
`r_cnode_audit1`/`r_tcb_corr`/`r_tcb_audit1`'s whitelists — the same
expected-fallout class every review lane has recorded. Prior lanes'
pins are untouched per the review-lane convention; the failures are
recorded verbatim in the sidecar; the next corrective re-aims the
whitelists.

## Gates

Run verbatim in the sidecar
`kernel/logs/solo-integration/cnode-rev-1.cmd.txt`: host suite from
`/tmp` (`RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml --lib`), `tools/check-abi-freeze.sh`,
`cargo check -p veridian-kernel --target x86_64-unknown-none`, and the
mechanical recount (248/145,828/564/133 + cap cluster 12,530/12/0).
TCG-only evidence; no hardware claims.
