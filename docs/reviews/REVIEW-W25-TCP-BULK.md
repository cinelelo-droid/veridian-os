# REVIEW: w25-tcp-bulk -- hostile independent re-derivation

Lane `rev-w25-tcp-bulk` (branch `rev/w25-tcp-bulk`).
Subject: `w25-tcp-bulk` merged on `wave1/integration` at
`f33dcba50` (merge parents `457603047`/`d12146971`; the impl lane
branched off `deaf14cb5`). Doc `docs/tracku/W25_TCP_BULK.md`;
evidence under `kernel/logs/w25-tcp-bulk/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`b68a562cd0552b3049a9f7edaa616f98d0af69789da57735fab8a4cd19e49338`,
432,511 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`, `iter1_terminal_marker=observed`,
`exit_status=0`, `marker_misses=0`). Impl pin
`kernel/tests/r01a-host/src/r_w25_tcp_bulk.rs` (8 tests). Impl
production delta (merge first-parent diff `457603047..f33dcba50`):
`vmm_smoke/src/linux_leg.rs`, `init/src/loader.rs` (stage_span
re-aim only), `tools/linux-guest/src/net-init.c` -- zero
`kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke`/persona sources, and a live rebuild of
the fused-tree `vmm_smoke` ELF for the stage_span re-measure.
Every logged line quoted here was extracted from the committed
log bytes; the seq chain, the byte totals, and the FNV-1a-64
fold were recomputed by an independent parser/folder, not by
trusting the lane's prints.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 3 notes

