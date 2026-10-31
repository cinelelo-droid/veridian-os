# w25-tcp-listen -- first inbound TCP session, e2e (guest as server)

Listen leg dispatched on `feat/w25-tcp-listen` off
`origin/wave1/integration` (tip `79976ee71`). Every prior TCP
leg was OUTBOUND: w23's handshake + small req/resp on :7,
w24's HTTP fetch + multi-conn on :80, w25's bulk stream --
all guest-connects a SYNTHESIZED peer answered. The inbound
path was never exercised: guest `socket()`+`bind()`+
`listen()`, a remote SYN arriving on the wire, the guest
stack's real syn-recv/backlog/accept-queue path answering
SYN|ACK, `accept()` returning a new fd, request bytes in,
response bytes out, close. This lane proves all of it.

## The rendezvous (answer-on-demand, causal order)

The guest cannot receive a SYN it never announced a listener
for. The rendezvous is a **UDP knock**: the persona's w25tl
block binds :8025, calls `listen(ls, 4)`, then sends a
datagram to the wire's `W25TL_KNOCK` port (10.0.2.2:9425)
carrying `W25TL` + the bound port BE16. `end_tx_frame`
observes the knock on the guest's own transmit stream -- the
same doctrine as every other answer on this wire: staged on
observation, never by time -- and only then stages the peer's
SYN. The causal order is therefore the guest's own:
bind+listen strictly before the SYN.

## The wire side (synthesized CLIENT, test domain)

`vmm_smoke/src/linux_leg.rs` only ([DECISAO]-grade STOP
holds: zero kernel/src bytes). The peer is a full direction
flip of the served arms: the WIRE originates the session.

- The knock arm (the UDP block, `dport == W25TL_KNOCK`)
  validates the datagram's checksum and payload, learns the
  guest endpoint (`lst_gip`/`lst_gmac`/`lst_lport`), draws a
  fresh ISN per session (`W25TL_ISN + conn<<12`), and stages
  a real SYN (MSS 1460 option) built by `w25tl_tcp_seg()` --
  source port `W25TL_EPH` (8425), source the gateway host
  itself (a distinct TCP tuple, not a reply on :7 or :80).
- The ephemeral-port arm (the TCP block, `dport == W25TL_EPH`)
  runs the client state walk: `lst_st` 0 idle / 1 syn_sent /
  2 established / 3 last_ack / 4 closed.
  - The guest's SYN|ACK (sport = the bound port, ack edge =
    the staged ISN+1, checksum valid) is the lane's
    first-half verdict -- the guest stack's syn-recv emitted
    it. On observing it the wire stages the completing ACK
    (whose delivery moves the guest's child socket onto the
    accept queue -- `accept()` returns it) and then the
    request `GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n`.
  - The guest's response bytes are consumed at the live seq
    edge into `lst_rbuf`; the edge ACK is staged back; a FIN
    riding the data (or bare) is consumed the same way and
    answered with the peer's FIN|ACK (`lst_st` -> 3).
  - The guest's final ACK of the peer's FIN confirms the
    close (`lst_st` -> 4, `cls`), and lands the response
    verdict: `rok` = the drained bytes byte-exact equal to
    the persona's written reply
    (`veridian w25tl listen reply\n`, 28 bytes).
  - Below-edge segments re-ACK the edge (and re-offer the
    FIN in last_ack) -- the duplicate arm covers a late
    SYN|ACK retransmit too; beyond-edge and stray segments
    count `lux`; a guest RST returns to idle (`lrs`);
    bad-checksum segments count `lck`, dropped silent.

## The guest side (real listen path, real child socket)

