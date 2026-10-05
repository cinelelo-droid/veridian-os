# corr-w25-dns-resolve -- corrective lane for rev-w25-dns-resolve

The corrective lane closing all three findings of
`docs/reviews/REVIEW-W25-DNS-RESOLVE.md` (REVISE
0c/0M/1m/2n; review merged at `d6297e9ad` onto
`wave1/integration`, merge of PR #478). Branched off
`origin/wave1/integration` tip `d6297e9ad`, so the lane base
IS the reviewed tree; PR base `wave1/integration`.

## Finding -> fix map

| Finding | Severity | Fix surface(s) | What changed |
|---|---|---|---|
| F-W25DR-REV-1 | m | `docs/tracku/W25_DNS_RESOLVE.md` :78-79 + TRACK-U `\| w25-dns-resolve \|` row | Both surfaces now describe the emitted query verbatim: `id, RD flags, QD=1 w25dr.test A IN, no additional records` -- the committed `w25dr qry=` bytes carry flags 0x0100 (RD only, AD/CD clear) and ARCOUNT=0 (the 28-byte message ends at QCLASS), exactly what the option-less packed resolv.conf makes stock glibc emit. The wire evidence was always honest; only the enumeration was invented. |
| F-W25DR-REV-2 | n | TRACK-U `\| w25-dns-resolve \|` row | The pin count reads `11 tests` -- the committed `r_w25_dns_resolve.rs` carries exactly 11 `#[test]`s (the lane doc's own `(11 tests)` was already right). |
| F-W25DR-REV-3 | n | `docs/tracku/W25_DNS_RESOLVE.md` | New "Not exercised (the resolver surface's negative space)" section enumerates the unexercised surface verbatim: AAAA/AF_UNSPEC dual-query, NXDOMAIN/NODATA negative answers, TC-bit truncation to TCP retry, retransmission/timeout, EDNS0, multiple nameservers/failover, search-list expansion (ndots default 1), CNAME chase, multi-answer records, and the getaddrinfo hint variants (no-hints, AF_UNSPEC, non-numeric service, AI_ADDRCONFIG). |

## Scope + re-derivation

* The lane delta is confined to the declared surfaces: the
  lane doc, the TRACK-U `| w25-dns-resolve |` row, the
  TRACK-U `| corr-w25-dns-resolve |` END row, the
  append-only review addendum, the lib.rs x3 admits, the
  `.gitignore` negations, this doc, the corr pin, the corr
  sidecar, and corr gate logs. The impl sidecar
  `w25-dns-resolve.cmd.txt` needed no correction -- the
  review itself called its "id 93c5, RD flags, QDCOUNT 1"
  enumeration honest.
* ZERO `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- every fix lands on a record
  surface, so no emitted byte changed and the carrier was
  not re-run (the committed log's sha256 is re-asserted
  in-pin).
* The frozen review pin file
  `kernel/tests/r01a-host/src/r_rev_w25_dns_resolve.rs`, the
  impl pin `r_w25_dns_resolve.rs`, and the review doc's
  findings section are byte-identical -- the impl pin never
  needled the falsified enumeration text (grep-verified),
  so no impl-pin re-aims were owed; the three
  `defect_*_w25dr_rev*` assertions are untouched and flip
  green on their own re-derivations.
* `r_corr_w25_dns_resolve.rs` carries per-finding
  behavioral re-derivations: the committed `w25dr qry=`
  bytes re-decoded field-by-field (id 0x93c5, flags 0x0100,
  QD=1/AN=0/NS=0/AR=0, qname `w25dr.test`, QTYPE A, QCLASS
  IN, 28 bytes) plus the packed resolv.conf re-derived
  option-less; the row's every `<N> tests` claim matched
  against the committed `#[test]` count; the
  negative-space section's member needles; the
  emit-after-check census property re-derived on the merged
  leg + persona (dr_q inside the well-formed+is_w25 gates,
  dr_a/dr_o inside their staged branches, ok_* fields inside
  their success branches, the teardown census recounting
  the verbatim prints); the carrier evidence re-asserted
  untouched by sha256; plus `corr_defect_pins_verbatim`,
  `corr_scope_records_and_declared_surfaces_only`, and
  `corr_bookkeeping`.
* The append-only `## Corrective addendum
  (corr-w25-dns-resolve)` in the review doc records all
  three CLOSED and names the defect pins; the findings
  section is untouched.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head; the FAILED diff on the merged head heals
  the three own defect flips (+5 upstream-window heals the
  self-union absorbed; 13 head-only reds all
  integrator-owned classes; any base-carried drift stays
  red at both ends, listed not fixed).
* `bash tools/check-abi-freeze.sh`
* FEATURED union ELF stage_span re-measure (vmm_smoke
  untouched in the lane delta -- rebuilt byte-identical):
  `RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start
  -C link-arg=-z -C link-arg=max-page-size=4096 -C
  relocation-model=static -C code-model=small -C
  link-arg=-static -C link-arg=--no-dynamic-linker" cargo
  build -p vmm_smoke --target x86_64-unknown-none --release
  --features w22-virtio-console` + `readelf -lW`
  per-segment page-span; rebuilt byte-identical base-vs-head
  (sha256 dd16fd28... -- zero emitted-byte delta). Fresh
  measure: 142 PT_LOAD pages (0x75000->117 + 0xddf8->14 +
  0xa970->11), demand 159 = 142+16+DDENV -- ONE PAGE over
  the then-recorded `limit: 4046` (demand 158, band
  3888..4046) at this lane's base `d6297e9ad`. The
  overshoot exists identically at base: vmm_smoke + every
  build input (Cargo.toml/lock, agent.ld,
  rust-toolchain.toml pin nightly-2026-09-02, all dep
  crates) is byte-identical since the 141-page record --
  pre-existing union-tip under-provisioning, INTEGRATOR-OWNED.
  The integrator re-derived the identical measure
  (142 PT_LOAD 117+14+11, demand 159) and healed it at
  `9efdc3137` (`limit: 4046 -> 4047`, rev-rlimit F-1) before
  this lane's self-union -- recorded as superseded, no lane
  re-aim owed.
* `rustfmt --edition 2021` on `r_corr_w25_dns_resolve.rs`
* US-ASCII sweep on every authored surface (`--` not the
  em-dash, `section-` not the section sign).

Verbatim tails + the EXPECTED-RED bookkeeping live in
`kernel/logs/solo-integration/corr-w25-dns-resolve.cmd.txt`;
gate logs land under `kernel/logs/corr-w25-dns-resolve/`.

CI note: tcg-boot-smoke systemic billing red, identical on
merged siblings.