Every substantive claim re-derives byte-exact from the
committed carrier: the :80 bulk session is the run's third
(`w24 http syn ... conn=3` :377102, ISN `W24_ISN + 3<<12` =
0x77243000, first send seq 0x77243001); the request arm took
`GET /w25` at n=37 seq 0x122a8f38 (= the SYN's seq+1, the
guest's own edge learned, not assumed); 52 `w25 bulk seg`
lines carry seqs 0x7724302b..0x77245803, each exactly
prev+len (51 x 200 + a 40-byte tail = 10,240 B body behind
the 42 B headers segment); the guest persona read to
`recv()==0` (total=10282 = 42+10240, `eof=1`), parsed at the
`\r\n\r\n` boundary, verified every byte against the wire's
own fill formula (`bad=0`), and printed an FNV-1a fold that
equals the wire's serve-side fold bit-for-bit
(`sum=0x4987125ebbc4d925` == `bsum=`, and this review's
independent fold of the formula over 10,240 bytes reproduces
the same constant). The guest stack -- not the model -- did
the reassembly: the wire only stages frames on the virtio
ring; the guest kernel's own `/proc/net/snmp` and
`/proc/net/netstat` counters read `retrans=0 ofo=0` for the
whole run. The stage_span union re-aim re-measured exactly:
the fused-tree `vmm_smoke` ELF built with the runner's flags
(+ `w22-virtio-console`) spans 117 distinct PT_LOAD pages
(94+12+11), demand 134 = 117 + 16 stack + DDENV, band
3888..4022 -- all literals the loader and pin assert.

The three findings are narration/record class: the impl pin's
Scope prologue records a superseded stage_span measurement
(113/130/4018 -- the w25-acpi-poweroff-era re-aim, never this
lane's value: its own commit ran 116/133/4021, the merge runs
117/134/4022); the lane doc's wire-side bullet says the
guest's ACKs "pace the stream honestly" while the doc's own
residual names the truth (the wire's drain is not ack-gated
and the ack stream lands almost entirely post-FIN); and the
impl sidecar's parenthetical "17 of the run's 25 hak counts"
asserts a `bak`-inside-`hak` containment the committed log
cannot establish (the st==2 arm counts mid-stream acks into
`bak` without `hak`). None touch a claimed mechanism.

## Per-claim re-derivation

### (a) carrier identity + session topology -- VERIFIED

- `.cmd.txt` `iter1_log_sha256=b68a562c..49338` == the
  committed log's live sha256 (recomputed this review);
  `iter1_terminal_marker=observed`, `exit_status=0`,
  `marker_misses=0`. The `.cmd.txt` `features=` field records
  `kernel_features` (mode-derived), not `VMM_SMOKE_FEATURES`
  -- the runner logs the latter at build time; the w22 census
  lines (`w14 con done`, `w22 done:`) are on the wire, so the
  feature was live.
- Three :80 sessions, ordered: conn=1 w24 `/w24` fetch (syn
  sport=36664 :299951, closed :307469), conn=2 w24mc-B (syn
  sport=60118 :328438, closed :362342), conn=3 w25b (syn
  sport=60126 :377102, closed :384759). Census `hcn=3 hsy=3
  hya=3 hes=3 hrq=3 hfa=3 hcl=3` -- all three sessions
  completed; exactly 3 `w24 http closed` prints (grep-verified).
- The w23 serial :7 session, the w24mc-A :7 session, and the
  DNS exchange all ran in the same boot (`tsy=2 sya=2 tes=2
  tdt=2 tka=2 trp=2 tfi=2 tfa=2 tcl=2`, `dnq=1 dna=1 dno=0
  dnb=0 dnk=0`), with `tux=0 trs=0 tcb=0 tdp=0 hux=0 hrs=0
  hcb=0 hdp=0` and `pdr=0` -- the no-regression claim holds.

### (b) seq-chain arithmetic -- VERIFIED by independent parse

- 52 `w25 bulk seg seq=0x.. n=NN staged` lines at
  378197..378249 (one `w14 irq inject` interleaves at :378205;
  the `..` span is honest). Recomputed: seq[i] ==
  seq[i-1]+n[i-1] for all 52; the first body seg 0x7724302b ==
  hdr seq 0x77243001 + hdr n 42 exactly; last 0x77245803 n=40;
  sum n = 10,240; sizes are 51x200 + 1x40. The hdr seq
  0x77243001 == ISN 0x77243000 (W24_ISN + 3<<12 for conn=3) +
  the SYN's +1 -- the wire's own ISN scheme, not a borrowed
  constant.
- The guest request consumed `seq=0x122a8f38` = the guest
  SYN's seq (0x122a8f37) + 1 -- gnxt learned from the peer's
  wire, not fabricated.

### (c) the fold -- VERIFIED by independent recompute

- Wire side: `bsum` seeded to FNV-1a-64 offset
  0xcbf29ce484222325 in the request arm, folded per staged
  byte with prime 0x100000001b3 inside `w25_bulk_pump`
  (linux_leg.rs:7609-7611), printed as `bsum=` on the last
  `w15net done` (:432491).
- Guest side: `w25b verify bad=0 sum=0x4987125ebbc4d925`
  (:383598) -- the persona's own fold of RECEIVED bytes.
- This review recomputed FNV-1a-64 over the formula
  `(i*31 + (i>>4) + 0xa5) & 0xff` for i in 0..10240:
  0x4987125ebbc4d925 -- the same constant on all three
  surfaces. A swapped, duplicated, or reordered segment would
  break the fold; a count alone would not.

### (d) the guest stack did the reassembly -- VERIFIED

- The wire's whole role is staging virtio-net rx frames
  (`pend` = `[[u8; 256]; 8]`); nothing in `vmm_smoke` parses
  HTTP or reassembles TCP on the guest's behalf.
- The persona path is real: socket -> connect(10.0.2.2:80)
  nonblock -> `w25b connect pr=1 err=0` (:378170) -> send 37B
  -> `w25b send rc=37 errno=0` (:379282) -> `recv_wait` loop
  into a 16 KiB buffer until `recv()==0` -> `w25b rx
  total=10282 eof=1` (:380417) -> minimal parse (`HTTP/1.0 `,
  `\r\n\r\n`, `Content-Length:`) -> `w25b status=200
  clen=10240 body=10240 eof=1 ok=1` (:382101) -> per-byte
  re-derive + FNV fold -> `w25b verify bad=0
  sum=0x4987125ebbc4d925` (:383598) -> the guest kernel's own
  Tcp:RetransSegs / TcpExt:TCPOFOQueue -> `w25b snmp retrans=0
  ofo=0` (:384746) -> `w25b close rc=0` (:385620) -> `w25b
  done` (:386347) -> `w19 netinit park` (:387261).
- The `recv()==0` EOF can only come from the wire's FIN|ACK
  (`w25 bulk fin staged` :378250) -- the guest saw the peer's
  close in-stream, in-band.

### (e) both-direction coverage -- VERIFIED at the lane's own bar

- Wire segments cross the virtio queues in both directions
  through the guest's real TCP stack: guest->peer SYN,
  request (37 B), sliding-edge ACKs (bak=17 observed), guest
  FIN (`w24 http closed` :384759 = the peer consuming the
  guest's FIN); peer->guest SYN-ACK, 42 B headers, 52 body
  segments, FIN|ACK.
- The `>=8KiB / >=10 segments` qualifier applies to the
  peer->guest direction only, and the lane says so: the impl
  brief's bar was "peer->guest ... dozens of sequential
  segments" and the doc bounds itself ("a stream large enough
  to force dozens of sequential peer-to-guest segments"). The
  review charge's looser "BOTH directions" phrasing is
  satisfied on the real traversal (request+ACKs+FIN up,
  headers+data+FIN down) and is not claimed stronger by the
  lane. Waived, not a defect.

### (f) depth/frame constants are the wire's own -- VERIFIED

- `pend: [[u8; 256]; 8]` + `pend_len: [usize; 8]` +
  `pend_drop` (linux_leg.rs; `pdr=0` on the census) -- the
  8x256 bounded queue. The 200 B segment size is a lane
  constant (`W25_BULK_SEG`), the 256 B frame bound and the
  8-deep queue are the wire's own; a full queue holds
  2048 B max, so the 10240 B body can never sit staged whole
  -- the pump must produce live, as claimed.
- `W25_BULK_LEN = 10*1024`, `W25_FNV_OFF`/`W25_FNV_PRIME` the
  standard 64-bit constants; `w25_bulk_request` checks
  `GET ` + exact path + a SP/CR delimiter (`/w25x` cannot
  alias, verified at linux_leg.rs).

### (g) census fields honest -- VERIFIED, no fabrication

- Every `b*` field has a real counter, a real counting site,
  and a print site: `bsg`/`bby`/`bsum` inside the pump
  (:7607-7614), `bos`/`brt` on the staged-seq-vs-`bulk_edge`
  edge check (:7582-7590), `bak` at two arms (st==2
  `bulk_on` arm :7210-7212; st==3 `bulk_fin` arm inside the
  `http_ack` arm :7298-7312), `bfn` = the `bulk_fin` flag
  (:7636), print block appended after `hdp=` (:8266-8279).
- Final census (:432491) matches the doc's literals verbatim:
  `bsg=52 bby=10240 bos=0 brt=0 bak=17 bfn=1
  bsum=0x4987125ebbc4d925`; `hcn=3 hcn-adjacent fields` all
  verified per (a); `pdr=0`.
- `bak` mid-stream vs post-FIN split is unverifiable from
  the committed log (pure ACKs are silent-accepted, no
  per-ack print) -- the mechanism is audited, the count is
  plausible; the doc's hedged disclosure covers it. The
  sidecar's sharper "17 of the run's 25 hak counts"
  containment is F-W25TB-REV-3.

### (h) stage_span union re-aim re-measured -- VERIFIED exactly

- Rebuilt `vmm_smoke` on this fused tree with the runner's
  flags (`-Tagent.ld --entry=_start -z max-page-size=4096
  -static --no-dynamic-linker`, `--features
  w22-virtio-console`): `readelf -l` gives 3 LOAD segments
  spanning 94+12+11 = 117 distinct 4 KiB pages. Demand =
  117 + 16 stack + DDENV = 134; committed `limit: 4022`
  covers it (band 3888..4022 inside fence 4022..4096). The
  loader's re-aim chain and the impl pin's `stage_span_reaimed`
  literals are exactly right.
- The impl pin's own Scope prologue, however, records "(113
  PT_LOAD + 16 stack + DDENV = demand 130, band 3888..4018)"
  -- the superseded acpi-poweroff-era re-aim, never this
  lane's committed state at any point (solo committed
  116/133/4021, merged tip runs 117/134/4022).
  F-W25TB-REV-1.

