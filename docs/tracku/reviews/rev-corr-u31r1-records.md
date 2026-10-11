# rev-corr-u31r1-records -- hostile re-verification of the corr-w25-u31r1-records merge

**VERDICT: SOUND -- 0c/0M/0m/2n.** Merge identity byte-clean, every heal
re-derived REAL by re-derivation (never trusted records), unions
keep-both, ledger canonical, markers empty. Two (n) findings minted on
the corrective's own records (F-U31R1R-REV-1, F-U31R1R-REV-2) -- both
are checkable false coverage claims the corrective's authored surfaces
make about its own heals; the merge itself is sound.

- Merge under review: `056cfbf98` (PR #853; parents `185e6acc2`
  integration / `68290bd54` corr lane tip; merge-base `a31b80b39` =
  the lane's own fork).
- Review tip: `f69a382c6` (four commits on: `b28d9e34f`
  rev-corr-affinity-wake #854, `f36095297` rev-corr-ld2-residues
  #856, `8907de820` rev-corr-sched-nits #857 + integrator heals
  `64915d0e3`/`27cc0336c`, `f69a382c6` w25-audit-component #858).
- Scope: RECORDS-ONLY re-verification of a records-only corrective
  lane. Zero kernel/src delta expected at the merge; verified.

## Merge identity

Two-parent graft, parents exactly as disclosed
(`185e6acc2` / `68290bd54`), merge-base `a31b80b39` = the lane's own
fork. P1 -> merge `kernel/src` delta: EMPTY. Lane window
(`a31b80b39..68290bd54`) `kernel/src` delta: EMPTY -- records-only.
The single `kernel/src` name inside the P2 -> merge diff
(`kernel/src/sched/scheduler.rs`) is the sched-nits heal unioned
through the lane's fused ancestry -- P1's own content, blob-identical
lane-tip == merge; not a u31r1 casualty.

## F-U31R1-REV-1 (n) -- sidecar ambient-reds carrier attribution

Re-derived at the u31-rev1 fork `f2f7bed5a`:

```
git show f2f7bed5a:<pin>.rs | grep -c 'fn live_census_cells'
  r_corr_w25_lsr_doccell      1
  r_corr_w25_lsr_rev1         1
  r_corr_w25_pmm_freedoc      1
  r_corr_w25_vmx_rip_order    1
  r_rev_corr_vmx_rip_order    0   <- NOT a carrier
```

The healed sidecar `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt`
ambient-reds block names the three true carriers under
`live_census_cells` with `Re-aim (corr-w25-u31r1-records)` provenance;
the false `r_corr_w25_timerfd` / `r_corr_w25_udp_datagram`
attribution is gone. REAL heal.

**Residual (minted F-U31R1R-REV-1):** the heal claims completeness
with "(r_corr_w25_vmx_rip_order was already named in the line above)"
(corr doc heal bullet + corr pin `//!` doc comment). Checkably false:
`grep -c 'r_corr_w25_vmx_rip_order'
kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt` == 0 -- the
fourth true carrier is named nowhere in the sidecar, and the line
above the attribution names the distinct rev pin
`r_rev_corr_vmx_rip_order` under `census_cells_live` (a different fn;
zero `live_census_cells` occurrences at the fork). The attribution
covers 3 of 4 true carriers and the coverage parenthetical is false.

## F-U31R1-REV-2 (n) -- swapped +51 per-file attribution

Re-derived the merge deltas:

```
git diff --numstat 0e082167d^1 0e082167d
  kernel/src/cap/space.rs                +19/-0
  kernel/src/vm.rs                       +7/-1   (net +6; 4,705 -> 4,711 nl)
  kernel/src/vm/guest_apic_runtime.rs    +29/-3  (net +26; 363 -> 389)
```

Every healable carrier reads the true split
`cap/space.rs +19, vm.rs +6, vm/guest_apic_runtime.rs +26` at the
merge: corr doc x2, sidecar x2 (header split + heal-section
breakdown), TRACK-U `| corr-w25-u31-rev1 |` row cell,
`r_u31.rs` Re-aim chain line (:582), the corrective addendum CLOSED
row in `REV_CORR_VMX_RIP_ORDER.md` (:252), and the
`r_corr_w25_u31_rev1` `//!` doc comment. Zero surviving swapped
copies outside the disclosed frozen texts.

Frozen carriers byte-verbatim as required: the F-U31-REV-1 findings
row in `REV_CORR_VMX_RIP_ORDER.md` (:197) is byte-identical to the
fork and keeps the seeded swap quote; the AUDIT_FINDINGS finding
cells carry the verbatim swap quotes inside the finding text
(status-normalized equality vs fork).

**Residual (minted F-U31R1R-REV-2):** the heal list claims
`r_u31.rs` was "corrected in place in both copies (the comment chain
and the tuple's comment block)" (corr doc) and "`r_u31.rs` Re-aim
comment (x2)" (corr pin `//!`). At the lane fork `a31b80b39`,
`r_u31.rs` carried exactly ONE swapped copy (line 582 -- the single
`Re-aim (corr-w25-u31-rev1)` chain entry inside the tuple's
loc-field comment; `grep -c 'vm.rs +26'` and `grep -c
'corr-w25-u31-rev1'` each return 1). "The comment chain" IS "the
tuple's comment block" -- one location described as two. The heal
itself is complete (that one copy now reads the true split); the
coverage description miscounts.

## F-U31R1-REV-3 (n) -- stale ambient cite literals

At fork `f2f7bed5a`, `r_corr_w25_lsr_rev1.rs`'s
`live_census_cells` asserts read `rows, 1_239` and `decls, 1_453`
(live-true at base). The corr doc's ambient cite now reads
`1_239 / 1_453` with Re-aim provenance; the never-true literals
`1_235` / `1_449` occur nowhere in the healed doc. REAL heal.

## F-LD2B-REV-1 (n) -- corrupted re-aim comment chains

Footprint re-derived at heal commit `3a11400e50c3` (not trusted
records): 31 pin files carrying the nested self-referential entry,
24 carrying the falsified `merge-corr-w25-vcpu-lifecycle-order`
`174_754 -> 174_942` delta, 1 carrying the `173_954 -> 174_942`
variant. Live pin-dir scan: ZERO occurrences of all three needle
shapes. Sampled repaired chains (`r_rev_corr_u31_rev1`,
`r_corr_w25_u31_rev1`, `r_audit_sched`) read single-level true
provenance `174_805 -> 174_942`; frozen pins' lane-window diffs are
comment-chain heals only (assert semantics untouched).
`defect_n_ld2brev1` is GREEN via real repairs: the asserting pins
carry the concat-assembled needles and the corrupted literals are
gone -- no bypass. REAL heal.

## Union honesty

Set-semantics minus on every junction, both directions:

- TRACK-U P1 -> merge drops: exactly 1 line -- the superseded
  `| corr-w25-u31-rev1 |` row carrying the swap (disclosed heal).
- `CORR_W25_U31_REV1.md` P1 -> merge drops: exactly 3 lines -- the
  two swap copies + the stale cite line the heal replaced.
- `.gitignore` / `lib.rs` / `AUDIT_FINDINGS.md`: ZERO content drops
  on both edges (AUDIT_FINDINGS' only superseded lines are the 4
  finding rows' OPEN -> MERGED status flips -- sanctioned integrator
  delta).
- REV_CORR_VMX_RIP_ORDER.md lane window: append-only; only the
  healed addendum row superseded.
- Census at merge `056cfbf98`: rows 1_260 / decls 1_474 /
  `fn defect_` sites 1_618 / kernel/src dir_loc 175_459 -- all
  re-derived exact (dir_loc via the pin recipe: newline count + 1
  for the unterminated file; plain `wc -l` gives 175_458).
- Census live at `f69a382c6`: rows 1_264 / decls 1_478 / sites
  1_637 / dir_loc 175_459 (successor merges fused the disclosed
  +N drift).
- Heal surfaces reached the merge byte-intact (doc, both sidecars,
  r_u31.rs, review doc, evidence dir); the only lane-tip -> merge
  deltas are the disclosed integrator edits (union keeps, census
  re-aims in the corr pin, status-normalized ledger accepts,
  .gitignore/TRACK-U sched-nits union).

## Ledger

`F-U31R1-REV-1`, `F-U31R1-REV-2`, `F-U31R1-REV-3`, `F-LD2B-REV-1`
each appear exactly once, all `| corr-w25-u31r1-records | MERGED |`,
finding texts byte-verbatim (status-normalized vs fork). No
duplicates; rows live-identical to merge blobs.

## Sidecar consistency

`kernel/logs/solo-integration/corr-u31r1-records.cmd.txt` records
BASE `a31b80b39` (the lane fork), the lane branch, the four heal
sections, expected-red disclosures, and gate claims; the receipts
under `kernel/logs/corr-w25-u31r1-records/` agree: `suite.txt` =
6/6 own-pin green, `abi-freeze.txt` = PASS, `fmt.txt` = empty
(clean), `rev-flip.txt` = the armed-defect flip tails plus the
disclosed frozen-pin ambient fails.

## Ambient disclosures at review tip (verified, NOT minted)

- `r_rev_corr_ld2_bootinfo`'s three frozen-literal reds
  (`census_cells_live` 1_256-pinned vs live 1_264,
  `rev_corr_bookkeeping_and_ascii` MODS seat interleaved by
  successor admits, `review_doc_addendum_append_only` count drift)
  -- the disclosed frozen-census/bookkeeping ambient class; the
  literals were live-true at their mint and drift via successor
  merges. Integrator re-aim class, never minted.
- `r_rev_audit_sched::ambient_reds_attributed`'s presence assert on
  the nested `174_942 /* ... 174_805 -> 174_942 */ -> 174_942 */`
  signature inside `r_audit_sched.rs` is armed-red live -- the
  integrator did not re-aim that assert; disclosed class the corr
  doc predicted.
- Pre-existing markers outside the window
  (`docs/tracku/reviews/w25-fchmodat2.md`) -- out of scope.

## Minted findings (2n)

| ID | Sev | Finding | Site |
|----|-----|---------|------|
| F-U31R1R-REV-1 | n | Corrective's REV-1 coverage claim false: 4th true carrier `r_corr_w25_vmx_rip_order` absent from the sidecar; "already named in the line above" names the distinct rev pin `r_rev_corr_vmx_rip_order` (not a `live_census_cells` carrier) | `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt` + `docs/tracku/CORR_W25_U31R1_RECORDS.md` + corr pin `//!` |
| F-U31R1R-REV-2 | n | Corrective's REV-2 copy-count overclaimed: `r_u31.rs` carried exactly 1 swapped copy at fork `a31b80b39`; "both copies" / "(x2)" miscount | `docs/tracku/CORR_W25_U31R1_RECORDS.md` REV-2 bullet + corr pin `//!` |

Rows minted `| fix lane pending | OPEN |` under
`### rev-corr-u31r1-records findings` in
`docs/tracku/AUDIT_FINDINGS.md`; armed defect pins
`defect_n_u31r1rrev1_sidecar_fourth_carrier` /
`defect_n_u31r1rrev2_copy_count_overclaimed` red until a corrective
names the fourth carrier / corrects the copy count.

## Records produced by this lane

- `docs/tracku/reviews/rev-corr-u31r1-records.md` (this file)
- `kernel/tests/r01a-host/src/r_rev_corr_u31r1_records.rs` (20
  tests; 2 armed defect pins red at mint)
- `kernel/logs/solo-integration/rev-corr-u31r1-records.cmd.txt`
- `kernel/logs/rev-corr-u31r1-records/` (suite/fmt/markers/ascii/
  union/census/abi-freeze receipts)
- TRACK-U +1 END row `| rev-corr-u31r1-records |`; lib.rs sorted
  MODS seat + pair-adjacent ROWS + END decl + lane comment;
  `.gitignore` negations; AUDIT_FINDINGS findings section + 2 rows.

## Gates

- `cargo test --lib r_rev_corr_u31r1_records` -- 18 green + 2
  armed defect reds at mint (expected; verbatim tail in evidence)
- `cargo test --lib r_corr_w25_u31r1_records` -- reviewed pin still
  green
- `bash tools/check-abi-freeze.sh` -- PASS
- `rustfmt --edition 2021` on this pin only -- clean
- marker scan `^(<{7}|>{7}|={7}|\|{7})` -- empty on window + blobs
- US-ASCII on all authored surfaces
