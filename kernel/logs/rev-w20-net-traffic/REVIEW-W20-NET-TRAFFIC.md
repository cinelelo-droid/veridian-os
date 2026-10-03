# REVIEW: w20-net-traffic (hostile independent review)

Lane: `rev-w20-net-traffic` (branch `rev/w20-net-traffic`)
Subject: `feat/w20-net-traffic`, PR #275, merged at `d3749bbe9`
into `wave1/integration` (first parent `75c67cb33`).
Docs under review: `docs/tracku/W20_NET_TRAFFIC.md`, the
`| w20-net-traffic |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w20-net-traffic.cmd.txt`, pin file
`kernel/tests/r01a-host/src/r_w20_net_traffic.rs`, the paired
`r31_1` assert edit, and the `vmm_smoke`/`tools/linux-guest` diff.
Canonical log under review:
`kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log`
(sha256 `289dfdd63bdab0f7...`, 259,454 lines -- both re-derived
verbatim). Pre-fix baseline under review:
`kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`
(100,583 lines).
Scope: read-only on production files and lane files; every claim
re-derived independently from source and committed artifacts.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 2 notes

The milestone claim itself is SOUND and re-derives in full: the
guest really did push a real virtio_net frame out the TX queue
(`txk=1` is a guest-originated doorbell-page fault draining a
guest-posted descriptor chain, not model self-injection) and the
model really did serve an authored frame into guest-posted RX
buffers that the GUEST's own counters prove consumed
(`/proc/net/dev` `eth0` rx=42B/1pkt verbatim at line 208526).
Both test-domain fixes are mechanically correct and match the
upstream/QEMU shapes claimed. Zero `kernel/src` bytes. The
post-merge suite FAILED set is byte-identical to the pre-merge
tip's -- zero lane-caused reds is verified, not just claimed.
The bound is honestly named (SYNTHETIC, ARP INCOMPLETE
corroborated verbatim). The charges are narration defects: one
miscounted transcript, one misattributed bound mechanism that
propagated into a pin docstring and a net-init comment, one
uncommitted-evidence citation, one census misquote.

## Verified claims (independent re-derivation)

### C-1 `txk=1` is a REAL guest frame -- SOUND

`txk` counts NPFs on the TX doorbell page, fired by the guest's
own MMIO write. The committed log carries the guest-originated
event pair verbatim: `w19 bell q=1 gpa=0x10001000` at line
187994 and, three lines earlier, the drained chain's head
`w19 tx frame=0x330x330x00x00x00x160x20x76...` at 187991 -- an
IPv6-multicast autoconf emit (dst `33:33:00:00:00:16`, ethertype
`0x86dd`, ICMPv6 MLD body `0x3a`) built by the guest kernel, not
authored by the model. The second printed frame at 188860 is
the AF_PACKET probe (dst `52:55:0a:00:02:02`, etype `0x88b5`,
payload `veridian w20 raw`), matching guest-side `rawtx rc=30`
at 190121 and the 30-byte emit length in `net-init.c`. Three
`netinit tx n=` UDP sends at 191405/192880/194355 (rc=23 each)
produce ARP who-has traffic past the netdev dump -- the
guest-visible `tx=248B/4pkts` at 208526 is a mid-run snapshot,
not the final drain. `txc=11 txb=742` count post-header chunk
bytes through the `service_tx` bounce path; `atx=43159` is
per-exit polls, correctly named in the bound section. `dsc=12`
descriptor pops vs `txc=11` chunks is coherent (first chain's
header desc carries no wire bytes after the 12-byte
virtio_net_hdr skip). No self-injection path touches `txk`.

### C-2 `rxk=1` proven by GUEST counters -- SOUND

