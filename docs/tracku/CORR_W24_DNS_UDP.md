# CORR-W24 DNS-UDP -- corrective leg

Lane `corr-w24-dns-udp` (corr/w24-dns-udp off
origin/wave1/integration @b792a4ea5, the tip carrying the
review's merge) closing the three findings of the hostile
review `rev-w24-dns-udp`
(`docs/reviews/REVIEW-W24-DNS-UDP.md`, verdict SOUND --
0c/0M/0m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs`) and zero
edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes. All
three findings are n-class record defects. Zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/`vmm_smoke`
bytes.

No corrective carrier re-run is owed: the fixes change
ledger/doc/comment bytes only -- no emitted line changes, so
the committed carrier
`kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log`
(sha256
`0f0e686f29b2879df789a084dd444fd1942452e792c9950fc68b3bcc6fb23dab`,
345,513 lines) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w24_dns_udp.rs`: the 29-byte query length re-derived
off the committed C array + the carrier's tx mark + the
`qry=` hex dump, the arm's qtype-only gate re-read off
`vmm_smoke/src/linux_leg.rs`, the END-decl convention
re-derived off the neighboring decl blocks, and the
corrected surfaces re-read.

## Finding -> fix map

**F-W24DNS-REV-1 (n) -- the TRACK-U row falsified the query
length.** `TRACK-U-NATIVE-USERLAND.md`'s `| w24-dns-udp |`
row claimed the persona sends "the composed 33-byte query".
The query is 29 bytes on every surface: the committed C
array in `net-init.c` is 29 bytes (12-byte header + `0x06
"w24dns"` + `0x04 "test"` + root `0x00` + QTYPE + QCLASS),
the carrier's tx mark reads `len=29 rc=29`, the `qry=` hex
dump is 58 hex chars = 29 bytes, and the lane doc's own
wording is "29-byte". The row now reads "the composed
29-byte query" (this row is the impl lane's ledger cell --
corrected honestly; the rev row keeps its verbatim defect
quote). Re-derived in `corr_rev1_tracku_query_len_fixed`
(the array needles + the `len=29 rc=29` mark + the 58-hex
`qry=` width re-asserted off the committed surfaces, then
the row re-read: `29-byte` present, `33-byte` gone).

**F-W24DNS-REV-2 (n) -- the QCLASS bound was unnamed.** The
`end_tx_frame` DNS arm's answer gate keys on `qtype == 1`
alone; the question's QCLASS field is never parsed, so a
QTYPE=A QCLASS!=IN question receives a response whose echoed
question carries the non-IN class while its answer RR
asserts CLASS IN -- an internally inconsistent answer to a
question class the wire does not serve. Latent (the persona
only sends IN; no exercised claim depends on it). The
finding is fix-agnostic -- name the bound or gate
`qclass == 1` -- and the narrowest fix wins: the lane doc's
"Bounds named honestly" section now names it ("the answer
gate keys on QTYPE alone -- QCLASS is never parsed, so a
question of any class receives the same answer set: a
QTYPE=A QCLASS!=IN question still gets the CLASS-IN A
answer (the wire serves the IN class only)"). The arm code
carries zero edited bytes. Re-derived in
`corr_rev2_qclass_bound_named` (the `let answer = qtype ==
1;` gate re-read unchanged and `qclass` confirmed absent
from the leg, then the doc surface re-read).

**F-W24DNS-REV-3 (n) -- the END-decl comment pair was
truncated.** lib.rs's decl block for `pub mod
r_w24_dns_udp;` missed the `// Decl at END -- every prior
END-reaching reader carries the` lead (its `//
successor_admits hatch.` tail dangled) and the `/* Re-aim
(w24-dns-udp):` opener never got its `// this lane's END
decl */` closer -- the pair every sibling decl carries.
The block now reads the full template verbatim:

```
// Decl at END -- every prior END-reaching reader carries the
// successor_admits hatch. /* Re-aim (w24-dns-udp):
// this lane's END decl */
pub mod r_w24_dns_udp;
```

Re-derived in `corr_rev3_end_decl_pair_restored` (the pair
re-derived off the two neighboring decl windows --
`r_corr_w24_hvc0_input` and `r_rev_w24_dns_udp` carry the
same halves -- then the w24-dns-udp window asserted for the
verbatim lines).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_dns_udp.rs` and zero edits to the review doc's
  findings -- the corrective addendum is append-only (the
  review's own marked fix-plan section stays verbatim above
  it).
- The three defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only touches
  outside lane bookkeeping are the TRACK-U row's 33->29
  record correction, the lane doc's Bounds bullet, and the
  lib.rs decl-block comment restore.
- The mechanism was never in doubt -- the review is SOUND;
  this lane corrects the record, not the machinery.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations for the gate-log dir
  `kernel/logs/corr-w24-dns-udp/` (paired base/head
  FAILED-name lists + suite diff).

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24dns_rev{1,2,3}` flip green on the
  committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  build-only; the arm is untouched.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The three defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