The persona's `w25tl` block (`tools/linux-guest/src/
net-init.c`) runs after the w25b bulk fetch:

1. `socket(AF_INET, SOCK_STREAM)` + `bind` on :8025
   (INADDR_ANY) + `listen(ls, 4)` -> `w25tl bind rc=0`,
   `w25tl listen rc=0`.
2. The knock -> `w25tl knock rc=7` (7-byte payload).
3. `accept` under O_NONBLOCK yield-spins (the tickless guest
   parks any kernel timed wait) until the handshake completes
   -> `w25tl accept fd=<n> peer=10.0.2.2:8425`.
4. Mid-session `/proc/net/tcp` dump -> `w25tl tcpdump begin`
   + the socket table verbatim: the `00000000:1F59 st 0A`
   LISTEN row and the child's `0F02000A:1F59 /
   0202000A:20E9 st 01` ESTABLISHED row -- the syn-recv +
   accept-queue path in the guest's own accounting.
5. `recv_wait` the request -> `w25tl recv rc=39` +
   `w25tl req ok=1` (`GET /w25tl` verbatim).
6. `send` the 28-byte reply -> `w25tl send rc=28`.
7. `close` the child + the listen socket -> `w25tl close
   rc=0`, `w25tl lclose rc=0`.
8. The guest stack's own counter: `/proc/net/snmp`
   Tcp:PassiveOpens across the block ->
   `w25tl snmp passive=<n>`, `w25tl passive-delta=1`.
9. `w25tl done`.

## What the carrier log proves

- **Handshake**: `w25tl knock lport=8025 conn=1`, `w25tl syn
  seq=... dport=8025 staged`, then the guest's answer
  `w25tl synack seq=... ack=... dport=8025` (the real
  listen path's SYN|ACK), `w25tl estab seq=... staged`
  (the completing ACK), `w25tl req n=39 staged`.
- **accept()**: `w25tl accept fd=<n> err=0
  peer=10.0.2.2:8425` -- the child fd the accept queue
  delivered, and the peer tuple matching the wire's
  ephemeral port.
- **Guest-stack ledger**: the mid-session /proc/net/tcp dump
  carries both the LISTEN row (`st 0A`, local :8025) and the
  child (`st 01`, rem 10.0.2.2:8425); `w25tl
  passive-delta=1` -- PassiveOpens counted exactly this
  handshake.
- **Data both ways + byte-exact verdict**: `w25tl req ok=1
  n=39`, `w25tl send rc=28`, the wire's `w25tl rx n=28`,
  and `w25tl closed rok=1` -- the drained stream byte-exact
  the persona's reply.
- **Close**: `w25tl fin`, `w25tl finack staged`, the guest's
  final ACK -> `w25tl closed rok=1`, census `cls=1`.
- **Census names the lane's counters**: the `w25tl done:`
  line reads `lcn=1 knk=1 syn=1 sya=1 est=1 rqs=1 drx=1
  rby=28 aks=1 pak=1 fin=1 fna=1 cls=1 rok=1 lux=0 lrs=0
  lck=0 ldp=0` -- all 18 fields verbatim, printed as a
  second census line so the served `w15net done:` census
  stays byte-identical.
- **No regression**: the serial w23 :7 session, the w24 /w24
  fetch, the w24mc pair, the DNS exchange, and the w25b bulk
  stream all ran clean in the same run (the served-session
  ledgers keep their own fields).

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's SYN, ACKs, request, and FIN|ACK from constants +
the learned guest endpoint; packets cross the virtio queues
both directions but there is no real NIC. Every guest-emitted
byte is real, and the guest's TCP stack did the actual work
of this lane: the syn-recv that emitted the SYN|ACK, the
accept queue that held the child, the child socket that
carried the request in and the response out, and the
FIN/close path on a session the guest never dialed.

## Named residuals (out of scope, unexercised)

- In-order delivery only -- a reordered SYN|ACK or response
  segment beyond the live edge counts `lux` (the named
  bound); the guest's hole-reassembly path stays unproven on
  the inbound direction, same bound as the outbound legs.
- One tracked inbound session at a time: a knock for another
  endpoint while a session is live counts `lux`; the guest's
  backlog queue itself was run with listen(ls, 4) but only
  one connection was ever offered.
- The wire never itself retransmits (no loss on the virtio
  channel, same as every prior lane); the guest's SYN|ACK
  retransmit path is covered by the duplicate arm but was not
  exercised on this host.
- The knock is a rendezvous mechanism, not a protocol: it
  exists so the wire's SYN is caused by the guest's own
  announce frame, preserving the wire's answer-on-demand
  doctrine.

## Verdict: PASS

Lane state: FIXED -- every pinned assertion on this lane's
territory is green against the committed evidence.

A remote SYN arrived on the wire, the guest's real listen
path answered SYN|ACK out of its syn-recv state, accept()
returned a child socket from the accept queue, a 39-byte
request crossed to the guest, a 28-byte response crossed back
byte-exact, and the session closed orderly -- the first
inbound TCP session e2e, with the guest as server.
