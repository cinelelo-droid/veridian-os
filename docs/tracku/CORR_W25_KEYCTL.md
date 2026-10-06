# CORR-W25 KEYCTL -- corrective leg

Lane `corr-w25-keyctl` (corr/w25-keyctl off
origin/wave1/integration tip `880db3f87` -- the
integrator heal sitting on top of the review's merge
`626c101f2`) closing the five findings of the hostile
review `rev-w25-keyctl`
(`docs/tracku/reviews/w25-keyctl.md`, verdict REVISE --
0C/0M/0m/5nn). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-keyctl)`). The lane
delta is record surfaces only: the impl lane sidecar's
ini/red glosses + three authored gate sections + the
committed paired-comm records the SECOND PASS binds --
no emit loop, wire byte, kernel, leg, init, or tools
byte.

No corrective carrier re-run or persona re-pack is owed:
every finding is a record-surface falsity -- the
committed carrier
(`kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log`,
sha256
`e8c4c8ce7d4ea3e1be32093409c9075ff10f58149c5b796b65c780218f764f8a`,
116,078 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The healed
states are re-derived host-side by
`r_corr_w25_keyctl.rs`.

## Finding -> fix map

**F-W25KC-REV-1 (nn, record-only) -- the sidecar's ini
bullet glossed `clk=` as a clock reading.** The lane
sidecar (`kernel/logs/solo-integration/w25-keyctl.cmd.txt`)
read "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire
time (clk=0 -- guest monotonic clock epoch; recorded,
never asserted)". `clk=` is not a clock reading: the
persona stores the `clock_gettime` syscall's return code
in `crc` (init.c :205) and prints it (:212) -- the lane's
own doc records `clk=<rc>` and its own pin's assert names
it the rc. CLOSED: the ini bullet names `clk=0` the
syscall's return code verbatim and drops the "0
ms"/"epoch" gloss. Re-derived in
`corr_rev1_clk_is_syscall_rc` (init.c `crc` store + print
sites re-walked + carrier `clk=0` mark verbatim + sidecar
healed gloss + stale gloss gone).

**F-W25KC-REV-2 (nn, record-only) -- the sidecar
fabricated the READ buffer size.** The red bullet
recorded `keyctl(KEYCTL_READ=11, k1, buf, 4096)`. The
committed call reads `rbuf` with `sizeof(rbuf)` = 256
(init.c :181 `static char rbuf[256], sbuf[64];`, :280
the call). CLOSED: the bullet records the shipped call
verbatim -- `rbuf, sizeof(rbuf)` against `rbuf[256]`.
Re-derived in `corr_rev2_read_buflen_256` (init.c decl +
call site + sidecar healed literal + stale `buf, 4096`
gone).

**F-W25KC-REV-3 (nn, record-only) -- the sidecar
fabricated the short-buffer probe buflen.** The same red
bullet recorded "the poisoned short-buffer probe (buflen
4, buffer primed 0xa5)". The committed probe buflen is
`kc_len(P2) - 1` = 18 (init.c :286) -- one short of
datalen 19, which is what makes it the `ret > buflen`
probe at all. CLOSED: the bullet records `buflen
kc_len(P2)-1 = 18`; the fabricated `buflen 4` is gone.
Re-derived in `corr_rev3_short_buflen_18` (init.c probe
call + P2's 19-byte payload re-derived + sidecar healed
literal + stale `buflen 4` gone).

**F-W25KC-REV-4 (nn, record-only) -- the "+34 newly-red"
member list named a pin that was red at base.** The
lane's PR body named
`r_audit_merge40::mods_rows_sortedness_documented` an
END-tail-census member; that pin asserts `pub mod
r_audit_merge40;` inside `lib.lines().rev().take(16)` and
at the suite's recorded base `947f07bbf` the decl sat 94
lines before EOF -- already red at base, so it can never
appear in a head-only comm diff. The claim lived only in
the uncommitted PR body, so the durable committed surface
for the correction is the sidecar's SECOND PASS (authored
under F-5). CLOSED: SECOND PASS now binds the committed
`kernel/logs/w25-keyctl/comm-head-only.txt` +
`comm-healed.txt` -- the impl pairing (base `947f07bbf`,
head `5b54774c5`) re-derived on this lane; head-only is
the empty record (zero own newly-red members -- every
once-"newly-red" foreign guard is red-at-both-ends under
the advanced tip) and healed carries one base-only name
(`r_w25_netlink_route::tests::stage_span_reaimed`) -- and
names no red-at-base pin a member. Re-derived in
`corr_rev4_no_red_at_base_member` (the committed comm
files exist + every member re-checked against the
committed record + the red-at-base pin's membership
re-derived red-at-base at `947f07bbf` and absent from the
record).

**F-W25KC-REV-5 (nn, record-only) -- the sidecar lacked
the family's committed gate/attribution sections.** The
TRACK-U `| w25-keyctl |` gate cell claims "verbatim tails
+ gate records" live in the sidecar, but the file carried
none of the family's three committed sections that both
merged siblings (`w25-netlink-route`, `w25-process-vm`)
and every rev sidecar carry. CLOSED: the sidecar now
carries FOREIGN STAGED FEEDS (the w24 hvc0in feed :9577,
the all-zero sibling censuses :116068-:116070, the absent
`w25pv done:` on this pre-fusion run -- all disclosed),
GATES (emit-gate + staged-feeds + US-ASCII +
zero-production), and SECOND PASS (the paired comm diff
bound to committed files). Re-derived in
`corr_rev5_gate_sections` (the three section names +
their disclosures verbatim).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `init`, `tools` bytes --
  the whole lane delta is .gitignore negations, the
  TRACKER's new corr END row, the review doc's
  append-only addendum, the corr doc, the impl lane
  sidecar's two corrected bullets + three appended
  sections, the new committed comm records under
  `kernel/logs/w25-keyctl/`, and this lane's own
  sidecar + pin file + lib.rs admits + paired gate
  logs under `kernel/logs/corr-w25-keyctl/`. The scope
  pin `corr_scope_record_surfaces_only` asserts the
  committed delta name-list plus append-only on the
  review doc, row-confinement on TRACKER, and
  fix-sites-only confinement on the impl sidecar.
- Frozen surfaces untouched: `r_rev_w25_keyctl.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, lane doc,
  persona sources, pack script, and carrier log are
  byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records
  now hold), not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base `/tmp/corr-w25kc-base` detached
  at `880db3f87`, head this branch); sorted FAILED-name
  comm = base-only exactly the five defect pins flipping
  green; head-only = sanctioned successor-scope classes
  only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-keyctl/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console` --
  clean (this lane authors zero vmm_smoke bytes).
- `rustfmt --edition 2021` on `r_corr_w25_keyctl.rs`;
  US-ASCII on every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-keyctl.cmd.txt`.
