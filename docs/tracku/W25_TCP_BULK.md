# w25-tcp-bulk -- sustained multi-segment TCP bulk transfer, e2e

Bulk leg dispatched on `feat/w25-tcp-bulk` off
`origin/wave1/integration` (tip `deaf14cb5`). Prior legs proved
single-shot TCP -- w23's handshake + small req/resp, w24's
multi-connection concurrency, the 3-segment `/w24` HTTP
response. What none of them exercised: a stream large enough
to force dozens of sequential peer-to-guest segments, sliding
seq/ack tracking sustained across the whole flow, reassembly
across segment boundaries in the guest's own stack, and the
guest consuming until the peer's FIN arrives mid-stream. This
lane proves all of it.

## The wire side (synthesized peer, test domain)

`vmm_smoke/src/linux_leg.rs` only ([DECISAO]-grade STOP holds:
zero kernel/src bytes). A `GET /w25` request on :80 arms the
bulk session:

- `w25_bulk_request()` recognizes `GET /w25` (method token +
  exact path + SP/CR delimiter -- `/w25x` cannot alias). The
  request consumes only its payload edge; a FIN riding it is
  left to the fin-only arm (one consume site).
- The arm stages a headers segment (`HTTP/1.0 200 OK` +
  `Content-Length: 10240` generated from the length constant,
  so the headers can never disagree with the stream) and
  records the serving ledger: endpoint learned from the
  request's own source tuple, `bulk_edge` = send edge after
  headers, `bsum` seeded to the FNV-1a-64 offset.
