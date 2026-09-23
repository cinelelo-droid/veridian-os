# A-CNODE-1 Corrective — AUDIT-REPORT-CNODE-1 findings

Lane: `a-cnode-corr` · branch `corr/cnode-1` · cut from `hoplite/parion-f1e092d0`
tip `01c4ab26` (the audit-cnode-1 merge-fix). Anchors re-derived at that tip;
the audit's own anchors were derived pre-merge, so every post anchor below
was re-derived by shape, not by line.

Convention: one commit `corr a-cnode-1: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every refusal
reuses an existing code: `RetypeError::AlignmentError` was dead-reserved
for exactly this arm; no new wire code needed); host pins re-aimed at
equal-or-greater strength in `r_cnode_audit1.rs` (plus the census/
recount cells of sibling lanes) and +8 new post-fix pins in
`r_cnode_corr.rs` (wired at the END of lib.rs). TCG-only evidence;
nothing here claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-CNODE-1-1 (M) | **FIXED** | `space.rs` :2220/:2190 `ensure_root_cdt_node` → `:1409` `create_root`; `ParentRef` bookkeeping only :2119-2122 | `space.rs` :1997-2000 signature `source_edge: (u32, u32)`; derive arm :2169-2178; edge-less fallback :2194-2210; `retype_alloc` :2300; callers `:1575`/:6760`/:7449` | Products of a retype are DERIVED under the carving untyped's `(cdt_node, cdt_gen)` edge via `derive_cdt_node(source_edge.0, source_edge.1)` — seL4-style children, so `cdt.revoke`/`CNODE_REVOKE` on the untyped cascades to all carved authority. The caller resolves the edge before the carve (re-entrancy-safe under the `CDT` mutex); `(CDT_NODE_NONE, GEN_NONE)` keeps the legit root mint for edge-less sources (bootstrap/test-seam caps — same pattern the IPC deposit uses). `insert_derived_cap`'s `:2653` derive was the tree's own proof the shape was always intended. |
| F-CNODE-1-2 (m) | **FIXED** | `cdt.rs` :110 unguarded gen=0 rewrite | `cdt.rs` :121-144 | `init` captures each occupied slot's running generation and restores it after `CdtEntry::empty()` — gens only climb; a stale (node, gen) stamp can never re-mint (the re-armable resurrection window closes). Re-entrancy preserved: the ~20 fixtures + `cap::init` boot path that legitimately re-init are unaffected. |
| F-CNODE-1-3 (m) | **FIXED** | `space.rs` :2095 `untyped.retype` before fallible arms :2190/:2220 | `space.rs` :2106/:2115 `pre_watermark` capture; `abort_retype` :2255; `clear_registry_object` :2275; unwind arms :2160/:2176/:2194/:2206/:2222/:2243 | The watermark is captured before `untyped.retype`; every post-carve `Err` (retype_alloc failure, derive failure, covered-arm insert/bind failure, generic insert failure) routes through `abort_retype` — `untyped.watermark = pre_watermark` + `clear_registry_object` frees the minted-but-uninstalled object. A refused retype burns zero pool. |
| F-CNODE-1-4 (m) | **FIXED** | `space.rs` :1960 `next_power_of_two`; `untyped.rs` :191 unaligned foreign base; dead `AlignmentError` | `untyped.rs` :181-184; `space.rs` :1966-1969 | `untyped.retype` produces the reserved `RetypeError::AlignmentError` when `base % PAGE_SIZE != 0` — `aligned_watermark` only preserves misalignment, it can never repair it. Refined from the audit's object-class reading to the **page floor**: a 4K-aligned-but-not-2MiB foreign base still mints — granule refusal is the MAP layer's contract (`InvalidGpa`), pinned by `r38_3`; the fix only kills sub-page bases (the `0x…803` class). Framebuffer arm floor-log2s via `size.checked_ilog2()` — never inflates past the real range, and drops a zero-sized fb. |
| F-CNODE-1-5..14 (n) | **FIXED ×10** | anchors per the report | `cnode.rs` :106, `cdt.rs` :206/:227/:333/:362, `space.rs` :1707, `capability.rs` :489, `cnode.rs` :181-187, `space.rs` :1701/:6723, `cdt.rs` :121-133 note, `space.rs` :6960-6970, `cdt.rs` :17-19 | 5: dead `checked_add` arms documented (registry twins + cdt alloc_node). 6: `serial_println` on both revoke truncation bounds ("revoke post-order worklist truncated", "revoke visit stack truncated"). 7: `CNode::insert` → `Result<Option<Capability>, &'static str>` with a named OOB `Err` — 4 callers updated (`:1575`/:6760`/:7449` typed-`?`, `:8994` intentional `let _`). 8: IoPort mint masks `object_ref = badge & 0xFFFF_FFFF`. 9: `move_cap_between_slots` gains `!cap_names_live_object || !cap_edge_valid → return None`. 10: `while j + 1 < pool.blocks_count` (no `blocks_count - 1` underflow shape). 11: `free_node` clears `parent`/`first_child`/retired `next_sibling`. 12: trailing cptr bits vs non-CNode terminal → `None`. 13: both `note_swept_cap` arms flag `mark_orphan_work()` on `unbind_cap`/`anchor_dead.push` failure. 14: the `cdt.rs` INVARIANT comment names `cap::init`/`test_cdt` as sanctioned exceptions. |
| A-CNODE-1-1 (note) | **DISPOSITIONED** | NODE_GEN_RETIRED reachable-live ambiguity | `cdt.rs` tombstone flow | Carried by design: the tombstone is disambiguated by `allocated` — the note documents, no code defect. |
| A-CNODE-1-2 (note) | **DISPOSITIONED** | MOVE/REVOKE flat root-slot indices vs walked cptrs | door arms | Carried verbatim — declared asymmetry, not a defect. |
| A-CNODE-1-3 (note) | **DISPOSITIONED** | global `!is_valid_at` sweep over every cnode | `space.rs` :6631-6640 | Carried verbatim — the sweep is load-bearing for totality (and is what the F-1 fix now feeds). |
| A-CNODE-1-4 (note) | **DISPOSITIONED** | retired tombstones shrink the 2048 arena | `cdt.rs` arena | Carried verbatim — documented permanence class. |
| A-CNODE-1-5 (note) | **DISPOSITIONED** | `untyped.reset()`/`cdt.depth()` self-test-only; `:1903` BOOT_INFO sole unsafe | `untyped.rs`, `space.rs` | Carried verbatim — the unsafe is boot-readonly, documented. |

