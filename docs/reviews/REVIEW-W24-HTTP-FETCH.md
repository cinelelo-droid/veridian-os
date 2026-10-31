# REVIEW W24 HTTP-FETCH -- hostile independent review

Lane under review: `feat/w24-http-fetch`, impl head
`8a459f352` (three lane commits `0587a68d7` / `1dd9eb3de` /
`8a459f352` on base `567084fe9`), merged into
`wave1/integration` at `dbecbdf84` (first-parent side of the
merge is the integration tip `1822e413f`). Subject surfaces:
`docs/tracku/W24_HTTP_FETCH.md`, the committed tip carrier
`kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log`
(199762 lines, sha256
`fbdede72621b98117d104dcb2379ca87cbfdef534959b76b1dadc71e672e146e`
-- matches the committed `.cmd.txt` `iter1_log_sha256`,
recomputed), the two discrimination carriers
`stall-tip-567084fe9.log` (196166 lines) and
`stall-w23tree-f12a298fc.log` (201659 lines), the sidecar
`kernel/logs/solo-integration/w24-http-fetch.cmd.txt`, the
host pins `kernel/tests/r01a-host/src/r_w24_http_fetch.rs`
(13 tests), and the merged source. Upstream controls re-read
from the w23-tcp-handshake carrier
`kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log`
(`dok=1` reference) and the merged `vmm_smoke/src/linux_leg.rs`
/ `tools/linux-guest/src/net-init.c` at tip.

**VERDICT: REVISE -- 0 critical / 0 major / 4 minor / 4 notes.**

