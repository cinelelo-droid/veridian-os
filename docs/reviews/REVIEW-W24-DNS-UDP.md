# REVIEW: w24-dns-udp (rev-w24-dns-udp)

Hostile independent review of `feat/w24-dns-udp` (impl tip
`a6af70dbfd720aafb3ad3044ebbb6ca8e5409422`, merged into
`wave1/integration` at `2a0ed7ed4d468977fd451c4f3531c22381f2b196`;
impl's own base = branch point
`d0041fc3bc2f693c22d51bb311be621330860f89`; PR #360). Lane doc
`docs/tracku/W24_DNS_UDP.md`; impl sidecar
`kernel/logs/solo-integration/w24-dns-udp.cmd.txt`; canonical
evidence
`kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log`
(sha256 `0f0e686f29b2879df789a084dd444fd1942452e792c9950fc68b3bcc6fb23dab`,
345,513 lines / 23,254,074 bytes -- all three match the committed
`.cmd.txt` `iter1_log_sha256` + `iter1_terminal_marker=observed`
and the impl sidecar's records).

Basis: this lane re-derives every claim from committed bytes and
the canonical log only -- never from the lane doc's own say-so.
Evidence slices in `kernel/logs/rev-w24-dns-udp/`; host pins
`kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs`. Read-only vs
production: zero kernel/src/shared/init/vmm_smoke/tools bytes
authored by this lane; zero edits to impl pins/doc/sidecar/row.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 3 notes

Every load-bearing claim re-derives byte-exact from the committed
carrier: the query is a real RFC 1035 DNS message (29 bytes on the
wire, ID 0x2407, `w24dns.test`, QTYPE A); the wire's new
proto-17/dport-53 arm validates the UDP checksum fold
(pseudo-header proto 17, accept path exercised -- the query's
checksum is nonzero) and emits a spec-valid response that this
review recomposed byte-for-byte and matched against the guest's
own `rrh=` hex verbatim; the guest's parse is a real gate (ID echo
+ QR + RCODE-0 + ANCOUNT >= 1 before `ok=1`, name walks over the
0xC0 pointer, TYPE/CLASS/RDLENGTH checks) not a print; and the
census is exact to the byte. The three findings are ledger /
doc-wording defects only (n-class), pinned expected-red for a
corr lane.

### Claim 1 -- the exchange is verbatim on the wire -- VERIFIED

* The wire's own decode fires once: `[vmm_smoke] w24 dns qry
  id=0x2407 sport=46028 qtype=1 name=w24dns.test` (:288288),
  immediately followed by `[vmm_smoke] w24 dns ans staged`
  (:288289) -- one query parsed, one answer staged on the `pend`
  door every sibling service rides.
* The guest's send mark follows (batched serial drain -- the
  guest's UART prints land ~2000 lines after the wire's own, the
  documented ordering reality of this carrier): `w24 dns tx
  name=w24dns.test id=0x2407 len=29 rc=29 errno=0` (:290195),
  then its own wire bytes `w24 dns
  qry=24070100000100000000000006773234646e7304746573740000010001`
  (:292418) -- 29 bytes verbatim.
* The response arrives on the guest's datagram socket: `w24 dns
  rx len=45 id=0x2407 flags=0x8580 qd=1 an=1` (:294157), the
  verbatim response head `w24 dns rrh=240785800001000100000000067
  73234646e7304746573740000010001c00c000100010000003c00040a000242`
  (:297161), `w24 dns resolved=10.0.2.66 ttl=60` (:298482),
  `w24 dns done ok=1` (:299418) -- all between `w24 done`
  (:288264) and `w19 netinit park` (:300321), inside the
  claim's stated window.
* Wire ordering is honest: the wire's `qry` precedes its `ans
  staged`, which precedes the guest's `rx`, which precedes
  `done` -- the only cross-stream ordering that means anything
  on this carrier.

### Claim 2 -- the response is spec-valid DNS -- VERIFIED

Decoded from the `rrh=` hex (45 bytes) and independently
recomposed by this review's own port of `w24_dns_pkt` --
byte-for-byte identical:

* Header: ID `0x2407` echoed verbatim; flags `0x8580` = QR | AA |
  RD (echoed) | RA, RCODE 0; QDCOUNT=1 (one question echoed --
  the arm serves one question per query, a named bound);
  ANCOUNT=1; NS=AR=0.
* Question section: bytes 12..29 of the response equal bytes
  12..29 of the query exactly -- the question is echoed
  verbatim, not re-synthesized.
* Answer: NAME `0xC00C` (compression pointer to offset 12 --
  the QNAME), TYPE 1 (A), CLASS 1 (IN), TTL `0x0000003c` = 60,
  RDLENGTH 4, RDATA `0a 00 02 42` = 10.0.2.66 -- exactly
  `W24_DNS_ADDR`. RFC 1035 4.1.4 form: compressed name, full RR
  tail.
* `w24_dns_pkt` composes all of it: ID copied from the query,
  `flags = 0x8480 | (query RD)`, QDCOUNT 1, ANCOUNT gated on
  `answer`, question `memcpy` of the wire-parsed question span,
  answer emitted only when `answer` (QTYPE A). The emitted
  IPv4+UDP headers are re-summed (`w21_cksum` on the IP header,
  `w24_udp_cksum` on the datagram); the emitted frame is 87
  bytes (14 eth + 20 IP + 8 UDP + 45 DNS).

### Claim 3 -- the checksum fold really validates -- VERIFIED

* `w24_udp_cksum` (`vmm_smoke/src/linux_leg.rs` :5832) builds the
  RFC 768 pseudo-header (`ph[9] = 17`, proto UDP; length = the
  datagram's UDP length field) and folds as `!sum(ph) + !sum(dg)`
  -- mathematically the one's-complement checksum over
  pseudo-header + datagram (folded sum of negated parts equals
  the negated folded sum; verified by this review's own port).
* Accept path really exercised: `csum != 0 &&
  w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0 ->
  dns_k`. The guest's query carries a nonzero checksum (Linux
  always emits one for IPv4 UDP; recomputed = `0x1492`), so the
  `csum != 0` branch gate and the fold both ran. Zero `w24 dns
  ckbad` prints in the log.
* The emitted response's checksum validates end-to-end: this
  review recomposed the datagram (sport 53, dport 46028, ulen
  53, the composed `0xff23` field, payload = the `rrh` bytes)
  and the receiver-side fold over pseudo-header + datagram
  comes out 0 -- a correct checksum by RFC 768 definition.
* The strongest independent check: the guest's rx is `len=45` --
  the real Linux UDP stack delivered the datagram to the
  datagram socket. `NET_FEATURES` in `virtio/net.rs` negotiates
  only MAC|STATUS (no csum offload), so the kernel computed and
  accepted the checksum in software; a bad checksum would have
  been silently dropped before the recv.

### Claim 4 -- the guest's parse verifies, not just prints -- VERIFIED

* Gate before `ok=1` (`net-init.c` :1212): `rx >= 12 &&
  rb[0] == 0x24 && rb[1] == 0x07 && (fl & 0x8000) &&
  (fl & 0xf) == 0 && an >= 1` -- ID echo, QR set, RCODE 0,
  ANCOUNT nonzero, all required.
* Question skip: `dns_name_end` walks each of `qd` questions
  (labels < 0x40 to a 0 byte, or a 0xC0 pointer ending the
  field) and fails the parse on a negative walk.
* RR gate: answer-name walk, then `p + 10 <= rx` before the
  fixed fields, `ty == 1 && cl == 1 && rl == 4 &&
  p + 4 <= rx` before reading RDATA; `resolved=` prints only
  inside that gate, and `done ok=%d` prints the gated flag.
* The `qry=` / `rrh=` hex prints are supplementary evidence
  (they are the verbatim wire bytes this review decodes); the
  verification is in the gate chain, not the prints.

### Claim 5 -- census honest; the :53-only bound honestly named -- VERIFIED

* Teardown census (:345497): `dnq=1 dna=1 dno=0 dnb=0 dnk=0`
  exactly -- dnq counts well-formed queries (one `w24 dns qry`
  print, one parse); dna counts staged A answers (one `ans
  staged`); dno/dnb/dnk are all 0 and the log carries zero
  `w24 dns nil staged` / `w24 dns badq` / `w24 dns ckbad`
  prints. `serr=0 nrst=0 pdr=0` -- the staged answer found a
  pend slot.
* The arm's own bound: `dport == W24_DNS_PORT` gates DNS parse
  -- the doc names it twice (":53 only", "a UDP datagram to any
  other port is still not DNS"). The persona's pre-existing :9
  UDP send probes stayed silent and uncounted, consistent with
  the named bound.
* `dns_q` counts observed well-formed queries even when `pend`
  is full -- `pend_drop` covers the dropped-stage case; the
  census names it "queries parsed", not "answers delivered" --
  honest.

## Findings

* **F-W24DNS-REV-1 (n)** -- TRACK-U's `| w24-dns-udp |` row
  claims the persona sends "the composed 33-byte query". The
  query is 29 bytes on every surface: the committed C array is
  29 bytes, the log's tx mark reads `len=29 rc=29`, the `qry=`
  hex dump is 58 hex chars = 29 bytes, and the lane's own doc +
  sidecar say "29-byte" everywhere. FIXED: the row names the
  true 29-byte length.
* **F-W24DNS-REV-2 (n)** -- the arm never parses QCLASS: the
  answer gate keys on `qtype == 1` alone, so a QTYPE=A
  QCLASS!=IN question receives a response whose question
  section echoes the non-IN class while its answer RR asserts
  CLASS IN -- an internally inconsistent answer to a question
  class the wire does not serve. Latent (the persona only sends
  IN; no exercised claim depends on it), but the bound is
  unnamed anywhere. FIXED (fix-agnostic): the lane doc names
  the class bound, or the arm requires QCLASS IN on the
  A-answer path.
* **F-W24DNS-REV-3 (n)** -- the lib.rs END-decl comment block
  for `pub mod r_w24_dns_udp;` is truncated vs the convention
  every sibling decl carries: the `// Decl at END -- every
  prior END-reaching reader carries the` lead line is missing
  (its `// successor_admits hatch.` tail dangles), and the
  `/* Re-aim (w24-dns-udp):` opener never gets its `// this
  lane's END decl */` closer. FIXED: the decl block carries
  the full template pair.

## Checked and waived

* `qend <= 198` vs the 214 that would fit the 256-byte wire
  shape: conservative bound inside the named bound -- waived.
* QDCOUNT echoed as 1 for a multi-question query: the arm
  serves one question per query; the doc names "multi-question
  messages out of scope" -- the response shape matches the
  declared service.
* The guest does not verify the echoed question bytes or the
  answer NAME pointer target: the doc claims only "skips the
  question section" and "parses the first RR's
  TYPE/CLASS/RDLENGTH/RDATA" -- verified as claimed.
* `w24 dns qry=` is the guest's self-printed hex of its own
  composed buffer, not the wire's view; the receipt evidence is
  the wire's parsed `qry id=` line. Both carry the same fields;
  nothing leans on the self-print for correctness.
* `timestamp_start == timestamp_end` in the `.cmd.txt` is the
  runner artifact (`tools/run-w3-linux-guest-r2.sh` echoes the
  start stamp post-iteration); same shape in committed sibling
  records.
* The wire-wide inbound doctrine -- no IP-header checksum
  validation, no fragment handling, no eth-dst check -- is the
  inherited shape every sibling arm shares (w21 ARP/ICMP, w23
  TCP, w24 HTTP); not a w24-dns-udp lane defect.
* `rxf`/`rxb` are wire-global counters including all prior
  traffic; the DNS contribution (87 bytes) is inside them, not
  claimed separately.
* The early `w15net done:` census (:33536, dnq=0) is the
  mid-boot census pair; the pins take `.last()` = teardown --
  consistent, no double count.
* `dnq` counts the query before the stage can drop; `pdr` /
  `pend_drop` covers the overflow class -- no inflation.
* GitHub Actions billing-block epoch: all remote checks fail
  ~2-3s at the platform; the lane's verification is its local
  gates, same as every sibling in this epoch.
* Sibling census/literal drift across earlier lanes (the base
  reds, including `r_rev_w24_http_fetch`'s bounded-window pin
  moved past offset 12000 by this lane's ~8KB DNS block) is
  integrator-owned and listed, not chased.

## Defect pins

Expected-red until corr; each asserts the FIXED state:

* `defect_n_w24dns_rev1_tracku_query_len` -- the TRACK-U
  `| w24-dns-udp |` row no longer claims a 33-byte query (the
  true length is 29 bytes).
* `defect_n_w24dns_rev2_qclass_bound` -- the class bound is
  named (doc names it or the arm requires QCLASS IN for the
  A-answer path).
* `defect_n_w24dns_rev3_end_decl_pair` -- the w24-dns-udp
  END-decl comment block carries the full convention pair
  (`// Decl at END --` lead + `// this lane's END decl */`
  closer).

## This lane's pins

Green re-derivation: carrier identity (sha256 + line/byte count
vs `.cmd.txt`/sidecar); query bytes decoded from the `qry=` hex
as a real RFC 1035 message and matched to the committed C
array; response decoded from the `rrh=` hex and recomposed
byte-for-byte by a test-local port of `w24_dns_pkt`; the
checksum fold proven both directions by a test-local
`w24_udp_cksum` port (emitted datagram receiver-folds to 0;
query datagram folds to 0 with a nonzero field, so the accept
path ran; `rx len=45` proves the real stack delivered); the
arm's gate ordering and census fields verified in source;
guest verify-gate needles; pend-staging shared door; impl and
rev scope diffs; docs/sidecar/TRACK-U records; rev bookkeeping
(doc, evidence dir, TRACK-U row, lib.rs x3, .gitignore,
US-ASCII). Plus the 3 `defect_n_w24dns_*` pins above.

## Corrective addendum (corr-w24-dns-udp)

Corr flips exactly the three defect pins green:

1. TRACK-U `| w24-dns-udp |` row: "the composed 33-byte query"
   -> the true 29-byte naming (the byte array's own size).
2. F-W24DNS-REV-2 fix-agnostic: either name the bound in
   `docs/tracku/W24_DNS_UDP.md` (the arm answers by QTYPE
   alone; any question class receives the same answer set), or
   gate `qclass == 1` inside the arm for the A-answer path.
3. lib.rs: restore the truncated END-decl comment pair for
   `pub mod r_w24_dns_udp;` (`// Decl at END -- every prior
   END-reaching reader carries the` lead + `// this lane's END
   decl */` closer), the shape every sibling decl carries.

No production semantics change is required to go green for F-1
and F-3; F-2 accepts either the doc naming or the arm gating.

## Corrective addendum (corr-w24-dns-udp)

All three findings are addressed on `corr/w24-dns-udp`
(branched off the `wave1/integration` tip carrying this
review's merge, `b792a4ea5`). Finding text and the marked
fix-plan section above are unchanged; the rows name where
each correction landed. All three are record corrections --
the mechanism was never in doubt (the verdict is SOUND).
Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
`vmm_smoke` bytes; the frozen review pin file carries zero
bytes in the lane delta. No corrective carrier re-run is
owed: the fixes change ledger/doc/comment bytes only -- no
emitted line changes, so the committed carrier stays the
runtime evidence under the frozen pins, and each fix's
obligation is re-derived host-side by
`r_corr_w24_dns_udp.rs` (the 29-byte length re-derived off
the committed C array + tx mark + `qry=` dump, the arm's
qtype-only gate re-read off `linux_leg.rs`, the END-decl
convention re-derived off the neighboring decl blocks, and
the corrected surfaces re-read).

| id | status | closure |
| --- | --- | --- |
| F-W24DNS-REV-1 | CLOSED | `TRACK-U-NATIVE-USERLAND.md`'s `| w24-dns-udp |` row no longer claims "the composed 33-byte query" -- it now reads "the composed 29-byte query", matching the committed C array, the `len=29 rc=29` tx mark, and the 58-hex `qry=` dump. Re-derived in `corr_rev1_tracku_query_len_fixed` (the array needles + tx mark + `qry=` width re-asserted, then the row re-read with `33-byte` gone). |
| F-W24DNS-REV-2 | CLOSED | The class bound is named: `docs/tracku/W24_DNS_UDP.md`'s "Bounds named honestly" section now states the arm answers by QTYPE alone -- QCLASS is never parsed, so a question of any class (a QTYPE=A QCLASS!=IN question included) receives the same CLASS-IN answer set; the wire serves the IN class only. The arm code is unchanged (the fix-agnostic closure the finding allows). Re-derived in `corr_rev2_qclass_bound_named` (the `qtype == 1` gate re-read unchanged, `qclass` absent from the leg, then the doc surface re-read). |
| F-W24DNS-REV-3 | CLOSED | lib.rs's `pub mod r_w24_dns_udp;` decl block carries the full convention pair again -- the `// Decl at END -- every prior END-reaching reader carries the` lead restored ahead of the `// successor_admits hatch. /* Re-aim (w24-dns-udp):` line, and the `// this lane's END decl */` closer restored between it and the decl. Re-derived in `corr_rev3_end_decl_pair_restored` (the pair re-derived off the `r_corr_w24_hvc0_input` and `r_rev_w24_dns_udp` decl windows, then the impl window asserted verbatim). |

Defect pins: `defect_n_w24dns_rev1_tracku_query_len`,
`defect_n_w24dns_rev2_qclass_bound`, and
`defect_n_w24dns_rev3_end_decl_pair` assert the corrected
states and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs`.
