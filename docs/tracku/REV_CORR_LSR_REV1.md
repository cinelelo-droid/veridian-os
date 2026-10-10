# REV_CORR_LSR_REV1 -- hostile re-verification of corr-w25-lsr-rev1 (PR #823)

Lane: `rev-corr-lsr-rev1` (record-only). Reviewed merge
`73d9245318d0f20ad079f3e5d1c11b7b641e1ec7` onto `wave1-integration`
(parents `775edf04b78c68a908dbebf28ae054a6f951f91a` integration-side,
`2eb77a2727345ecf3ca1449a18a0f1a883e5ff7b` corr lane tip; merge-base
`038c3c489b64c362a1adb74768ade7386989d702`). Subject: the corr lane's
heal of F-LSR-REV-1 (n, the OPEN finding of
`docs/tracku/REV_CORR_LSR_DOCCELL.md`) -- a FORM regression in
`docs/ring0/R0_14_TCB_STATEMENT.md`: the cap/ and syscall/ cluster
rows carried comment-first LoC cells, panicking the w5sn pin's
strict `row.split('|').nth(3)` parse and regressing the lsrrev1
pin's strict-Result twin. The lane restored the positional-cell
contract (bare-first cells, contract note in the section-3 preface);
the integrator re-aimed the cap/ cell 20,639 -> 20,658 for the
ambient F-VR-5 space.rs heal, spliced the duplicated comment-first
cap/ row, stamped F-LSR-REV-1 MERGED, and re-aimed the corr pin's
census/want surfaces. Reviewed at merged tip
`dd92903766c8c8759d3f0f282091b05274f0806a` (= this lane's base; the
merge-to-tip delta is the records-only rev-corr-vcpu-lifecycle-order
merge). Corr doc `docs/tracku/CORR_W25_LSR_REV1.md`. Review pin
`r_rev_corr_lsr_rev1`; sidecar
`kernel/logs/solo-integration/rev-corr-lsr-rev1.cmd.txt`; evidence
`kernel/logs/rev-corr-lsr-rev1/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

The claimed heal re-derives clean at the merged tip: all four
strict-parsed cluster rows (loader/ 1,190; component/ 18,495; cap/
20,658; syscall/ 12,400) lead their LoC cells with bare numbers that
exactly match live cluster recounts, with provenance riding later
cells and the contract documented in the section-3 preface. The
regression was REAL at the first parent (cap/ and syscall/ were
comment-first there; both pins would panic). The merge is a real
two-parent merge whose first-parent->merge and merge->tip kernel/src
deltas are both EMPTY -- the ambient F-VR-5/6/7 heal files were
already in the first parent and land byte-verbatim. The
lane-tip->merge kernel/src delta is confined to the three files
whose differences are wholly attributable to the disclosed ambient
merge `0e082167d` (PR #822). Every other delta file is a records
surface; the junctions are union byte-honest and the ledger's only
removals are the four re-resolved `| F-` rows. The corr pin's
integrator edits are all disclosed and Re-aim-tagged (POSITIONAL
20_639 -> 20_658, OPEN -> OPEN-or-MERGED, census re-aims), and the
merged doc carries exactly one cap/ row in bare-first form. Both
defect pins flip green on real literals. Marker scan across both
windows is empty. No new defects filed.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`73d924531` is a two-parent merge: first parent `775edf04b`
(integration tip, itself the janitorial after PR #822), second
`2eb77a272` (corr lane tip), merge-base `038c3c489`. The production
delta shape is clean:

- The first-parent->merge `kernel/src` numstat is EMPTY -- the
  ambient heal files were already in the first parent via
  `0e082167d` (PR #822). No production byte re-landed.
- The merge->tip `kernel/src` delta is EMPTY -- the only commit in
  the window is the records-only rev-corr-vcpu-lifecycle-order
  merge `dd9290376`.
- The lane-tip->merge `kernel/src` delta is confined to
  `cap/space.rs`, `vm.rs`, `vm/guest_apic_runtime.rs` -- each
  byte-identical to its first-parent blob and attributable to the
  disclosed ambient merge `0e082167d` (the PR #822 heal delta).
- Every other delta file is a records surface: junctions
  (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`), docs,
  kernel/tests pins, kernel/logs evidence. Zero surfaces outside
  those families.

