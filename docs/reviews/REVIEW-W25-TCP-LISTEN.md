# REVIEW: w25-tcp-listen -- hostile independent re-derivation

Lane `rev-w25-tcp-listen` (branch `rev/w25-tcp-listen`).
Subject: `w25-tcp-listen` merged on `wave1/integration` at
`0776ed580` (merge parents `d826473ef`/`6efd2f13e`; the impl lane
branched off `79976ee71`), integrator heals through
`03d6a56a6` -- bookkeeping-only (`TRACK-U-NATIVE-USERLAND.md` +
`lib.rs`). Doc `docs/tracku/W25_TCP_LISTEN.md`; evidence under
`kernel/logs/w25-tcp-listen/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`c1f6e8c9cfa061fc85cbfd8f43a9092deb9d7d1e3a741c1dfbe5e150ba7dc591`,
464,617 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`, `iter1_terminal_marker=observed`,
`exit_status=0`, `marker_misses=0`). Impl pin
`kernel/tests/r01a-host/src/r_w25_tcp_listen.rs` (10 tests).
Impl production delta (merge first-parent diff
`d826473ef..0776ed580`): `vmm_smoke/src/linux_leg.rs`,
`init/src/loader.rs` (stage_span re-aim only),
`tools/linux-guest/src/net-init.c` -- zero
`kernel/src`/`shared`/`libveridian` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes
and the merged `vmm_smoke`/persona sources. Every logged line
quoted here was extracted verbatim from the committed carrier;
every sequence number was reparsed from the marker fields and
the protocol edges recomputed, not trusted from the prints.

## VERDICT: SOUND -- 0 critical / 0 major / 1 minor / 4 notes

