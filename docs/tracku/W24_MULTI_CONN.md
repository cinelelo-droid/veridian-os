# w24-multi-conn -- two concurrent guest TCP connections, e2e

Concurrency leg dispatched on `feat/w24-multi-conn` off
`origin/wave1/integration` (tip `daf08698e`). The wire's peer
model tracks per-service connection state -- the
`W23_SVC_PORT` (:7) echo session on the `tcp_*` fields, the
`W24_HTTP_PORT` (:80) HTTP session on `http_*`, dispatched
by dest port in `end_tx_frame` -- but every prior leg
exercised them strictly serially: w23's :7 session closed
completely before w24's :80 SYN. That leaves a real
question unanswered: can the model
hold TWO connections open at once, or was the "two tracked
conns" claim a serialized illusion? This lane proves the
former, honestly -- and fixes the one real defect it
uncovered.

## The model defect (found, fixed, pinned)

The :7 peer walk's SYN arm gated on `self.tcp_st <= 1`
(listen or syn_rcvd). After the first :7 session reached
`closed` (`tcp_st == 4`), a second SYN fell through the whole
arm chain to `tux` -- the "listener" died with its first
session. A real peer's accept queue does not die with a
session, and the :80 walk already got this right
(`http_st == 0 || http_st == 4` re-listens, `http_conn`
counting sessions, ISN offset per session).

Fix (`vmm_smoke/src/linux_leg.rs`, the declared test domain):
a new `self.tcp_st == 4` re-listen arm immediately after the
pinned `<= 1` arm and before the RST arm. It re-learns the
guest endpoint (`tcp_lport`/`tcp_gip`/`tcp_gnxt`), derives
the session ISN as `W23_ISN + (tcp_cls + 1) << 12` (session
index = confirmed closes + 1, so conn #2 serves under seq
`0x77232000` -- seqs never alias across connections), stages
the SYN-ACK, and prints ` conn=` on the syn line. The pinned
`<= 1` gate text is preserved verbatim; `kernel/src` carries
zero bytes of this lane ([DECISAO]-grade STOP respected).

## The concurrent session (what the persona does)

After the serial w23/w24 sessions (regression baseline --
both still run end-to-end first), the `w24mc` block:

1. Opens `as` (SOCK_STREAM -> 10.0.2.2:7) and `bs`
   (SOCK_STREAM -> 10.0.2.2:80), both `O_NONBLOCK`.
2. Issues `connect(as)` THEN `connect(bs)` BEFORE awaiting
   either -- both SYNs are on the wire while neither
   handshake has completed. Two half-open connections in
   flight: the proof cannot be serialized.
3. `wait_fd` on both; on success prints `w24mc both-open=1`
   and dumps `/proc/net/tcp` -- ONE read showing remote rows
   `0202000A:0007` and `0202000A:0050` together.
4. Interleaved data: `send(as)` the 26-byte
   `veridian w24mc tcp a-data\n`, then `send(bs)` the 37-byte
   `GET /w24` request -- each send rides the other's live
   window.
5. A's echo reply drains first and must be the 23-byte
   `veridian w23 tcp reply\n` VERBATIM (memcmp + hex dump) --
   the cross-talk check: a cross-wired peer would hand A B's
   HTTP bytes; a seq mixup would hang the recv on deadline.
6. `shutdown(as, SHUT_WR)` while B is mid-response -- the
   guest-initiated close path exercised inside B's window.
7. B drains to the peer's FIN (server-initiated close), same
   status/Content-Length parse as the serial fetch.
8. A's final `recv` reads the peer's own FIN|ACK EOF --
   `rc=0`, never B's bytes.
9. Close order guest-side: B first (its FIN answers the
   server's close while A sits in last-ack), then A. Peer
   order was already B-then-A (server FIN at req time, A's
   FIN at shutdown) -- FINs-in-either-order in both
   directions.

## What the carrier log proves

- **Both handshakes, conn=2**: `w23 tcp syn sport=... conn=2`
  + `w23 tcp synack seq=0x77232000` (:7 re-listen ISN) and
  `w24 http syn sport=... conn=2` + `w24 http synack
  seq=0x77242000` (:80 session #2). Both SYN prints precede
  BOTH estab lines.
- **Per-conn seq/ack**: `w23 tcp estab ... ack=0x77232001`
  vs `w24 http estab ... ack=0x77242001` -- each completing
  ACK lands on its own session's seq edge.
- **Interleaved segments**: `w23 tcp data n=26` then
  `w24 http req n=37` inside the overlap; `w23 tcp fin seq=`
  (guest-initiated A close) while B's response segments were
  already streaming; `w23 tcp closed` (A's final ACK) then
  `w24 http closed` (B's guest FIN).
- **No cross-talk, guest-verified**: `w24mc a reply-ok=1` and
  `w24mc a rxd=` hex-decodes to the :7 reply byte-exact;
  `w24mc b status=200 clen=44 body=44 eof=1 ok=1` and
  `w24mc b rxd=` decodes to `W24_BODY`; `w24mc a eof rc=0`.
- **Ledger clean**: last `w15net done:` -- `tsy=2 sya=2
  tes=2 tdt=2 trp=2 tfi=2 tfa=2 tcl=2` on :7 and `hcn=2
  hsy=2 hya=2 hes=2 hrq=2 hbd=0 hsg=6 hfa=2 hcl=2` on :80;
  anomalies `tux=0 trs=0 tcb=0 tdp=0 hux=0 hrs=0 hcb=0
  hdp=0`, `pdr=0` -- the 8-deep staged-reply FIFO never
  overflowed even with A's ack+reply, B's 4-segment response
  + finack, and A's finack staged inside the same overlap.

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's segments from constants + the learned guest
endpoint; it is not loopback (the packets cross the virtio
queues both directions) and not a real NIC. Every
guest-emitted byte is real. One tracked session per service
at a time remains the bound: concurrent means :7 live WHILE
:80 is live -- a second SYN on the SAME port mid-session is
still `tux`/`hux` territory, unchanged.

## Named residual (out of scope, unexercised)

The :7 walk keeps its pre-existing `else if self.tcp_st == 2`
serving-arm shape -- the same latent F-7-class corner the
w24 review named on :80 (a FIN riding the completing ACK
would be accepted without consuming the FIN flag). This
lane's w24mc session sends FIN standalone after estab (the
guest's `shutdown` lands its own segment), so the corner
stays unexercised; zero bytes changed. Also pre-existing:
the :7 `<= 1` arm re-learns the endpoint on any SYN in
syn_rcvd without an endpoint match (the :80 arm checks
`sport`/`gip` there) -- same story, named for the ledger.

## Verdict: PASS

Two TCP sessions genuinely concurrent end to end: both
handshakes overlapped, interleaved data with correct
per-conn seq/ack, both close directions in both orders,
byte-verbatim replies on both conns, zero anomaly counters.
The one model defect found (the :7 listener dying at
`closed`) is fixed in the test domain and pinned.

## Evidence

`kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log`
(+ `.cmd.txt` invocation record). Sidecar:
`kernel/logs/solo-integration/w24-multi-conn.cmd.txt`.
Host pins: `kernel/tests/r01a-host/src/r_w24_multi_conn.rs`.