`rxk` counts NPFs on the RX doorbell page: `w19 bell q=0
gpa=0x10000000` at 187924, followed by the served-frame head
`w19 rx frame=0x20x760x650x720x690x64...` at 187926 -- dst
`02:76:65:72:69:64` (the LEG_MAC), src `52:55:0a:00:02:02`,
ethertype `0x0806`, the authored `W15_RX_FRAME` ARP reply.
Guest-side proof is verbatim: `/proc/net/dev` at 208526 reads
`eth0: 42 1 0 0 0 0 0 0 | 248 4 0 0 0 0 0 0` -- rx_bytes=42
is exactly the served frame length (census `rxb=42 rxf=1`).
Consumption is also proven causally: `w14 irq inject
addr=0xfee00000 data=0x25` at 187925 is the RX-queue MSI that
made the guest stack account the buffer.

### C-3 The notify-cap fix -- SOUND

Pre-fix `vmm_smoke/src/virtio/pci.rs` emitted the notify
capability's `length` field as `NOTIFY_ELEM_BYTES` (4) while
`bar_size[NOTIFY_BAR]` already carried `notify_len` -- the BAR
advertised the whole region, the cap field named one doorbell
element. Post-fix the cap emit passes `notify_len =
(NQ * NOTIFY_MULTIPLIER).next_power_of_two()`; `NOTIFY_ELEM_BYTES`
survives only as the constant and inside `queue_notify`'s
in-page bound (`in_page >= NOTIFY_ELEM_BYTES`), which is the
correct residual use. One cap-emit site serves all three virtio
functions -- no other function still publishes a 4-byte notify
length. The guest-side bound check is quoted correctly:
`off * notify_offset_multiplier + 2 > cap.length` -> -ENOMEM;
q0 passes (`0*0x1000+2 <= 4`), q1 fails (`0x1002 > 4`), and for
NQ=2 `notify_len = 0x2000 > PAGE_SIZE` pushes the guest onto the
per-VQ `pci_iomap_range` path, matching QEMU's whole-region
`cap.length` shape. Runtime corroboration: the post-fix trace
binds both queues on distinct vectors (`w14 net done:
vec=0x0,0x1,0x2 vprog=3`).

### C-4 The LINK_UP fix -- SOUND (with one evidence-class note)

Pre-fix `W12_CFG` published `status = 0` (LINK_DOWN); post-fix
line 5440 of `linux_leg.rs` constructs the wire config with
`net::STATUS_LINK_UP`. Guest-visible effect is verbatim:
`carrier=1` at 195551, `oper=up` at 196531, then real TX counts
at 208526. The linkwatch/`dev_deactivate` -> `noop_qdisc`
mechanism is the correct kernel path for carrier-off egress
drop (drops below `ndo_start_xmit`, so the avail ring never
advances and the TX doorbell page is never written). The one
gap is evidence class: the `npf=1 txk=0` intermediate state
(post-notify-fix, pre-LINK_UP) is quoted as observed/measured
in the doc, sidecar, and TRACK-U row, but no committed log
carries a `dok=1` census with `txk=0` -- only the final `npf=2
txk=1` state is committed (F-W20NT-REV-3).

### C-5 `dok=1 qen=2` on all three functions -- SOUND

Net: `w15net done` census at 259439 -- `dok=1 fok=2 qpgm=18
qen=2 st=15`, status read `0xf` at 42336 (ACK|DRIVER|
FEATURES_OK|DRIVER_OK), `qen=2` matches the two queue_enable=1
writes in the io trace (42270, 42294). Blk: `w14 blk done` at
259429 -- `vec=0x0,0x1,0xffff vprog=2 dec=1 msi=1`, bound and
delivering. Rng: `w14 rng done` at 259431 -- `dec=3 msi=3`. The
three-function binding claim is honest.

### C-6 IRQ path -- SOUND

`w14 irq inject addr=0xfee00000` verbatim; exactly 11 net
deliveries (data `0x25` x1 + `0x26` x10) matching census
`irq=11 msd=11`; `w14 net done: dec=11,0,0,0 msi=11,0,0,0`;
`w14 done: msi_delivered=15 msi_seen=15 latched=15` = 11 net +
3 rng + 1 blk, self-consistent.

### C-7 Synthetic-RX bound honesty -- SOUND on the bound, defect on the mechanism