Every mechanism claim re-derives SOUND end to end from the
committed artifacts: the wire's :80 peer is a complete,
independent, checksum-gated TCP session machine with its own
endpoint and seq edges; the guest HTTP client is a real
SOCK_STREAM exchange; the yield-spin conversion is total and
honest; and the stall attribution (a pre-existing guest-tick
deficiency, not this lane's diff) is proven by the two
discrimination carriers byte-for-byte. The PARTIAL verdict is
declared on every surface. The defects are
documentation-class: three committed surfaces narrate the
frozen probe one state-write too far ("ACK|DRIVER written" --
the trace shows only reset + bare ACKNOWLEDGE), the
.gitignore comment describes a full exchange the committed
carrier does not contain, the TRACK-U row claims the w23
session ran in the same carrier (its :7 ledger is all-zero),
"11 tests" miscounts 13, and three smaller
evidence/naming notes. Zero production-byte edits by the
review lane; the impl authored zero kernel/src/shared/init
bytes; all authored surfaces are US-ASCII.

## C-1 Mechanism completeness -- SOUND

WIRE (`vmm_smoke/src/linux_leg.rs`, audited at tip, not from
the lane doc): the :80 branch is an `else if dport ==
W24_HTTP_PORT` arm inside the existing IPv4/proto-6/dst-GW
gate, parallel to and disjoint from the `dport == 7` arm.
Constants verified: `W24_HTTP_PORT = 80`, `W24_ISN =
0x7724_0000`, `W23_WIN = 29200`, `W24_BODY` is 44 bytes.
The session machine is independent: `http_lport`/`http_gip`
endpoint, `http_gnxt`/`http_wnxt` seq edges, `http_st` 0/1/2/3/4
walk, own ledger `hcn hsy hya hes hrq hbd hsg hak hfa hcl hux
hrs hcb hdp` appended to `w15net done:` after the :7 ledger.

State-walk arms re-derived: checksum gate
(`w23_tcp_cksum(...) != 0` -> `hcb`, silent drop) precedes all
arms; SYN arm requires `http_st == 0 || == 4 || (== 1 &&
same endpoint)` -- a foreign SYN mid-session falls through to
`hux`, never answered (the named bound holds); completing ACK
requires `flags & ACK && ackn == http_wnxt`; the st==2 request
arm consumes `plen` plus a riding FIN bit into `http_gnxt`
(one ack edge covers both, as narrated), stages the 200
(headers + two body segments, PSH|ACK each) or an honest 404
with `Content-Length: 0` (`hbd`), then the peer's FIN|ACK ->
st=3; st==3 consumes the guest FIN -> ACK + `hcl` -> st=4, or
pure ACKs -> `hak`; below-edge seqs -> `hdp` re-ACK / FIN|ACK
re-offer; beyond-edge / unknown endpoint -> `hux`. RST ->
listen (`hrs`) -- see F-6 on its endpoint-blindness.
`w24_http_head` computes `Content-Length` digits from
`body.len()` itself -- the header can never disagree with the
wire, as claimed. `pend` grew 4 -> 8 slots, still bounded,
drops still counted `pdr`. ISN offsets by `hcn << 12` -- seq
space never aliases across sessions.

GUEST (`tools/linux-guest/src/net-init.c`, audited at tip):
SOCK_STREAM socket -> `fcntl` O_NONBLOCK -> `connect()` to
`htonl(0x0a000202)`/`htons(80)` -> `wait_fd(POLLOUT, 30s)` ->
`SO_ERROR` check -> `send()` the 37-byte `GET /w24
HTTP/1.0\r\nHost: veridian\r\n\r\n` -> `recv_wait()` loop to
`recv()==0` (the wire's FIN) -> parse `HTTP/1.0 ` prefix +
status digits + `\r\n\r\n` boundary + `Content-Length` digits
+ `body == (size_t)clen` -> `w24 status=%d clen=%d body=%zu
eof=%d ok=%d` + `w24 rxd=` hex -> `close()` -> `/proc/net/tcp`
dump -> `w24 done`. The :7 session (w23 block) runs and
closes before the :80 connect; the ifindex-fail path `goto
park`s cleanly. The single-connection-per-service invariant
is respected on both sides.

## C-2 Stall attribution -- SOUND (narrated one step late; see F-1)

The pre-existing guest-tick bound is honestly evidenced on
all three committed carriers:

- The frozen virtio probe is identical on every log:
  `w15net done: cfg=171,25 io=3,2 dfeat=0 acc=0 st=5 dok=0
  fok=0 ...` (carrier :199748; stall-tip :196152; w23tree
  :201645), `w19 diag net=lo` (no eth0 ever appears).
- The complete io trace on the carrier is five status-port
  accesses: `w15 io wr off=20 n=1 v=0x0` (reset, :25843),
  `rd v=0x0` x2 (:25858, :25873), `wr v=0x1` (bare
  ACKNOWLEDGE, :25888), `rd v=0x1` (:31474, matching the
  sysfs diag `status=0x00000001`). `io=3,2` = 3 reads + 2
  writes = `st=5` accesses. The DRIVER bit (0x2 -> 0x3) was
  never written; the probe froze between the ACK write and
  the DRIVER write, a step earlier than the surfaces narrate
  (F-1). blk and rng show the identical 5-access freeze
  (`w17 blk`/`w17 rng` io traces + `dok=0`), so the stall is
  boot-wide, not net-specific.
- Tick deficiency verbatim: `w12 done: pit_edges=0
  rtc_fires=0` (:199725), `w16intx done: ... io_dlv=0
  vec30=0` (:199743), `w23 done: vec30=0 ... due=15654`
  (:199744) -- 15654 LAPIC-deadline commit sites the guest
  treats as spurious (no LAPIC MMIO model, so the
  `lapic_clockevent` handler stays NULL). The w23tree
  discriminator carries `vec30=10` + `io_raise=11` -- the
  fabricated sparse ticks f12a298fc still had -- and stalls
  identically, which is consistent with the lane's own
  reading (the fabrication was the only sparse tick, not a
  live periodic source).
- On the two pre-yield-spin trees (stall-tip, w23tree), pid1
  wedges in `clock_nanosleep nr=230` (`w18 frame pid=1
  comm=0x74696e690x0 nr=230`, stall-tip :196124 / w23tree
  :201620) and never reaches the fail print -- the run dies
  silently. On the carrier (this lane's code), the yield-spin
  survives the whole 90 s deadline and reports
  `w19 netinit fail ifindex tries=20117` (:154524), then
  `goto park` skips the roster; pid1 sits parked in `pause()`
  (`nr=34`, :199720) -- the designed end-state -- until the
  `w15 post-userspace bound: 8192 kernel exits` teardown
  (:199707) via `SYS_PROCESS_EXIT` (:199762). The doc's
  "post-init park bound" names a bound that does not exist
  (F-8).
- Discrimination is complete: identical stall on unmodified
  base 567084fe9 AND on w23's tree f12a298fc (whose canonical
  run bound `dok=1`, `tsy=1 ... tcl=1 tux=0 trs=0` clean --
  carrier :320824), so the bound is pre-existing and
  environment-wide, not this lane's diff.
- The lane's own tick-block pin
  (`log_records_the_tick_block`) is green and names the same
  needles; the two exchange pins
  (`log_records_full_fetch`, `log_body_is_verbatim`) are the
  declared expected-red pair.

## C-3 The yield-spin tools change -- SOUND, masks no signal

`git diff` re-derived: `mono_ms()` reads CLOCK_MONOTONIC via
vDSO (TSC direct, no jiffies), `spin_step()` = 4 ms quiet
compute + `sched_yield()`, `spin_ms()`, `wait_fd()` (poll(0)
loop against the wall deadline), `recv_wait()` (EAGAIN retry
with deadline, returns -2 on expiry). Every timed wait in the
file is converted: the w19 ifindex wait (600x`usleep(100ms)`
-> 90 s yield-spin), w19 tx pacing, the w21 arp/ping waits
(SO_RCVTIMEO -> O_NONBLOCK + recv_wait), the w23
connect/recv/eof waits, and the w24 connect + response loop.
`grep` confirms zero `usleep(`/`SO_RCVTIMEO`/timed-`poll(`/
`nanosleep` calls remain (only comments name them); the
single remaining blocking call is `pause()` at the park --
deliberate, the designed end-state. Errors propagate
honestly (poll errors return verbatim; timeouts return 0 /
-2 distinctly), so no real signal is masked: a refused
connect, a truncated response, or a missing FIN each lands
as its own census/mark, not a wedge. This is the difference
between an honest bounded miss and an unkillable one --
proven differentially against the stall logs.

## C-4 PARTIAL declaration + bookkeeping -- SOUND (surfaces mostly honest; see F-*)

- PARTIAL declared on every surface: doc verdict line,
  TRACK-U row, sidecar VERDICT, lib.rs END-decl comment, and
  the commit subjects (`PARTIAL, env-blocked`).
- Carrier identity: sha256 + 199762 lines recompute to the
  `.cmd.txt` `iter1_log_sha256` record exactly.
- The lane's own expected-red pair is correctly classified
  (paired suite: the only w24-module reds are the two
  declared pins; `log_records_the_tick_block` green).
- Sorted MODS/ROWS admits verified (`r_w24_http_fetch` after
  `r_w23_tcp_handshake`; `| w24-http-fetch |` after
  `| w23-tcp-handshake-rev |`); END decl at :20190 with the
  successor_admits hatch.
- `git show` scope audit: the three lane commits touch
  linux_leg.rs, net-init.c, the pin file, lib.rs, doc,
  sidecar, carriers, .gitignore, TRACK-U -- ZERO
  kernel/src/shared/init bytes.
- US-ASCII verified on every authored surface by byte scan
  (doc, sidecar, pin file, net-init.c all clean; the lane's
  added lines in linux_leg.rs clean -- the file's
  pre-existing non-ASCII comments are untouched).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  clean at tip; `bash tools/check-abi-freeze.sh` PASS.

## Findings

### F-W24HF-REV-1 (m): the frozen probe is narrated as "ACK|DRIVER written" -- DRIVER was never written

Three committed surfaces describe the stall one state-write
too far: the lane doc ("st=5 (ACK|DRIVER written, never a
feature read)", :139) and the sidecar twice ("(ACK|DRIVER
written, no feature reads)" :21; "status ACK|DRIVER written
once" :41). The committed io trace shows the complete status
sequence on all three virtio functions: `wr v=0x0` (reset)
then `wr v=0x1` (bare ACKNOWLEDGE) -- five accesses total
(`io=3,2 st=5`), DRIVER (0x3) never written, matching the
guest's own sysfs readback `status=0x00000001`. The probe
froze between the ACKNOWLEDGE write and the DRIVER write --
the attribution substance (env-bound stall) is unaffected,
but the surfaces assert a register write the log does not
contain.

FIXED: the three surfaces name the committed trace (reset +
bare ACKNOWLEDGE written; the probe never returned to write
DRIVER).

### F-W24HF-REV-2 (m): the .gitignore comment claims the committed carrier records the full exchange

`.gitignore` :531-535 describes the w24-http-fetch evidence
dir as a carrier that "records the full HTTP exchange
verbatim -- SYN, the staged SYN-ACK, the GET request, headers
+ staged body + the peer's FIN|ACK, the guest's FIN/close,
and the second peer's census ledger". The committed carrier
contains zero exchange bytes (`hcn=0 ... hdp=0`, no `w24`
guest marks at all) -- it records the env-blocked stall plus
the two discrimination carriers. This is a stale
expected-outcome comment left un-corrected after the tick
block made that outcome unreachable -- the same defect class
as F-W23PU-REV-1.

FIXED: the comment names the committed content (the
tick-block stall + the two discrimination logs).

### F-W24HF-REV-3 (m): "11 tests" miscounted on two surfaces

The impl sidecar SCOPE bullet (:95) and the TRACK-U row
(:1129) both claim "11 tests"; the committed pin file has 13
`#[test]`s. FIXED: the count is corrected on both surfaces.

### F-W24HF-REV-4 (m): the TRACK-U row claims the w23 chain ran in the same carrier -- its :7 ledger is all-zero

The `| w24-http-fetch |` row (:1129) closes with "the w23
session's own chain runs in the same carrier (regression:
both pass)". On the committed carrier the :7 ledger is
all-zero (`tsy=0 sya=0 tes=0 tdt=0 ... tdp=0`, :199748) --
the w23 session never ran on this boot: the `w19 netinit
fail` parks the whole network roster before either session.
Both exchanges are post-tick-lane targets, not results the
committed carrier records.

FIXED: the row names the committed outcome (both sessions
unreached on this carrier; the w23 regression rides the same
tick unblock).

### F-W24HF-REV-5 (n): the sidecar's `due=15339` needle is attributed to the carrier it isn't from

The sidecar EVIDENCE section (headed "what the committed log
carries verbatim") cites `w23 done: ... due=15339` (:44).
The committed carrier prints `due=15654` (:199744); 15339 is
the stall-tip discrimination log's value (:196148). FIXED:
the needle names the carrier's own value (or is attributed
to its own log).

### F-W24HF-REV-6 (n): the :80 RST arm is endpoint-blind, unnamed

`flags & W23_RST` resets the live :80 session to listen
(linux_leg.rs :5548) BEFORE the `sport == http_lport &&
gip == http_gip` endpoint match (:5562) -- a RST to port 80
from any endpoint tears down the tracked session. This is the
same exposure class the w23 review charged as F-W23TCP-REV-3
and the w23 corr lane named; the w24 lane doc enumerates
"RST -> back to listen (hrs)" without the blindness. FIXED:
a lane surface names the arm's endpoint-blindness (the w23
doc convention: "endpoint-blind").

