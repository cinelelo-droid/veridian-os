# REV_CORR_U31_REV1 -- hostile re-verification of corr-w25-u31-rev1 (PR #829)

Lane: `rev-corr-u31-rev1` (record-only). Reviewed merge
`18501d4b9bb220d09c57e853e5c64eb28348812a` onto `wave1-integration`
(parents `d74f8b9ee4976f9831aaeec6f7aa95fbca9c96ad` integration-side,
`2f6140f935ac68cac5f762fbc19e34a98fb3f242` corr lane tip; merge-base
`f2f7bed5a3c33a5122a74c3820024e61f80a621b`). Subject: the corr lane's
heal of F-U31-REV-1 (n, the OPEN finding of
`docs/tracku/REV_CORR_VMX_RIP_ORDER.md`) -- a stale census cell:
`r_u31::u31_lib_end_and_recount`'s tuple loc cell read `174_753`
while the live newline-byte recipe measured 174,804 -- the
`corr-w25-vcpu-lifecycle-order` merge `0e082167d` grew kernel/src
+51 and its janitorial re-aim pass missed `r_u31.rs`, the first
miss in an unbroken five-merge re-aim chain. The lane re-aimed the
cell `174_753 -> 174_804` with `Re-aim (corr-w25-u31-rev1)`
provenance (files/unsafe/asm cells re-derived live-true verbatim),
flipped both armed surfaces green, and closed the finding via an
append-only review-doc addendum; the integrator stamped the ledger
MERGED (single-row dedupe), re-aimed the corr pin's census cells +
OPEN want, admitted the six sibling census pins and two
END-successor hatches, and landed three ambient rev-corr records
merges in the lane-tip->merge window. Reviewed at merged tip
`18501d4b9` (= this lane's base; merge == tip, no janitorial
window). Corr doc `docs/tracku/CORR_W25_U31_REV1.md`. Review pin
`r_rev_corr_u31_rev1`; sidecar
`kernel/logs/solo-integration/rev-corr-u31-rev1.cmd.txt`; evidence
`kernel/logs/rev-corr-u31-rev1/`.

## VERDICT: SOUND -- 0c/0M/0m/3n

The claimed heal re-derives clean at the merged tip: the tuple
loc cell `174_804` equals the live newline-byte recipe at the merge
(174,804; dir_loc `wc -l` convention reads 174,805 via the
unterminated `test.rs` bonus -- both disclosed), and the
files/unsafe/asm cells (250/834/171) re-derive live-true verbatim
as honest negatives. The regression was REAL at the merge base:
`f2f7bed5a` carries `174_753` against a byte-identical kernel/src
measuring 174,804. The merge is a real two-parent merge whose
first-parent->merge, merge->tip, AND lane-tip->merge kernel/src
deltas are all EMPTY -- the heal is byte-exact records-only. The
window's delta files are confined to record surfaces and are
wholly attributable to the three ambient rev-corr merges
(`31f3150a8` pmm-freedoc #826, `a8940050c` space-doors #827,
`d74f8b9ee` lsr-rev1 #828 -- the last being the merge's own first
parent). Junctions are union byte-honest; the ledger's single
removal is the disclosed F-U31-REV-1 row rewrite to MERGED. The
corr pin's integrator edits are all disclosed and Re-aim-tagged
(census 1_240->1_243 / 1_454->1_457 / sites 1_512->1_532, OPEN ->
OPEN-or-MERGED want). Both armed surfaces flip green via the real
literal. Marker scan across the window is empty. Three narration
findings minted (all n-class): a false sibling-census attribution
in the corr sidecar, a swapped +51 per-file split propagated from
the frozen finding text, and a stale lsr-pin literal cite in the
corr doc.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`18501d4b9` is a two-parent merge: first parent `d74f8b9ee`
(integration tip -- the rev-corr-lsr-rev1 records merge), second
`2f6140f93` (corr lane tip), merge-base `f2f7bed5a`. The merge is
the integration tip itself (merge == MERGED_TIP; no janitorial
window). The production delta shape is clean:

