# CORR lane: SharedFrame DMA-bind-widen corrective (rev-w8-dma-bind-widen)

Lane `corr/w8-dma-bind-widen`, base `rev/w8-dma-bind-widen` merged
on top of `wave1/integration` @ `96a39d3e5` (the w7-sf-dma-unbind
impl/rev/corr chains fused into the A-D1 family — the merged
dispatch surface is dense 0…86 with `SYS_SHAREDFRAME_DMA_UNBIND`
85 + `SYS_SHAREDFRAME_DMA_WIDEN` 86 both live), PR into
`wave1/integration`. Closes the single finding of
`docs/reviews/REVIEW_W8_DMA_BIND_WIDEN.md` (**SOUND —
0c/0M/0m/1n**) — the RDX "installs replanted" out-count claimed a
replant over a ledger row that was never found. The wire contract
is unchanged: `RDX = installs replanted` already documented "rows
actually moved"; the count now matches it (the freeze §13 record
names only the merged-tip census re-derivation — no row's wire
shape moved).

## What landed

- **F-W8DBW-REV-1 (n)** — `sharedframe_dma_widen`'s
  `replanted += 1` counted per collected install unconditionally.
  On the `row_found == false` path — the bound domain's
  `mappings` ledger lacks the install's recorded claim tuple
  (`find(|row| **row == old_row)` miss, or the domain object
  itself gone) — no ledger row moved and the SLPT-twin legs never
  ran, yet RDX claimed a replant; worse, the window-side
  `SharedDmaInstall` record had already re-stamped to
  `install_perms & widen_perms` past the absent row, widening the
  divergence the exact-tuple release keys on. Unreachable under
  the ledger↔install lockstep invariant; model-constructible by
  dropping the row out-of-band. **Fix — the review's first,
  records-first option**: the increment is gated on `row_found`
  (`if row_found { replanted += 1; }`), so RDX counts only ledger
  rows actually moved — the sibling unbind door's
  `Ok(Some(_)) => drained += 1` discipline (a counted row is a
  moved row). The alternative — refuse the diverged state
  (`InvalidState`) — was declined: it would type the call a
  failure while leaving the window-side install re-stamp, already
  committed per-install by then, standing — an inversion of the
  door's records-first, all-or-nothing-validation shape (the
  refusal battery runs *before* any record moves; once the loop
  is moving records it completes them).

## Verification

The expected-red defect pin in
`kernel/tests/r01a-host/src/r_rev_w8_dma_bind_widen.rs` —
`defect_n_w8dbw_rev1_replanted_count_counts_only_found_rows` —
flips green with zero edits to the review file's defect tests:
the diverged-ledger fixture (bind R → map → drop the ledger row
out-of-band → widen R|W) now answers `Ok(0)`, inside the pin's
accepted `Ok(0) | Err(_)` set. The corr pins at
`kernel/tests/r01a-host/src/r_corr_w8_dma_bind_widen.rs`
(7 tests) re-derive the fix at source AND on the host model:

- `f1_count_gated_on_row_found` — the flattened door body carries
  `if row_found { replanted += 1; }` and the unconditional count
  ahead of `Ok(replanted)` is gone; the exact-tuple
  `find(|row| **row == old_row)` stays.
- `f1_diverged_ledger_counts_zero` — the defect fixture
  re-derived: `Ok(0)` over zero moved rows.
- `f1_found_row_still_counts` — positive control: the live claim
  row still counts `Ok(1)` and carries `install_perms & widen_perms`
  after the move — the gate does not suppress real replants.
- `defect_pin_flips_green` — the review file's pin + expected-red
  provenance re-derived (zero review edits).
- `review_addendum_records_closure` — the review doc's corrective
  addendum lands.
- `tracker_census` + `evidence_and_bookkeeping` — TRACK-U END row,
  impl/rev Evidence amendments, sorted MODS/ROWS + END decl,
  R0_14 `cap/`/`syscall/`/`**total**` live recounts, lane doc +
  sidecar needles.

## Evidence shape

- TRACK-U END row `| corr-w8-dma-bind-widen |` (census 518→519) +
  impl/rev Evidence cells carry `(correction landed via
  corr-w8-dma-bind-widen)`; own-lane pin census cells re-aimed
  (`rows, 511`→519 impl, `rows, 512`→519 rev, manifest
  `arms = 84`/`members = 86`→`85`/`87`, `95`→`96` names,
  `155_901`→`156_248` impl census).
- lib.rs: sorted `"r_corr_w8_dma_bind_widen"` MODS +
  `"| corr-w8-dma-bind-widen |"` ROWS inserts, END decl block,
  `recount:kernel_loc` tip arm `156_248` (live recount at corr
  head — wave1's 155,935 + the w8 impl/rev kernel legs fused in
  the union + the corr gate legs).
- The merged surface is dense 0…86: `r36_7`'s reserved-band
  needle re-aimed `67–69, 86+` → `67–69, 87+`;
  `abi_gates::kernel_syscall_numbering` (contiguous-from-0
  density) restored green by the union itself — no pin edit.
- R0_14 `cap/` 16,660→16,908 (+248), `syscall/` 9,946→10,011
  (+65), `**total**` 155,935→156,248 (+313) live recounts;
  unsafe/asm unmoved (no new sites).
- Freeze manifest regenerated (`arms = 85`/`members = 87`, §2
  doc-hash) with the §13 record row naming the merged-tip
  re-derivation — zero wire-surface change.
- Other lanes' census literals (`r_w7_sf_dma_unbind`,
  `r_rev_w7_sf_dma_unbind` member/name cells; prior `rows, N`
  literals) drift integrator-owned expected-red — classified in
  the sidecar, not chased.

## Gate status

`cargo check -p veridian-kernel --target x86_64-unknown-none`
clean (default); host suite + `bash tools/check-abi-freeze.sh`
green under this lane — verbatim tails at
`kernel/logs/solo-integration/corr-w8-dma-bind-widen.cmd.txt`.
**VERDICT: CLOSED.**
