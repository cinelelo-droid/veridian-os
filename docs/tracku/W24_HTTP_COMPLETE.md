# w24-http-complete -- the HTTP exchange, e2e on the merged tip

Completion leg of `w24-http-fetch`, dispatched on
`feat/w24-http-complete` off `wave1/integration` (tip
9cda4952a). The impl lane merged PARTIAL: the mechanism (guest
HTTP client + the wire's :80 second tracked connection) was a
reviewed, corrected, compilable truth, but the carrier could
not reach the exchange -- the guest had no working tick and
the virtio probe froze at `st=5`/`dok=0` mid-negotiation.
`w24-guest-tick` (merged f0dd1563e) landed the faithful LAPIC
TSC-deadline comparator (`consumer.rs` `guest_tsc()` reads the
real `_rdtsc()`; `tsc_deadline` arms verbatim from the guest's
MSR write; fires deliver src=due on vec 0xec), so the guest's
jiffies advance and kernel-internal waits wake. This lane is
the named re-run: zero production bytes, the verbatim carrier
evidence under `kernel/logs/w24-http-complete/`, and host pins
asserting the FIXED state.

## The exchange (now observed, not just implemented)

`SOCK_STREAM` -> non-blocking `connect()` to 10.0.2.2:80 ->
the wire's SYNTHESIZED peer answers SYN-ACK (per-session ISN
`0x7724_0000` + `hcn<<12`, so session 1 acks under seq
`0x77241000`) -> the completing ACK establishes -> `send()`s
the 37-byte `GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n` ->
the wire parses the request line (`req path=ok`) and serves
the staged HTTP/1.0 200: headers segment + the body split
across two further PSH|ACK segments + the peer's FIN|ACK (the
server-initiated close) -> the guest recv()s to `recv()==0`,
parses `HTTP/1.0 200` and `Content-Length: 44`, checks the
received body byte count equals it, prints the body verbatim
hex (`w24 rxd=`) -> `close()` -> `/proc/net/tcp` -> `w24 done`
-> park. The guest-side parse is part of the e2e claim.

## What the re-run verifies

- **The bound is dead in the run, not just the source**: the
  net function's probe completes negotiation -- the `w15net
  done:` census reads `dok=1` with feature-ok reads and queue
  enables counted; the impl lane's frozen signatures (`st=5
  dok=0`, `w19 netinit fail ifindex`) are absent. The guest's
  own tick census (`w23 done:`) carries real `fires=` through
  the due path (`fires <= due+wake`), `apolls=` counted, and
  `vec30=0 io=0 pic=0` -- no fabrication reintroduced.
- **The peer walk is correct in merged truth**: the corr
  `F-W24HF-REV-7` fix is present -- the :80 syn_rcvd arm is a
  plain `if self.http_st == 1` followed by a standalone `if
  self.http_st == 2` (NOT `else if`), so a FIN or payload
  riding the completing ACK is consumed by the serving arms in
  the same pass (one ack edge covers data+FIN). Verified at
  `vmm_smoke/src/linux_leg.rs`; zero vmm_smoke bytes in this
  lane's delta.
- **The exchange lands verbatim, in order**: `w24 http syn
  seg=` -> `w24 http synack seq=0x77241000 ... staged` -> `w24
  http estab` -> `w24 http req n=37` + `req path=ok` -> `w24
  http seg seq=` x3 (headers + two body segments) -> `w24 http
  finack staged` -> `w24 http closed`; guest-side `w24 connect
  pr=1 err=0`, `w24 send rc=37`, `w24 rx total=` with `eof=1`,
  `w24 status=200 clen=44 body=44 eof=1 ok=1`, `w24 rxd=`
  decoding byte-identical to `W24_BODY`, `w24 close rc=0`,
  `w24 done`.
- **The :7 regression session is intact in the same run**: the
  w23 chain (`synack seq=0x77230000` -> estab -> `data n=22`
  -> FIN both ways -> `w23 tcp closed`) precedes the fetch,
  and its ledger keeps the clean shape.
- **Census needles honest**: on the last `w15net done:` --
  :80 `hcn=1 hsy>=1 hya=hsy hes=1 hrq=1 hbd=0 hsg=3 hfa=1
  hcl=1 hux=0 hrs=0 hcb=0`; :7 `tsy>=1 sya=tsy tes=1 tdt=1
  tka>=1 trp>=1 tfi=1 tfa=1 tcl=1 tux=0 trs=0 tcb=0`.

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's segments from constants + the learned guest
endpoint; it is not loopback (the packets cross the virtio
queues both directions) and not a real NIC. Every
guest-emitted byte is real. `W24_HTTP_PORT` (80) remains a
bounded SECOND tracked connection per service: one tracked
session per port, foreign SYN mid-session -> `hux`.

## Observed residual (named, not fixed -- out of scope)

The :7 peer walk keeps its own pre-existing `else if
self.tcp_st == 2` shape -- the same latent F-7-class corner
the w24 review named on :80 (a FIN riding the completing ACK
would be accepted without consuming the FIN flag, stranding
the guest's next segment beyond the live edge -> `tux`).
Unexercised by this session: the w23 close's FIN arrives
standalone after estab, and the corr review scoped only the
:80 copy. Named here for the ledger; zero bytes changed.

## Verdict: PASS (exchange complete)

The full HTTP exchange lands verbatim on the merged tip; both
service ledgers and the tick census are honest; the run ends
on the designed `w15 post-userspace bound: 8192 kernel exits`
end-state teardown bound (the `w18 err bound:` teardown print
follows) before its terminal marker `[vmm_smoke] exiting;
teardown via SYS_PROCESS_EXIT`.

## Evidence

`kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log`
(+ `.cmd.txt` invocation record). Sidecar:
`kernel/logs/solo-integration/w24-http-complete.cmd.txt`.
Host pins: `kernel/tests/r01a-host/src/r_w24_http_complete.rs`.
