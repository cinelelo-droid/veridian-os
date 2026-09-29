# REVIEW-W8-DMA-BIND-WIDEN — hostile independent review of lane `w8-dma-bind-widen`

Date: 2026-09-29. Branch `rev/w8-dma-bind-widen` off
`impl/w8-dma-bind-widen` (head `633957636`, merge-base with
`wave1/integration` = `b77c8ec6e`). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w8-dma-bind-widen` (PR #98) — A-D1-12,
`SYS_SHAREDFRAME_DMA_WIDEN` (row 86): widen a live bound window's
domain-visibility ceiling on its live binding — the A-D1-10 named
out-of-scope residual ("widening a bound window's domain visibility
on a live binding — refused by design") and the A-D1-11 §8 "rights
widening" deferral, consumed. RDI = SharedFrame CPtr (WRITE), RSI =
`widen_perms` over the row-79 `DMA_PERM_READ|DMA_PERM_WRITE` mask
alphabet (`0 ≡ R|W` unrestricted), RDX = 0 reserved-in / installs
replanted out, RAX = 0 / `SYS_ERR_VM_*` (the VmmError alphabet). The
door is widen-only: the compare is over effective masks — identical
answers `Ok(0)` idempotent without touching a record; a word that
drops a held bit refuses `InvalidMapping` records-first (narrowing
stays row 79's installs-free strict-subset re-bind discipline);
otherwise the ceiling re-stamps FIRST (`bind_dma_domain`, same
domain — the programmed-device proof survives), then every live
install's claim row + `SharedDmaInstall` record widen in lockstep to
`install_perms & widen_perms` (an install's own post-demote rights
still cap its row), and the SLPT twin drains + replants each moved
row through the recorded `dma_programmed_devices` set in the same
hold (`#[cfg(all(feature = "iommu-program", not(test)))]`). Plus the
cap/CDT/live battery verbatim, the abi-twin const + register-map
rows, the libveridian wrapper, the §13 amendment + manifest
markers, the TRACK-U/R0_14 census re-aims, and a 9-test host pin
module.

Verdict: **SOUND** — `0c/0M/0m/1n` (0 critical / 0 major / 0 minor /
1 note).