### F-W24HF-REV-7 (n): a FIN riding the completing ACK is accepted without consuming the FIN

The syn_rcvd arm (:5567) requires `flags & ACK && ackn ==
http_wnxt` -- a FIN+ACK completing the handshake satisfies
the gate and moves the machine to serving WITHOUT consuming
the FIN into `http_gnxt`; the next segment then lands beyond
the live edge -> `hux`. The shape is inherited verbatim from
the :7 peer's identical arm (:5237) and consistent with the
named in-order bound, but no surface names the corner.
FIXED: the doc names the arm shape (a FIN on the completing
ACK is taken as the completion; the FIN itself is
unconsumed, so the next segment counts `hux`).

### F-W24HF-REV-8 (n): "the post-init park bound" names no bound that exists

The lane doc (:164) says the run "tears down on the post-init
park bound". No bound by that name exists; the bound that
fired is `w15 post-userspace bound: 8192 kernel exits`
(:199707), tripping while pid1 sat parked in `pause()`
(`nr=34` on the w18 frame, :199720) -- the same bound the
wedge runs hit. FIXED: the doc names the fired bound
verbatim.

## What was NOT charged

- The :80 census fields missing from the TRACK-U row's
  clean-fetch enumeration (`hak`, `hdp`) -- the row lists a
  selection of fields, not the full ledger; the census print
  carries all fourteen.