The bound's bottom line is honest and corroborated: RX is named
SYNTHETIC/`W15_RX_FRAME` in doc, pin, and TRACK-U; the guest
ARP table at 213354 reads `10.0.2.2 0x1 0x0 00:00:00:00:00:00 *
eth0` -- flags `0x0`, INCOMPLETE, exactly as claimed. The
mechanism attributed to it is wrong (F-W20NT-REV-2).

### C-8 Scope + suite claims -- SOUND

Merge diff `75c67cb33..d3749bbe9` touches `.gitignore`,
TRACK-U, `docs/tracku/W20_NET_TRAFFIC.md`, the two lane log
files, lib.rs, `r31_1.rs`, `r_w20_net_traffic.rs`,
`net-init.c`, `linux_leg.rs`, `pci.rs` -- zero `kernel/src`
bytes, zero kernel `*.rs` outside `kernel/tests`. Suite at the
merge tip: `8830 passed / 493 failed / 19 ignored`; suite at the
pre-merge first parent: `8824 / 493 / 19`; the sorted FAILED-name
`comm -13/-23` diff is EMPTY both directions -- the merge added
zero reds and the +6 pass delta is exactly the six new
`r_w20_net_traffic` tests. The sidecar's literal `8772/510`
belongs to the lane-head worktree snapshot (different union) and
is labeled as such; the claim's substance -- lane pins green,
zero lane-caused reds -- holds at the merged tip. `r31_1`'s
paired assert now checks `cap.length == (NQ*MULTIPLIER)
.next_power_of_two()`; green at tip.

## Findings

### F-W20NT-REV-1 (m) -- the wedge transcript ran THREE passes, not "TWICE"

`docs/tracku/W20_NET_TRAFFIC.md` lines 33-36: "the guest ran the
whole vq-setup loop TWICE (per-vq vector policy, then shared)".
The committed baseline it quotes
(`kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`)
carries THREE passes: q0 vec `0x1` writes at 42797/43491/44177
(three attempts), q1 vec `0x2` at 43025/43719 and `0x1` at 44405
(two per-vq attempts, then one shared attempt), three `0xffff`
vector-NONE teardown writes at 43085/43779/44465, then status
`0x8b` at 44565. The doc's own quoted census encodes the same
count: `noff=6` is six `queue_notify_off` reads = 3 attempts x 2
queues, `qsz=12` is 3 x 2 x (write+readback), `qpgm=48` matches
three full two-queue programs. The doc under-counts by one pass
and drops that the per-vq policy was tried twice before the
shared fallback. The defect-pin asserts the corrected text.
Corrected state: the narration says three passes (two per-vq
vector attempts, one shared) or drops the count.

### F-W20NT-REV-2 (m) -- the bound misattributes the ARP failure to fields; it is ordering

The doc's Bound section: "the reply's fields do not satisfy the
pending `10.0.2.2` solicitation" and "matching the
solicitation's spa/tpa pair is successor-lane work". The
committed frame bytes contradict the field claim: the served
reply's sender is `52:55:0a:00:02:02`/`10.0.2.2` -- exactly the
solicited target -- and its target is the LEG_MAC/`10.0.2.15`,
exactly the solicitor. Every field already satisfies the
pending who-has; nothing about spa/tpa needs "matching".

The real cause is ordering, provable from the same log: the
reply is delivered at line 187926, immediately on the first RX
doorbell-page fault at device-open; the guest's first UDP send
(which triggers the solicitation) is at 191405 -- ~3,479 lines
later. At delivery time no `10.0.2.2` neighbour entry exists,
and Linux does not create neighbour entries from unsolicited
ARP replies (`arp_process` looks the sender up with
`__neigh_lookup(..., creat=0)`), so the reply is dropped. When
the who-has finally goes out the wire is already drained --
`W12Wire` serves `W15_RX_FRAME` exactly once
(`rx_len` returns the frame only while `rx_armed` and it is
consumed on the first fill) -- so the entry sits INCOMPLETE
forever. Timing + one-shot service, not field mismatch.