Every claim was independently re-derived from the production diff
and every census cell independently recounted — nothing in the lane
doc, A-D1-12, the sidecar, or the PR description was trusted. The
mechanism is correct: the widen-only compare is exact (the only
reachable widenings are `R→R|W` and `W→R|W`; disjoint and narrowing
words refuse), records-first ordering holds (the ceiling re-stamps
before any row moves, so every planted row is ⊆ the ceiling at
every commit), install↔ledger lockstep is exact (the row moves by
its recorded claim tuple and the release sweep's exact-tuple match
still finds it — the find advances past already-moved rows, so
identical tuples would still widen correctly), demote cannot
resurrect a bit (`install_perms` re-derives from the post-demote
`map_flags`), and the twin's `Ok→break / PermissionDenied→continue
/ Err(_)→break` discrimination matches the corrected commit-leg and
narrow-leg shape verbatim. Zero wire-shape change verified by the
freeze gate on this head. The single finding is an out-count
semantic that over-claims on a diverged ledger the door itself
tolerates — unreachable under the ledger↔install lockstep
invariant the door maintains.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W8DBW-REV-1 | note | `kernel/src/cap/space.rs:8979` (`replanted += 1` in `sharedframe_dma_widen`) | RDX = "installs replanted" is counted unconditionally per collected install — including the `row_found == false` path, where the domain ledger lacks the install's recorded claim tuple (`find(|row| **row == old_row)` miss at :8916, or the domain object itself absent → `unwrap_or((false, None))` at :8922). On that path the SLPT twin never runs and no ledger row moves, yet the out-count claims a replant — and the window-side record has *already* re-stamped at :8903 past the absent row, widening the divergence the exact-tuple release keys on. Unreachable under the ledger↔install lockstep invariant (the door's own legs are the only writers), but the count's documented meaning is not conditional on the row existing. Model-constructible: drop the ledger row out-of-band (`dma_domain_object_mut(...).mappings.remove(idx)`) and `sharedframe_dma_widen` returns `Ok(1)` with zero rows moved — the install record now claims `R|W` against a ledger that carries nothing for it, and `drop_shared_dma_record`'s exact-tuple position-find can never release the record. | Count only rows actually moved (gate `replanted += 1` on `row_found`), or refuse the diverged state (`InvalidState`) — either closes the over-claim. Expected-red pin `defect_n_w8dbw_rev1_replanted_count_counts_only_found_rows`. |

## Axis dispositions (verified, not findings)

1. **Gate battery order — verbatim and fail-closed.** Re-executed
   on the host model: CNode live → sf cap `SharedFrame`+WRITE → CDT
   validity → live object → out-of-mask `widen_perms` →
   `InvalidArgument` → `reserved != 0` → `InvalidArgument` → no
   `dma_binding()` → `InvalidMapping` → dead/recycled domain
   (generation-exact `slot_matches_handle(DmaDomain)`) →
   `InvalidMapping` → lifecycle ∉ `Created|Active` →
   `InvalidMapping`. The mask + reserved checks run before any
   binding state is consulted; every refusal class is reachable on
   the model and re-executed. The reserved word sits after the cap
   battery (sibling `sharedframe_dma_program` checks it first) —
   both orders are the door's own convention; widen matches row
   79's battery-first shape and its own documented ordering, and
   each refusal still reaches the wire. Not a divergence.
2. **Effective-mask compare is exact.** `current_eff`/`new_eff`
   canonicalize `0 ≡ R|W`; identical ⇒ `Ok(0)` idempotent *before*
   the target collect — no record is touched on a no-op re-widen.
   `(current_eff & !new_eff) != 0` ⇒ `InvalidMapping` — narrowing
   and disjoint words both refuse (re-executed: `R→W`, `R|W→R`,
   `R|W→W` all refuse; `R→R|W` commits). `widen_perms` is
   mask-checked first so `new_perms_u8 = widen_perms as u8` can't
   truncate. The stored word keeps the caller's canonical spelling
   (0 stays 0, R|W stays R|W — both decode to the same effective
   ceiling everywhere `dma_bind_perms()` is consulted) — cosmetic
   aliasing only, matching row 79's convention.
3. **Records-first ordering + lockstep.** The ceiling re-stamp
   (`bind_dma_domain(domain_handle, new_perms_u8)` at :8883) runs
   before any row moves; the per-install legs then rewrite the
   `SharedDmaInstall` record (:8903) and the ledger row (:8916–8918)
   to the same `new_row_perms = install_perms & new_eff`. The
   ledger find is `**row == old_row` — the exact tuple INCLUDING
   perms — so a moved row no longer matches the old tuple and a
   second identical-tuple install finds the *next* still-old row;
   identical-tuple installs widen correctly (verified by shape,
   unreachable anyway since the map door refuses leaf collisions).
   `update_install_dma_perms`'s `*m == updated` identity check is a
   defensive no-op under the hold — the install slot cannot recycle
   mid-door.
4. **Twin replant — discriminated shape, in-hold.** The
   `#[cfg(all(feature = "iommu-program", not(test)))]` leg runs
   only `if row_found`, only with a `stamped_did`, only with a
   non-empty recorded `dma_programmed_devices` set — drain by the
   OLD tuple (`unmap_domain_iova(did, Iova(old_row.iova),
   old_row.len)`), replant at `new_row_perms` through the first
   still-assigned member (`Ok(())→break`,
   `Err(PermissionDenied)→continue`, `Err(_)→break`) — the exact
   discrimination corr-w7 restored to the narrow leg, already
   correct here. `let _ =` on the drain and the `Err(_)→break`
   replant bound are the disclosed fail-closed design (the ledger
   row is the truth; twin convergence is best-effort) — matches the
   narrow twin's shape and the amendment's own disclosure.
5. **`bind_dma_domain` same-domain re-stamp keeps the proof.** It
   clears `dma_programmed_devices` only when `self.dma_binding !=
   Some(domain)` (:669) — a same-domain widen re-stamp never loses
   the recorded device-set the twin legs read per install.
   Verified at source.
6. **Release stays exact-tuple symmetric.** The install's
   `dma.mapping` and the ledger row carry the same widened tuple,
   so `drop_shared_dma_record`'s `position(|m| *m == dma.mapping)`
   still finds the moved row — unmap drops it plus
   `dma_ref_count` 1→0 (re-executed green).