### 2. F-LSR-REV-1 -- REAL (positional cells restored bare-first)

At the first parent, the cap/ row's LoC cell was
`<!-- Re-aim (merge-corr-w25-space-doors): 19,920 -> 20,639 ... --> 20,639`
and the syscall/ row's was `<!-- Re-aim (merge-corr-w25-ipc-pairing):
12,343 -> 12,400 ... --> 12,400` -- comment-first, so the strict
`nth(3)` parse panics InvalidDigit on both (loader/ and component/
still parsed bare). At the merged tip all four cells are bare-first
and equal the live cluster recounts: loader/ **1,190**, component/
**18,495**, cap/ **20,658**, syscall/ **12,400**. The section-3
preface carries the contract note (`Positional-cell contract
(corr-w25-lsr-rev1, F-LSR-REV-1): ... row.split('|').nth(3)` -> bare
u64 ... never `<!-- Re-aim (...) --> N` inside the LoC cell, which
panics the parsers InvalidDigit). `defect_n_w5sn_rev1_r014_cluster_census`
and `defect_n_lsrrev1_r014_positional_cells_regressed` are green at
tip via real literals -- verified in-suite.

### 3. Integrator disclosures -- ALL VERIFIED

Every disclosed integrator edit re-derives in the merge diff:

- **cap/ cell re-aimed 20,639 -> 20,658 bare-first**: the merged
  cap/ row reads `| \`cap/\` | 8 | 20,658 | <!-- Re-aim
  (merge-corr-w25-lsr-rev1): LoC cell 20,639 -> 20,658 (+19
  cap/space.rs F-VR-5 lifecycle heal, bare-first form kept) -->
  <!-- Re-aim (corr-w25-lsr-rev1): positional-cell contract
  restored ...` -- the number leads its cell, the provenance chain
  rides the composition cell.
- **Duplicated comment-first cap/ row removed**: exactly one
  `| \`cap/\`` row exists at merge-base, first parent, lane tip,
  merge, and tip; the merged row is the healed bare-first one.
- **F-LSR-REV-1 flipped `| corr-w25-lsr-rev1 | MERGED |`**: the
  ledger minus-line is the lane's `| ... | OPEN |` row, the plus
  line carries the lane assignee + MERGED stamp.
- **Census re-aims on the corr pin**: rows 1_235 -> 1_237, decls
  1_449 -> 1_451, sites base 1_492 -> 1_497 (+5 sibling pin files),
  dir_loc 174_754 -> 174_805 (+51 lifecycle heals) -- each carrying
  `Re-aim (merge-corr-w25-lsr-rev1)` provenance inline.
- **POSITIONAL cap literal 20_639 -> 20_658** on the corr pin's
  re-derivation table, tagged.
- **OPEN want relaxed to OPEN-or-MERGED**: `row.contains(MARK) &&
  (row.contains("| OPEN |") || row.contains("| MERGED |"))`, tagged
  `integrator flip landed`.

### 4. Union byte-honesty -- CLEAN

- `.gitignore` / `TRACK-U-NATIVE-USERLAND.md` / `lib.rs`: zero
  content-line removals across the window.
- `AUDIT_FINDINGS.md`: removals confined to the four re-resolved
  `| F-` rows (F-VR-5/6/7 ambient MERGED flips + the F-LSR-REV-1
  MERGED flip) plus blank separators.
- `R0_14_TCB_STATEMENT.md`: removals confined to the four fused
  census-cell rows (cap/, vm/, top-level, **total**) -- all
  `| `-shaped digit cells.
- Corr pin: removals confined to the six disclosed lines (POSITIONAL
  20_639, OPEN-only want, census 1_235/1_449/1_492/174_754).
