# CORR-W25 IPV6 -- corrective leg

Lane `corr-w25-ipv6` (corr/w25-ipv6 off
origin/wave1/integration tip `42e2c5aad` -- the
rev-w25-ipv6 review's own merge) closing the three
findings of the hostile review `rev-w25-ipv6`
(`docs/reviews/REVIEW-W25-IPV6.md`, verdict REVISE --
0c/1M/1m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_ipv6.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-ipv6)`). The lane
delta is record surfaces only: the lib.rs END admit
comment (F-2), the lane doc + lane sidecar (F-3), the
review doc's addendum, TRACK-U, the corr doc/pin/
sidecar, and `.gitignore`.

No corrective carrier re-run or re-pack is owed: every
fix is a record-class literal (a test-file comment and
two provenance notes). No emitted byte changed -- the
compiled persona (`tools/linux-guest/src/w25-ipv6-init.c`),
the pack script, and the cpio members are untouched --
so the committed carrier
(`kernel/logs/w25-ipv6/carrier-release.host-smp1-m768.log`,
sha256
`7d2c30d84118e2d293dc3ae6c87d765b19e248978b3e4f2d9da60ed6d20b589c`,
244,483 lines) stays the runtime evidence under the
frozen pins, and each fix's obligation is re-derived
host-side by `r_corr_w25_ipv6.rs`.

## Finding -> fix map

**F-W25V6-REV-1 (M) -- the armed band under-provisioned
the union ELF.** The lane's prov entry re-aimed
`limit: 4048` (capacity 160) while the merged tip's
FEATURED union ELF demanded 163 pages. CLOSED
integrator-side before this lane branched: at the base
tip `init/src/loader.rs` reads `base: 3888` /
`limit: 4051`, and the prov entry `Re-aim (integrator,
rev-w25-ipv6 F-1)` appended at the mega-line END
records the union re-measure -- 146 PT_LOAD (120+15+11)
+ 16 stack + DDENV = demand 163, band 3888..4051 inside
the fence headroom 4051..4096. This lane verified the
heal at the base tip and touched nothing; re-derived in
`corr_rev1_band_covers_union_demand` (the live `limit:`
row extracted off the `base: 3888` spec reads >= 4051,
the integrator's F-1 prov entry sits at the chain END
carrying `146 PT_LOAD`, `demand 163`, `3888..4051`,
`4051..4096`, and the lane's own `Re-aim (w25-ipv6`
entry re-anchors).

**F-W25V6-REV-2 (m) -- the admit comment described the
abandoned design.** lib.rs's END comment for
`// LANE w25-ipv6` told run4's forked-child story (a
REAL forked ::1 TCP6 listener child, pipe report, exit
42) while the shipped persona is single-process.
CLOSED: the block now describes the in-process ::1
TCP6 session on the ::1:9666 listener -- connect()
completes the loopback handshake inside the connecting
syscall, accept() returns the session's OTHER kernel
endpoint, the accepted socket's getpeername == the
connector's getsockname tuple `eq=1`, `w25v6 lo req`/
`w25v6 lo rep` cross byte-exact full-duplex, NO FORK
with run4's forked-child design kept only as named
abandoned history. Re-derived in
`corr_rev2_comment_matches_shipped_persona` (the block
carries none of the abandoned literals and records the
shipped design; the persona itself re-anchors the
claim -- init.c is fork-free, its `apn` gate compares
the accepted end's getpeername against the connector's
getsockname tuple `sin6_port`-exact, and the carrier
holds the pair's marks verbatim: `acp fd=6 any=0`,
`apn ... eq=1`, `gpn pt=9666`).

**F-W25V6-REV-3 (n) -- the cited denial literal lived in
a sibling's log, unnamed.** The prov entry's quote
`staging demand 160 exceeds declared span 3888..4047;
denied` exists only in the sibling w25-sched baseline
log (`kernel/logs/w25-sched/baseline-denial-d160.
host-smp1-m768.log` :216, sha256 `29df1305..`) -- the
w25-ipv6 lane's own demand-163 pre-staging was never
recorded denied, and no w25-ipv6 surface named the
furnishing log. CLOSED honestly on the two surfaces
the review named: the lane doc `docs/tracku/W25_IPV6.md`
("Denial-line provenance") and the lane sidecar
`kernel/logs/solo-integration/w25-ipv6.cmd.txt`
("DENIAL-LINE PROVENANCE") each name the furnishing log
verbatim and record that the lane's own evidence
carries no loader-emitted `staging demand` line (the
quote is the citation's subject, not a lane-produced
denial record). Re-derived in
`corr_rev3_denial_provenance_named` (the sibling log's
sha256 and :216 literal re-derived live; the committed
carrier re-checked clean of `staging demand`; both
named surfaces carry `baseline-denial-d160`; the defect
pin's own five-surface list re-derived satisfied).

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
Two defect pins flip green by real fix and one was
already green at the base tip:

- `defect_m_w25v6_rev1_stage_span_underprovisioned` --
  GREEN AT BASE: the integrator's `limit: 4051` + END
  prov entry already satisfy the pin (`base: 3888`,
  `Re-aim (w25-ipv6`, a prov entry naming this lane,
  live limit >= 4051). Verified, untouched.
- `defect_m_w25v6_rev2_end_comment_describes_forked` --
  GREEN BY THIS LANE: the `// LANE w25-ipv6` ...
  `pub mod r_w25_ipv6;` block no longer carries
  `a REAL forked ::1 TCP6 listener`, `pipe report`,
  or `exit 42`.
- `defect_n_w25v6_rev3_denial_provenance_unnamed` --
  GREEN BY THIS LANE: the sibling log still holds the
  literal at :216, and two w25-ipv6 surfaces now name
  `baseline-denial-d160`.

All three pin assertions are byte-identical to the
merged review.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_ipv6.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- pinned by
  `corr_scope_declared_surfaces`; the frozen rev pin
  file is zero-diff.
- No ELF-input byte moved: the FEATURED union ELF
  re-measure is not owed (live band `3888..4051` /
  demand 163 unchanged).
- The abandoned design's literals do not leak back:
  the healed comment names run4's history hyphenated
  (`forked-child`) and the citation literal is quoted
  only as the provenance note's subject.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-ipv6/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (the
  F-1 pin is green at both ends via the integrator
  heal; the two lane-side defect flips land green;
  head-only reds are sibling self-purity/scope pins
  tripping on this lane's record surfaces -- all
  integrator-owned, classified). Verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-ipv6/`.
- `bash tools/check-abi-freeze.sh`.
- rustfmt --edition 2021 on the authored pin file only
  (lib.rs is not rustfmt-normalized at tip; the
  authored hunks follow file house style).
