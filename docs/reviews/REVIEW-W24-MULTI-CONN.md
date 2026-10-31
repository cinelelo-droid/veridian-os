# REVIEW: w24-multi-conn (rev-w24-multi-conn)

Hostile independent review of `feat/w24-multi-conn` (impl tip
`624f57cca` = HEAD's second parent, merged into
`wave1/integration` at `39e328f0a98039f5704e7f087f069ade04989731`
-- the integration tip this review cut from; impl's own base =
merge-base `daf08698e`). Lane doc `docs/tracku/W24_MULTI_CONN.md`;
impl sidecar `kernel/logs/solo-integration/w24-multi-conn.cmd.txt`;
canonical evidence
`kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log`
(sha256 `d59d3bd0f7b4e64ffc5611d7ea433ae3a77d0c8263f8c6fb735240dd0d6277f7`,
383,049 lines -- both match the committed `.cmd.txt`
`iter1_log_sha256` + `iter1_terminal_marker=observed` and the impl
sidecar's records).

Basis: this lane re-derives every claim from committed bytes and
the canonical log only -- never from the lane doc's own say-so.
Evidence slices in `kernel/logs/rev-w24-multi-conn/`; host pins
`kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs`. Read-only vs
production: zero kernel/src/shared/init/vmm_smoke/tools bytes
authored by this lane; zero edits to impl pins/doc/sidecar/row.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 2 notes

Every load-bearing claim re-derives byte-exact from the committed
carrier and source: the concurrency is REAL (one `/proc/net/tcp`
read carries both sessions at `st=01` while the wire's own prints
show both SYNs preceding both estabs; both `connect()`s issue
before either `wait_fd` in the committed persona source);
per-connection seq/ack state is correct per conn with no
cross-talk (staged `pend` frames bake full tuple+seq at stage
time; A's `rxd=` hex is the 23-byte `:7` reply verbatim, B's is
the 44-byte `W24_BODY` verbatim, and the wire's per-conn seq
edges chain arithmetically); the per-session ISN offset is honest
(`W23_ISN + (tcp_cls+1)<<12` = `0x77232000` for conn #2, printed
verbatim at :288302); the new `tcp_st == 4` re-listen arm is the
correct silicon shape (a post-close SYN is a new incarnation --
the arm re-learns the endpoint and re-enters `syn_rcvd`, the same
pattern the proven :80 walk already uses at `http_st == 0 ||
http_st == 4`); and the census is field-exact against the print
sites. The two findings are doc-completeness nits on bounds the
lane added or overclaimed -- n-class, pinned expected-red for a
corr lane.

### Claim 1 -- concurrency is real, not serialized -- VERIFIED

* The committed persona issues BOTH `connect()` calls before
  awaiting either: `connect(as,:7)` then `connect(bs,:80)` with
  `O_NONBLOCK` on both sockets, then `wait_fd` polling; the guest
  prints `w24mc syn a-err=115 b-err=115` (:289495) -- both
  `EINPROGRESS`, the nonblocking-connect signature.
* The wire's own prints prove overlap: conn #2 :7 SYN at :288301,
  conn #2 :80 SYN at :288305 -- BOTH SYNs land BEFORE either
  estab (:288320 :7, :288322 :80). If the persona had connected A
  to completion before starting B, the :80 SYN would follow the
  :7 estab, not precede it.
* The guest-side proof is one kernel-table snapshot, not two
  reads stitched: the `tcpdump-both-open` block (:293260) is a
  single `open("/proc/net/tcp")` + single `read()` into one
  buffer (net-init.c :1377-1387), gated by `both-open=1`
  (:292038; `a_pr=1 a_err=0 b_pr=1 b_err=0` :291113) -- and the
  ONE dump carries `0F02000A:E9B2 0202000A:0007 01` (:304263,
  conn A ESTABLISHED) AND `0F02000A:AAF4 0202000A:0050 01`
  (:307939, conn B ESTABLISHED) AND the conn-1 remnant
  `0F02000A:E9AC 0202000A:0007 06` (:300599, TIME_WAIT). The
  guest's own kernel saw both sessions live simultaneously.
* Data interleaves inside the overlap on the wire: `w23 tcp data
  n=26 seq=0xb7bb4995` (:307952) and `w24 http req n=37
  seq=0x13b39cbc` (:309088) both land while both conns are
  established; the guest's marks `a send rc=26` (:309075) and
  `b send rc=37` (:310210) bracket them (COM1 drain skew, the
  documented ordering reality of this carrier).
* The serial baseline precedes the concurrency run honestly:
  conn #1 :7 closed at :259101 and conn #1 :80 closed at
  :278468 -- both complete before either conn-2 SYN. The
  `conn=2` print on both new SYNs is the lane's own session
  marker, and `w23 done`/`w24 done`/`w19` ordering is intact.

### Claim 2 -- per-conn seq/ack is correct; no cross-talk -- VERIFIED

* Cross-talk is impossible by construction: `pend` frames are
  baked at stage time via `copy_from_slice` of a fully-formed
  segment (tuple + seq + ack + payload all fixed inside the
  frame); a staged :7 reply cannot reach :80's socket and vice
  versa because the guest kernel demuxes received frames by
  4-tuple. The wire's per-service arms only consult their own
  `tcp_*`/`http_*` state, and the endpoint match
  (`sport == lport && gip == gip`) binds each arm to its conn.
* Conn A (:7) arithmetic verified end to end: SYN seq
  `0xb7bb4994` (:288301) -> synack `seq=0x77232000
  ack=0xb7bb4995` (:288302, peer ISN+1 = the SYN edge) -> estab
  `ack=0x77232001` (:288320) -> data `seq=0xb7bb4995 n=26`
  (:307952, gnxt advances to `0xb7bb49af`) -> FIN
  `seq=0xb7bb49af` (:314263, exactly the post-data edge) ->
  finack staged (:314264) -> `w23 tcp closed` (:314279).
* Conn B (:80) arithmetic verified: SYN `0x13b39cbb` (:288305)
  -> synack `seq=0x77242000 ack=0x13b39cbc` (:288306) -> estab
  `ack=0x77242001` (:288322) -> req `n=37 seq=0x13b39cbc`
  (:309088) -> response segs `seq=0x77242001 n=39` (:309090),
  `seq=0x77242028 n=22` (:309091, `0x77242001`+39 =
  `0x77242028` exactly), `seq=0x7724203e n=22` (:309092,
  `0x77242028`+22 = `0x7724203e`), `finack` (:309093, whose seq
  is `0x77242054` = `0x7724203e`+22 -- the FIN consumes one
  more) -> `w24 http closed` (:322201).
* The guest-verified bytes isolate each conn: A's `rxd=` hex
  (:313292) decodes to `veridian w23 tcp reply\n` (23 bytes =
  `W23_REPLY` verbatim, `a recv rc=23` :311355, `a reply-ok=1`
  :314250 -- a memcmp, not a print). B's `rxd=` hex (:321076)
  decodes to `veridian w24 http fetch body -- wire-served\n`
  (44 bytes = `W24_BODY` verbatim; `b rx total=83` :316509 =
  39+22+22 payload bytes, `b status=200 clen=44 body=44 eof=1
  ok=1` :318127 -- a parse, not a print). A's `a eof rc=0`
  (:322177) is the peer-FIN EOF on A's own socket. B's reply
  bytes cannot leak into A -- different sockets, different
  payload constants, both byte-exact.
* Close orders verified both directions: guest-initiated FINs
  arrive A-then-B (`w23 tcp fin` :314263 before `w24 http
  closed` :322201 -- B's guest FIN drains its response first);
  peer-initiated FINs run B-then-A (`w24 http finack` :309093
  before `w23 tcp finack` :314264 -- B's response completed
  first). Neither direction's order is fabricated: each close
  follows its own conn's seq edge.

### Claim 3 -- the per-session ISN derivation is honest -- VERIFIED

* The st==4 arm derives `isn = W23_ISN + ((tcp_cls as u32) + 1)
  << 12` (linux_leg.rs :6148). `tcp_cls` counts confirmed closes
  only -- incremented solely on the st==3->4 final-ACK edge
  (:6341). For conn #2, `tcp_cls == 1` post-conn-1-close, so
  `isn = 0x77230000 + (2<<12) = 0x77232000` -- matching the
  printed synack `seq=0x77232000` (:288302) byte-exact.
* `conn=2` prints `tcp_cls + 1` (:6162) -- the session index,
  honest: it counts completed sessions, and conn #2 is the
  second completed-tracked incarnation.
* The :80 walk already uses the same shape (`http_conn` counting
  sessions, `(http_conn as u32) << 12` per-session offset at
  :6456-6477); conn #2's `0x77242000` (:288306) is `W24_ISN +
  2<<12`. Both derivations verified against their wire prints.

### Claim 4 -- the `tcp_st == 4` re-listen arm is the right silicon
###          shape, and the defect it fixes was real -- VERIFIED

* Pre-merge, a post-close :7 SYN had no arm: at `39e328f0a^1`
  the chain was `SYN && !ACK && tcp_st <= 1` (st=4 > 1: false)
  -> `RST` (false -- SYN flag) -> endpoint-match `tcp_st >= 1 &&
  sport == tcp_lport && gip == tcp_gip` (false -- conn #2's new
  sport `59826` != conn #1's learned `59820`) -> `tux`. The
  listener died with its first session. Real defect, real fix.
* The arm's placement is semantically correct: after the
  `<= 1` SYN arm (disjoint -- `st == 4` vs `st <= 1`), before
  the RST arm and the serving arm. A SYN on a closed session is
  a new incarnation; the arm re-learns `(sport, gip)` (conn #2's
  new tuple), sets fresh `gnxt = seq+1`, `wnxt = isn+1`, stages
  the SYN-ACK, and enters `st = 1` (`syn_rcvd`) -- exactly the
  :80 `http_st == 0 || http_st == 4` shape silicon-observably
  equivalent for the exercised path (the guest's new tuple
  distinguishes the incarnation; TIME_WAIT does not gate a new
  tuple).
* The arm's `conn=` print, ISN offset, and endpoint re-learn all
  verified in source and on the wire (claims 1-3).

### Claim 5 -- census honest vs print sites; ledger clean -- VERIFIED

* Last census (:383032) field-by-field vs the wire print counts:
  `tsy=2 sya=2` = 2 :7 SYN prints + 2 :7 synack prints (conn #1
  + conn #2); `tes=2` = 2 estab prints; `tdt=2` = `w23 tcp data`
  prints (n=22 conn1 + n=26 conn2); `tka=2` = 2 `ack staged`;
  `trp=2` = 2 reply pushes; `tfi=2 tfa=2` = 2 fin + 2 finack
  prints; `tcl=2` = 2 `w23 tcp closed`; `tux=0 trs=0 tcb=0
  tdp=0` = zero unexpected/rst-in-window/ckbad/pend-drop prints
  of those classes anywhere in the log. `:80` side: `hcn=2
  hsy=2 hya=2 hes=2 hrq=2 hsg=6 hak=8 hfa=2 hcl=2 hux=0 hrs=0
  hcb=0 hdp=0` -- `hsg=6` = 6 response segs (3 per conn), `hak=8`
  = 8 ack-staged prints (4 per session), `hfa=2` = 2 finacks.
  `pdr=0 serr=0` -- clean pend + syscall ledgers.
* The `w15net done:` print site enumerates every field the pins
  read (linux_leg.rs :7520+); the mid-boot census (:33541) is
  pre-exchange (`tcl=0 hcl=0`); the pins' `.last()` takes the
  teardown line -- no double count.
* Census `hak=8` present in the line but omitted from the doc's
  claim list -- a subset listing, not a contradiction (the doc
  enumerates the load-bearing fields; `hak` is a stage counter
  for :80 acks).

### Claim 6 -- records honest; ledger and scope clean -- VERIFIED

* Lane doc claims verified verbatim against the log: the
  conn-2 ISNs (:75-78), the both-open dump (:80-87), the
  close-order claims (:88-91), the census quote (:92-98), the
  bounds (:107-109), the named residuals (:111-122) -- the
  F-7-class :7 corner is real (the serving arm keeps
  `if st==1 {..} else if st==2 {..}` -- a FIN riding the
  completing ACK enters st==1, sets st=2, and the FIN is NOT
  consumed that pass; confirmed in source :6202-6218, mirroring
  F-W24HF-REV-7's pre-fix shape on :80) and the `<= 1` endpoint
  re-learn is real (`<= 1` arm at :6078 has no `sport`/`gip`
  match).
* Impl sidecar (234 lines): carrier invocation verbatim
  (`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
  host --smp 1 --memory 768 --release --timeout 3600`), sha +
  line count match, paired suite-diff recorded (9470/591 base,
  9469/607 head, +15 pins green, 16 expected-red classified by
  name -- all scope/bookkeeping/positional classes).
* TRACK-U `| w24-multi-conn |` row (:1166) matches the doc +
  log; `.gitignore` carries `!kernel/logs/w24-multi-conn/**/*.log`.
* Scope: impl production delta = `vmm_smoke/src/linux_leg.rs` +
  `tools/linux-guest/src/net-init.c` only; zero kernel/src/
  shared/init bytes. This rev lane authors zero production bytes
  (verified via `git log --first-parent --no-merges --name-only`
  scoped to kernel/src, shared, init, libveridian, tools,
  vmm_smoke/src).

## Findings

* **F-W24MC-REV-1 (n)** -- the doc's invariant "seqs never alias
  across connections" (lane doc :34; impl pin :21 "seq numbers
  never alias across") is stated unconditionally but is
  falsified on a reachable model path. `tcp_cls` increments only
  on the st==3->4 close edge; the RST arm sets `tcp_st = 0`
  without touching `tcp_cls` (:6192-6196); and the `<= 1` arm
  serves the base `W23_ISN` unconditionally (:6108). So a conn
  RST'd after conn #1's close (cls=1, st back to 0) re-listens
  through the `<= 1` arm and serves `0x77230000` -- conn #1's
  exact ISN -- for a different session: the seq spaces DO alias
  across connections on that path. Benign in every reachable
  persona (one tracked session per port at a time means no live
  cross-talk), but the unconditional invariant overclaims.
  FIXED: the doc/pin bound the invariant to the st==4 re-listen
  path (or the RST-recycle reuse is named as a bound).
* **F-W24MC-REV-2 (n)** -- the residuals section names two
  corners but misses the TIME_WAIT-shaped one the lane's own new
  arm creates: post-close, `tcp_st == 4` accepts ANY `SYN &&
  !ACK` with no seq/tuple discrimination, so a stale
  retransmitted SYN of the dead conn would open a phantom
  session where silicon's TIME_WAIT would absorb it (an
  old-window duplicate is dropped; a new-incarnation SYN needs a
  fresh ISN -- the model cannot distinguish). Narrow -- a real
  guest stack emits no SYN retransmits after a completed
  handshake, so no shipped claim depends on it -- but it is the
  new arm's own bound, distinct from the named `<= 1` re-learn
  residual, and unnamed. FIXED (fix-agnostic): the doc's
  residuals name it, or the arm takes a guard.

## Checked and waived

* The `connect-ok`-style marks print `a-err=115 b-err=115`
  (EINPROGRESS) rather than a literal "connect-ok" string -- the
  lane doc claims the errno values, which the log carries
  verbatim (:289495); waived.
* COM1 drain skew: wire prints precede the guest's marks for the
  same event (e.g. `w23 tcp data` :307952 vs `a send` :309075)
  -- the documented carrier reality; ordering pins read
  wire-side + guest-side separately.
* Post-session dump shows conn A in `st=06` TIME_WAIT
  (:336191) alongside conn-1's older TW (:332516) -- the guest's
  real stack keeps TW; the wire model does not (see
  F-W24MC-REV-2); the guest-side rows are honest either way.
* `serr=0`/`msd=54`/`scq=186` in the final census are
  wire-global counters including all prior legs' traffic; the
  TCP contribution is inside them, not claimed separately.
* `timestamp_start == timestamp_end` in the `.cmd.txt` is the
  runner artifact; identical shape in committed sibling records
  (w23-tcp-handshake, w24-http-fetch, w24-dns-udp).
* The `<= 1` arm also accepting a conn-2 SYN when st==0 would be
  the RST-recycle path (F-W24MC-REV-1) -- the same arm's
  pre-existing no-endpoint-check re-learn is already named by
  the doc; the finding is the unnamed ISN consequence, not a new
  arm bug.
* GitHub Actions billing-block epoch: all remote checks fail
  ~2s at the platform; the lane's verification is its local
  gates, same as every sibling in this epoch.
* Sibling pin drift across earlier lanes (base reds) is
  integrator-owned and listed in the sidecar's paired diff, not
  chased.

## Defect pins

Expected-red until corr; each asserts the FIXED state:

* `defect_n_w24mc_rev1_isn_alias_bound` -- the lane doc's ISN
  invariant is bounded to the re-listen path (or names the
  RST-recycle base-ISN reuse) -- the unconditional "never alias"
  claim is falsified on the RST->`<= 1`-arm path.
* `defect_n_w24mc_rev2_stale_syn_timewait` -- the residuals
  name the stale-SYN/no-TIME_WAIT bound on the re-listen arms
  (doc names it, or the arm guards).

## This lane's pins

Green re-derivation: carrier identity (live sha256 + line count
vs `.cmd.txt`/sidecar); both-open single-read `/proc` dump
carrying both `st=01` rows; wire-order proof (both SYNs before
both estabs); per-conn seq/ack arithmetic chains on both
sockets; `rxd=` hex decodes byte-exact vs `W23_REPLY`/`W24_BODY`;
close-order both directions; ISN arm internals (`tcp_cls`
incremented only on st==3->4; `<= 1` arm base-ISN; st==4 arm
`+(tcp_cls+1)<<12`); census field-vs-print-site equality; the
defect's reality at the merge's first parent (no matching arm ->
`tux`); docs/sidecar/TRACK-U records; scope (impl delta =
linux_leg.rs + net-init.c only; rev lane zero production bytes);
rev bookkeeping (doc, evidence dir, TRACK-U row, lib.rs x3,
.gitignore, US-ASCII). Plus the 2 `defect_n_w24mc_*` pins above.

## Corrective addendum (corr-w24-multi-conn)

Both findings are addressed on `corr/w24-multi-conn`
(branched off the `wave1/integration` tip carrying this
review's merge, `065c44fa0`). Finding text and the marked
fix-plan sections above are unchanged; the rows name where
each correction landed. Both are n-class bounds on the :7
re-listen arms, and both close by real mechanism in
`vmm_smoke/src/linux_leg.rs` -- the declared test domain,
explicitly in scope for the peer-model fix this review
named. Zero `kernel/src`/`shared`/`init`/`libveridian`/
`tools` bytes; the frozen review pin file carries zero
bytes in the lane delta. No corrective carrier re-run is
owed: conn #1 still derives `0x77230000` (:254095) and
conn #2 `0x77232000` (:288302) byte-exact -- the persona's
conn-2 sport `59826` differs conn-1's learned `59820`, so
the new TIME_WAIT guard does not gate the exercised path,
the stale-SYN absorb and the RST-recycled re-listen are
unreachable from the shipped persona, and no emitted line
changes -- the committed carrier stays the runtime
evidence under the frozen pins, and each fix's obligation
is re-derived host-side by `r_corr_w24_multi_conn.rs`.

| id | status | closure |
| --- | --- | --- |
| F-W24MC-REV-1 | CLOSED | `vmm_smoke/src/linux_leg.rs`: the `flags & W23_ACK == 0 && self.tcp_st <= 1` arm now detects the recycled listen (`self.tcp_st == 0 && self.tcp_syn != 0` -- `tcp_st` reaches 0 only through the RST arm), retires it into `tcp_cls` at that re-listen (the RST arm's own window stays cls-free), and derives `W23_ISN + (tcp_cls + 1) << 12` -- the same stream the pinned `st==4` arm serves -- so a post-RST reconnect never re-serves conn #1's exact `0x77230000`. The lane doc's fix paragraph now reads "session index = incarnations retired + 1" and the named residual states the history plainly (recycle used to re-serve the base `W23_ISN`; the stream is now consistent). |
| F-W24MC-REV-2 | CLOSED | `vmm_smoke/src/linux_leg.rs`: the `st==4` arm now splits on the learned endpoint -- `sport == self.tcp_lport && gip == self.tcp_gip` absorbs the SYN as `tdp` (the dead conn's tuple is still learned at `st==4`, so an exact repeat is the stale retransmit, and nothing is staged), while only a NEW tuple takes the re-listen body. The exercised conn-2 path is unaffected (`59826` differs `59820`; `0x77232000` :288302 verbatim). The remaining bound is named in the lane doc's residuals: the guard is tuple-keyed, so a same-tuple SYN after real TIME_WAIT expiry is still absorbed -- unreachable from the guest's monotonic ephemeral allocator. |

Defect pins: `defect_n_w24mc_rev1_isn_alias_bound` and
`defect_n_w24mc_rev2_stale_syn_timewait` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs`.