Every substantive claim re-derives byte-exact from the
committed carrier. The rendezvous is genuinely
answer-on-demand: the lane's only SYN build site sits inside
the UDP-knock arm (`dport == W25TL_KNOCK`, payload magic
`W25TL` + bound port BE16, checksum-gated), and the carrier's
causal order holds -- `bind rc=0` :387748, `listen rc=0`
:388685, `knock lport=8025 conn=1` :388698, `syn seq=
0x77251000 dport=8025 staged` :388699. The handshake
arithmetic recomputes end to end: wire ISN `0x77251000` =
`W25TL_ISN + 1<<12`; the guest's SYN|ACK `seq=0xa3c36b2d
ack=0x77251001` acks exactly ISN+1 and carries a guest-chosen
ISN outside the wire's `0x7725` family; the completing ACK
the wire stages rides both edges (`seq=0x77251001
ack=0xa3c36b2e`); the 39-byte request is staged; the
28-byte response drains at the guest's first data edge
(`rx n=28 seq=0xa3c36b2e` = gISN+1); the guest's bare FIN
lands at `0xa3c36b4a` = gISN+29; `closed rok=1` is a
byte-exact verdict (`rbuf[..rlen] == W25TL_RESP`).

The claim's load-bearing half -- that the GUEST's real TCP
stack ran syn-recv/backlog/accept-queue, not the wire model --
survives three independent provenance checks: (1) the
`synack` marker carries no `staged` while every wire-emitted
segment prints it (observation, not staging); (2)
`w25tl_tcp_seg`, the lane's only wire-side TCP builder,
hardcodes `sport = W25TL_EPH` (8425) -- no wire path can emit
a `sport=8025` segment, so the observed SYN|ACK cannot be
model-fabricated; (3) `end_tx_frame` parses only completed
guest TX chains off the virtio ring (`w12_service` ->
`dev.service_tx`), and the synack arm LEARNS
`lst_gnxt = seq + 1` -- the guest's seq is read, not assumed.
The guest-side ledger is real fs state: `accept fd=5 err=0
peer=10.0.2.2:8425`, the mid-session `/proc/net/tcp` dump
carries the `st 0A` LISTEN row `00000000:1F59` and the
child's `st 01` ESTABLISHED row `0F02000A:1F59
0202000A:20E9` with `rx_queue 0x27` = the 39-byte request
still buffered pre-recv -- and `Tcp:PassiveOpens` delta=1
(proof of INBOUND direction: the guest was the passive
opener). The 18-field census lands verbatim
(`lcn=1 knk=1 syn=1 sya=1 est=1 rqs=1 drx=1 rby=28 aks=1
pak=1 fin=1 fna=1 cls=1 rok=1 lux=0 lrs=0 lck=0 ldp=0`) and
the served-side w15net ledger is unregressed (`tsy=2 sya=2
hcn=3 hcl=3 dnq=1 dna=1 bsg=52 bby=10240`, every anomaly
counter 0, `pdr=0`).

Five findings, none touching the mechanism's truth -- one
evidence-label defect (m) and four record defects (n):

- **F-W25TL-REV-1 (m)** the committed marker `w25tl synack
  seq=0xa3c36b2d ack=0x77251001 dport=8025` prints `lst_lport`
  -- the SYN|ACK's SOURCE port 8025 -- labeled `dport`. The
  observed segment's real destination port is the wire's
  ephemeral 8425. The sibling `w25tl syn seq=... dport=8025`
  line IS correct (the wire's SYN really dials :8025), so one
  `dport=` label names opposite direction fields across the
  committed pair -- direction-label ambiguity inside the
  lane's own evidence, on the very marker that proves
  direction.
- **F-W25TL-REV-2 (n)** the lane doc's "the `w25tl done:`
  line reads" quote drops `ldp=0` -- the 18th census field,
  the duplicate arm's own counter, an arm the doc itself
  names -- and rewrites `=` to `>=` on `drx`/`aks`/`pak`.
  A paraphrase presented as a verbatim read.
- **F-W25TL-REV-3 (n)** the persona's `req ok=1` verdict is
  `rcv >= 10 && memcmp(rb, "GET /w25tl", 10) == 0` -- a
  10-byte prefix check over the 39-byte request; the trailing
  29 bytes cross unverified, asymmetric with the response
  direction's byte-exact `rok`.
- **F-W25TL-REV-4 (n)** the TRACK-U `| w25-tcp-listen |` row
  claims "the 37-byte request arrives"; the request is 39
  bytes on every surface (the `W25TL_REQ` literal is 39,
  `w25tl req n=39 staged`, `recv rc=39`, `req ok=1 n=39`).
- **F-W25TL-REV-5 (n)** the data-riding-FIN arm's `w25tl fin
  seq=` print emits the segment's START `seq`, not the FIN's
  sequence edge `seq + plen` -- latent mislabel on the path
  this run did not take (the bare-FIN arm printed
  `seq=0xa3c36b4a`, correct there because `plen == 0`).

## Per-claim re-derivation

### (a) carrier identity + clean run -- VERIFIED

464,617 lines; sha256
`c1f6e8c9cfa061fc85cbfd8f43a9092deb9d7d1e3a741c1dfbe5e150ba7dc591`
matches `.cmd.txt` `iter1_log_sha256` byte-for-byte;
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`; kernel banner `Linux version 7.1.13` at
:13943; teardown `exiting; teardown via SYS_PROCESS_EXIT` at
:464617 (last line). A single `tcpdump begin`, single `done`.

### (b) answer-on-demand rendezvous -- VERIFIED

The SYN is staged ONLY inside the knock arm: `dport ==
W25TL_KNOCK` (:8262), UDP checksum checked (`csum != 0 &&
w24_udp_cksum != 0` -> `knock ckbad`, counted), payload magic
`m[..5] == b"W25TL"` + BE16 `lport` (:8275), fresh-vs-live
gate (`lst_st == 0 || lst_st == 4` -> conn++/new ISN;
`lst_st == 1 && same endpoint` -> re-SYN as a retransmit
answer; otherwise `knock unx`, counted). `w25tl_tcp_seg`
appears with `W23_SYN` exactly once in the file (:8315) --
the knock handler is the lane's single SYN origin. Causal
order on the carrier: `bind` :387748 < `listen` :388685 <
`knock rx` :388698 < `syn staged` :388699 < `synack` :388714
< `estab staged` :388715 < `req staged` :388716 -- the
guest's bind+listen provably precede the SYN, which is what
"answer-on-demand" means. The knock datagram's own `rc=7`
(:389761) is the 7-byte payload send return.