The same false mechanism propagated into two more authored
surfaces: `r_w20_net_traffic.rs`'s docstring claims "The reply
pre-seeds the guest ARP cache for the probe target" (it cannot;
unsolicited replies seed nothing), and `net-init.c`'s comment
claims "the wire's ARP reply completes the exchange so data
frames follow" (it does not; only more who-hases follow). The
TRACK-U row repeats the field-mismatch claim.

Bound-verdict impact: the named bound itself (RX synthetic,
guest consumption proven, ARP unresolved) is still TRUE -- only
the causal attribution and the successor direction are wrong.
Corrected state: the doc/pin/comment attribute the INCOMPLETE
entry to the reply arriving before the solicitation exists
(one-shot wire, unsolicited-reply drop), and name
reactive/in-order injection -- not field matching -- as the
successor path.

### F-W20NT-REV-3 (n) -- `npf=1 txk=0` is uncommitted-probe evidence, unmarked

The doc (lines 79-80), the sidecar ("npf=1 txk=0 measured"), and
the TRACK-U row ("npf=1 txk=0 observed") all cite the
intermediate run that followed the notify fix and preceded the
LINK_UP fix. No committed artifact carries it: the only
committed `dok=1` census is the final `npf=2 txk=1 rxk=1` line;
every other committed `w15net done:` has `dok=0`/`txk=0` (wedge
or pre-bind states). This is the accepted uncommitted-probe
evidence class (precedent: rev-w17-userspace-bind N-3), but the
lane surfaces do not mark it that way -- the doc presents it as
derivable measurement. Corrected state: mark it uncommitted
probe evidence, or commit the intermediate log.

### F-W20NT-REV-4 (n) -- TRACK-U quotes `used=1`; the census says `used=12`

The TRACK-U row's RX evidence clause quotes the census as
`rxk=1 rxf=1 rxb=42 used=1`. The committed census line at
259439 reads `used=12` (used-ring posts across both queues --
the counter `cen.used` increments at both post sites in
`linux_leg.rs`). The doc's own quote (line 163) is correct;
only the tracker misquotes it. Corrected state: `used=12`.

## Bounds

- `txk`/`rxk` are doorbell-page NPF counts (one map per page) --
  honestly named in the bound section; later doorbell writes do
  not NPF, so `txc`/`txb`/`dsc` carry the flow truth.
- `w19 tx frame=`/`w19 rx frame=` prints are capped at two heads
  each (`cen.txhd < 2`, `cen.rxhd < 2`); the census, not the
  print budget, is the authoritative count -- also named.
- The RX transport is real end to end (posted buffers, used
  ring, MSI, guest accounting); only the frame CONTENT is
  authored -- the SYNTHETIC label is accurate, not a hedge.
- This review adds no census-table joins: zero `users` recount,
  zero sibling re-aims beyond the +1 row/+3 admits/+1 negation
  documented in the sidecar.

## Deliverables

- This review doc.
- `kernel/tests/r01a-host/src/r_rev_w20_net_traffic.rs` --
  green re-derivations (canonical sha256/lines/census verbatim,
  TX/RX guest-side evidence + ordering, MSI chain, notify-cap
  shape, LINK_UP guest reach, baseline three-pass count,
  zero-kernel/src scope) plus four `defect_*` expected-red pins
  asserting the corrected states above, plus review bookkeeping.
- lib.rs x3: sorted MODS insert after `r_rev_w19_net_traffic`,
  sorted ROWS insert after `| w20-net-traffic |`, END decl
  append.
- TRACK-U +1 END row `| w20-net-traffic-rev |`.
- `.gitignore` +1 negation
  `!kernel/logs/rev-w20-net-traffic/**/*.log`.
- Sidecar `kernel/logs/solo-integration/rev-w20-net-traffic.
  cmd.txt`.
- Lane doc `docs/tracku/REV_W20_NET_TRAFFIC.md`.

## Findings ledger