## F-CNODE-1-1 consumer census (the §8 gate the brief required)

Derive-under-untyped landed because the census showed no
pinned-invariant contradiction:

| consumer | check | result |
| --- | --- | --- |
| `cdt.revoke` subtree walk | post-order over `first_child`/`next_sibling` | products die in the untyped's subtree — revoke-totality restored |
| `ParentRef::Untyped` pin (`has_live_child_with_parent`, `reclaim_pins` → `PinReason::UntypedChildren`) | memory-safety layer is registry bookkeeping, never consults CDT shape | **still true** — a live carved product pins its untyped; the pin releases when the child dies (pinned behaviorally in `r_cnode_corr`) |
| root-mint assumptions | census of `ensure_root_cdt_node` call sites | only edge-less installs (bootstrap `cap::init`, test seams, IPC deposit edge-less pattern) still root-mint — no production consumer assumed products-are-roots |
| `r19_untyped_a1` pins | the pre-fix pins asserted foreign frame/endpoint survive an untyped revoke | **re-aimed to post-fix truth** — the cascade now sweeps them (the sanctioned fix; the pin file carries the `Re-aim (a-cnode-corr)` markers) |

seL4-parity check: `insert_cap`-cloned caps share the source edge
(no new derivation) — matching seL4 where copies sit under the source
edge and die with their ancestors.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (audit-cnode-1 merge) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 145,088 | **145,336** (+248) |
| lexical unsafe | 559 | 564 (+5) |
| `asm!` | 133 | 133 |

Delta: `cap/space.rs` +184/+3 (retype source-edge + derive arm +
`pre_watermark`/`abort_retype`/`clear_registry_object` unwind +
move gates + trailing-bit refusal + note_swept flags + fb arm;
+3 `unsafe` from the CDT-lock census recount convention); `cdt.rs`
+39/+0 (gen-preserving init + truncation logs + free_node clears);
`cnode.rs` +12/+0 (insert Result + merge bound); `capability.rs`
+4/+0 (badge mask); `untyped.rs` +9/+0 (page-floor check); `mod.rs`
+0/+0 (INVARIANT comment); `cap/` cluster 12,486 LoC / 12 unsafe /
0 asm! (was 12,238 / 9 / 0); space.rs `CDT.lock()` sites 27 (was 26),
`debug_assert!` 3 (was 2).

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} +
| wc -l` → 145,336; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl'
kernel/src | wc -l` → 564; `grep -rhc 'asm!' kernel/src --include='*.rs'
| paste -sd+ | bc` → 133.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-cnode-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (3812-pass shape: prior 3804 suite + 8 `r_cnode_corr` pins + re-aimed recount cells).
- `tools/check-abi-freeze.sh` — `PASS: frozen surface identical to committed manifest` (`shared/` untouched; zero wire-shape changes).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` — PASS (`Finished dev profile`).

## Re-aim inventory (equal-or-greater strength, all marked)

`r_cnode_audit1.rs`: 14 defect pins re-aimed at post-fix shapes
(`/// F-X — Re-aim (a-cnode-corr): FIXED.` headers) + census cells
(LoC 242/423/661/263/178/9/10677, CDT.lock() 27, debug_assert 3,
kernel_src 248/145,336). `r19_untyped_a1.rs`: two tests re-aimed to
the post-fix cascade truth (the semantic consequence of F-1). Sibling
lanes' recount cells re-aimed where the merge crossed constants
(`r_comp_rev1`/`r_boot_rev1`/`r_mem_rev1`/`r_sys_rev1`/`r42_2`/`r42_6`
LoC cells; `r_cap_rev1` debug_assert census; `r_cap_audit1` flat
needles for the two insert-`?` callers; `r19_*`/`r20_*`/`r24_*`/
`r38_*` re-aim markers where prior re-aims referenced the pre-fix
anchors).

## Pre-existing observations (not lane findings)

- The CDT lock ordering (`CAP_SPACE → CDT`) is respected on every new
  arm — the caller resolves the source edge BEFORE the carve so the
  `derive_cdt_node` call inside `retype_into_slot` re-acquires `CDT`
  on a path where `CAP_SPACE` is held and `CDT` is not (same order the
  audit census verified).
- `retype_into_slot`'s dead-edge arm exercises `abort_retype` through
  the derive failure — the pin feeds a `cdt.revoke`d edge rather than
  a stale-generation cap because the door-side gen check already
  refuses the latter before this path is reached.
