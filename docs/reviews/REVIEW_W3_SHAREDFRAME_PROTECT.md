# REVIEW-W3-SHAREDFRAME-PROTECT — hostile independent review of `w3-sharedframe-protect`

Lane under review: `feat/w3-sharedframe-protect` @ `6084c43b` (PR #44),
base `wave1/integration`. Claim: A-D1-4, `SYS_SHAREDFRAME_PROTECT` on
armed reserved row 78 — demote-only rights rewrite of live SharedFrame
installs: WRITE-holder-only, walks installed PTEs under CAP_SPACE hold,
rewrites rights bits, paired records updated, refuses
no-installs/invalid-rights/widening (84 rows / 92 SYS_* names / 82 arms
/ 84 members / TRACK-U 460).

**Verdict: REVISE — 0c/0M/1m/2n.** Every headline claim independently
re-derived and holds. But the door manufactures `shootdown_pending` on
a still-present leaf it just re-flagged — violating the pending bit's
contract in a way every consumer then exploits to drop both paired
records under a live translation.

## Method (independent; nothing trusted from the lane's own pins)

All re-verification is against the lane head `6084c43b`, read-only on
production files. Model legs run in this review's own pin file.

1. **Source audit** — `cap/space.rs` 7354-7550 (`sharedframe_protect`),
   dispatch arm `syscall/mod.rs` 7098-7121, ABI twins
   `syscall/abi.rs` + `shared/src/syscall_abi.rs`, census cells
   (`r40_1`/`r40_2`/`r40_3`), `A-D1-4` amendment, manifest.

2. **Model re-derivation** — fixtures wired through the real model
   plumbing (`sharedframe_map`, `PageTableManager::seed_page`/
   `map_page`, `SHOOTDOWN_WEDGED`, `TRANSLATIONS`/`TRANSLATION_FLAGS`):
   demote matrix (including the disjoint-bit/WC trick), cross-vspace +
   cross-window scope, foreign-phys drift, WRITE-cap gate, wedged-
   shootdown invariants.

3. **Census/amendment** — reserved alternation, census arrays,
   `NEVER_EMITTED` alias, `## Surface touched`, manifest cells,
   freeze-check re-run.

## VERIFIED (the attack surface, held)

- **Demote-only is real — wire and kernel.** The refusal runs before
  any mutation, on two independent guards: `(new_flags &
  !FRAME_MAP_KNOWN_BITS) != 0 → InvalidArgument` and `(new_flags &
  FRAME_MAP_EXEC) != 0 → InvalidArgument` — EXEC is simply absent from
  the shared-frame rights family, so no bit-alias can smuggle exec in.
  The demote gate is `new_flags & !m.map_flags != 0` over **every live
  install** of the named page — subset semantics, so a disjoint bit
  (e.g. asking `FRAME_MAP_WC` of a W-only install) refuses as
  widening, and the gate vets the whole live set before the first PTE
  is touched (a refused widen is total — verified: leaf and both
  records byte-identical).
- **No PTE-flag weakening.** The flag word is synthesized at
  `space.rs:~7430` from a fixed `PRESENT | USER | NO_EXECUTE` profile;
  `WRITABLE` is the only caller-influenced bit. There is no path by
  which the rights word can unset PRESENT/USER, set PWT/PCD/GLOBAL, or
  clear NX — the caller can only ever request the presence/absence of
  W. WT/UC/PAT-family bits do not exist in the rights vocabulary.
- **PTE walk hits only the named window's installs.** The collect
  filters `m.gpa == gpa_base` against THIS `sf_id`'s records
  (`SharedInstall.gpa` is recorded at map — page-exact, not
  window-range). Verified: a second window's install at the same
  vaddr under the same root is untouched byte-for-byte; the same
  window's installs under two registered vspaces demote in one call.
- **Foreign leaves are never written.** `reprotect_page_expect` gates
  the re-flag on `translate() == expected_phys` — the phys recorded
  when THIS window mapped the page. Verified: a leaf rebound to a
  foreign phys → `PhysMismatch` → the stale paired records drop
  wholesale and the foreign PTE stays byte-identical. No cross-window
  aliasing is reachable.
- **TLB shootdown ordering is correct in the happy path.** The
  re-flag writes the leaf, then issues the acknowledged Protect
  shootdown on every affine CPU, and stale-marked CPU sleepers are
  swept; the leaf is authoritative RO+NX before the call returns —
  no CPU can keep writing through a stale writable entry afterward
  (the residual, F-1, is the *failure* path, not ordering).
- **WRITE-holder enforcement is real.** The gate consults the
  looked-up cap's own `rights` word (`has_right(WRITE)`) in the
  caller's cspace — not the caller's domain or ambient authority.
  Verified: a READ-bearing copy of the same object refuses
  `CapSpace`; a WRITE-bearing cap on a different object-type cptr
  refuses `CapSpace`. A read-only holder cannot demote.
- **Paired-record atomicity.** The demote gate precedes all mutation;
  per-leaf, the PTE re-flag and BOTH record rewrites run under the
  same `CAP_SPACE` hold; the walk is fully serial — no interleaving
  with unmap/map/revoke is possible mid-call (the cap-space lock is
  the only lock taken, and `vmm::` edits go through per-vspace locks
  inside the same hold). A call either demotes the whole live set or
  refuses wholesale; there is no half-demoted return.
- **Unmap/revoke interplay.** `protect` cannot race `unmap` — both
  take `CAP_SPACE`. Unmap-after-demote is sound: `unmap_frame_translations`
  walks the same records, and the RO leaf unmaps identically. Destroyed
  vspaces classify as `Absent`-alike (`NeverRegistered`/not-found) and
  are dropped as stale bookkeeping before any leaf is read.
- **Census + amendment hygiene.** Row 78 is out of every reserved
  census array: `r40_1`'s served-member list arms
  `SYS_SHAREDFRAME_PROTECT` (the alias is not served); `r40_3`'s
  `NEVER_EMITTED` retains `SYS_DEVICE_RESERVED_78` — the alias stays
  named-and-never-emitted, matching the freeze contract; the dispatch
  alternation narrowed to `SYS_DEVICE_RESERVED_79` alone. A-D1-4
  carries `## Surface touched` + `## Out of scope`. Manifest rebake
  verified identical (`arms = 82`, `members = 84`, 92 names, doc-hash
  rows present); `bash tools/check-abi-freeze.sh` → PASS rc=0.

## FINDINGS

**F-W3SP-REV-1 (m) — the door manufactures `shootdown_pending` on a
still-present leaf it just re-flagged; the pending contract then drops
its records while the leaf keeps translating.**

The `shootdown_pending` bit's contract is uniform across every
consumer, per `mark_mapping_pending`'s own doc-comment
(`cap/space.rs:377-380`): *"Called when an unmap cleared the PTE but
the acknowledged shootdown timed out."* — i.e. pending means **the PTE
is already gone**, and an ACK proves the last stale TLB reference
drained, so the record can drop. `sweep_shared_installs` (~7626),
`unmap_frame_translations`' pending arm (~11160-11178 — its comment
is verbatim: *"a shootdown-pending record has its PTE already cleared
by the original unmap — translate can never prove the stale remote TLB
entry is gone … ACK ⇒ the stale entry is proven gone and the record
drops"*), and this door's own pending leg (7498-7506) all implement it.

But the new door calls `mark_mapping_pending` from the
`ShootdownFailed` arm (~7532-7538) on a leaf `reprotect_page_expect`
just **re-flagged in place and left PRESENT**. The bit now means the
opposite: the translation is live, authoritative RO+NX. The next
retry-ACK — driven by this door's pending leg on the caller's next
`protect`, by `sweep_shared_installs`, or by `unmap_frame_translations`
— applies the absent-leaf contract to a present leaf: **both paired
records drop while the leaf still translates.** Reproduced on the host
model: wedge → protect (records retained, leaf RO) → unwedge →
next protect ACKs → `test_sharedframe_install_count` → 0 while
`translate(USER_VA)` still returns the frame's phys.

The consequences compound, all from one wrong bit:

- **Orphaned live translation, unwedgeable.** The vaddr maps
  read-only in the address space but NOTHING in the bookkeeping layer
  can reach it: `sharedframe_map` at that va refuses "virtual address
  already mapped" forever (translate succeeds); `sharedframe_unmap`
  and the frame-death sweep find no records to walk. The page is a
  permanent, invisible RO lease in the target vspace.
- **Records' `map_flags` go stale while `blocked` is set.** On the
  wedged call the pair retains the pre-failure rights word (W) while
  the leaf is already RO — the temporary divergence the lane doc
  acknowledges, with the difference that the "teardown-committed"
  story is wrong: nothing tears the translation down.
- **On frame death the orphan becomes a dangling pointer.** With the
  pair already dropped, `unmap_frame_translations` cannot see the
  leaf; the frame frees under a live RO translation pointing into
  reclaimed memory.

Row-10 `SYS_FRAME_PROTECT` carries the same latent shape (~11204) —
this door inherits the arm structure — but extending it to a new
object family with paired records, on a lane whose own doc files it
as intended ("the pair stays teardown-committed"), manufactures a new
orphan class rather than inheriting a benign one.

**FIX:** discriminate leaf state where the pending bit is consumed
(present leaf ⇒ keep the pair with the demoted rights word and clear
pending only after the re-driven shootdown ACKs; absent ⇒ drop), or
make the retry actually unmap the still-present leaf before dropping
the pair. Expected-red pin
`defect_m_w3sp_rev1_pending_orphans_live_leaf` asserts the fixed
invariant — a translating leaf never outlives its paired records.

**F-W3SP-REV-2 (n) — `update_shared_install_flags` discards both
exact-match bools.**

`cap/space.rs:7713-7740`: `frame.update_mapping_flags(m, new_flags);`
(7725) and `sf.update_install_flags(m, new_flags);` — both return
`bool`, both ignored. A half-failed pair update (record dropped
between classification and update, or an exact-match miss) still
writes the other side, silently diverging the two records the
function exists to keep in lockstep. FIX: consume the bools —
`debug_assert!(…)` or refuse on mismatch — so the lockstep guarantee
is enforced, not assumed. Expected-red pin
`defect_n_w3sp_rev2_update_flags_bool_discarded`.

**F-W3SP-REV-3 (n) — reserved-typed narration still names armed
row 78.**

Machine-checked cells are all correct; comments drifted: `r40_1.rs`
header still narrates "72, 78, 79 to the typed refusal" and its arm
text the "78|79" alternation; `r40_2.rs` "5 reserved-typed (67–69 +
72/78/79)" (now 4: 67-69 + 79); `r40_3.rs`'s "78/79" remark. Cosmetic
but the census files are where future lanes derive what's armed —
the comments now mis-state the armed set. Expected-red pin
`defect_n_w3sp_rev3_reserved_comment_drift`.