### (i) request arm + FIN mechanics -- VERIFIED at source

- The `GET /w25` arm runs before the generic `plen>0` w24
  arm, consumes only the payload edge (`http_gnxt += plen`),
  re-zeros the serve ledger (re-request re-serves), learns
  the endpoint from the request's own source tuple, stages
  the 42 B headers `PSH|ACK` at `http_wnxt`, and sets
  `bulk_edge = wnxt` (:6986-7069).
- A FIN riding the request segment falls through to the
  fin-only arm (:7214-7262): `bulk_on=false`, gnxt+1, peer
  FIN|ACK staged, st->3 -- the "honest early abort" claim is
  real code, unexercised on this run and not claimed as
  exercised.
- `w25_bulk_pump` is called from exactly two sites
  (`end_tx_frame`'s tail and `rx_fill`'s head-packet pop);
  the impl pin asserts the same count.

## Refutation pass -- the targets survive

1. **Could the model have reassembled instead of the guest?**
   No: the wire only stages `pend` frames on the virtio rx
   ring. The guest kernel's own TCP counters (`RetransSegs=0`,
   `TCPOFOQueue=0` whole-run via /proc) and the persona's
   `recv()==0` EOF, `\r\n\r\n` parse, per-byte verify, and
   close are all guest-side work. The wire emits no HTTP
   parse and holds no reassembly state.
