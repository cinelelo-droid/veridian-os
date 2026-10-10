# CORR-W25-LSR-REV1 -- corrective leg closing F-LSR-REV-1

Lane `corr-w25-lsr-rev1` at `wave1/integration` tip `038c3c489`
(already carrying the `rev-corr-lsr-doccell` merge) healing the
one OPEN finding of the hostile review of the
`corr-w25-lsr-doccell` merge `6845d383f` (PR #808) -- report
`docs/tracku/REV_CORR_LSR_DOCCELL.md`, verdict SOUND
0c/0M/0m/1n. Zero `kernel/src` production bytes; records-only
closure; the frozen review pins' asserts were never edited --
both armed defect pins flip green via real literals.

## Finding

F-LSR-REV-1 (n) -- `defect_n_w5sn_rev1_r014_cluster_census` red
at the review tip: a FORM regression, not a truth regression.
The w5sn pin's strict positional `loc_cell`
(`row.split('|').nth(3)` -> u64) panics `InvalidDigit` on the
`cap/` row (and `syscall/` would follow) because post-merge
sanctioned integrator re-aims that kept both cells live-true
re-wrote them comment-first:

- `95dfc054d` (PR #809, corr-w25-ipc-pairing): `syscall/` LoC
  cell `12,343` -> `12,400`, written
  `<!-- Re-aim (...) --> 12,400`.
- `8f4e9c906` (PR #816, corr-w25-space-doors): `cap/` LoC cell
  `19,920` -> `20,639`, written
  `<!-- Re-aim (...) --> 20,639`.

At the merge `6845d383f` all four positionally-parsed cells
(loader/component/cap/syscall) were bare and the pin was green
on real literals; the bare-cell contract that merge delivered
survived on loader/ + component/ only. The second armed pin
(`r_rev_corr_lsr_doccell`'s
`defect_n_lsrrev1_r014_positional_cells_regressed`) reports the
same form regression non-panicking: cap/ + syscall/ not
strict-parsable.

## Heal (the doc fix, per the finding's own preferred disposition)

`docs/ring0/R0_14_TCB_STATEMENT.md` section-3 table:

- `cap/` LoC cell (nth(3)): comment-first
  `<!-- Re-aim (merge-corr-w25-space-doors): 19,920 -> 20,639 (+719 cap/space.rs F-SD door-arm heals) --> 20,639`
  -> bare `20,639`. The displaced provenance comment relocated
  into the row's unsafe cell (a LATER `|` field), prefixed by
  `<!-- Re-aim (corr-w25-lsr-rev1): positional-cell contract restored (F-LSR-REV-1) -->`.
- `syscall/` LoC cell (nth(3)): comment-first
  `<!-- Re-aim (merge-corr-w25-ipc-pairing): 12,343 -> 12,400 (+57 syscall/mod.rs displaced-waiter/gen machinery) --> 12,400`
  -> bare `12,400`. The displaced provenance comment relocated
  into the row's composition cell, same corr re-aim prefix.
- Contract documented in the section-3 preface: the
  `Positional-cell contract (corr-w25-lsr-rev1, F-LSR-REV-1)`
  HTML comment states that the loader/component/cap/syscall LoC
  cells are parsed positionally by host-side defect pins and
  must stay BARE numerics -- `N <!-- Re-aim (...) -->` means the
  number leads its own cell and the provenance comment rides a
  later cell, never `<!-- Re-aim (...) --> N` inside the LoC
  cell. Other cluster rows' cells remain free-form.

## Sweep (same miss class)

All four positionally-parsed cells checked, not just the two
the defect named:

| cluster | nth(3) before | nth(3) after | live `dir_loc` | verdict |
|---------|---------------|--------------|----------------|---------|
| `loader/` | `1,190` (bare) | `1,190` | 1,190 | already honest -- verbatim |
| `component/` | `18,495` (bare) | `18,495` | 18,495 | already honest -- verbatim |
| `cap/` | `<!-- Re-aim --> 20,639` | `20,639` | 20,639 | healed |
| `syscall/` | `<!-- Re-aim --> 12,400` | `12,400` | 12,400 | healed |

Honest negatives: `loader/` and `component/` were already bare
(the contract this finding cites survived on exactly the rows
the post-merge re-aims did not touch); they carry no
`Re-aim (corr-w25-lsr-rev1)` mark -- this lane claims no heal
it did not perform. Every other cluster row's LoC cell
(`iommu/`, `sched/`, `acpi/`, `virtio/`, `pci/`, `ipc/`,
`mm/`, `arch/` ...) is free-form per the documented contract --
comment-first forms there parse nothing positionally and were
left untouched.

Provenance honesty: the displaced strings
`12,343 -> 12,400` and `19,920 -> 20,639` survive exactly once
each inside the relocated comment chains, so merged-tip
pin-asserted strings keep matching; each healed row carries a
`<!-- Re-aim (corr-w25-lsr-rev1): positional-cell contract restored (F-LSR-REV-1) -->`
mark; `Re-aim (corr-w25-lsr-rev1)` occurs exactly twice in the
doc (the two healed cells).

## Defect-pin flips (real literals, never edited asserts)

- `r_rev_w5_sharedframe_nested::defect_n_w5sn_rev1_r014_cluster_census`
  -- baseline `InvalidDigit` panic at `loc_cell` on the `cap/`
  row (stash-roundtripped pre-heal tree); post-heal GREEN:
  `loc_cell(cap_row) == cluster_loc("kernel/src/cap") == 20,639`,
  `loc_cell(sys_row) == cluster_loc("kernel/src/syscall") == 12,400`.
- `r_rev_corr_lsr_doccell::defect_n_lsrrev1_r014_positional_cells_regressed`
  -- baseline listed `cap/` + `syscall/` cells not
  strict-parsable; post-heal GREEN: all four cells strict-parse
  and equal the live `dir_loc` recount.

## Ambient reds at the lane tip (not this lane's findings)

- `r_rev_w5_sharedframe_nested` carries three more reds on
  `cap/space.rs` call-shape drift (`defect_n_w5sn_rev3_*`,
  `verified_derive_arm_source_shape`,
  `verified_l2_gmem_honestly_impossible`) -- post-merge source
  drift, identical at this lane's fork (the lane touches zero
  `kernel/src` bytes); integrator territory.
- `r_rev_corr_lsr_doccell::census_cells_live` asserts literal
  TRACK-U rows `1,234` / `pub mod ` decls `1,448` / `fn defect_`
  sites `1,484+mine(8)` -- this lane's mandatory +1 TRACK-U END
  row (rows -> 1,235) and +1 `pub mod` END decl (decls -> 1,449)
  re-aim it ambient-red, the documented every-lane class the
  integrator fuses at merge. This pin file carries ZERO
  `fn defect_` text (the census needle is assembled), so the
  sites arm stays green at 1,492.
- `r_corr_w25_lsr_doccell::live_census_cells` same class.

## Bookkeeping

- Ledger `docs/tracku/AUDIT_FINDINGS.md` F-LSR-REV-1 row:
  assignee `corr lane pending` -> `corr-w25-lsr-rev1`, status
  stays `| OPEN |` (integrator flips to MERGED); the in-window
  ledger delta is exactly that one line.
- Review doc `docs/tracku/REV_CORR_LSR_DOCCELL.md`: append-only
  `## Corrective addendum (corr-w25-lsr-rev1)` at file END,
  `| F-LSR-REV-1 | CLOSED |`; frozen content verbatim.
- Pin module `kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs`
  (7 tests): healed-literal re-derivation (strict nth(3) parse
  == live `dir_loc` == literal per cluster), bare-cell contract
  form (cell exactly `N`, contract note present, displaced
  comments preserved, honest-negative rows unmarked),
  frozen-window diffs (`kernel/src` empty; both rev pins + the
  reviewed corr pin verbatim; review doc append-only; ledger
  one-line delta), LIVE census cells (rows 1,235 / decls 1,449
  / sites 1,492+0 / dir_loc 174,754), corr bookkeeping
  (TRACK-U END row + sorted MODS seat
  `r_corr_w25_lsr_doccell` < `r_corr_w25_lsr_rev1` <
  `r_corr_w25_madvise` + pair-adjacent ROWS after
  `| rev-corr-lsr-doccell |` + END `pub mod` decl +
  `successor_admits` hatch + .gitignore negations + US-ASCII),
  provenance-chain honesty.
- TRACK-U +1 END row `| corr-w25-lsr-rev1 |`; lib.rs x3
  (sorted MODS + pair-adjacent ROWS + END decl + lane comment);
  `.gitignore` negations `!kernel/logs/corr-w25-lsr-rev1/**/*.{log,txt}`
  (+ unbraced twins) + `!kernel/logs/solo-integration/corr-w25-lsr-rev1.cmd.txt`.
- Evidence `kernel/logs/corr-w25-lsr-rev1/` (suite.txt,
  rev-flip.txt, abi-freeze.txt, fmt.txt) + sidecar
  `kernel/logs/solo-integration/corr-w25-lsr-rev1.cmd.txt`
  carrying verbatim command tails.

## Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_lsr_rev1`
- `cargo test --lib r_rev_w5_sharedframe_nested` (defect pin
  flips GREEN; ambient space.rs-drift reds disclosed above)
- `cargo test --lib r_rev_corr_lsr_doccell`
  (`defect_n_lsrrev1` flips GREEN; census re-aim class above)
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021` on the own pin file + US-ASCII.

PR base `wave1/integration`. Do NOT merge.