7. **Demote cannot resurrect a widened bit.** Post-widen,
   `narrow_shared_dma_claim`'s `install_perms` re-derives from the
   install's live `map_flags` (demote clears `FRAME_MAP_WRITE` via
   `update_install_flags` — verified), and its own ledger find is
   the current tuple — a widened row narrows in lockstep to the
   demoted rights, never below/above (re-executed green).
8. **Wire shape + dispatch arm — byte-exact.** The unconditional
   arm at mod.rs:7194 passes `frame.rdx` INTO the door (reserved
   validated inside, `reserved != 0 → InvalidArgument`) and writes
   `frame.rdx = replanted` on `Ok` only — the row-84 pattern, no
   F-W7DU-REV-1-class dropped arg. The `_` arm, parked rows, and
   the u64::MAX tail are untouched; `VmmError::as_return_code`
   carries the claimed `SYS_ERR_VM_*` alphabet. Manifest cells
   recount: `arms = 84` / `members = 86`; 95 non-`SYS_ERR_`
   `SYS_*` names (114 total const decls − 19 error codes) in both
   abi twins.
9. **cfg lattice.** The twin's `unpack_dma_device_bdf` consult is
   gated `all(feature = "iommu-program", not(test))` — identical to
   the packer's sibling gate. `cargo check` clean on default, on
   `virtio,iommu-program,r02b-i1-logical-topology`, AND on bare
   `iommu-program` (the minimal cfg that compiles the twin legs) —
   all three verified first-hand on this head.
10. **Census cells — all recounted first-hand.** kernel/src: **247
    files / 155,901 LoC** (`find kernel/src -name '*.rs' -exec cat
    {} + | wc -l`), cap/ **16,626**, space.rs **14,754**, syscall/
    **9,946**, iommu/ **8,628**, virtio/ **15,299** — all exact
    against this head. TRACK-U `| ` rows: **511** (the lane's END
    row). The lane's own census pin cells are honest.
11. **Suite classification — every failure is a disclosed
    integrator-owned literal.** `7176 passed / 326 failed / 19
    ignored` on this head — one failure more than the lane's logged
    `7177/325`; the delta sits inside the classified population
    (which census literal measured differently in the lane's
    reconstructed run is immaterial — every failure classifies).
    The 326 decompose as: TRACK-U census literals (511 vs pinned
    507/510/…), kernel/src recount + per-cluster LoC literals,
    R0_14 cells, manifest/dispatch census literals (`arms = 83`,
    `members` counts), two w6-era source needles (`space.rs missing
    dma_programmed_device:Option<u32>` — the field widened to the
    array, disclosed by that lane), prior reviews' standing
    `defect_*` pins, and the `PoisonError` cascades off the
    mid-lock census panics. The cascade claim verified first-hand:
    `r_w3_sharedframe_dma_bind` re-run in isolation — 16 passed, 2
    failed (only `tracker_census` + corr bookkeeping literals stay
    red). Zero `r_w8_dma_bind_widen::*` failures.