## SOUND summary

Demote-only is enforced at every layer the brief asked about — wire
(unknown bits + EXEC refused before mutation), algebra (subset over
each live install's recorded word — disjoint-bit tricks refuse as
widening), and PTE synthesis (fixed PRESENT|USER|NO_EXECUTE profile,
WRITABLE the only caller bit — no present/UC/WT weakening is
expressible). The walk is page-exact (`gpa` recorded per install) and
phys-gated per leaf — foreign pages are never written and drifted
records drop wholesale. The WRITE cap gate consults the looked-up
cap's own rights. Both records rewrite atomically under the same
CAP_SPACE hold; unmap/mid-unmap races are structurally impossible.
Census, amendment, manifest, and freeze-check all verify clean.

The single actionable finding is F-W3SP-REV-1: the pending-bit
violation manufactures orphaned live translations — invisible to
every sweep, unwedgeable by `map`, and dangling on frame teardown.
Same-shape latent defect exists on row-10 `SYS_FRAME_PROTECT`
(inherited), but this door extends it to SharedFrame paired records
and documents it as intended. **fix-in-corr recommended** (small,
self-testable: leaf-state discrimination in the pending consumers or
real unmap on retry).

Review pins:
`kernel/tests/r01a-host/src/r_rev_w3_sharedframe_protect.rs`
(ledger census, lib.rs admissions, demote matrix re-verification,
WC/disjoint-bit algebra, cross-vspace+cross-window+foreign-leaf scope,
PTE flag-profile caller-proof, census+amendment re-verification,
F-1 expected-red defect pin, F-2/F-3 expected-red source pins,
bookkeeping — 10 tests). Gates: verbatim tails in
`kernel/logs/solo-integration/rev-w3-sharedframe-protect.cmd.txt`.

