# REV-URT-1 Corrective — urt-rev-1 findings discharge

Lane: `urt-r1-corr` · branch `corr/urt-r1` · cut from
`hoplite/parion-f1e092d0` tip `a551a96d` (the urt-rev-1 review
merge — `corr/urt-r1` branches from the merge's tip verbatim,
already carrying U.20's `1340..1405` relocation). All three
findings of `docs/reviews/REV-URT-1.md` (verdict REVISE
0c/0M/2m/1n — all 6 a-urt-corr claims verified on merged source,
these are the escapees) are discharged here. Small lane —
`assistant/` + `user/` + docs only: kernel/src untouched, `shared/`
byte-identical (`tools/check-abi-freeze.sh` PASS); zero wire-shape
changes, zero new error variants — the refusal reuses the existing
io-class `D3_VFS_ERR_IO` the seven bounded shell sites already
carry. The one init/src touch is comment-only doc honesty under
F-1's discharge mandate (recorded below).

## Dispositions

| finding | verdict | pre anchor | post anchor | what landed |
| --- | --- | --- | --- | --- |
| F-URT-REV-1-3 (minor) | **FIXED** | `assistant::stream_fetch` (`#[cfg(feature = "weights-stream")]`, assistant/src/main.rs) matched `Ok(got) => filled += got as usize` with no `got < want` trip — a folded short-`Ok` mid-stream (the `vfs_read_bulk` fold contract's Ambiguous/Lapsed classes return short `Ok`) silently re-armed the pull on the unknowable cursor; tree-wide falsification of the fold doc's "every consumer carries `n < want`" contract | `stream_fetch` now classifies the pull like the shell's seven bounded sites: `Ok(got) if got < want => return Err(D3_VFS_ERR_IO)` — the arm precedes the fill arm, so a short `Ok` is refused typed (io-class) before it can re-arm; `Err(code) => return Err(code)` unchanged; the zero-yield `Ok(0)` case folds under the same bound (`want ≥ 1` in-loop) | The sanctioned fix — classify, then **refuse TYPED**, not truncate: the fetch leg is strictly sized like the staged path (`assist_engine/decode`'s `Pulled::read_at` refuses `end > len` pre-fetch and clamps `want = min(len - off, win.len())`, so every fetch is strictly inside the file — a short `Ok` is never a legitimate EOF, always the lapsed/drift class), and the `FnMut(u64, &mut [u8]) -> Result<(), u64>` signature expresses no partial fill (no truncate arm exists to take). Refusal shape documented in the function's doc comment. **Pull-site census (tree-wide, verified — not trusted from the note):** assistant/ carries exactly 1 raw `vfs_read_bulk` call (stream_fetch — now classified) + 3 `pull_bounded`+`PullDrain`-classified drains; user/ carries exactly 1 raw `vfs_read_bulk` call — bulkread's clamp leg (`vfs_read_bulk(ep_t, fd_t, (D3_BULK_MAX * 2) as u64, buf)`: deliberately over-want — `served=n` IS the leg's evidence marker and every served word is pattern-verified, so a drifted cursor surfaces `verified=0`, never silent) + bounded/hand-classified legs (`pull_bounded` ×2, `pull_n_verify`'s `PullWord::Sentinel \| PullWord::Lapsed => break`); `user/fetch` and `user/filereader` consume `pull_bounded` only (can't-know drains to DONE — no `want` contract to violate). The fold doc's "every consumer" claim is honest tree-wide again for every contract-bearing consumer; bulkread's evidence leg is the documented-benign exception the doc's own ambiguity carves out. |
| F-URT-REV-1-2 (nit) | **VERIFIED FIXED at merge** — dispositioned | Review-time truth: `u5_spawn.rs` carried `SHELL_STAGE_LIMIT = 3760` (mirroring the vacated `3700..3760` shell window — tautologically green) + "3700 stage base"/"abutting" prose stale | U.20's relocation already landed the fix at merge: `SHELL_STAGE_LIMIT: u64 = 1405` (`u5_spawn.rs`:162, mirroring `loader.rs` `stage_span.limit`) and the prose narrates the real window (`1340..1405` at :22/:137/:156 — "the shell's U.20-relocated staging window"). No stale `3700..3760`-as-shell-window prose survives; `3760` legitimately stays as `SPAWN_POOL_BASE` in `spawn_pool.rs` (the pool's own band, unrelated to the shell window) | Verification + pin upkeep only — no source change needed. `r_urt_rev1`'s residual pin renamed `f_urt_rev_1_2_u5_spawn_merged_band_pinned` (it was already merge-dispositioned to assert 1405; doc comment updated to record FIXED-at-merge honestly, `Re-aim (urt-r1-corr)` marked); `r_urt_r1_corr` pins the merged cell + the prose class. |
| F-URT-REV-1-1 (minor) | **DISCHARGED — doc-honesty half; leg revival carried** | Review truth: the 1065..1128 move's premise was lane-cut truth (cut at demand 63 pre-U19, `opt-level="z"` merged between → merged demand 54 ≤ 60 — dead ceremony wrt stated reason); already superseded anyway by U.20's `1340..1405` relocation. Review's unclaimed upside: the vacated `3700..3760` band could revive the Phase-5 vm-pager/init-image leg dead since U8's collision | Verified on this tree: (a) the shell's `stage_span` is `SlotSpan { base: 1340, limit: 1405 }` exactly once — no 1065/3700/944 cell survives; (b) the freed `3700..3759` band has no silent re-occupier — LLM worker floors `3500/3600 + idx*32` cap at 3696 below it, the spawn pool legitimately owns `3760..` above it, and the only minter inside is the vm-pager's **transient** init-image window (`VM_PAGER_INIT_IMAGE_FRAME_BASE = 3700`, `init/src/main.rs`:41, minted for the validation leg and revoked by `revoke_init_image_frames` before spawn) — freed-for-revalidation, never a reclaim; (c) init/src docs narrate the real chain: `loader.rs`'s spec comment records `944..999 (demand 50 at U.4) → 3700..3760 (U8 kill/status/budget surface) → 1065..1128 (a-urt-corr wave, U11-freed pool band) → 1340..1405 (U.20, demand's own edge — 65 over the window's 60, one over the pool band's 64)` and names the vacated window's return to the radix-top free span | Doc-honesty half landed: `init/src/loader/spawn_pool.rs`'s merge-spliced stale half ("the shell's stage span re-occupies its first 63 slots" — a stale 1065 claim spliced into U.20's rewrite) removed; the comment now narrates merged truth (1065..1129 re-surveyed for the shell's U.20 window, stays vacant — a slot short of the demand — the 1340..1405 band above the transient rodata owns it). **Scope note:** init/src is outside the named lane surface (`assistant/` + `user/` + docs); this touch is comment-only and falls squarely under F-1's own discharge text ("init/src docs narrate the real chain … rather than a stale 1065 claim") — kernel/src untouched and `shared/` byte-identical still hold. **Carried note (out of scope):** the actual Phase-5 vm-pager init-image leg revival at 3700..3760 is a separate userland wiring decision — the band is free and the transient window's mint/revoke discipline is proven, but reviving the permanent leg needs the vm-pager consumer wiring, not a corrective lane. Recorded here for the architect. |

## Pull-site census (tree-wide — F-3's own verification)

| site | pull surface | classification |
| --- | --- | --- |
| `assistant/src/main.rs` `stream_fetch` | `vfs_read_bulk` ×1 | **now bounded** — `got < want` ⇒ `Err(D3_VFS_ERR_IO)`, arm precedes fill |
| `assistant/src/main.rs` ×3 | `pull_bounded` + `PullDrain` | bounded drains — `PullDrain::Lapsed`/Done-handled (9 `PullDrain::` mentions) |
| `user/bulkread` | `vfs_read_bulk` ×1 | **documented-benign** — deliberately over-want clamp leg; `served=n` evidence marker + per-word `PATTERN` verify ⇒ drift = `verified=0` |
| `user/bulkread` | `pull_bounded` ×2 + `pull_n_verify` | bounded drains + hand-classified `PullWord::Sentinel \| Lapsed => break` |
| `user/fetch`, `user/filereader` | `pull_bounded` ×1 each | can't-know drains to DONE — no `want` contract |

## Pin re-aims (equal-or-greater strength, all `Re-aim (urt-r1-corr)` marked)

- `r_urt_rev1::f_urt_rev_1_3_contract_overclaim_pinned` → renamed
  `f_urt_rev_1_3_stream_fetch_classifies_pull`: the old
  `Ok(got)=>filled+=gotasusize,` needle matched the legitimate
  fill arm too — vacuous post-fix, not just stale. Re-aimed pins
  assert the classified shape: `Ok(got)ifgot<want=>returnErr(
  D3_VFS_ERR_IO),` presence, the fill arm retained, and
  classify-before-fill ordering — none of which the unfixed shape
  can satisfy. The "every consumer carries `n < want`" claim pin
  stays (the claim is now TRUE tree-wide, not merely present).
- `r_urt_rev1::f_urt_rev_1_2_stale_u5_spawn_literal_present` →
  renamed `f_urt_rev_1_2_u5_spawn_merged_band_pinned` (was already
  merge-dispositioned to assert 1405; doc comment now records the
  FIXED-at-merge disposition honestly).
- `r_urt_rev1::report_ledger_sidecar_and_last_mod` — the
  LAST-row assert (no table row may follow `| urt-rev-1 |`)
  converted to the canonical whitelisted-families shape (a
  successor lane's row is a whitelisted family, not a failure);
  the `mods.last() == r_urt_rev1` assert converted to positional
  + SUCCESSORS whitelist (`["pub mod r_urt_r1_corr;"]`).
- `r_urt_rev1` module doc — stale `[1065,1128) once` cell +
  "pinned present" residual framing rewritten to the discharged
  state (honest comments).
- `r_iommu_r1_corr` SUCCESSORS — `"pub mod r_urt_r1_corr;"`
  admitted (4 → 5).
- `r_urt_rev1::relocation_span_and_vacancy_cells` — asserts were
  already architect-re-aimed to `1340..1405`; doc comment updated
  to narrate the merged band (was still written `[1065,1128)`).

## New pins (`kernel/tests/r01a-host/src/r_urt_r1_corr.rs`, 7 tests)

- `f_urt_rev_1_3_stream_fetch_classifies` — guard-arm flat needle,
  ordering, typed routing, strictly-sized doc premise, feature
  gate intact.
- `f_urt_rev_1_3_pull_site_census` — tree-wide walks: assistant/
  has exactly 1 `vfs_read_bulk(` + 3 `pull_bounded(`; user/ has
  exactly 1 `vfs_read_bulk(` (bulkread's clamp leg, its benign
  markers asserted); fetch/filereader carry `pull_bounded` and
  no raw bulk; the fold-doc contract text stands.
- `f_urt_rev_1_2_stage_limit_1405_and_prose` — merged cell + stale
  prose classes absent + `SPAWN_POOL_BASE` legitimately stays.
- `f_urt_rev_1_1_span_cell_and_freed_band` — `1340..1405` exactly
  once, no 1065/3700/944 span cell, chain doc tokens, no
  `base:3700..3750` occupier cells, transient window
  mint+revoke present, `LLM_WORKER_NOTIF_BASE=3600` fence +
  `VM_PAGER_INIT_IMAGE_FRAME_BASE` declared once.
- `rev1_residual_pins_re_aimed` — the re-aim markers, new pin
  names, and SUCCESSORS admission asserted.
- `report_ledger_sidecar_and_last_mod` — report names every
  finding id + carried vm-pager note; `| urt-r1-corr |` row at
  `## U-ledger` END under the 22-family whitelist; sidecar
  fields; `pub mod r_urt_r1_corr;` LAST.
- `recount_cells_merged_truth` — mechanical walk re-executed.

## Recount

Mechanical recount at this lane's tree (re-executed, not copied):
**246 .rs / 146,500 LoC / 570 lexical unsafe / 135 `asm!`** —
identical to the urt-rev-1 merged cell set modulo file/LoC drift
from intervening merges (the review recorded 248/146,488 at its
merge; a-lo-corr's 153-LoC shadow-module delete + the U.20 merge
land the current merged truth at 246/146,500). This lane touches
no kernel/src bytes — no waterfall needed; the cell is carried
verbatim into the pins.

Commands (verbatim, also in the sidecar):
`find kernel/src -name '*.rs' | wc -l` → 246;
`find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146500;
`grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src | wc -l` → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ | bc` → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/urt-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — PASS (host pins, incl. the 7 new + re-aimed review residuals).
- `tools/check-abi-freeze.sh` — PASS byte-identical (zero wire-shape changes; `shared/` untouched).
- `cargo check -p veridian-kernel` — clean.
- Feature arm: `cargo check -p assistant --features weights-stream` — clean (the F-3 fix lives behind that gate; text-verified pins cover it per lane convention).

**TCG leg: not run — documented honestly.** The sanctioned fix
lands in `assistant::stream_fetch` behind
`#[cfg(feature = "weights-stream")]`, which is not TCG-reachable
(the weights-stream path streams a pulled model — the ai-g16
sidecar records ~85s/token on the stories260k fixture and
~110min/token at the 135M class under TCG, outside any run
budget). The `r_urt_corr` TCG-leg pattern applies to the shell's
bounded sites, not to assistant's gated fetch leg — the fix is
proven by the host pins (arm shape + ordering + census) and
`cargo check --features weights-stream`. TCG-only evidence,
never hardware.