- `w25_bulk_pump()` is the live producer: every guest frame
  observed while the stream is live tops the 8x256B pending
  queue up again (call sites: `end_tx_frame`'s tail -- the
  request's first fill + every ack-driven refill -- and
  `rx_fill`'s head-packet pop, the drain-side sustainment).
  Neither side's cadence can starve the other, and the queue
  can never burst the whole body -- the guest's ACKs pace the
  stream honestly.
- Each body segment carries `seq = http_wnxt`, which is also
  `bulk_edge` from the previous stage -- seq[i] ==
  seq[i-1] + len[i-1] by construction, and the pump
  re-verifies the edge before every stage (`bos` counts an
  edge slip, `brt` an edge-behind re-serve; both stayed 0).
- When the body's last byte is staged the pump queues the
  peer's FIN|ACK (`bfn`) and transitions the session to
  fin_sent; a guest FIN arriving mid-stream aborts the unsent
  tail honestly (`bulk_on` cleared, the peer's FIN|ACK
  closes what was served).

## The guest side (real TCP, real verify)

The persona's `w25b` block (`tools/linux-guest/src/net-init.c`)
opens a third :80 session after the w24mc pair:

1. `connect` + `wait_fd` -> `w25b connect pr=1 err=0`.
2. `send` of `GET /w25 HTTP/1.0\r\nHost: veridian\r\n\r\n`
   (37 bytes) -> `w25b send rc=37`.
3. `recv_wait` loop into a 16 KiB buffer until `recv()==0` --
   the peer's FIN as EOF -> `w25b rx total=10282 eof=1`
   (42 header + 10240 body bytes).
4. Minimal HTTP parse (status, `\r\n\r\n` boundary,
   Content-Length vs delivered body) -> `w25b status=200
   clen=10240 body=10240 eof=1 ok=1`.
5. Byte-exact verify: every body byte re-derived through the
   wire's own fill formula (`(i*31 + (i>>4) + 0xa5) & 0xff`)
   and the whole body folded with FNV-1a-64 ->
   `w25b verify bad=0 sum=0x4987125ebbc4d925`. A count alone
   could miss a swapped or duplicated segment; the fold cannot.
6. The guest stack's own counters as the second ledger --
   `/proc/net/snmp` Tcp:RetransSegs and `/proc/net/netstat`
   TcpExt:TCPOFOQueue over the whole run ->
   `w25b snmp retrans=0 ofo=0`.
7. `close` -> `w25b close rc=0`, then `w25b done`.

## What the carrier log proves

- **Handshake + request**: `w25 bulk req n=37 seq=...`, then
  `w25 bulk hdr seq=0x77243001 n=42 staged` (:80 session #3's
  ISN, `W24_ISN + 3<<12`).
- **Dozens of honestly-chained segments**: 52 `w25 bulk seg`
  lines, seqs 0x7724302b .. 0x77245803, each exactly
  prev+len (51 segments of 200 bytes + a 40-byte tail) --
  well over the lane's >= 10-segment / >= 8 KiB bar.
- **Byte-exact end to end**: the wire's served-body fold
  `bsum=0x4987125ebbc4d925` equals the guest's received-body
  `sum=` verbatim; `bad=0` byte mismatches.
- **FIN after data, close ledger clean**: `w25 bulk fin
  staged`, guest reads EOF, `w25b close rc=0`; the :80 close
  ledger counts `hcl=3` (all three sessions) and `hcn=3`.
- **Census names the lane's counters**: final `w15net done`
  reads `bsg=52 bby=10240 bos=0 brt=0 bak=17 bfn=1
  bsum=0x4987125ebbc4d925` -- segments-served,
  bytes-delivered, out-of-order count, retransmit count, the
  sliding-ack count, the FIN flag, the fold -- appended after
  `hdp=` so prior census literals are untouched.
- **No regression**: the serial w23 :7 session, the w24 /w24
  fetch, the w24mc concurrent pair, and the DNS exchange all
  ran clean in the same run (tux/trs/tcb/tdp/hux/hrs/hcb/hdp
  all 0, `pdr=0` -- the pending queue never dropped).

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's segments from constants + the learned guest
endpoint; packets cross the virtio queues both directions but
there is no real NIC. Every guest-emitted byte is real, and
the guest's TCP stack did the actual work of this lane: it
tracked the seq space across 52 segments, reassembled the
body, generated the pacing ACKs, and held the close ledger.

## Named residuals (out of scope, unexercised)

- The stream is strictly in-order by construction -- the
  lane's own brief defers non-contiguous arrivals; the guest's
  reassembly-of-holes path stays unproven (the `bos`/`brt`
  anomaly counters and the guest's `ofo=` SNMP counter exist
  to name it when a harder leg asks).
- Segment size is fixed at 200 bytes (52 segments). The queue
  depth (8) and frame bound (256) are the wire's own constants;
  varying-MTU or loss-injection streams are a later leg.
- `bak` counts pure-ACKs at the live edge for the bulk session
  -- mid-stream while `bulk_on`, and post-FIN while `bulk_fin`
  (the wire's drain is not ack-gated, so on this host the
  guest's sliding-ack stream lands almost entirely in the
  post-FIN window; both arms feed the same ledger). Post-FIN
  acks still count into `hak` as before -- the ledgers overlap
  by design.
- Retransmit paths on the wire side: `brt` counts a served-seq
  edge slip (never fires on an honest run); the wire never
  itself retransmits (no loss on the virtio channel, same as
  every prior lane).

## Verdict: PASS

Lane state: FIXED -- every pinned assertion on this lane's
territory is green against the committed evidence.

A 10 KiB body streamed through the guest's real TCP stack in
52 seq-chained segments, read to the peer's FIN, verified
byte-exact two ways (formula re-derivation + matching FNV-1a
folds on the wire's serve ledger and the guest's receive
ledger), guest-side SNMP counters clean (`retrans=0 ofo=0`),
close ledger clean, all prior sessions unregressed.

## Evidence

`kernel/logs/w25-tcp-bulk/carrier-release.host-smp1-m768.log`
(+ `.cmd.txt` invocation record). Sidecar:
`kernel/logs/solo-integration/w25-tcp-bulk.cmd.txt`.
Host pins: `kernel/tests/r01a-host/src/r_w25_tcp_bulk.rs`.