## Corrective addendum — `corr/w3-sharedframe-protect`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W3SP-REV-1 (m) | **Closed at source.** `shootdown_pending` is honest about leaf state. The `ShootdownFailed` arm (space.rs:~7580) writes the committed demotion into BOTH paired records via `update_shared_install_flags` first, then marks the frame record pending — pending now means "invalidation owed on a LIVE leaf" (the `mark_mapping_pending` doc records both meanings). Every consumer discriminates the leaf before the drop contract: this door's pending leg (retry-ACK ⇒ `translate == frame_phys` ? `clear_mapping_pending` + pair kept at the demoted word : `drop_shared_install_records`), `sweep_shared_installs`'s fast-path (gated on leaf-not-ours; a live leaf falls through to the phys-match unmap — an honest failure there re-marks pending under the real PTE-cleared contract), and `unmap_frame_translations`'s pending arm (same gate — the shared repair also closes row-10 `SYS_FRAME_PROTECT`'s inherited latent shape). New `FrameObject::clear_mapping_pending`. A translating leaf can never outlive its paired records; the orphan/unwedge/dangle class is gone. Expected-red pin `defect_m_w3sp_rev1_pending_orphans_live_leaf` goes green; impl pin `consult_legs_stale_and_pending` re-aimed to the keep-pair semantics. |
| F-W3SP-REV-2 (n) | **Closed at source.** `update_shared_install_flags -> bool` — `hits &= frame.update_mapping_flags(...)` and `hits &= sf.update_install_flags(...)`, both consumed: the Reprotected arm blocks the call on a half-miss (reported refusal, never silent divergence), the wedged arm `debug_assert!`s it. Expected-red pin `defect_n_w3sp_rev2_update_flags_bool_discarded` goes green. |
| F-W3SP-REV-3 (n) | **Closed at source.** r40_1/r40_2/r40_3 reserved-typed comments narrowed to row 79 — the armed rows are named by their amendments (72 by A-30-1 `SYS_VCPU_SREGS`, 78 by A-D1-4 `SYS_SHAREDFRAME_PROTECT`); machine cells were already correct. Expected-red pin `defect_n_w3sp_rev3_reserved_comment_drift` goes green. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w3_sharedframe_protect.rs` (5 tests); `pub mod r_corr_w3_sharedframe_protect;` at lib.rs END; MODS/ROWS sorted inserts; TRACK-U END row (census 461→462) + impl/rev Evidence cells amended; sidecar `kernel/logs/solo-integration/corr-w3-sharedframe-protect.cmd.txt`; lane doc `docs/tracku/CORR_W3_SHAREDFRAME_PROTECT.md`. Kernel diff is `kernel/src/cap/space.rs` only (+88 LoC net — leaf-state discrimination, `clear_mapping_pending`, bool consumption, doc contracts); no ABI drift (`tools/check-abi-freeze.sh` PASS; A-D1-4 surface identical). The ~160 lane-head census cells (`rows, 460/461` → 462, `152_586` → `152_674`, central `recount:kernel_loc` ×2) are re-aimed in place with `Re-aim (corr-w3-sharedframe-protect)` markers — fully green suite on this head.
