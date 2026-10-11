# CORR-W25-U31-REV1 -- corrective leg closing F-U31-REV-1

Lane `corr-w25-u31-rev1` at `wave1/integration` tip `f2f7bed5a`
(already carrying the `rev-corr-vmx-rip-order` merge) healing the
one OPEN finding of the hostile review of the
`corr-w25-vmx-rip-order` merge `b61fea65e` (PR #817) -- report
`docs/tracku/REV_CORR_VMX_RIP_ORDER.md`, verdict SOUND
0c/0M/0m/1n. Zero `kernel/src` production bytes; records-only
closure; the frozen review pin's asserts were never edited --
the armed defect pin flips green via the real literal.

## Finding

F-U31-REV-1 (n) -- `r_u31::u31_lib_end_and_recount`'s tuple loc
cell read `174_753` while the live newline-byte recipe measured
174,804 at the review tip `73d924531` (and still does at this
lane's fork `f2f7bed5a`): the `corr-w25-vcpu-lifecycle-order`
merge `0e082167d` grew kernel/src +51 (cap/space.rs +19, vm.rs
+6, vm/guest_apic_runtime.rs +26) and neither the merge nor its
janitorial re-aim pass touched `kernel/tests/r01a-host/src/r_u31.rs`
-- the first miss in an unbroken five-merge re-aim chain
(space-doors / vmx-rip-order / ipc-pairing / pmm-freedoc /
pending-relatch each re-aimed the cell). Form-vs-value defect:
the cell was stale, the recipe live. The suite's other
kernel/src census literals (`dir_loc` `174_805` cells across
sibling pins) were re-aimed by that same janitorial pass --
`r_u31.rs` was the only file the chain missed, and its own
newline-only recipe (`nl_loc` = 174,804, not the `wc_loc`+edge
`dir_loc` = 174,805) is what the armed pin measures.

## Heal (the literal re-aim)

`kernel/tests/r01a-host/src/r_u31.rs` tuple loc cell (line ~580):
`174_753` -> `174_804`, carrying
`/* Re-aim (corr-w25-u31-rev1): 174_753 -> 174_804 (+51 lifecycle-merge heals cap/space.rs +19, vm.rs +6, vm/guest_apic_runtime.rs +26, .rs-only -- the merge 0e082167d re-aim chain missed this file; F-U31-REV-1 heal) */`

*Re-aim (corr-w25-u31r1-records): F-U31R1-REV-2 heal -- the +51
per-file split was carried swapped here verbatim from the frozen
F-U31-REV-1 finding text; the true merge deltas are vm.rs +6
(numstat +7/-1; 4,705 -> 4,711 nl and wc-l) and
vm/guest_apic_runtime.rs +26 (numstat +29/-3; 363 -> 389).*
provenance, prepended newest-first in the cell's existing re-aim
comment chain. The lane's r_u31.rs delta is exactly one line
each way -- no second literal moved.

## Sweep (same miss class)

Every cell of the tuple checked, not just the stale one:

| cell | pinned before | pinned after | live recipe | verdict |
|------|---------------|--------------|-------------|---------|
| files | 250 | 250 | 250 | already honest -- verbatim |
| loc | 174_753 | 174_804 | 174,804 (nl_loc) | healed |
| unsafe | 834 | 834 | 834 | already honest -- verbatim |
| asm | 171 | 171 | 171 | already honest -- verbatim |

Honest negatives: files/unsafe/asm were already live-true (the
+51 lifecycle leg added lines only, no new .rs file, no
`unsafe`/`asm!` hits); they carry no `Re-aim (corr-w25-u31-rev1)`
mark -- this lane claims no heal it did not perform. The other
suite-wide kernel/src census literals were re-aimed by the
lifecycle merge's own pass (`174_805` dir_loc cells) and were
not re-touched.

## Defect-pin flips (real literals, never edited asserts)

- `r_rev_corr_vmx_rip_order::defect_n_u31rev1_u31_loc_cell_stale`
  -- baseline: pinned cell `174_753` vs live `174_804` (red at
  this lane's fork); post-heal GREEN: the pin's own parse
  (`"250,"` + first digit run) lands on `174_804` ==
  `nl_loc("kernel/src")` 174,804.
- `r_u31::u31_lib_end_and_recount` -- baseline red on the same
  stale literal (`assert_eq!` measured tuple vs pinned tuple);
  post-heal GREEN: `(250, 174_804, 834, 171)` == the live
  recipe.

## Ambient reds at the lane tip (not this lane's findings)

- `r_rev_corr_vmx_rip_order::census_cells_live` asserts literal
  TRACK-U rows `1_239` / `pub mod ` decls `1_453` -- this lane's
  mandatory +1 TRACK-U END row (rows -> 1,240) and +1 `pub mod`
  END decl (decls -> 1,454) re-aim it ambient-red, the
  documented every-lane class the integrator fuses at merge.
  Its sites (`1_506 + mine(6)`) and `dir_loc` (`174_805`) arms
  stay green -- this pin file carries ZERO `fn defect_` text
  (the census needle is assembled) and the lane touches zero
  kernel/src bytes.
- Sibling live-census pins across the suite (rows/decls literal
  cells, e.g. `r_corr_w25_lsr_rev1::live_census_cells` at rows
  1_239 / decls 1_453, `r_corr_w25_vmx_rip_order`, the audit /
  rev / fix census family) are red at base identically or made
  redder by the same +1/+1 class -- integrator-owned
  expected-reds, never this lane's findings.
  *(Re-aim (corr-w25-u31r1-records): F-U31R1-REV-3 heal -- the
  cited literals `1_235` and `1_449` never existed in the
  window; the pin's true cells at the lane fork `f2f7bed5a` are
  `1_239 / 1_453`, live-true and green at base.)*
- `r_rev_corr_vmx_rip_order::rev_corr_bookkeeping_and_ascii`
  pins the minted row's `fix lane pending` placeholder and its
  `| OPEN |` tail verbatim. This lane's sanctioned assignee
  flip (`fix lane pending` -> `corr-w25-u31-rev1`, status stays
  OPEN -- the convention every corr pin asserts, e.g.
  `r_corr_w25_vmx_rip_order`'s "assignee cell not updated in
  place") turns that frozen needle red at lane tip; the
  integrator's merge flips `OPEN` -> `MERGED` and re-aims the
  needle in the same edit regardless -- same frozen-literal
  re-aim class as `census_cells_live`, disclosed, never this
  lane's finding.

## Bookkeeping

- Ledger `docs/tracku/AUDIT_FINDINGS.md` F-U31-REV-1 row:
  assignee `fix lane pending` -> `corr-w25-u31-rev1`, status
  stays `| OPEN |` (integrator flips to MERGED); the in-window
  ledger delta is exactly that one line.
- Review doc `docs/tracku/REV_CORR_VMX_RIP_ORDER.md`:
  append-only `## Corrective addendum (corr-w25-u31-rev1)` at
  file END, `| F-U31-REV-1 | CLOSED |`; frozen content verbatim.
- Pin module `kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs`
  (7 tests): healed-literal re-derivation (defect-pin parse ==
  live `nl_loc` == `174_804`; tuple == live recipe), tuple sweep
  honest negatives (files/unsafe/asm == live; delta == one line
  each way), frozen-window diffs (`kernel/src` empty; rev pin +
  reviewed corr pin verbatim; review doc append-only; ledger
  one-line delta), LIVE census cells (rows 1,240 / decls 1,454 /
  sites 1,512+0 / dir_loc 174,805), corr bookkeeping (TRACK-U
  +1 END row + sorted MODS seat `r_corr_w25_timerfd` <
  `r_corr_w25_u31_rev1` < `r_corr_w25_udp_datagram` +
  pair-adjacent ROWS after `| rev-corr-vmx-rip-order |` + END
  `pub mod` decl + `successor_admits` hatch + .gitignore
  negations + US-ASCII), defect-pin parse honesty.
- TRACK-U +1 END row `| corr-w25-u31-rev1 |`; lib.rs x3
  (sorted MODS + pair-adjacent ROWS + END decl + lane comment);
  `.gitignore` negations `!kernel/logs/corr-w25-u31-rev1/**/*.{log,txt}`
  (+ unbraced twins) + `!kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt`.
- Evidence `kernel/logs/corr-w25-u31-rev1/` (suite.txt,
  rev-flip.txt, abi-freeze.txt, fmt.txt) + sidecar
  `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt`
  carrying verbatim command tails.

## Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_corr_w25_u31_rev1`
- `cargo test --lib r_rev_corr_vmx_rip_order`
  (`defect_n_u31rev1` flips GREEN via the real literal; census
  re-aim class above)
- `cargo test --lib r_u31` (`u31_lib_end_and_recount` flips
  GREEN via the real literal)
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021` on the own pin file + US-ASCII.

PR base `wave1/integration`. Do NOT merge.