| Finding | State | Corrected state pinned |
| --- | --- | --- |
| F-W20NT-REV-1 | OPEN | doc names three setup passes (two per-vq, one shared) or drops the count -- `defect_m_w20nt_rev1_loop_ran_three_times` |
| F-W20NT-REV-2 | OPEN | doc + pin docstring + net-init comment + TRACK-U attribute the INCOMPLETE entry to ordering (reply precedes the solicitation; unsolicited replies create no neighbour entry; one-shot wire), not field mismatch -- `defect_m_w20nt_rev2_arp_cause_is_ordering` |
| F-W20NT-REV-3 | OPEN | the `npf=1 txk=0` intermediate is marked uncommitted-probe evidence (or the log is committed) -- `defect_n_w20nt_rev3_npf1_uncommitted` |
| F-W20NT-REV-4 | OPEN | the TRACK-U row quotes `used=12` -- `defect_n_w20nt_rev4_used12_in_tracker` |

## Corrective addendum (corr-w20-net-traffic)

All four findings are addressed on `corr/w20-net-traffic`
(branched off the wave1/integration tip carrying this review's
merge, 97a1853a9). Finding text above is unchanged; each row
names where the correction landed. corr (w20-net-traffic):
this leg is doc-side only -- every fix is a narration
correction on the net-traffic lane's own machinery
(`docs/tracku/W20_NET_TRAFFIC.md`, the `r_w20_net_traffic`
pin docstring, the `net-init.c` comments, the impl sidecar
`kernel/logs/solo-integration/w20-net-traffic.cmd.txt`, and
the `| w20-net-traffic |` TRACK-U row). Zero
`kernel/src`/`shared`/`vmm_smoke`/`init` bytes; the only
`tools/` delta is comment text in `net-init.c`. No corrective
carrier re-run is owed: all four findings are narration
defects, and the committed canonical log stays the runtime
evidence (byte-identical under the frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W20NT-REV-1 | CLOSED | `docs/tracku/W20_NET_TRAFFIC.md` now narrates THREE vq-setup passes (two under the per-vq vector policy, one under the shared-vector fallback), each programming both queues and writing one queue's vector back to NONE before the driver gives up with status `0x8b` -- matching the baseline io trace (q0 vec writes x3, q1 per-vq x2 + shared x1, `0xffff` teardowns x3) and the quoted census (`noff=6`, `qsz=12`, `qpgm=48`). Re-derived in `corr_rev1`. |
| F-W20NT-REV-2 | CLOSED | the doc's Bound section, the `r_w20_net_traffic` docstring, both `net-init.c` comments, the impl sidecar's NAMED BOUNDS entry, and the TRACK-U row all attribute the INCOMPLETE `10.0.2.2` entry to ordering, not fields: the reply's spa/tpa already satisfy the solicitation (`corr_rev2` parses `W15_RX_FRAME` and re-checks sender proto `10.0.2.2` == the who-has target), but the one-shot reply lands at device-open ~3,479 log lines before the first solicitation exists, Linux creates no neighbour entry from an unsolicited reply, and the wire never answers the later who-hases. The named successor path is answer-on-demand injection (a reply served in response to a solicitation / a second solicitation), not field matching. |
| F-W20NT-REV-3 | CLOSED | `npf=1 txk=0` is marked uncommitted intermediate-probe evidence in the doc, the impl sidecar, and the TRACK-U row -- each now notes that no committed `dok=1` census carries `txk=0`. `corr_rev3` re-runs the committed-artifact scan over the `*.log` files under `kernel/logs` (zero committed `w15net done` census lines pair `dok=1` with `txk=0`; the sole `dok=1` census is the canonical `npf=2 txk=1` tail). |
| F-W20NT-REV-4 | CLOSED | the `| w20-net-traffic |` TRACK-U row's RX-evidence quote now reads `rxb=42 used=12`; `corr_rev4` re-parses `used=` off the committed census line and checks the row's quote against that value rather than a literal. |

Defect pins: `defect_m_w20nt_rev1_loop_ran_three_times`,
`defect_m_w20nt_rev2_arp_cause_is_ordering`,
`defect_n_w20nt_rev3_npf1_uncommitted`, and
`defect_n_w20nt_rev4_used12_in_tracker` assert the corrected
state and flip green on this branch with zero edits to
`r_rev_w20_net_traffic.rs`. Addendum edits are marked
`corr (w20-net-traffic):`.
