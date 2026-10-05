# CORR-W25 SYSV-MSQ -- corrective leg

Lane `corr-w25-sysv-msq` (corr/w25-sysv-msq off
`origin/wave1/integration` @36c8ac12e, the tip carrying
the review's own merge) closing the two findings of the
hostile review `rev-w25-sysv-msq`
(`docs/reviews/REVIEW-W25-SYSV-MSQ.md`, verdict REVISE --
0c/0M/1m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke`/`tools` bytes anywhere in the
lane delta -- this leg is record-domain only.

No corrective carrier re-run is owed: the one corr-side
fix is claim-text on the lane doc, the impl sidecar, and
the TRACK-U impl row -- no emitted wire byte changes.
The committed carrier
(`kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log`,
sha256 `c0543c63d4fc20aed145af196dbf4d3e0bb6fbd32d3f8d383c952d147e83659c`)
stays the runtime evidence under the frozen pins, and
each fix's obligation is re-derived host-side by
`r_corr_w25_sysv_msq.rs`.

## Finding -> fix map

**F-W25MSQ-REV-1 (n) -- the uncounted hush chain was
misordered + under-disclosed.** The persona emits
`w25nz printk-mute` (init.c :104) BEFORE `w25nz
echo-off` (:117) and `w25nz mounts` (:126); on the wire
the first mark landed at :43187 mangled worst of the
three -- `[guest] ?veridian-ldd guest:e w25ncz
prhintk-omute  rc=1w` -- while the claims surfaces
opened the enumeration at :44359 and TRACK-U called
echo-off "the first hush mark". CLOSED on all three
surfaces: the impl sidecar's GOAL EVIDENCE now opens the
enumeration at :43187 with the mangled wire quoted
verbatim (rc=1 legible = the mute landed) and labels
:44359/:45348 the second/third hush marks; the
`| w25-sysv-msq |` TRACK-U row names printk-mute the
first hush mark at :43187 with the verbatim mangle; the
lane doc's census+evidence section enumerates the same
chain (printk-mute :43187 -> echo-off :44359 -> mounts
:45348). The wire bytes themselves are untouched -- the
fix corrects the documents' claims about them.
Re-derived in `corr_rev1_hush_chain_disclosed` (wire
re-anchors at :43187/:44359/:45348 + the persona emit
order re-read + all three surfaces re-read for the
enumeration and the verbatim mangle).

**F-W25MSQ-REV-2 (m, integrator-owned) -- the post-merge
heal re-committed the live-literal class; healed by the
integrator in this review's own merge.** Merge
`36c8ac12e` re-aimed
`r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live`'s
stale-side needles to superseded literals: the tail
cross-check counts `loader.matches("limit: 4042") == 0`
(a superseded literal, never the live `limit: 4043`)
and the audit-side assert names
`!loader.contains("limit: 4042")` -- am32's own stale
needle, tracking the current supersession. CLOSED as
healed-by-integrator: the pin is satisfiable again and
green at tip, verified in this lane's paired run.
Residual, recorded not chased: the frozen defect pin
keeps its cut-time re-anchor asserting the buggy shape
`loader.matches("limit: 4043")` is present, which the
heal falsified -- the pin is unsatisfiable by
construction (the m-AM34-1 self-contradiction class)
and stays red at both paired ends; a frozen defect
assertion is never edited. Re-derived in
`corr_rev2_healed_by_integrator` (the healed needle
state re-read + the live literal re-extracted + the
defect pin's own FIXED-side asserts re-evaluated).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_sysv_msq.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- `defect_n_w25sm_rev1_hush_first_mark_misnamed` flips
  green by a real fix on the declared record surfaces,
  not by re-aiming an assertion.
  `defect_m_w25sm_rev2_heal_live_literal_recommitted`'s
  FIXED-side asserts hold at tip under the integrator's
  heal; its cut-time re-anchor is unsatisfiable
  post-heal and stays red at both ends (classified, not
  chased).
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- the lane delta is record
  surfaces only (`docs/tracku/W25_SYSV_MSQ.md`,
  `kernel/logs/solo-integration/w25-sysv-msq.cmd.txt`,
  `TRACK-U-NATIVE-USERLAND.md`, the review doc's
  addendum, lib.rs admits, and this lane's own files).
- No corrective carrier re-run owed -- the emitted wire
  bytes are byte-identical (no code changed at all);
  the mangled :43187 line is recorded verbatim, never
  repaired.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-sysv-msq/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_n_w25sm_rev1_*` flips green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs
  + sorted FAILED lists in
  `kernel/logs/corr-w25-sysv-msq/`.
- `bash tools/check-abi-freeze.sh` -- verdict recorded
  verbatim in the sidecar.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized
  (the crate tree is not rustfmt-clean at tip; authored
  hunks follow file house style).
- US-ASCII verified on all authored + corrected files.