12. **Row-85 hole + frozen-pin drift — transient by design, honest
    in the doc.** The lane allocates row 86 over the named-reserved
    row 85 (the unbind chain's number — already occupied on
    `wave1/integration` at `96a39d3e5` by `SYS_SHAREDFRAME_DMA_UNBIND`,
    so the merged result is dense 0…86). On this standalone head
    the gap turns two frozen pins red, both lane-introduced:
    `abi_gates::kernel_syscall_numbering_is_dense_and_stable`
    ("gap or insertion at 85") and `r36_7`'s reserved-band needle
    (`67–69, 85+` vs the doc's re-aimed `67–69, 85, 87+`). The
    lane's doc edit is *correct* — 85 is reserved, 86 armed, 87+
    deferred — the pins' literals just can't express a
    named-reserved hole; integrator re-aim at merge, classified not
    chased.
13. **`let _ = (row_found, stamped_did);` dead-store** (:8923) —
    cosmetic shim silencing unused-variable warnings when
    `iommu-program` isn't compiled; the pair is consumed only
    inside the cfg'd twin block. No semantic effect.
14. **Reconstruction disclosure honored.** The lane's sidecar
    carries the "BRIEF RECONSTRUCTION DISCLOSURE" naming its
    gate-log provenance; the reproduced numbers re-execute within
    one test of the logged claim (see axis 11).

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=$HOME/repos/w8rev \
  cargo test --manifest-path $HOME/repos/w8rev/kernel/tests/r01a-host/Cargo.toml --lib
  → FAILED. 7176 passed; 326 failed; 19 ignored  (all 326 =
    integrator-owned census/literal/PoisonError classes — zero
    behavioral, zero lane-own; cascade victims pass in isolation;
    lane logged 7177/325 — 1-test count delta inside the
    classified population)

bash tools/check-abi-freeze.sh
  → PASS: all 1 manifest-touching transition(s) amendment-covered;
    frozen surface identical to committed manifest (regen
    provenance verified)

cargo check -p veridian-kernel --target x86_64-unknown-none
  → Finished `dev` profile (warnings only)
cargo check -p veridian-kernel --target x86_64-unknown-none \
    --features 'virtio,iommu-program,r02b-i1-logical-topology'
  → Finished `dev` profile (warnings only)
cargo check -p veridian-kernel --target x86_64-unknown-none \
    --features 'iommu-program'
  → Finished `dev` profile (warnings only — the twin legs' minimal
    cfg lattice compiles clean)
```

## Corrective addendum — `corr/w8-dma-bind-widen`

Per-finding closure on this corrective head (`corr/w8-dma-bind-widen`
carries `rev/w8-dma-bind-widen` merged on top of `wave1/integration`
with the w7-sf-dma-unbind impl/rev/corr chains fused into the A-D1
family — the merged dispatch surface is dense 0…86, `SYS_SHAREDFRAME_DMA_UNBIND`
85 + `SYS_SHAREDFRAME_DMA_WIDEN` 86 both live; the 155,901/511 census
figures in the original findings are the rev head's — the corr
re-derives at the merged head: kernel/src **156,248**, `cap/`
**16,908**, `syscall/` **10,011**, `space.rs` **15,036**, TRACK-U
`| ` rows **519**):

| Finding | Closure |
|---|---|
| F-W8DBW-REV-1 (n) | **Closed — count gated on `row_found`.** `sharedframe_dma_widen`'s `replanted += 1` is now `if row_found { replanted += 1; }` — the review's first, records-first option: RDX claims only ledger rows actually moved by the exact-tuple `find(|row| **row == old_row)` (the sibling unbind door's `Ok(Some(_)) => drained += 1` discipline — a counted row is a moved row). On the `row_found == false` path (the bound domain's ledger lacks the install's recorded claim tuple, or the domain object itself is gone) the door answers `Ok(0)`: the window-side `SharedDmaInstall` re-stamp still lands per-install, but no replant is minted for a row that was never found — the exact-tuple divergence no longer widens past a phantom count. The refuse-diverged-state alternative (`InvalidState`) was declined as inconsistent with the door's records-first discipline: the per-install record re-stamp is already committed by the time the row lookup runs, so a mid-loop refusal would type the call a failure while leaving that commit standing — an all-or-nothing inversion this door does not carry (its refusal battery runs before any record moves). Expected-red pin `defect_n_w8dbw_rev1_replanted_count_counts_only_found_rows` greens with zero edits to the defect test — `Ok(0)` sits inside its accepted `Ok(0) \| Err(_)` set. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w8_dma_bind_widen.rs`
(7 tests — the fix leg at source AND in-model incl. the live-row
positive control, defect-green re-derivation, review-addendum,
census/evidence/bookkeeping); `pub mod r_corr_w8_dma_bind_widen;` at
lib.rs END; sorted MODS/ROWS inserts; TRACK-U END row
`| corr-w8-dma-bind-widen |` (census 518→519) + impl/rev Evidence
cells amended; corr lane doc at `docs/tracku/CORR_W8_DMA_BIND_WIDEN.md`;
sidecar at `kernel/logs/solo-integration/corr-w8-dma-bind-widen.cmd.txt`
(verbatim gate tails). Gates at this head: host suite green (the
defect pin flipped), `bash tools/check-abi-freeze.sh` clean,
`cargo check -p veridian-kernel --target x86_64-unknown-none` clean
under both the default profile and
`iommu-program,virtio,r02b-i1-logical-topology`.
