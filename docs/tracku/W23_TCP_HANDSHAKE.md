# w23-tcp-handshake -- the guest's first real TCP session

Successor of `w21-arp-resolve`/`w21`+`w19`/`w20`/`w15`, dispatched
on `feat/w23-tcp-handshake` off `wave1/integration`. The prior net
lanes proved virtio_net end-to-end into L3/L4: the guest bound the
driver (w15), emitted real TX frames (w19/w20 UDP), resolved ARP
on demand (w21 who-has -> staged reply -> REACHABLE), and
completed an ICMP echo round-trip (w21: request out, SYNTHESIZED
reply in -- honestly named). TCP was never attempted. This lane
drives the guest's first real TCP session and proves every stage.

## The session

`SOCK_STREAM` socket -> `connect()` to the wire's served endpoint
10.0.2.2:7 -> the guest egresses a real SYN -> the wire answers as
a faithful peer (SYN-ACK, see below) -> the guest's stack
completes the three-way handshake and `connect()` returns -> real
data both ways (`send()` drains a TX segment to the wire; the
wire pushes a staged reply segment `recv()` returns) -> the
orderly close (`shutdown(SHUT_WR)` egresses the guest FIN; the
wire answers FIN|ACK; on FIN|ACK receipt the guest's own TCP
stack emits the final ACK itself -- the TIME_WAIT transition,
not a `close()` segment -- so `w23 tcp closed` lands BEFORE
the drained `shutw`/`eof`/`close` marks, guest prints
trickling byte-wise through COM1 VM-exits; the peer's FIN
also surfaces as `recv()==0`) -> teardown clean.

## Mechanism

Wire side (test-domain, `vmm_smoke` -- zero kernel/src bytes):

- `end_tx_frame` (the w21 answer-on-demand classifier) gains a
  TCP branch: IPv4, proto 6, dst `W21_GW_IP` (10.0.2.2), dport
  `W23_SVC_PORT` (7). Every accepted segment passes the TCP
  checksum check -- pseudo-header + segment folded, `!= 0` drops
  it silently and counts `tcb`, exactly what a real peer does.
  No checksum offload exists on this virtio_net feature set
  (MAC|STATUS only), so the guest emits full checksums and the
  wire's segments carry full checksums.
- The peer's honest state walk, one connection tracked by the
  guest endpoint learned on its SYN (`tcp_lport`/`tcp_gip`) with
  live seq edges each way (`tcp_gnxt`/`tcp_wnxt`):
  - **SYN** (flags SYN, no ACK, state listen/syn_rcvd) ->
    SYN-ACK staged: seq = the wire's own ISN `0x7723_0000`,
    ack = guest seq+1, window 29200, MSS 1460 option, IPv4+TCP
    checksums recomputed. A retransmitted SYN re-stages the
    SYN-ACK (idempotent in syn_rcvd). Endpoint-blind: ANY
    served-port SYN while `tcp_st <= 1` re-learns the tracked
    endpoint (`tcp_lport`/`tcp_gip` overwrite unconditionally),
    so a foreign SYN in syn_rcvd hijacks the session.
  - **completing ACK** (state syn_rcvd, seq == `tcp_gnxt`,
    ack == `tcp_wnxt`) -> established. `w23 tcp estab` marks it.
  - **data segment** (established, plen > 0) -> an ACK of the
    advanced edge, then the staged reply `W23_REPLY`
    ("veridian w23 tcp reply\n", 23 bytes) as PSH|ACK -- two
    packets through `pend[4]` for a legible ledger.
  - **guest FIN** (established) -> one FIN|ACK segment (the
    ACK-of-FIN and the peer's FIN, seq = `tcp_wnxt`), state
    last_ack.
  - **final ACK** (last_ack, ack == `tcp_wnxt`) -> closed.
    `w23 tcp closed` marks it.
  - **dup segments** (seq below the live edge) -> the edge is
    re-ACKed (or the FIN|ACK re-offered in last_ack) -- the
    peer's honest retransmit answer, counted `tdp`.
  - **RST** -> back to listen, counted `trs`. Endpoint-blind:
    the arm fires before the endpoint match, so a served-port
    RST from any endpoint resets the session.
  - **unexpected** segments (out-of-order beyond the live edge,
    stray SYN in established, unknown endpoint on the served
    port) -> counted `tux`, never answered. In-order delivery
    is the lane's named bound: no reassembly, no retransmission
    of the wire's own segments beyond the named re-offers.
    The two endpoint-blind arms above are the peer's fidelity
    simplification -- defensible inside the one-tracked-
    connection bound, now named.
- The `w15net done:` census carries the peer ledger verbatim:
  `tsy`/`sya`/`tes`/`tdt`/`tka`/`trp`/`tfi`/`tfa`/`tcl`/`tux`/
  `trs`/`tcb`/`tdp` -- a clean session reads tsy>=1 sya=tsy
  tes=1 tdt>=1 trp>=1 tka>=tdt tfi=1 tfa=1 tcl=1 tux=0 trs=0
  tcb=0.

Guest side (`tools/linux-guest/src/net-init.c`, static init):

- After the w21 blocks, a `SOCK_STREAM`/`IPPROTO_TCP` socket
  `connect()`s (non-blocking + `poll`, 30 s bound, SO_ERROR
  harvested) to 10.0.2.2:7, `send()`s "veridian w23 tcp data\n"
  (22 bytes), `recv()`s the staged reply (23 bytes, payload
  printed verbatim hex in `w23 rxd=`), `shutdown(SHUT_WR)`s,
  observes `recv()==0` on the peer's FIN, `close()`s, then dumps
  `/proc/net/tcp` while the timewait row still shows.

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds the
peer's segments from constants + the learned guest endpoint; it
is not loopback (the packets cross the virtio tx/rx queues both
directions through the emulated device) and not a real NIC. Every
guest-emitted byte is real -- the guest's own TCP stack produced
the SYN, the completing ACK, the data segment, the FIN, and the
final ACK, all drained through the virtqueue to the wire.

## Evidence

`kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log`
-- verbatim needles: `w23 tcp syn seg=` (the SYN's tx bytes),
`w23 tcp synack seq=0x77230000 ... staged`, `w23 tcp estab`,
`w23 tcp data n=22`, `w23 tcp reply n=23 staged`, `w23 tcp fin`,
`w23 tcp finack staged`, `w23 tcp closed`; guest-side `w23
connect pr=1 err=0`, `w23 send rc=22`, `w23 recv rc=23`, `w23
rxd=7665...790a`, `w23 shutw rc=0`, `w23 eof rc=0`, `w23 close
rc=0`, `w23 done`; closing census + the SYS_PROCESS_EXIT
teardown marker. Sidecar:
`kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt`.
