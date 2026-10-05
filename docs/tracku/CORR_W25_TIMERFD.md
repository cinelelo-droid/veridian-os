# CORR-W25 TIMERFD -- corrective leg

Lane `corr-w25-timerfd` (corr/w25-timerfd off
origin/wave1/integration tip `db5a98f4e` -- the review's own
merge) closing the three findings of the hostile review
`rev-w25-timerfd` (`docs/tracku/reviews/w25-timerfd.md`,
verdict REVISE -- 0c/0M/1m/2n). The review was findings-only
per the rev-lane contract: no `r_rev_w25_timerfd.rs` pin
file, no TRACK-U row, no lib.rs admits -- so zero defect_*
assertions exist to flip and this lane's
`r_corr_w25_timerfd.rs` pins the FIXED states directly. Zero
edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-timerfd)`); the impl
sidecar's verbatim record likewise stands untouched (its
N-1 tighten is an append-only CORRECTIVE ADDENDUM).

The lane delta is record/mode-bit/pin-bound class: a `chmod
755` on the pack script, an append-only corrective addendum
on the impl sidecar, and one loosened assert bound + comment
on the impl pin -- zero `vmm_smoke` bytes, zero
`kernel/src`/`shared`/`init`/`libveridian` bytes, zero
emitted-byte change (pinned by
`corr_scope_records_and_mode_only`).

No corrective carrier re-run or persona re-pack is owed: all
three findings are record/mode/pin class -- nothing the
guest emitted changes, so the committed carrier
(`kernel/logs/w25-timerfd/carrier-release.host-smp1-m768.log`,
sha256 `9415abb4...4a5de2`, 105,662 lines) stays the runtime
evidence, and each fix's obligation is re-derived host-side
by `r_corr_w25_timerfd.rs`.

## Finding -> fix map

**F-W25TF-REV-1 (m) -- pack script committed
non-executable.** `tools/linux-guest/pack-w25-timerfd-initramfs.sh`
landed mode `100644` while every `pack-w25-*` sibling is
`100755`, so the sidecar's verbatim carrier-build invocation
(`w25-timerfd.cmd.txt:123-124`, the script invoked by path)
fails `Permission denied` on the committed tree. CLOSED:
`chmod 755` -- the index now records `100755`, the blob is
byte-identical to the base (the fix is the mode bit alone),
and all 40 `pack-w25-*` scripts read `100755` (the disclosed
`pack-ext-smp-concurrency-initramfs.sh` outlier is a
`pack-ext-*` name outside the measured class, another lane's
file). The review verified the evidence itself was
unaffected (`bash <script>` re-derives both sha256s); this
fix restores verbatim replay. Re-derived in
`corr_rev1_pack_script_mode_755` (index mode + base/HEAD
blob identity + sibling mode census + the sidecar's
invocation needle).

**N-1 -- the `}`-drop claim over-stated.** The impl
sidecar's TIP-DEFECT DISCLOSURE said the `d55eb9a6b` union
"dropped EVERY w25fn arm-closing `}` at BOTH census sites --
twelve unclosed `if` arms". Measured: each site carries 13
w25fn counting arms; the merge dropped 12 of 13 own-indent
`}` closers per site -- the thirteenth (last) arm's closer
is shared with the enclosing block's `}` (which survived),
so "EVERY" is loose for that arm while "twelve unclosed
`if` arms" is exact. CLOSED: append-only CORRECTIVE
ADDENDUM at the END of `w25-timerfd.cmd.txt` recording the
12-of-13 measure; the verbatim disclosure stands and the
substance (nesting residue made deeper arms unreachable -- a
real semantic break; resolve-side repair intact on tip) is
unchanged. Re-derived in
`corr_n1_w25fn_drop_claim_tightened`: the broken merge blob
still shows twelve `+= 1;` -> next-`if` adjacencies per
site with `w25fn_all` running into the block tail's prints
and closing on the enclosing `}`; on tip all thirteen arms
carry their own `}` at both sites.

**N-2 -- armed-gettime bound over-tight.** The impl pin
asserted `rem_s >= 0 && rem_s <= 59` while its own panic
text and the mechanism contract are `(0,60]` -- a valid run
can print `s=60` when the guest clock has not ticked between
the 60s arm and the adjacent gettime (over-tight by
construction; vacuous vs the committed `s=59 ns=999998535`).
CLOSED: the bound now reads `rem_s <= 60` with a
`Re-aim (corr-w25-timerfd)` supersession comment -- the
sanctioned loosening of this lane's own re-derivation
self-pin (the pin, not the evidence). The `(s,ns) != (0,0)`
open-end pin and every other gtm assert stand. Re-derived
in `corr_n2_gettime_bound_contract` (the loosened assert +
supersession comment + the carrier's gtm fields re-parsed
under the contract + the persona's 60000ms arm re-anchored).

## Finding-pin status (honest account)

Every finding's FIXED condition holds on this branch. The
review shipped no `defect_*` pins (findings-only contract),
so nothing flips a named review assertion; the corr module's
six pins assert the fixed states directly and are green at
head.

## Discipline kept

- Zero edits to the review doc's findings and zero edits to
  the impl sidecar's verbatim record -- both corrections are
  append-only (the scope guard pins zero deletions over the
  merge base on both surfaces).
- Zero `kernel/src`/`shared`/`init`/`libveridian` bytes;
  zero `vmm_smoke` bytes -- the `tools` delta is exactly the
  pack script's mode bit (blob identical at both ends), the
  `kernel/tests` delta is exactly the impl pin's
  comment+bound, this pin file, and the lib.rs admits.
- The pack script's recorded sha256 evidence chain is
  unaffected: a mode bit is not a content byte.
- US-ASCII on every authored/appended surface.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable:
  `!kernel/logs/corr-w25-timerfd/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the `r_w25_timerfd` scoped run carries the loosened
  bound green (the module's one pre-existing red,
  `stage_span_reaimed` on the superseded `limit: 4052`
  armed literal -- the integrator healed the live band to
  4053 -- is the sanctioned supersession class the review
  itself disclosed; integrator-owned, not a finding).
  Verbatim suite logs + sorted FAILED lists in
  `kernel/logs/corr-w25-timerfd/`; EXPECTED-RED
  classification in the sidecar.
- `bash tools/check-abi-freeze.sh`.
- rustfmt --edition 2021 on the authored pin file + the
  touched impl pin (lib.rs is not rustfmt-normalized at
  tip; the authored hunks follow file house style).
