# CORR-W24 MULTI-CONN -- corrective leg

Lane `corr-w24-multi-conn` (corr/w24-multi-conn off
origin/wave1/integration @065c44fa0, the tip carrying the
review's merge) closing the two findings of the hostile
review `rev-w24-multi-conn`
(`docs/reviews/REVIEW-W24-MULTI-CONN.md`, verdict SOUND --
0c/0M/0m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Both findings are n-class bounds on the :7 re-listen
arms the impl lane added, and both close by real mechanism
in `vmm_smoke/src/linux_leg.rs` (the declared test domain):
zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`
bytes; the only `vmm_smoke/src` file touched is
linux_leg.rs.

No corrective carrier re-run is owed: conn #1 still derives
`0x77230000` (:254095) and conn #2 `0x77232000` (:288302)
byte-exact -- the persona's conn-2 sport `59826` differs
conn-1's learned `59820`, so the new TIME_WAIT guard does
not gate the exercised path, the stale-SYN absorb and
RST-recycled re-listen are unreachable from the shipped
persona, and no emitted line changes -- the committed
carrier
`kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log`
(sha256
`d59d3bd0f7b4e64ffc5611d7ea433ae3a77d0c8263f8c6fb735240dd0d6277f7`,
383,049 lines) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w24_multi_conn.rs`.

## Finding -> fix map

**F-W24MC-REV-1 (n) -- "seqs never alias across
connections" overclaimed on the RST-recycle path.** The lane
doc's invariant was unconditional, but `tcp_cls` counted
only confirmed `st==3->4` closes, the RST arm returned
`tcp_st` to 0 untouched, and the `<= 1` arm served the base
`W23_ISN` to any SYN -- so a conn RST'd after conn #1's
close re-listened through `<= 1` and re-served conn #1's
exact `0x77230000` to a different session. The fix is a
mechanism, not a narrower claim: the `<= 1` arm now detects
the recycled listen (`self.tcp_st == 0 && self.tcp_syn != 0`
is airtight -- `tcp_st` reaches 0 only through the RST arm,
and only after a SYN was already served, so the guard fires
exactly once per dead incarnation), retires it into
`tcp_cls` at that re-listen (the RST arm's own window stays
cls-free -- the retirement is lazy at the one site the model
still consults the ISN slot in), and derives
`W23_ISN + (tcp_cls + 1) << 12` -- the same stream the
pinned `st==4` arm serves, so `tcp_cls` now means
"incarnations retired" (close OR RST-recycle) and every
incarnation draws a seq space no served session held. A
SYN retransmit in syn_rcvd also re-serves the live
session's own ISN instead of the base one. Conn #1 keeps
`0x77230000` (:254095 verbatim). Re-derived in
`corr_rev1_rst_recycle_retires_incarnation` (the RST
window re-read cls-free, the guard + `+= 1` + derivation
re-read in arm order, the arithmetic re-computed for cls
0 and 1, both committed synacks re-read, and the doc's
named bound re-read).

**F-W24MC-REV-2 (n) -- the st==4 re-listen arm accepted ANY
SYN post-close.** Silicon's TIME_WAIT absorbs a stale
retransmitted SYN of the dead conn; the model re-opened a
phantom session on the dead seq space. The fix is a
mechanism: the arm now splits on the learned endpoint --
`sport == self.tcp_lport && gip == self.tcp_gip` (the dead
conn's tuple is still learned at `st==4`, so an exact
repeat is the stale retransmit) absorbs it as the duplicate
segment it is (`tdp`, nothing staged), and only a NEW tuple
takes the re-listen body -- the exercised conn-2 path is
unaffected (its sport `59826` differs conn-1's `59820`, so
the guard does not gate it; `0x77232000` :288302 verbatim).
The residual bound is named in the lane doc: the guard is
tuple-keyed, so a same-tuple SYN after real TIME_WAIT
expiry is still absorbed where silicon would eventually
accept it -- unreachable from the guest's monotonic
ephemeral allocator. Re-derived in
`corr_rev2_stale_syn_timewait_guard` (the guard + absorb +
no-pend ordering re-read, the five accept needles + the
pinned ISN stream re-read, the committed tuple difference
re-read, and the named residual re-read).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_multi_conn.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only
  at END.
- The two defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Mechanism scope: `vmm_smoke/src/linux_leg.rs` only (the
  lane's declared test domain, explicitly in scope for the
  peer-model fix the review named) -- zero `kernel/src`/
  `shared`/`init`/`libveridian`/`tools` bytes.
- `tcp_cls`'s semantic widened honestly: confirmed closes +
  RST-recycled incarnations retired at re-listen -- the
  census `tcl` field reads identically on every committed
  run (zero RSTs on this carrier) and its comment now names
  the widened meaning.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations for the gate-log dir
  `kernel/logs/corr-w24-multi-conn/` (paired base/head
  FAILED-name lists + suite logs).

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24mc_rev{1,2}` flip green on the
  committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `VMM_SMOKE_FEATURES=w22-virtio-console cargo build -p
  vmm_smoke --target x86_64-unknown-none --release` --
  the arm edits compile.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; linux_leg.rs and lib.rs are NOT
  rustfmt-normalized (the crate tree is not rustfmt-clean at
  tip; authored hunks follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The two defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's vmm_smoke/src + docs/TRACK-U/lib.rs edits as a
  touch inside their frozen scopes (`zero_production_bytes`
  / `lane_scope_is_evidence_only` / `bookkeeping`-class pins
  on rev and feat lanes alike, plus the reviewed lane's own
  frozen scope pin reading the linux_leg.rs touch) -- the
  same class every production-touching corr lane records;
  integrator-owned, green again at the next fuse.
