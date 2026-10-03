# w24-http-fetch -- the guest's first real HTTP exchange

Successor of `w23-tcp-handshake`, dispatched on
`feat/w24-http-fetch` off `wave1/integration`. w23 proved the
TCP path end to end (SOCK_STREAM -> SYN -> SYN-ACK ->
established -> data both ways -> FIN close, every byte verbatim
on the wire). This lane rides that proven transport: the guest's
first real HTTP request/response -- a real `GET`, a parsed
status line and Content-Length, and EOF on the peer's FIN.

## The exchange

`SOCK_STREAM` socket -> `connect()` to the wire's second served
endpoint 10.0.2.2:80 -> real SYN out -> the wire answers as the
same faithful SYNTHESIZED peer (SYN-ACK with its own ISN
`0x7724_0000`) -> the completing ACK establishes the session ->
the guest `send()`s a real request
`GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n` (37 bytes) -> the
wire parses the request line and serves a staged HTTP/1.0 200:
the headers segment, the body split across two further PSH|ACK
segments, then the peer's own FIN|ACK -- the classic
server-initiated HTTP/1.0 close -> the guest reads to EOF
(`recv()==0` on the wire's FIN), parses the status line
(`HTTP/1.0 200`) and the `Content-Length` header, and checks the
received body byte count equals it -> `close()` -> teardown
clean. The guest-side parse is part of the e2e claim: the bytes
are checked, not just drained.

## Mechanism

Wire side (test-domain, `vmm_smoke` -- zero kernel/src bytes):

- `end_tx_frame` gains a second TCP branch: IPv4, proto 6, dst
  `W21_GW_IP` (10.0.2.2), dport `W24_HTTP_PORT` (80). The :7
  branch is byte-identical -- the two peers are parallel
  machines. Accepted :80 segments pass the same pseudo-header +
  segment checksum fold; `!= 0` drops silently, counted `hcb`.
- **The tracked-connection choice: a bounded SECOND tracked connection
  per service.** The :80 session has its own endpoint
  (`http_lport`/`http_gip`) and live seq edges
  (`http_gnxt`/`http_wnxt`) -- independent of the :7 session's
  `tcp_*` state. The single-connection invariant is kept
  per-service: one tracked session per port, and in this lane
  the sessions are sequential in practice (the :7 session
  closes before the HTTP connect). A foreign SYN while a :80
  session is live is the named bound -- counted `hux`, never
  answered; a SYN from listen or closed (re)opens the next
  session (`hcn` counts served sessions, the ISN offsets by
  `hcn << 12` so seq numbers never alias).
- The peer's honest state walk: `http_st` 0 listen / 1 syn_rcvd
  / 2 serving / 3 fin_sent / 4 closed:
  - **SYN** -> SYN-ACK staged (seq = `W24_ISN`+`hcn<<12`, ack =
    guest seq+1, MSS 1460, window 29200, checksums recomputed).
  - **completing ACK** -> serving (`hes`, `w24 http estab`).
    A FIN riding the completing ACK is consumed into
    `http_gnxt` in the same pass -- the just-established
    segment flows through the serving walk, so the peer's
    FIN|ACK answers the close (the empty-close shape)
    instead of the FIN going unconsumed and the guest's
    next segment landing beyond the live edge -> `hux`
    (the F-W24HF-REV-7 corner, fixed corr-side).
  - **request segment** (plen > 0) -> the request line is
    parsed: `GET /w24` earns the staged 200; any other request
    an honest `404 Not Found` with `Content-Length: 0` (counted
    `hbd`). The 200 is emitted as three staged data segments --
    headers, body first half, body second half -- each PSH|ACK
    with the live ack edge and full checksums, then the peer's
    FIN|ACK; state fin_sent. `Content-Length` is emitted from
    `W24_BODY.len()` itself, so the header can never disagree
    with the bytes on the wire. A FIN riding the request
    segment is consumed with the payload -- one ack edge covers
    both, as a real peer acks.
  - **guest FIN** (fin_sent, seq == edge) -> ACK-of-FIN staged,
    closed (`hcl`, `w24 http closed`). Pure ACKs of the
    response/FIN are accepted silent (`hak`).
  - **dup segments** (seq below the live edge) -> the edge is
    re-ACKed, or the FIN|ACK re-offered while it is out
    (`hdp`). **RST** -> back to listen (`hrs`) --
    endpoint-blind: the arm fires before the endpoint
    match, so a served-port RST from any endpoint resets
    the live session (the same exposure class the w23
    review named). **unexpected**
    (out-of-order beyond the live edge, foreign SYN mid-
    session, unknown endpoint) -> `hux`, never answered. Same
    named bound as :7: in-order delivery only, no reassembly,
    no retransmission beyond the named re-offers.
- The `w15net done:` census appends the :80 ledger after the
  :7 ledger, each per-stage count named: `hcn`/`hsy`/`hya`/
  `hes`/`hrq`/`hbd`/`hsg`/`hak`/`hfa`/`hcl`/`hux`/`hrs`/`hcb`/
  `hdp` -- a clean fetch reads hcn=1 hsy>=1 hya=hsy hes=1 hrq=1
  hbd=0 hsg=3 hfa=1 hcl=1 hux=0 hrs=0 hcb=0.
- The staged-answer queue `pend` grew 4 -> 8 slots: one
  request's 4-packet burst (headers + 2 body + FIN|ACK) plus
  headroom for a colliding :7 answer; still bounded, drops
  still counted `pdr`.

Guest side (`tools/linux-guest/src/net-init.c`, static init):

- After the w23 block's `w23 done` (the :7 session fully
  closed), a fresh `SOCK_STREAM`/`IPPROTO_TCP` socket
  `connect()`s (non-blocking + yield-spin wait, 30 s bound,
  SO_ERROR harvested) to 10.0.2.2:80, `send()`s the 37-byte
  request, `recv()`s in a loop until `recv()==0` (the wire's
  FIN -- the EOF a real HTTP/1.0 close produces), then parses:
  the status line must decode `HTTP/1.0 200`,
  `Content-Length:` is found in the header block, and
  `body == clen` is checked against the received byte count --
  the verdict prints in `w24 status= clen= body= eof= ok=`;
  the body prints verbatim hex in `w24 rxd=`. `close()` then
  `/proc/net/tcp` while the timewait rows still show,
  `w24 done`, park.
