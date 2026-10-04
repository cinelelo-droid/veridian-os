# CORR-W25 TCP-LISTEN -- corrective leg

Lane `corr-w25-tcp-listen` (corr/w25-tcp-listen off
origin/wave1/integration @63ca659c1, the tip carrying the
review's merge) closing the five findings of the hostile
review `rev-w25-tcp-listen`
(`docs/reviews/REVIEW-W25-TCP-LISTEN.md`, verdict SOUND --
0c/0M/1m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Zero `kernel/src`/`shared`/`init`/`libveridian`
bytes; the `vmm_smoke` delta is exactly the two print-label
corrections in `vmm_smoke/src/linux_leg.rs`; the `tools`
delta is exactly the w25tl persona block in
`tools/linux-guest/src/net-init.c`.

No corrective carrier re-run is owed: F-REV-1 and F-REV-5
are print-label corrections on marker sites (the segments
the wire stages and the seq edges it computes are
unchanged), F-REV-3 alters only the persona's verification
strictness (the request the wire stages is the same 39-byte
literal; the verdict gets stricter, not different bytes),
and F-REV-2/F-REV-4 are claim-text. The committed carrier
(`kernel/logs/w25-tcp-listen/
carrier-release.host-smp1-m768.log`) stays the runtime
evidence under the frozen pins, and each fix's obligation
is re-derived host-side by
`r_corr_w25_tcp_listen.rs` (the wire's hardcoded ephemeral
sport re-read, the 18-field census re-parsed off the
carrier, the staged request literal's byte count
recomputed, the FIN arm's fold arithmetic re-read).

## Finding -> fix map

**F-W25TL-REV-1 (m) -- the synack marker's port field was
mislabeled.** `w25tl synack seq=0xa3c36b2d ack=0x77251001
dport=8025` printed `lst_lport` -- the SYN|ACK's SOURCE
port -- labeled `dport`; the observed segment's real
destination port is the wire's ephemeral 8425, and the
sibling `w25tl syn ... dport=8025` line is correct (the
wire's SYN really dials :8025), so one `dport=` label named
opposite-direction fields across the pair. CLOSED in
`vmm_smoke/src/linux_leg.rs`: the synack print block names
the field `sport=` (the bound listener's own port -- an
honest name for the value it prints), operand unchanged.
The wire SYN's `dport=` label stays -- that read IS a
destination port. Re-derived in
`corr_rev1_synack_label_honest` (the builder's hardcoded
`W25TL_EPH = 8425` sport re-read, the corrected print
window re-checked `sport=`-present/`dport=`-absent, the
sibling SYN marker's `dport=` kept, the committed carrier's
old line re-read as frozen evidence).

**F-W25TL-REV-2 (n) -- the census quote dropped a field and
paraphrased operators.** The lane doc's "the `w25tl done:`
line reads" quote dropped `ldp=0` -- the 18th census
field, the duplicate arm's own counter, an arm the doc
itself names -- and rewrote `=` to `>=` on drx/aks/pak.
CLOSED in `docs/tracku/W25_TCP_LISTEN.md`: the quote now
names all 18 fields verbatim (`lcn=1 knk=1 syn=1 sya=1
est=1 rqs=1 drx=1 rby=28 aks=1 pak=1 fin=1 fna=1 cls=1
rok=1 lux=0 lrs=0 lck=0 ldp=0`). The TRACK-U impl row's
ledger claim -- the same defect class on a sibling surface
-- was corrected to the same verbatim read. Re-derived in
`corr_rev2_census_quote_verbatim` (the carrier's final
census re-parsed field-by-field, the doc quote re-read in
flat form -- `ldp=0` present, `>=` absent -- the impl row
re-read the same way).

**F-W25TL-REV-3 (n) -- the request check was a 10-byte
prefix.** The persona's `req ok` verdict was
`rcv >= 10 && memcmp(rb, "GET /w25tl", 10) == 0` -- the
first 10 of the 39 staged request bytes; the trailing 29
(` HTTP/1.0\r\nHost: veridian\r\n\r\n`) crossed unverified,
asymmetric with the response direction's byte-exact `rok`.
CLOSED in `tools/linux-guest/src/net-init.c`: the verdict
is `rcv == 39 && memcmp(rb, "GET /w25tl HTTP/1.0\r\nHost:
veridian\r\n\r\n", 39) == 0` -- the complete request
literal, byte-exact both directions. Re-derived in
`corr_rev3_req_byte_exact` (the wire's `W25TL_REQ` constant
re-read and its 39-byte length recomputed, the carrier's
`n=39` surfaces re-read, the persona's compare block
re-checked for the full literal + the 39 bound, the
prefix-only shape verified gone).

**F-W25TL-REV-4 (n) -- the ledger row's byte count was
stale.** The TRACK-U `| w25-tcp-listen |` row claimed "the
37-byte request arrives"; the request is 39 bytes on every
surface (the `W25TL_REQ` literal is 39, `w25tl req n=39
staged`, `recv rc=39`, `req ok=1 n=39`). CLOSED in
`TRACK-U-NATIVE-USERLAND.md`: the impl row now says the
39-byte request arrives; the stale literal is absent from
the whole ledger. Re-derived in
`corr_rev4_tracker_39_bytes` (the literal's length
recomputed, the carrier's 39-surfaces re-read, the row and
the whole ledger re-checked).

**F-W25TL-REV-5 (n) -- the data-riding FIN marker printed
the segment start.** The data-riding-FIN arm's `w25tl fin
seq=` print emitted the segment's START `seq`, not the
FIN's sequence edge `seq + plen` -- a latent mislabel on
the path this run did not take (the bare-FIN arm printed
`seq=0xa3c36b4a`, correct there because `plen == 0`).
CLOSED in `vmm_smoke/src/linux_leg.rs`: the data arm's
operand is `seq.wrapping_add(plen as u32)` -- the FIN's own
sequence edge, the same edge `lst_gnxt` already folds in
via `plen` + the FIN flag. The bare-FIN arm keeps `seq`
(plen == 0 makes seq the edge). Re-derived in
`corr_rev5_fin_edge_aware` (the arm bounds re-anchored, the
edge-aware operand re-read, the bare-FIN operand verified
kept).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_tcp_listen.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The five defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; `vmm_smoke/src` delta is exactly
  `linux_leg.rs`; `tools` delta is exactly
  `tools/linux-guest/src/net-init.c` (the w25tl persona).
- No corrective carrier re-run owed -- the corrected code
  emits identical bytes on every path the committed run
  exercised (the synack `sport=` field and the data-FIN
  edge operand differ only in what a future run would
  print; the bare-FIN arm this run took is untouched).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable: `!kernel/logs/corr-w25-tcp-listen/
  **/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25tl_rev{1..5}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-tcp-listen/`.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the leg edits
  compile clean.
- Persona compile gate: `gcc -static -O2` on
  `tools/linux-guest/src/net-init.c` -- clean.
- `bash tools/check-abi-freeze.sh` -- FAIL `lost marker:
  ee1cbf3a`, PRE-EXISTING and base-identical (audit-30's
  deaf14cb5 healed the stray `||||||| ee1cbf3a` row out of
  ABI-FREEZE-1.0.md section-13 but the manifest was never
  re-baked; the gated regen refuses absent a naming
  section-13 amendment). Integrator-owned, listed not
  chased -- the same classification every lane since
  audit-30 records.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The five defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses,
  `successor_admits`-class last-row/last-mod pins on other
  lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`
  and `r_w24_http_complete`-class hard last-decl asserts)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading
  this lane's vmm_smoke/tools/docs/TRACK-U/lib.rs/
  kernel-tests edits as a touch inside their frozen scopes
  (`zero_(unowned)_production_bytes` /
  `review_bookkeeping` / `lane_scope_is_evidence_only`
  classes) -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
- The frozen review doc's own defect re-anchors and the
  impl pin's `linux_leg.rs` machinery needles read the
  corrected source: the synack arm, the `lst_lport` operand,
  the two `w25tl fin seq=` sites, the `W25TL_REQ` literal,
  and the dup arm are all re-anchored still-present by the
  defect pins' own re-anchor halves, so no frozen pin goes
  stale from the fixes.