### (c) handshake seq arithmetic -- VERIFIED by independent parse

Reparsed from the marker fields, not the prose:
`conn=1` -> wire ISN `0x7725_0000 + 1<<12` = `0x77251000`
(the `w25tl syn seq=` field). SYN|ACK `ack=0x77251001` =
ISN+1 exactly -- the guest consumed the SYN's sequence byte.
The completing ACK the wire stages: `seq=0x77251001` (the
wire's own next edge) and `ack=0xa3c36b2e` = guest ISN+1 --
the wire consumed the SYN|ACK's sequence byte. Response:
`rx n=28 seq=0xa3c36b2e` = gISN+1, the first data edge.
Guest FIN: `seq=0xa3c36b4a` = `0xa3c36b2e + 28` = the exact
data edge (bare-FIN arm). Every ack field sits on the
protocol edge; every seq field advances by payload only.

### (d) the SYN|ACK is guest-stack emitted -- VERIFIED three ways

(1) Marker shape: `w25tl synack seq=0xa3c36b2d
ack=0x77251001` carries NO `staged` -- while `syn`, `estab`,
`req`, `ack`, `finack` all print `staged`. The wire prints
`staged` when it pushes a frame into `pend`; the synack
print is an observation of a guest-TX chain. (2) Builder
impossibility: `w25tl_tcp_seg` writes
`out[t..t+2].copy_from_slice(&W25TL_EPH.to_be_bytes())`
(:6359) -- the source port is ALWAYS 8425. No wire path can
emit `sport=8025`; the observed SYN|ACK's sport was 8025
(the arm requires `sport == self.lst_lport` :7772). (3)
Ingress: `end_tx_frame` (:6636) is called once per completed
guest TX chain in `w12_service` (:8599) -- the only path
into the arm; wire-staged frames go to `pend` -> guest RX
and never re-enter observation. Bonus: the arm's guard
requires `ackn == self.lst_wnxt` (the staged ISN+1), matching
`gip`, checksum zero; and `lst_gnxt = seq.wrapping_add(1)`
LEARNS the guest's ISN -- `0xa3c36b2d` is outside the wire's
`0x7725_x000` family, never a model constant. The guest
kernel's syn-recv emitted this segment; the accept queue
held the child until the completing ACK.

### (e) accept() child + peer tuple -- VERIFIED

`w25tl accept fd=5 err=0 peer=10.0.2.2:8425` :391303 -- the
child fd returned by a real accept() on the listen socket,
peer tuple verbatim = the wire's ephemeral endpoint. The
persona's spin (`O_NONBLOCK` + 30 s) and the
`peer=`-printing `getpeername`/`accept` sockaddr path are
real libc calls in `net-init.c` (w25tl block :1882+).

### (f) request/response + rok verdict -- VERIFIED

`w25tl req n=39 staged` :388716 = `W25TL_REQ.len()` (the
literal `GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n` is
39 bytes). Guest `recv rc=39` :411741, `req ok=1 n=39`
:412711 (see F-3: prefix-only check -- the COUNT is still
honest). Response: persona `send rc=28` :413807 = the
`"veridian w25tl listen reply\n"` literal (28); wire
`rx n=28 seq=0xa3c36b2e` :412735 drains it at the correct
edge into `lst_rbuf`; at the close's final ACK
(`ackn == lst_wnxt && plen == 0 && !FIN` :8017) the wire
lands `rok = (rlen == RESP.len() && rbuf[..rlen] ==
RESP[..])` (:8030) -- byte-exact, both directions.
`closed rok=1` :413836.

### (g) procfs rows + PassiveOpens are real guest fs state -- VERIFIED

The mid-session dump window (:395950 `sl` header -> :410640)
carries, verbatim from the committed bytes: row `0:
00000000:1F59 00000000:0000 0A` = INADDR_ANY :8025 LISTEN
(0x1F59 = 8025, st 0x0A); row `2: 0F02000A:1F59
0202000A:20E9 01 00000000:00000027` = 10.0.2.15:8025 <->
10.0.2.2:8425 ESTABLISHED (0x20E9 = 8425), `rx_queue 0x27` =
39 = the staged request's byte count still buffered
pre-recv. Rows 1/3 `st 06` TIME_WAIT = prior sessions'
children -- honest adjacent kernel state, not a staged
tableau. These bytes are the guest's `/proc/net/tcp` content
read by the persona -- kernel fs state; the wire model
cannot write a procfs row. `snmp passive=1` :416641 +
`passive-delta=1` :417666 come from two real
`proc_col_val("/proc/net/snmp", "Tcp", "PassiveOpens")`
reads (baseline :1897, post :2103) around the session --
the guest kernel's own count of completed PASSIVE opens.
Direction confirmed: the guest listened; the wire dialed.

### (h) 18-field census + w15net no-regression -- VERIFIED

Final `w25tl done:` :464593 parses to all 18 fields at the
re-derived values (lcn/knk/syn/sya/est/rqs/drx/rby=28/aks/
pak/fin/fna/cls/rok all 1 except rby=28; lux/lrs/lck/ldp=0 --
no unx, no rst, no ckbad, no dup observed, matching the
zero-hit grep). The early all-zero census :35875 is a
w15net_done checkpoint print the impl pin itself names --
present-but-early, not the verdict surface. The final
`w15net done:` :464592 keeps the prior legs' ledgers intact:
tsy=2 sya=2 (two :7 sessions), hcn=3 hsy=3 hya=3 hes=3
hrq=3 hcl=3 (three :80 sessions all closed), dnq=1 dna=1
(DNS), bsg=52 bby=10240 bak=17 bfn=1 (bulk), every error
counter 0, pdr=0.

### (i) stage_span re-aim -- VERIFIED at the committed literals

`init/src/loader.rs` `limit: 4024` + the `119 PT_LOAD
(96+12+11) + 16 stack + DDENV = demand 136` provenance --
the impl row's re-aim is live in the loader, and the impl
pin asserts the same literals. (This lane re-checks the
committed literals; a fresh ELF re-measure rides the
fused-tree build gate.)

### (j) impl scope -- VERIFIED

First-parent diff `d826473ef..0776ed580` on production paths
(kernel/src, shared, init, vmm_smoke, tools) = exactly
{`init/src/loader.rs`, `tools/linux-guest/src/net-init.c`,
`vmm_smoke/src/linux_leg.rs`}; the `smp_entry.rs` delta
visible under the merge-base diff entered through the
integration side (comment-polish on the w25inj door,
unrelated). The heal commits (`5cf5f491d`, `1e0ea236a`,
`03d6a56a6`) touch TRACK-U + lib.rs only -- bookkeeping.
This rev lane authored zero production bytes.

## Refutation pass -- the targets survive

- **"The wire fabricated the SYN|ACK."** Impossible:
  `w25tl_tcp_seg` is the only TCP builder and its sport is a
  compile-time 8425; the synack arm sits on the guest-TX
  parse path; the guest ISN is a learned value outside the
  wire's ISN family. Three independent walls.
- **"Direction confusion -- guest dialed out."** Refuted:
  `PassiveOpens` counts only inbound completions and moved
  exactly +1; `accept()` returned a child fd with
  `peer=10.0.2.2:8425`; the wire's SYN dport=8025 targets
  the bound port; the procfs ESTABLISHED row keys
  remote=8425.
- **"The request was short/fabricated."** The wire stages
  the 39-byte `W25TL_REQ` literal, the guest's recv returned
  39, and the procfs row's `rx_queue=0x27` (39) was the
  request still buffered BEFORE the recv -- a guest-kernel
  count the wire cannot forge.
- **"`rok` could be vacuously true."** No: `rbuf` fills only
  from the guest-TX data arm at the seq edge; the verdict
  compares both length AND bytes against the literal at the
  last-ACK close.
- **"Census fabricated."** Each of the 18 counters
  increments inside a distinct arm and cross-checks against
  independently parsed markers (rby==rx n, est==completing
  ACK staged, sya==synack observed). No self-report-only
  field.
- **"The early all-zero census at :35875 contradicts the
  claim."** It is the mid-run w15net_done checkpoint the
  impl pin itself names; the verdict surface is the last
  `w25tl done:` at :464593 -- disclosed, not hidden.

## Checked and waived (not findings)

- The tcpdump is a single 2048-byte persona read -- enough
  for this run's four rows (sl..3 all printed); a larger
  table would truncate silently, a named bound of the
  persona's own shape.
- `lst_st >= 2` on the data arm admits st==4 post-close:
  post-close segments on the tuple hit seq-window/dup/unx
  counting rather than silent drop -- cosmetic, the bound
  is named.
- The `doff < 20` gate sits after the seq/ackn field reads:
  safe because the TCP dispatch entry requires
  `iptot >= ihl + 20` upstream (:6736).
- The wire does not validate the guest's `ackn` on the
  data arm (seq-edge-only consumption) -- in-order-only
  residual, same class the lane already names.
- The synack arm does not assert the SYN|ACK's window value
  -- guest-chosen by provenance; nothing to check against.
- Zero `w25tl ckbad`/`rst`/`unx`/`dup`/`knock bad` on the
  carrier, matching lux/lrs/lck/ldp=0 -- the anomaly arms
  exist and were never entered.
- `lst_st == 1` on the live-knock path re-stages the SYN for
  a retransmitted knock -- intended answer-on-demand
  retransmit semantics.

## Findings census

| id | sev | surface | one-line |
|----|-----|---------|----------|
| F-W25TL-REV-1 | m | carrier marker + linux_leg.rs:7789 | `synack ... dport=8025` prints the SYN|ACK's SOURCE port labeled `dport` (real dport = 8425); sibling `syn` line's `dport=8025` is correct -- one label, opposite fields |
| F-W25TL-REV-2 | n | docs/tracku/W25_TCP_LISTEN.md:114 | census "reads" quote drops `ldp=0` and rewrites `=` to `>=` on drx/aks/pak |
| F-W25TL-REV-3 | n | tools/linux-guest/src/net-init.c:~2056 | `req ok` checks 10 of 39 request bytes (`memcmp` prefix) -- asymmetric vs byte-exact `rok` |
| F-W25TL-REV-4 | n | TRACK-U-NATIVE-USERLAND.md:1199 | impl row says "37-byte request"; every surface carries 39 |
| F-W25TL-REV-5 | n | vmm_smoke/src/linux_leg.rs:7928 | data-riding-FIN `w25tl fin seq=` prints segment-start seq, not the FIN's seq+plen edge (latent; bare-FIN arm was taken) |

## Defect pins (expected-red until corr-w25-tcp-listen)

- `defect_m_w25tl_rev1_synack_dport_mislabel` -- the synack
  print window in linux_leg.rs emits no ` dport=` field
  (FIXED: honest `sport=`/`lport=` name, or none).
- `defect_n_w25tl_rev2_census_quote_drops_ldp` -- the lane
  doc names `ldp=` (FIXED: the census claim names all 18
  fields verbatim).
- `defect_n_w25tl_rev3_req_prefix_only` -- the persona's
  req-ok block compares the complete request (FIXED: the
  full literal `GET /w25tl HTTP/1.0` or a 39-byte bound in
  scope).
- `defect_n_w25tl_rev4_tracker_req_bytes_39` -- the TRACK-U
  row no longer claims 37 (FIXED: says 39).
- `defect_n_w25tl_rev5_fin_seq_mislabel` -- the data-arm
  `fin seq=` operand is edge-aware (FIXED: `seq + plen` or
  equivalent).

Each pin re-anchors the defect surface inside itself first
(the synack window still contains ` ack=`, the dup arm still
exists, the `memcmp` site still exists, the row still
exists, both `fin seq=` sites still exist) so a pin cannot
drift green by unrelated edits. Companion green pins
re-derive every headline claim; 12 green + 5 defect = 17
tests in `kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs`.

## Corrective addendum (corr-w25-tcp-listen)

All five findings are addressed on `corr/w25-tcp-listen`
(branched off the `wave1/integration` tip carrying this
review's merge, `63ca659c1`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25TL-REV-1 and F-W25TL-REV-5 are marker-label
corrections in `vmm_smoke/src/linux_leg.rs` (test domain),
F-W25TL-REV-3 is a verification-strictness correction in
the w25tl persona (`tools/linux-guest/src/net-init.c`), and
F-W25TL-REV-2/F-W25TL-REV-4 are claim-text corrections --
no corrective carrier re-run is owed: the segments the wire
stages and the seq edges it computes are unchanged, the
persona's stricter compare reads the same staged 39 bytes,
and the committed carrier stays the runtime evidence under
the frozen pins. Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes.

| id | status | closure |
| --- | --- | --- |
| F-W25TL-REV-1 | CLOSED | The synack print block in `vmm_smoke/src/linux_leg.rs` names the field `sport=` -- the operand `lst_lport` IS the SYN|ACK's own source port (the bound listener 8025), so the honest label for what the marker prints; the observed segment's real dport remains the wire's ephemeral 8425 (the builder's hardcoded `W25TL_EPH` sport). The wire SYN's own `dport=` label stays -- that read IS a destination port. Re-derived in `corr_rev1_synack_label_honest` (the corrected print window re-checked `sport=`-present/`dport=`-absent, the sibling SYN marker's `dport=` kept, the committed line re-read as frozen evidence). |
| F-W25TL-REV-2 | CLOSED | The lane doc's `w25tl done:` census quote in `docs/tracku/W25_TCP_LISTEN.md` now names all 18 fields verbatim -- `ldp=0` restored and `=` no longer paraphrased as `>=` on drx/aks/pak. The TRACK-U `| w25-tcp-listen |` impl row's ledger claim (same defect class) was corrected to the same verbatim read. Re-derived in `corr_rev2_census_quote_verbatim` (the carrier census re-parsed, both quotes re-read in flat form). |
| F-W25TL-REV-3 | CLOSED | The persona's `req ok` verdict in `tools/linux-guest/src/net-init.c` now compares `rcv == 39 && memcmp(rb, "GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n", 39) == 0` -- the complete request literal, byte-exact both directions like the wire's `rok`. Re-derived in `corr_rev3_req_byte_exact` (the staged literal's 39-byte length recomputed, the compare block re-read, the prefix-only shape verified gone). |
| F-W25TL-REV-4 | CLOSED | The TRACK-U `| w25-tcp-listen |` impl row now says "the 39-byte request arrives"; the stale 37-byte claim is absent from the whole ledger. Re-derived in `corr_rev4_tracker_39_bytes` (the literal's length recomputed, the carrier's n=39 surfaces re-read, the row + ledger re-checked). |
| F-W25TL-REV-5 | CLOSED | The data-riding-FIN arm's `w25tl fin seq=` operand in `vmm_smoke/src/linux_leg.rs` is `seq.wrapping_add(plen as u32)` -- the FIN's own sequence edge after this segment's data, the same edge `lst_gnxt` folds in via `plen` + the FIN flag. The bare-FIN arm keeps `seq` (plen == 0 makes seq the edge). Re-derived in `corr_rev5_fin_edge_aware` (the arm bounds re-anchored, both operands re-read). |

Defect pins: `defect_m_w25tl_rev1_synack_dport_mislabel`,
`defect_n_w25tl_rev2_census_quote_drops_ldp`,
`defect_n_w25tl_rev3_req_prefix_only`,
`defect_n_w25tl_rev4_tracker_req_bytes_39`, and
`defect_n_w25tl_rev5_fin_seq_mislabel` assert the corrected
states and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_tcp_listen.rs`.
