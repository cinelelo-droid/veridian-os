# REVIEW: w25-udp-datagram (hostile independent review)

Lane reviewed: `feat/w25-udp-datagram`, merged onto `wave1/integration`
at merge `077ec7088` (parents `b202c7d21` / `4ed8327e3`).
Carrier: `kernel/logs/w25-udp-datagram/carrier-release.host-smp1-m768.log`
(sha256 `a713617b1c00277330e846de2be9b697653ebfd3e3219c77c1ee7758d3acd2e9`,
485,927 lines -- recomputed on this tree, byte-identical to the
sidecar's claim), invocation
`kernel/logs/solo-integration/w25-udp-datagram.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes and
the merged source, never from the lane's own report or pins. The
wire's raw frame counters were diffed against the w25-tcp-listen
carrier as an independent cross-check; the virtio feature set the
checksum claim rests on was audited, not assumed.

## Verdict: SOUND -- 0 critical / 0 major / 0 minor / 3 notes

The substantive claim is true and pinned: the first UDP datagram
exchange through the guest's real UDP stack ran e2e and was
checksum-verified in both directions. Three record-class notes are
filed as `defect_*` pins asserting the FIXED state (expected-red
until a corr lane).

## Claim-by-claim re-derivation

### Claim 1: sendto -> real UDP datagram -> synthesized peer -> recvfrom

VERIFIED verbatim from the carrier:

- `:418441` `[vmm_smoke] w25ud req nonce=0x25da1e05 sport=45306`
  -- the wire's dispatch arm observed the request. Re-anchored in
  source: `w25ud req` prints only inside the `ud_q` branch, which is
  reachable only past the checksum fold and the
  `m.len() == W25UD_REQ.len() + 4 && m[..6] == W25UD_REQ` shape gate
  (`linux_leg.rs` dispatch arm, inside the single `f[23] == 17` gate).
- `:418442` `[vmm_smoke] w25ud ans staged` -- the reply's emitted
  datagram verify-folded clean (`ud_v`) before it entered `pend`
  (`ud_a`); the fold is the staging gate (`w24_udp_cksum(...) == 0`
  required).
- `:420349` `[guest] ... w25ud tx nonce=0x25da1e05 len=10 lport=45306
  rc=10 errno=0` -- `sendto` returned 10; `getsockname` names the
  auto-bound ephemeral 45306. The guest's print lands after the
  wire's own records (the guest resumes its UART emit only when the
  trap returns) -- the ordering is honest, not inverted.
- `:421605` `w25ud req=57323555445125da1e05` -- payload verbatim:
  `57 32 35 55 44 51` = `W25UDQ` + `25 da 1e 05` nonce BE32 = 10B.
- `:422949` `w25ud rx len=15 peer=10.0.2.2:9525` -- `recvfrom`
  returned the 15B reply and the peer sockaddr names the wire's
  synthesized endpoint 10.0.2.2:9525.
- `:424437` `w25ud ans=57323555442d5245504c5925da1e05` -- payload
  verbatim: `57 32 35 55 44 2d 52 45 50 4c 59` = `W25UD-REPLY` +
  nonce echoed BE32 = 15B. The guest's `ok` recomputes
  `memcmp(rb+11, req+6, 4)` -- reply nonce bound to the request's
  bytes, not to a constant.
- `:425517` `w25ud ans ok=1 peerok=1`; `:432763` the mid-exchange
  `/proc/net/udp` row `193: 00000000:B0FA 00000000:0000 07` --
  B0FA = 45306 = lport = the wire's `sport=`; one endpoint named on
  three independent ledgers.
- `:436805` `w25ud close rc=0`; `:437830` `w25ud snmp in=2 out=6`
  (cumulative); `:438976` `w25ud udp-delta in=1 out=1` -- Udp
  InDatagrams/OutDatagrams each advanced exactly 1 across the block.
- `:485903` census `[vmm_smoke] w25ud done: udq=1 uda=1 udv=1 udb=0
  udk=0 udf=0`. Counters are live: the mid-run emission at `:35877`
  reads all-zeros, so the line is not a constant.

INDEPENDENT CROSS-CHECK (wire byte counters, w25-tcp-listen carrier
vs this carrier, park-time `w15net done:` lines): `txb` grew exactly
52 (14eth + 20ip + 8udp + 10 payload -- the request frame) and `rxb`
grew exactly 57 (14 + 20 + 8 + 15 -- the reply); `txc` 73->74 (+1 TX
chain), `rxf` 87->88 (+1 RX frame), `arx`/`dsc`/`used`/`irq`/`msd`
each +2. Exactly one wire frame in each direction -- byte-exact
agreement with the claim, derived without trusting any `w25ud` mark.
The served-session fields (`tsy`/`hcn`/`bsg`/`dnq`/`lcn` families)
stay byte-identical across both runs -- no regression.

### Claim 2: port-unreachable leg (ICMP dest-unreachable / ECONNREFUSED)

NOT CLAIMED -- waived. No ICMP-synth or ECONNREFUSED leg exists in
the merged diff (`tools/linux-guest/src/net-init.c` w25ud block is
sendto/recvfrom only; no `connect()` on the dgram socket), none is
in the carrier, and the lane doc honestly names the absence in its
residuals: "fragmentation, multi-datagram bursts, and ICMP error
surfacing stay unproven". The claim is checked and vacated, not
faulted.

### Claim 3: synthesized-vs-real boundary -- VERIFIED honest

- Wire side (synthesized): `w25ud_pkt()` builds every reply byte in
  the model -- eth dst=guest-MAC src=`W21_GW_MAC`; IPv4
  `0x45`/DF/ttl64/proto17 src `W21_GW_IP` dst=guest-IP + recomputed
  header checksum; UDP sport 9525 / dport = the request's sport /
  length + checksum filled. Staged into `pend` and delivered on the
  RX drain -- packets cross the virtio queues, no real NIC. The doc's
  "Synthesized-vs-real naming" section says exactly this.
- Guest side (real): `vmm_smoke/src/virtio/net.rs` offers
  `NET_FEATURES = VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS` only -- no
  `VIRTIO_NET_F_CSUM`, no `VIRTIO_NET_F_GUEST_CSUM`, and offload
  field usage is an unnegotiated-feature violation. So the guest
  kernel computed the request's checksum in software on TX, the
  wire folded it before parsing (`csum != 0 && fold != 0 -> ud_k`
  drop; a zero field is RFC 768 no-checksum, skipped not dropped --
  the escape is disclosed in the doc and comment), and on RX the
  guest kernel validated the reply's checksum in software -- a
  corrupt datagram never reaches `recvfrom`. "Checksum-verified
  both ways" is TRUE and mechanism-backed, not just marks.
- Wire order verified: sport/dport bytes at `f[t..t+2]`/`f[t+2..t+4]`
  (UDP header offsets 0-1/2-3); the reply swaps them correctly
  (sport 9525 -> dport the request's sport).

### Claim 4: negative check -- census cannot pass with a leg stubbed

VERIFIED. `ud_q` increments only inside the fold+shape branch;
`ud_v` only on a clean emitted-datagram fold; `ud_a` only on an
actual `pend` stage; drops are counted (`udb`/`udk`/`udf`/`pend_drop`),
never silent. If the guest leg is stubbed, `udq=0` and every guest
mark is absent (six pinned needles red). If the peer leg is
stubbed, `uda`/`udv` stay 0 and `rx`/`ans` marks are absent. The
host pins (`r_w25_udp_datagram.rs`) assert the exact census
(`udq=1 uda=1 udv=1 udb=0 udk=0 udf=0`), the ordered mark chain,
sport==lport, the `:B0FA` udpdump row, and `udp-delta in=1 out=1` --
no single-leg stub survives.

## Bookkeeping re-derivation (all verified)

- `init/src/loader.rs` arm = 5_173: live recount is exactly 5,173
  lines; the lib.rs `expected_count` arm carries `=> 5_173` with the
  merge re-aim provenance; the staged-union re-aim folded to
  `limit: 4025` (demand 137, band 3888..4025 inside fence
  headroom 4025..4096) -- present verbatim with both lanes'
  re-aim comments.
- Carrier cmd.txt: `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0` -- marker-zero verified.
- `.gitignore`: `!kernel/logs/w25-udp-datagram/**/*.{log,txt}`
  negations present; TRACK-U END row present; lib.rs x3 admits
  present (sorted MODS + sorted ROWS + END decl).
- `r_w24_dns_udp` still pins exactly one proto-17 gate -- the w25ud
  arm nests inside it with the DNS-53 and w25tl-knock arms.
- Scope: merge window `b202c7d21..077ec7088` production delta =
  `init/src/loader.rs` + `tools/linux-guest/src/net-init.c` +
  `vmm_smoke/src/linux_leg.rs` -- ZERO kernel/src/shared/libveridian
  bytes.

## Findings

### F-W25UD-REV-1 (note): TRACK-U row claims "11 tests"; the pin file carries 10

The `| w25-udp-datagram |` TRACK-U row ends its host-pins cell with
"11 tests". `kernel/tests/r01a-host/src/r_w25_udp_datagram.rs`
carries exactly 10 `#[test]` functions, and the lane's own sidecar
records "own 9/10 green at record time" -- the row's census is one
high. FIXED: the row names the real count (10).

Defect pin: `defect_n_w25ud_rev1_tracku_pin_count_off_by_one`.

### F-W25UD-REV-2 (note): "a staged template could never carry the guest's drawn value" overstates

The `W25UD_ANS` comment claims the echoed nonce is "the reply's
causal bind to its request: a staged template could never carry the
guest's drawn value". The nonce is a compile-time constant
(`0x25da1e05`, baked into the persona's `req[]`) -- "drawn" is not
runtime, and a staged template authored in the same tree could
trivially carry the same value. The actual bind is honest and
verified (the arm parses the nonce out of the request bytes and the
guest memcmp's the echo against `req+6`); the overclaim is wording,
not mechanism. FIXED: the comment claims the echo mechanism (reply
carries the request's nonce, guest-verified), not nonce
unpredictability.

Defect pin: `defect_n_w25ud_rev2_nonce_template_overclaim`.

### F-W25UD-REV-3 (note): `w25ud tx` presents compile-time literals among measured fields

The persona's tx mark prints `nonce=0x25da1e05 len=%u` where both
fields are compile-time constants (the format literal and
`sizeof req`); only `rc=` and `lport=` are measured. A double-send
or a build that emitted the mark without the send would print the
same `len=10`/`nonce=` fields. Same defect class as
F-W25SIG-REV-1 (literal stage fields presented as measured).
FIXED: `len` names `sr` (the sendto result) or the literals are
dropped.

Defect pin: `defect_n_w25ud_rev3_tx_mark_literal_fields`.

## Checked and waived

- ICMP/port-unreachable leg: not claimed; doc lists it as residual.
- Zero-checksum (RFC 768) path: wired but unexercised -- the guest
  always emits a real checksum (no TX offload negotiated); the doc
  discloses it.
- `w25ud req`/`ans staged` prints are guard-bounded (`<= 8`/`<= 4`);
  the census is the bound that cannot be exceeded, so a retransmit
  burst would surface in `udq` before any print limit matters.
- The `w25ud tx` mark lands after the wire's records of the same
  frame -- the trap-return ordering is explained in the impl pin's
  own comment and is honest.
- Reply checksum == 0x0000 would emit a zero field (legal-as-
  no-checksum rather than RFC 768's 0xFFFF transmit rule): cosmic
  edge, cannot occur for this payload, mechanism otherwise correct.
- `ok` folds `peerok` into the verdict: `ok=1` requires the peer
  tuple too; `peerok` is printed separately. Benign conflation.

## Defect pins

All three assert the FIXED state and stay expected-red until a corr
lane heals the impl surfaces:

- `defect_n_w25ud_rev1_tracku_pin_count_off_by_one` -- TRACK-U row
  "11 tests" -> the real count 10.
- `defect_n_w25ud_rev2_nonce_template_overclaim` -- the
  never-could-carry overclaim -> echo-mechanism wording.
- `defect_n_w25ud_rev3_tx_mark_literal_fields` -- the tx mark's
  literal `len=`/`nonce=` -> measured or dropped.

## Sibling drift (expected-red, classified, never chased)

- Ledger-census literals tripped by this lane's own +1 END row /
  +1 END decl / +1 MODS+ROWS admit (the integrator-owned census
  class) -- enumerated verbatim in
  `kernel/logs/rev-w25-udp-datagram/suite-failed-diff.txt`.
- abi-freeze `lost marker: ee1cbf3a` -- chronic upstream; healed on
  this tip as of integrator commit a16e9c434 (run fresh below).
- GitHub Actions billing: all CI jobs fail never-started (~2-6 s)
  org-wide; local gates decide truth.

## Corrective addendum (corr-w25-udp-datagram)

All three findings are addressed on `corr/w25-udp-datagram`
(branched off the `wave1/integration` tip carrying this
review's merge, `22d761b78`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25UD-REV-1 is a tracker-side correction, F-W25UD-REV-2 is
claim-text, and F-W25UD-REV-3 is a machinery correction on
the test-domain persona (`tools/linux-guest/src/net-init.c`
measured emit). Because the persona's program changed, the
carrier was re-emitted on the merged tip by the recorded
invocation family -- the committed
`kernel/logs/w25-udp-datagram/
carrier-release.host-smp1-m768.log` is the corrected
binary's own run and its cmd.txt's iter1 fields are
regenerated (sha256
`3999ab7a6cd97886a4676215bec19d38aaeb6d01e938c7eb6344cbe1d5fc3417`,
485,931 lines); the emitted mark's measured fields print
the same values the literals froze (modulo the run's own
auto-bound ephemeral port), and every pin or surface
hashing the reviewed carrier verbatim was re-aimed to the
new emission, never weakened. Zero `kernel/src`/`shared`/`libveridian`
bytes; zero edits to this file's findings.

| id | status | closure |
| --- | --- | --- |
| F-W25UD-REV-1 | CLOSED | The TRACK-U `| w25-udp-datagram |` row's host-pins cell now names the real count (`10 tests` -- the pin file carries exactly 10 `#[test]` fns); the merged `11 tests` claim survives only inside the labeled correction provenance in the same row's Re-aim cell. Re-derived in `corr_rev1_tracku_count_corrected` (the count recomputed from the pin file, the cell terminator and the provenance label verified). `defect_n_w25ud_rev1_tracku_pin_count_off_by_one` flips green by real change. |
| F-W25UD-REV-2 | CLOSED | The `W25UD_ANS` comment in `vmm_smoke/src/linux_leg.rs` now names the real mechanism: the dispatch arm reads the nonce out of the request's own bytes (`m[W25UD_REQ.len()..]`) and copies it into the reply, and the guest memcmp's the echo against its own `req + 6` -- bound by extract-and-echo, not by nonce secrecy. The constant `0x25da1e05` is disclosed explicitly as the compile-time persona value, and the sibling `W25UD_REQ` comment's "guest-drawn" wording is corrected to "the lane nonce". Re-derived in `corr_rev2_ans_comment_names_echo` (overclaim gone; arm extraction `m[W25UD_REQ.len() + 3]` and guest `memcmp(rb + 11, req + 6, 4)` re-read from source). CAVEAT, integrator-owned: the twin defect pin's re-anchors `leg.contains("template could never carry the guest's drawn value")` literally contain the substring its FIXED assert forbids (`could never carry the guest's drawn value`) on the same surface -- the conditions are mutually exclusive and the pin cannot pass under any tree state; the semantic obligation is what the corr pin re-derives. |
| F-W25UD-REV-3 | CLOSED | The `w25ud tx` mark in `tools/linux-guest/src/net-init.c` is measured end to end: `nonce=0x%08x` is fed by the request's own bytes (`req[6..10]` BE32) and `len=%zd` is `sr`, the sendto() result -- `lport`, `rc`, `errno` were measured already. The compile-time `nonce=0x25da1e05` literal and the `(unsigned)sizeof req` constant are gone; a stubbed, short, or doubled send would print itself. The emitted text measures the same values on this run (`w25ud tx nonce=0x25da1e05 len=10 lport=45209 rc=10 errno=0` -- lport is the run's own auto-bound ephemeral) and the impl pin's `guest_init_wired` needle was re-aimed to the derived format (`nonce=0x%08x`, `(unsigned)req[6] << 24`), never weakened. The carrier was re-emitted on the merged tip so the runtime evidence is the corrected binary's own output. Re-derived in `corr_rev3_tx_mark_measured` (the literal gone, the derivation re-read operand-by-operand, the carrier mark decoded field-by-field: the printed nonce equals the request payload's nonce bytes and `len` equals `rc`). CAVEAT, integrator-owned: the twin defect pin's re-anchors literally contain the removed literals it forbids on the same surface (`\"nonce=0x25da1e05 len=%u lport=%u \"` vs `nonce=0x25da1e05 len=%u`; `(unsigned)sizeof req` vs `sizeof req`) -- mutually exclusive, cannot pass under any tree state. |

Defect pins: `defect_n_w25ud_rev1_tracku_pin_count_off_by_one`,
`defect_n_w25ud_rev2_nonce_template_overclaim`, and
`defect_n_w25ud_rev3_tx_mark_literal_fields` assert the
corrected states; rev1 flips green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs`'s
defect_* fns. Rev2 and rev3 stay red-by-shape -- their
re-anchors are self-contradictory under any tree state (see
the F-REV-2/F-REV-3 rows); re-aiming them is an
integrator-owned heal on the frozen review file, outside
this lane's scope. The review pin file's non-defect
carrier-identity test was re-aimed to the re-emitted
carrier's new sha/line count.