- The first-parent->merge `kernel/src` numstat is EMPTY -- no
  production byte moved.
- The merge->tip delta is empty by construction (merge == tip).
- The lane-tip->merge `kernel/src` name-set is EMPTY -- the heal
  carries zero kernel/src bytes (the +51 lifecycle leg it accounts
  for landed inside the lane's own ancestry at `0e082167d`).
- Every other window delta file is a records surface
  (`kernel/tests/`, `kernel/logs/`, `docs/`, `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md`).

### 2. F-U31-REV-1 -- REAL (loc cell re-aimed to the live recipe)

The defect was real at `f2f7bed5a`: `r_u31.rs` read `174_753`
while `nl_loc(kernel/src)` measured 174,804 (kernel/src is
byte-identical base<->merge -- the staleness is the +51 lifecycle
leg, not a moving target). At the merge the tuple reads
`(250, 174_804, 834, 171)` with the newest-first `Re-aim
(corr-w25-u31-rev1)` provenance prepended to the cell's existing
chain; all four cells equal the live `u31_lib_end_and_recount`
recipe re-derived from merge blobs (files 250, nl 174,804, unsafe
{ + unsafe fn + unsafe impl 834, asm! 171). The five prior
kernel/src merges each carry their own re-aim marks on the cell;
`0e082167d` carries none -- the first miss claim re-derives.

- The armed pin's own extraction (`armed_loc_cell`-equivalent
  parse through `(files, loc, unsafe_n, asm_n)` -> past `250,` ->
  first digit run) lands `174_804` == live `nl_loc` -- the defect
  pin flips green on the real literal, not a relaxed needle.
- `r_corr_w25_u31_rev1`'s healed_literal machinery targets the
  same cell; its census cells were integrator re-aimed to live.

### 3. Integrator disclosures -- ALL VERIFIED

- Ledger: exactly one `| F-U31-REV-1 |` row at both lane tip and
  merge; the window's only ledger removal is that row's rewrite to
  `| corr-w25-u31-rev1 | MERGED |` (tip carried `| corr-w25-u31-rev1
  | OPEN |`). The other window plus-lines are the three ambient
  rev-corr finding sections (no new `| F-` rows minted inside the
  window).
- Corr pin `r_corr_w25_u31_rev1`: census re-aims `1_240 -> 1_243`,
  `1_454 -> 1_457`, sites `1_512 -> 1_532` and the OPEN-or-MERGED
  want -- every edit Re-aim-tagged `merge-corr-w25-u31-rev1`.
- Reviewed pin `r_rev_corr_vmx_rip_order`: frozen `| OPEN |`
  needle relaxed to OPEN-or-MERGED, Re-aim-tagged.
- Sibling census pins re-aimed to the merge-time literals carry
  Re-aim tags (spot-verified on `r_corr_w25_lsr_rev1`).
- END-successor hatches relaxed on `r_rev_corr_lsr_rev1` and
  `r_rev_corr_vcpu_lifecycle_order` (`tail.starts_with` /
  `pub mod` successor admits, each Re-aim-tagged).
- Review doc: append-only -- the merged doc is byte-prefix-equal
  to the merge-base doc plus the lane-authored `## Corrective
  addendum (corr-w25-u31-rev1)` carrying the `| F-U31-REV-1 | ...
  | CLOSED |` row; untouched lane-tip->merge.

### 4. Union byte-honesty -- CLEAN

`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`: zero minus
lines lane-tip->merge (junctions appended, never dropped). The
ledger's single minus line is the disclosed F-U31-REV-1 row
rewrite; no other `| F-` row moved. Every remaining plus-line in
the ledger is an ambient rev-corr section header or
clean-records note.

### 5. Census honesty -- EXACT

Re-derived from merge blobs: TRACK-U `| ` rows 1,243; lib.rs
`pub mod ` decls 1,457; `fn defect_` sites 1,532; kernel/src
`wc -l` dir_loc 174,805; newline-byte nl_loc 174,804. All
integrator re-aims landed on exactly those literals. The census
differs from the corr pin's lane-tip literals only by the lane's
own +1/+1 admissions.

### 6. Janitorial window -- NONE (merge == tip)

`MERGED_TIP == CORR_MERGE`; there is no merge->tip window to
audit. The lane-tip->merge window is fully accounted for by the
three ambient records merges (each verified records-only on its
own P1->merge window).

## Collateral reds at the merge (disclosed, not defects of the heal)

- Stale-census pins not re-aimed by this merge were already stale
  at `f2f7bed5a` with identical literals (spot-audited across the
  census-pin family: no window-introduced red).
- The `r_ext_*` family and other feature-gated suite reds pre-date
  the window (ambient suite noise; see evidence `ambient.log`
  vs the `rev-corr-lsr-rev1` baseline).
- The abi-freeze quirk inside the `@240cc1078e09` amendment marker
  (unresolved A-IPC5-1-ABSOLUTE-DEADLINE evidence) is byte-identical
  at the merge base -- ambient, documented by the corr lane.

## Findings

| Finding | Sev | Claim |
|---------|-----|-------|
| F-U31R1-REV-1 | n | `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt` (ambient-reds section) attributes `live_census_cells` "each carries the identical census literals" to `r_corr_w25_timerfd` / `r_corr_w25_udp_datagram` -- neither module carries that fn nor any census literal at the lane tip or the merge. A checkable false sibling attribution. |
| F-U31R1-REV-2 | n | The records' +51 per-file attribution swaps vm.rs and vm/guest_apic_runtime.rs: authored surfaces carry "cap/space.rs +19, vm.rs +26, vm/guest_apic_runtime.rs +6" but the true merge deltas are vm.rs +6 (numstat +7/-1; 4,705 -> 4,711 nl and wc-l) and guest_apic_runtime.rs +26 (numstat +29/-3; 363 -> 389). Seeded verbatim by the frozen F-U31-REV-1 finding text (rev-corr-vmx-rip-order) and propagated into the corr doc, sidecar x2, TRACK-U row, r_u31.rs Re-aim comment, corrective addendum, corr pin doc comment. Healable: corr doc, sidecar, r_u31.rs comment, corr pin doc comment; verbatim-frozen carriers (TRACK-U row, ledger row, addendum) stay ambient. |
| F-U31R1-REV-3 | n | `CORR_W25_U31_REV1.md` ambient-reds example cites `r_corr_w25_lsr_rev1::live_census_cells` "at rows 1_235 / decls 1_449"; at the lane fork `f2f7bed5a` that pin's cells read 1_239 / 1_453 (live-true, green at base -- it falls under "made redder" at best, but the cited literals never existed in the window). |

## Honest negatives / residuals

- The three armed pins (`defect_n_u31r1rev_*`) are red at this
  lane's tip by design; each asserts the correct healed state on
  the healable surfaces only.
- The frozen carriers of the swapped split (TRACK-U row, ledger
  row, review-doc addendum) cannot be edited without violating
  the frozen-text contract; they are disclosed ambient and the
  defect pin does not assert on them.
- Dispatch file `/home/ubuntu/dispatch/rev-corr-u31-rev1.txt` was
  absent at lane start; the lane proceeded on the review doc +
  lane conventions (record-only shape, deliverable set, gates)
  and discloses the absence here.

## Limitations

- The abi-freeze gate was observed green on the reviewed evidence;
  the ambient A-IPC5-1 amendment-marker quirk was confirmed
  byte-identical at the base, not re-litigated.
- The ambient-reds audit compares literals across base<->merge on
  the census-pin family; it does not re-run every stale pin.
- `nl_loc` vs `wc -l` dir_loc diverge by the unterminated
  `test.rs` bonus (+1); both literals are used exactly where the
  pinned recipes use them.