2. **Could the 52-segment chain be print-fabrication?** No:
   the seqs re-derive arithmetically off the committed bytes
   (each exactly prev+len, first chained off the headers
   edge), and the guest's independent `total=10282` +
   `bad=0` + matching fold can only exist if those bytes
   actually arrived through the stack. A printed-but-unsent
   segment would break both.
3. **Could the fold be a precomputed constant pasted on both
   sides?** No: this review regenerated the constant from the
   fill formula alone (FNV-1a-64 over
   `(i*31+(i>>4)+0xa5)&0xff`, 10,240 bytes) and it matches
   both printed surfaces; the wire folds only bytes it staged
   and the guest folds only bytes it received -- two
   independent folds agreeing on a 64-bit value.
4. **Does "the guest's ACKs pace the stream" hold?** Not
   literally -- the drain is ungated and this run's acks
   landed essentially all post-FIN -- but the doc's residual
   names exactly that, so the lane bounds itself honestly;
   the wire-side sentence's framing is the narration defect
   (F-W25TB-REV-2), not a hidden mechanism.

## Checked and waived (not findings)

- "the peer's FIN arrives mid-stream" / commit-title "FIN
  mid-stream": the peer's FIN|ACK is staged immediately after
  the last body byte (in-band end-of-stream, not
  mid-transfer); "mid-stream" is inherited from the impl
  brief's own wording ("the guest consuming until FIN
  mid-stream"), and the doc's wire section describes the true
  order. Waived.
- `w24 http req n=37` prints at :378195 alongside `w25 bulk
  req` for the same request -- the shared :80 request ledger
  counts it (`hrq=3` includes the bulk request). Not a
  double-fetch; waived.
- The TRACK-U row's "`limit: 4020 -> 4022`" compresses the
  solo 4020->4021 + merge 4021->4022 pair; the sidecar and
  the loader's re-aim comment chain carry the full chain.
  Waived.
- Guest marker prints lag the wire staging prints by ~2k
  lines (`w25b send rc=37` at :379282 after the last stage
  at :378250): the serial drain batches persona output
  behind wire prints; the ordering inside each channel is
  correct and cross-checks (request seq matches the SYN's
  +1). Waived.
