# CORR_W25_U31R1_RECORDS -- corr-w25-u31r1-records

Records-only corrective leg at `wave1-integration` tip `a31b80b39`
(the corr-w25-ld2-residues merge, PR #849) healing four `n`
findings on their healable surfaces. Zero `kernel/src` production
bytes; the frozen finding texts, the frozen rev pins' assert
semantics, and the frozen-carrier copies of the swapped split
stay verbatim -- disclosed ambient below.

## Findings

### F-U31R1-REV-1 (n) -- false live_census_cells attribution

`kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt`'s
ambient-reds section attributed `live_census_cells` ("each carries
the identical census literals") to `r_corr_w25_timerfd` /
`r_corr_w25_udp_datagram`. Neither module carries that fn nor any
census literal at any rev in the window -- a checkable false
sibling attribution.

**Heal:** the attribution now names the true sibling carriers at
the u31-rev1 lane fork `f2f7bed5a`, verified by
`grep -rn 'live_census_cells' kernel/tests/r01a-host/src/`:
`r_corr_w25_lsr_doccell` / `r_corr_w25_lsr_rev1` /
`r_corr_w25_pmm_freedoc` (`r_corr_w25_vmx_rip_order` was already
named in the line above). Carries `Re-aim
(corr-w25-u31r1-records)` provenance.

### F-U31R1-REV-2 (n) -- swapped +51 per-file attribution

Authored records of the `corr-w25-vcpu-lifecycle-order` merge
`0e082167d` carried "cap/space.rs +19, vm.rs +26,
vm/guest_apic_runtime.rs +6" -- the two per-file deltas swapped.
True deltas (`git diff --numstat 0e082167d^1 0e082167d`):
cap/space.rs +19/-0, vm.rs +7/-1 = net +6 (4,705 -> 4,711 nl and
wc-l), vm/guest_apic_runtime.rs +29/-3 = net +26 (363 -> 389).
The swap was seeded verbatim by the frozen F-U31-REV-1 finding
text and propagated into every downstream record.

**Heal (every healable carrier):**

- `docs/tracku/CORR_W25_U31_REV1.md` -- the prose attribution
  (line ~18) and the quoted Re-aim comment (line ~35), with a
  `Re-aim (corr-w25-u31r1-records)` disclosure.
- `kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt` --
  the header split (line ~4) and the heal-section breakdown
  (line ~25), each with provenance notes.
- `TRACK-U-NATIVE-USERLAND.md` `| corr-w25-u31-rev1 |` row cell
  -- in-place correction.
- `kernel/tests/r01a-host/src/r_u31.rs` -- the
  `Re-aim (corr-w25-u31-rev1)` comment's split corrected in
  place in both copies (the comment chain and the tuple's
  comment block); no new comment bytes added so the armed parse
  window is unmoved.
- `docs/tracku/REV_CORR_VMX_RIP_ORDER.md` corrective addendum
  -- the CLOSED row's `/ vm.rs +6 / vm/guest_apic_runtime.rs
  +26` restored (the addendum is healable; the findings table
  above it is frozen).
- `kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs` doc
  comment -- the `//!` attribution line.

### F-U31R1-REV-3 (n) -- stale lsr cite literals

`CORR_W25_U31_REV1.md`'s ambient-reds example cited
`r_corr_w25_lsr_rev1::live_census_cells` "at rows 1_235 / decls
1_449". At the lane fork `f2f7bed5a` the pin's cells read
`1_239 / 1_453` (live-true, green at base) -- the cited literals
never existed in the window.

**Heal:** the cite now reads `1_239 / 1_453` with a
`Re-aim (corr-w25-u31r1-records)` note.

### F-LD2B-REV-1 (n) -- corrupted re-aim comment chains

Minted by rev-corr-ld2-bootinfo (PR #845): heal commit
`3a11400e5`'s `dir_loc` re-aim substitution re-matched `174_805`
inside comments -- including inside its own just-inserted
output -- corrupting re-aim chains across ~31 pin files: nested
self-referential entries (`174_942 /* <self> */ -> 174_942`) and
24 falsified `merge-corr-w25-vcpu-lifecycle-order` deltas
(`174_754 -> 174_942` carrying the wrong right side, plus one
`173_954 -> 174_942` variant in `r_corr_w25_vcpu_lifecycle_order`).
Comment-only corruption; every live literal recount stayed exact.

**Heal:** every corrupted chain restored to true provenance --
single-level `Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 ->
174_942` entries and the true lifecycle deltas `174_754 ->
174_805` / `173_954 -> 174_805`. The two pins that carry those
literals as live needles (`r_rev_corr_ld2_bootinfo`,
`r_rev_audit_sched`) now assemble them via `concat!` -- the
runtime strings are byte-identical while the files stay clear
of the corrupted text their own live scans look for. Live
result: `defect_n_ld2brev1_reaim_chain_corrupted` flips green
via the real repairs; `defect_n_ld2brev2` stays green.

## Discipline kept

- Frozen surfaces never edited: the F-U31R1-REV finding texts in
  `AUDIT_FINDINGS.md` (only the fix-lane cells moved
  `fix lane pending` -> `corr-w25-u31r1-records`, status stays
  `OPEN`), the `| F-U31-REV-1 | n |` findings-table row in
  `REV_CORR_VMX_RIP_ORDER.md`, the rev pins' assert semantics
  (`r_rev_corr_u31_rev1`, `r_rev_corr_vmx_rip_order`), and
  `r_u31.rs` beyond its Re-aim comment text.
- Frozen-carrier copies of the swap stay verbatim and are
  disclosed ambient: the F-U31-REV-1 finding text (rev doc
  findings table + `AUDIT_FINDINGS.md` F-U31R1-REV-2 finding
  cell) still quotes the seeded "vm.rs +26" text -- it is the
  historical record of the defect, never edited.
- `r_rev_corr_u31_rev1.rs` and `r_rev_corr_vmx_rip_order.rs`
  each carried one corrupted comment chain -- cleaned under
  F-LD2B-REV-1 (comment text only; zero assert semantics moved).
- `r_rev_corr_ld2_bootinfo.rs` + `r_rev_audit_sched.rs` needle
  literals concat-assembled -- runtime needles byte-identical.

## Ambient reds at the lane tip (not this lane's findings)

- `r_rev_audit_sched.rs`'s F-LD2B-REV-1-class presence assert
  (`pin.contains` on the nested signature in `r_audit_sched.rs`)
  flips ambient-red via this heal -- the corruption it pinned as
  already-minted is now cleaned. Integrator re-aim class.
- `r_rev_corr_u31_rev1`'s armed defect asserts
  (`defect_n_u31r1rev_*`) document merge-time blobs and stay red
  by construction until the integrator re-aims -- same class as
  every corr lane's expected-red disclosure.
- `r_rev_corr_ld2_bootinfo`'s `census_cells_live`,
  `rev_corr_bookkeeping_and_ascii` and
  `review_doc_addendum_append_only` were ambient-red at this
  lane's fork already (census literal drift + a pair-adjacency
  cell the corr-w25-ld2-residues merge interleaved); this lane's
  +1/+1 census class adds the documented every-lane drift the
  integrator fuses at merge.
- Frozen-carrier ambient disclosures (above): verbatim copies
  of the swapped split and the false attribution remain in the
  frozen finding texts by design.

## Gates

```text
cd /tmp && RUST_MIN_STACK=16777216 \
  R01A_HOST_REPO_ROOT=/home/ubuntu/repos/veridian-os \
  cargo test --manifest-path \
  /home/ubuntu/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml \
  --lib r_corr_w25_u31r1_records            # own pins green
cargo test --lib rev_corr_ld2_bootinfo      # defect_n_ld2brev1
                                            # flips green;
                                            # defect_n_ld2brev2 stays
bash tools/check-abi-freeze.sh              # PASS
rustfmt --edition 2021 own pin file only
marker scan + US-ASCII                      # clean
```

Verbatim tails in `kernel/logs/corr-w25-u31r1-records/` (suite,
rev-flip, abi-freeze, fmt receipts).