- Every other touched pin: removals confined to census literals,
  Re-aim-tagged lines, healed-evidence needles (the ambient
  F-VR-5/6/7 assert classes on the audit/relatch pins), want
  flips, doc-cell literals, or punctuation.

### 5. Census honesty -- EXACT

Re-measured AT THE MERGE (`73d924531`): TRACK-U `| ` rows **1,237**,
lib.rs `pub mod ` decls **1,451**, `fn defect_` sites **1,497**,
kernel/src dir_loc **174,805** (wc -l convention over .rs, +1 for
`test.rs`, the sole unterminated .rs). R0_14 cells recount true at
the merge: cap/ **20,658**, vm/ **389**, top-level **8,296**, total
**174,805**; the four positional cells bare-first at merge.

### 6. Janitorial window (merge->tip) -- DISCLOSED

The merge->tip delta is exactly the ambient
rev-corr-vcpu-lifecycle-order lane's records (its pin, doc, ledger
section, TRACK-U row, lib.rs admits, .gitignore negations, logs) plus
its Re-aim-tagged census re-aims on `r_corr_w25_lsr_rev1` (rows
1_237 -> 1_238, decls 1_451 -> 1_452, sites base 1_497 -> 1_506) and
`r_rev_corr_lsr_doccell` -- every code line carrying `Re-aim (`
provenance. Marker scan `^(<{7}|>{7}|\|{7})` over both windows:
empty.

## Collateral reds at the merge (disclosed, not defects of the heal)

- `r_rev_w5_sharedframe_nested` space.rs-drift asserts
  (`verified_derive_arm_source_shape`,
  `verified_l2_gmem_honestly_impossible`,
  `defect_n_w5sn_rev3_source_miss_error_class` -- the
  `lookup_slot_cap`/`slot_matches_handle` verbatim needles sit
  outside the pins' extracted fn-body window since the space-doors
  heal restructured `sharedframe_derive`): red at the first parent,
  the merge, and the tip (`space.rs` byte-identical at all three) --
  ambient, pre-existing, NOT reported as new.
- Old-literal / spine drift in `r_audit_vmx_worldswitch`,
  `r_audit_vspace_memory`, `r_audit_fault_entry`, `r_audit_irq_ipi`,
  `r_mm_audit1` -- ambient, pre-existing.
- The duplicated `| audit-vm-runloop |` ROWS seat at lib.rs ~13179/
  ~13181 -- ambient, pre-existing at merge and tip.
- `docs/tracku/reviews/w25-fchmodat2.md` :152-158 carries
  line-initial conflict markers inside a verbatim quote block --
  ambient stale damage, identical at merge-base and tip, untouched
  by both windows; recorded, not fixed.

## Findings

None minted. Clean-records note appended to
`docs/tracku/AUDIT_FINDINGS.md`.

## Honest negatives / residuals

- The pin asserts on git/text surfaces; it does not boot the
  kernel. The heal re-derivations are literal/parse checks, the
  same class as the defect pins they verify.
- The ambient-heal attribution for the three kernel/src files is by
  name-set union over the disclosed ambient merges (PR #822
  kernel/src heals; PR #821 records-only); each of those merges is
  itself documented in the ledger.
- Both defect pins were run in-suite at tip: green via real
  literals (see the sidecar tail). The three ambient space.rs-drift
  reds are red at the first parent too -- `space.rs` is
  byte-identical across the whole window, so nothing in this merge
  changed their truth value.
- `r_corr_w25_lsr_rev1`'s own `live_census_cells` is armed-red in
  this lane's tree only: my records add +1 TRACK-U row, +1 decl,
  and my pin's `fn defect_` sites, so its tip-pinned census drifts
  until the integrator's re-aim at merge -- the standard
  armed-census mechanics every lane produces, not a finding.

## Limitations

Scope: merge `73d924531` + the merge->tip window to `dd9290376`.
Ambient reds listed above are explicitly out of scope per dispatch.