- An early all-zero `w15net done` prints mid-run (:35824);
  the doc and the impl pin both scope to the LAST census,
  which carries the final ledger. Waived.
- `.cmd.txt` `features=` records the runner's
  `kernel_features` (mode-derived), not `VMM_SMOKE_FEATURES`
  -- same shape on every w24+ carrier; the w22 census lines
  are on the wire. Waived.
- `timestamp_start` == `timestamp_end` in the carrier
  `.cmd.txt` -- the runner writes both fields at exit;
  pre-existing record shape. Waived.
- `rxb=15075 txb=4227 rxf=82` totals are consistent with the
  staged frame sizes (14+20+20+payload each) but are not
  byte-exact re-derived -- no claim depends on the exact
  value. Waived.
- `bak=17` / `hak=25` are not independently recountable
  (pure ACKs are silent-accepted with no per-ack print); the
  counters, arms, and overlap semantics are audited at
  source. The count is plausible; the sidecar's stricter
  containment phrasing is F-W25TB-REV-3. Waived as a count.
- `w4 guest halt after exits=4856`-style early idle halts
  are the known boot pattern; the run continued to the
  post-userspace bound (`w15 post-userspace bound: 8192
  kernel exits` :432372). Waived.
- `w25 done: img=0 ...` (:432475-ish tail census block) is
  the w25-blk-write-path lane's blk census, a different w25
  namespace; not this lane's ledger. Waived.

## Findings census

**0 critical / 0 major / 0 minor / 3 notes.**

- **F-W25TB-REV-1 (n)**: `r_w25_tcp_bulk.rs`'s Scope prologue
  records the stage_span re-aim as "(113 PT_LOAD + 16 stack +
  DDENV = demand 130, band 3888..4018)" -- the superseded
  w25-acpi-poweroff-era measurement. At the pin's own commit
  the tree demanded 133 under band 4021; at the merged tip
  134 under 4022 (re-measured this review: 117 PT_LOAD pages
  on the fused ELF). The prologue's own file asserts the
  correct literals one test below, so the record contradicts
  itself. FIXED: the prologue names the live re-aim
  (117/134/4022) or its commit-time state (116/133/4021).
- **F-W25TB-REV-2 (n)**: `W25_TCP_BULK.md`'s wire-side bullet
  says "the queue can never burst the whole body -- the
  guest's ACKs pace the stream honestly", while the doc's own
  residual names the true mechanism: "the wire's drain is not
  ack-gated, so on this host the guest's sliding-ack stream
  lands almost entirely in the post-FIN window". The run
  backs the residual: all 53 stage prints land in a 56-line
  window (:378196..378250) while the guest's rx-EOF marker
  prints at :380417 -- the stream was served before its ack
  stream could gate it. Acks are observed and counted
  (`bak`), not pacing. FIXED: the wire-side sentence names
  the drain/frame-fed pacing (or drops the ack-pacing claim).
- **F-W25TB-REV-3 (n)**: the impl sidecar says the ungated
  drain "lands most guest acks post-FIN on this host (17 of
  the run's 25 hak counts)" -- asserting `bak`'s 17 inside
  `hak`'s 25. But `bak` is fed by two arms: the st==2 arm
  counts mid-stream acks into `bak` WITHOUT `hak`; only the
  st==3 arm counts into both. The containment holds only if
  the mid-stream count is exactly 0, which no committed
  evidence establishes (pure ACKs carry no print), and the
  "most" hedge conflicts with the flat "17 of ... 25"
  containment unless it is. FIXED: name the overlap honestly
  (the doc's own "post-FIN acks still count into hak as
  before -- the ledgers overlap by design"), or soften the
  parenthetical.

## Defect pins (expected-red until corr-w25-tcp-bulk)

- `defect_n_w25tb_rev1_pin_prologue_demand_stale`
- `defect_n_w25tb_rev2_ack_pacing_overclaim`
- `defect_n_w25tb_rev3_hak_containment_unverifiable`