- **Tick-free waits (lane-found constraint, all legs).** The
  nested guest has no working periodic tick under the carrier:
  the LAPIC MMIO model is absent so the TSC-deadline vector
  lands spurious, and the PIT/IO-APIC legacy route never
  commits a delivery (`io_dlv=0` on every census). Any kernel
  blocking wait -- `usleep`, a timed `poll`, a timed `recv` --
  parks its caller forever (the post-userspace bound census
  named pid1 parked in `clock_nanosleep`, nr=230), and every
  earlier lane only escaped because the virtio probe's pure-io
  wall finished before init ever slept. Every timed wait in
  the file is now a yield-spin: a `CLOCK_MONOTONIC` deadline
  read straight off the vDSO TSC (advances with no tick at
  all), each `sched_yield()` between checks handing the CPU to
  the probe/driver kworkers -- the wait itself feeds the thing
  it waits on. The `pause()` park stays blocking on purpose:
  it is the designed end-state.

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's segments (SYN-ACK, response segments, FIN|ACK) from
constants + the learned guest endpoint; it is not loopback (the
packets cross the virtio tx/rx queues both directions through
the emulated device) and not a real NIC. Every guest-emitted
byte is real -- the guest's own TCP stack produced the SYN, the
completing ACK, the request segment, the close FIN, and the
interleaved ACKs, all drained through the virtqueue.

## Verdict: PARTIAL (env-blocked)

The mechanism is implemented and gated on both sides; the
carrier cannot currently reach the exchange because the guest
has **no working tick** under this hypervisor boot: every
census reports `io_dlv=0`, `pit_edges=0`, `rtc_fires=0`, and
the LAPIC TSC-deadline vector lands spurious (the LAPIC MMIO
model is absent, so `lapic_clockevent.event_handler` stays
NULL). jiffies never advance, so any kernel-internal blocking
wait parks forever -- the virtio function-driver probe stalls
at `io=3,2 st=5` (reset + bare ACKNOWLEDGE written, then the
probe never returned to write DRIVER -- never a feature read)
and the net device never binds. This is a tip/environment
condition, not the lane's diff: the identical stall reproduces
on the unmodified base 567084fe9 AND on f12a298fc (w23's own
source tree, whose canonical run bound `dok=1` hours earlier)
-- the discrimination logs are committed beside the carrier
(`stall-tip-567084fe9.log`, `stall-w23tree-f12a298fc.log`).
Every earlier lane escaped because init reached the eth0
roster after the probe's pure-io wall; on this boot init gets
there ~9 guest-seconds sooner and hits the first sleeping
wait in lane history. The lane's guest side no longer depends
on the tick at all (yield-spin waits), so the probe stall is
the only remaining bound. A dedicated guest-tick lane
(PIT pin-2/RTC edge delivery -- the model accepts the guest's
ch0 program but never fires) is dispatched to restore the
tick; once it lands this lane's mechanism should reach the
HTTP 200 on the next carrier.

## Evidence

`kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log`
(PARTIAL): the run shows the tick-block verbatim -- the guest
survives the 90 s eth0 wait on yield-spins and reports it
honestly (`w19 netinit fail ifindex tries=20117`), the probe
census stays frozen (`w15net done: ... io=3,2 dfeat=0 st=5
dok=0`), and the run tears down on the `w15 post-userspace
bound: 8192 kernel exits` bound -- it tripped while pid1 sat
parked in `pause()` (`nr=34` on the w18 frame).
The two discrimination carriers sit beside it:
`stall-tip-567084fe9.log` (unmodified tip base, same stall)
and `stall-w23tree-f12a298fc.log` (w23's exact source tree,
same stall -- the env-vs-code discriminator).

Post-tick-lane target needles, unchanged: `w24 http syn seg=`,
`w24 http synack seq=0x77241000 ... staged`, `w24 http estab`,
`w24 http req n=37` + `w24 http req path=ok`, `w24 http seg
seq= ... staged` x3, `w24 http finack staged`, `w24 http
closed`; guest-side `w24 connect pr=1 err=0`, `w24 send rc=37`,
`w24 rx total= eof=1`, `w24 status=200 clen=44 body=44 eof=1
ok=1`, `w24 rxd=` (the served body hex-verbatim), `w24 close
rc=0`, `w24 done`; the w23 session's own chain in the same run
(regression: both sessions pass) + closing census + the
SYS_PROCESS_EXIT teardown marker. Sidecar:
`kernel/logs/solo-integration/w24-http-fetch.cmd.txt`.