- The `vec30=10` presence on the w23tree discriminator --
  consistent with f12a298fc predating the irq-storm fix; it
  strengthens (does not falsify) the "no live periodic tick"
  attribution, since the stall is identical with and without
  the fabricated sparse ticks.
- `pend_drop`/`hux`/`hdp` print bounds (<=4/<=8) -- bounded
  honesty, by design.
- The `w18` frame's `comm=0x74696e690x0` hex encoding of
  "init" -- the print shape is the lane's, not a defect.

## Evidence

`kernel/logs/rev-w24-http-fetch/evidence-slices.log`
(verbatim needle slices from all three carriers + the w23
control line), `source-audit.log` (the :80 arm ordering, the
yield-spin helpers, the guest w24 block, the impl commit
scope audit), `suite-failed-diff.txt` (paired base-vs-HEAD
FAILED-name comm diff). Host pins:
`kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs`.
Sidecar:
`kernel/logs/solo-integration/rev-w24-http-fetch.cmd.txt`.

## Corrective addendum (corr-w24-http-fetch)

All eight findings are addressed on `corr/w24-http-fetch`
(branched off the `wave1/integration` tip carrying this
review's merge, `6cea376ba`). Finding text above is
unchanged; each row names where the correction landed. Seven
closures are doc/record-side; F-W24HF-REV-7 is a real
state-machine fix in the :80 peer walk
(`vmm_smoke/src/linux_leg.rs`, the lane's declared test
domain). Zero `kernel/src`/`shared`/`init`/`tools` bytes.
No corrective carrier re-run is owed: the exchange stays
unreached under the same pre-existing guest-tick bound the
w24-guest-tick lane owns, and the committed carrier stays
the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W24HF-REV-1 | CLOSED | The three surfaces now name the committed trace: the lane doc ("reset + bare ACKNOWLEDGE written, then the probe never returned to write DRIVER -- never a feature read") and the impl sidecar twice (VERDICT + the frozen-probe EVIDENCE bullet: "status writes were reset + bare ACKNOWLEDGE once (DRIVER never written)"); the impl pin's tick-block comment is corrected on the same terms. Re-derived in `corr_rev1_stall_narrated_honestly`. |
| F-W24HF-REV-2 | CLOSED | The `.gitignore` comment now names the committed content: the env-blocked stall verbatim (the frozen probe's five status-port accesses, the yield-spin ifindex fail, the parked pid1, the clean teardown) plus the two discrimination carriers. Re-derived in `corr_rev2_gitignore_names_stall`. |
| F-W24HF-REV-3 | CLOSED | Both surfaces now count the pin file's real 13 `#[test]`s (impl sidecar SCOPE bullet + TRACK-U row), re-counted live off the file in `corr_rev3_test_count_recounted`. |
| F-W24HF-REV-4 | CLOSED | The TRACK-U `| w24-http-fetch |` row now names the committed outcome: the w23 session's chain is equally unreached on this carrier (its :7 ledger is all-zero -- the ifindex fail parks the whole net roster before either session); both exchanges are post-tick-lane targets riding the same unblock. Re-derived in `corr_rev4_row_names_committed_outcome` (the all-zero :7 ledger re-read off the carrier). |
| F-W24HF-REV-5 | CLOSED | The sidecar EVIDENCE needle now names the carrier's own value `due=15654` (re-read off the committed log in `corr_rev5_due_needle_own_value`). |
| F-W24HF-REV-6 | CLOSED | The lane doc's state walk now names the arm endpoint-blind verbatim: "the arm fires before the endpoint match, so a served-port RST from any endpoint resets the live session". Re-derived in `corr_rev6_rst_arm_named_blind`. |
| F-W24HF-REV-7 | CLOSED | Real fix, not narration: the syn_rcvd arm is no longer an `else if` -- a segment that just completed the handshake flows through the serving walk in the same pass, so a FIN (or payload) riding the completing ACK is consumed by the st==2 arms (the empty-close shape: `http_gnxt` +1, FIN|ACK staged, st=3) instead of stranding the guest's next segment beyond the live edge -> `hux`. The lane doc names the corner and the consumed shape. Re-derived in `corr_rev7_fin_on_completing_ack_consumed`. |
| F-W24HF-REV-8 | CLOSED | The lane doc now names the fired bound verbatim -- `w15 post-userspace bound: 8192 kernel exits`, tripping while pid1 sat parked in `pause()` (`nr=34` on the w18 frame). Re-derived in `corr_rev8_fired_bound_named`. |

Defect pins:
`defect_m_w24hf_rev1_stall_narrated_past_driver`,
`defect_m_w24hf_rev2_gitignore_overclaims_carrier`,
`defect_m_w24hf_rev3_test_count_miscount`,
`defect_m_w24hf_rev4_row_claims_w23_chain_ran`,
`defect_n_w24hf_rev5_due_needle_wrong_log`,
`defect_n_w24hf_rev6_rst_arm_endpoint_blind_unnamed`,
`defect_n_w24hf_rev7_fin_on_completing_ack_unnamed`, and
`defect_n_w24hf_rev8_park_bound_misnamed` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs`.
