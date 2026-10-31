# rev-w20-net-traffic -- lane doc

Hostile independent review of `feat/w20-net-traffic` (impl PR
#275, merged `d3749bbe9` into `wave1/integration` over first
parent `75c67cb33`). Every load-bearing claim was re-derived
from the committed artifacts -- the canonical carrier log, the
w19 baseline log, the `vmm_smoke`/`tools/linux-guest` diff, and
the merge pair -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c/0M/2m/2n.**

The milestone is SOUND: the guest pushed a real virtio_net
frame out the TX queue and consumed a model-authored frame off
the RX queue, both ends proven by committed artifacts including
the guest's own counters. The charges are narration defects:
one miscounted transcript in the root-cause section, one
misattributed mechanism in the named bound (propagated to the
pin docstring, the net-init comment, and TRACK-U), one
uncommitted-probe citation, one census misquote.

Report: `kernel/logs/rev-w20-net-traffic/REVIEW-W20-NET-TRAFFIC.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w20_net_traffic.rs`
Sidecar: `kernel/logs/solo-integration/rev-w20-net-traffic.cmd.txt`

## What re-derives SOUND

- `txk=1` is a real guest chain: `w19 bell q=1
  gpa=0x10001000` (:187994) is a guest MMIO write to the TX
  doorbell page; the drained head at :187991 decodes to the
  guest kernel's IPv6-multicast autoconf emit
  (`33:33:00:00:00:16`/`0x86dd`, ICMPv6 `0x3a`), and :188860
  decodes to the AF_PACKET `veridian w20 raw` probe
  (`52:55:0a:00:02:02`/`0x88b5`, `rawtx rc=30`). Three UDP
  sends `tx n=0..2` rc=23 and the mid-run `tx=248B/4pkts` at
  :208526 are coherent with `txc=11 txb=742` (post-header
  bytes; `atx=43159` is per-exit polls, named honestly).
- `rxk=1` is proven by the GUEST, not model accounting:
  `/proc/net/dev` `eth0` shows rx=42B/1pkt at :208526 == the
  served `W15_RX_FRAME` exactly; `w19 bell q=0 gpa=0x10000000`
  at :187924 then `w19 rx frame=` at :187926.
- The notify-cap fix is mechanically right: pre-fix emitted
  `length = NOTIFY_ELEM_BYTES` (4) while the BAR already
  advertised `notify_len`; post-fix `cap.length = notify_len`
  (`NQ * 0x1000` pow2) matches QEMU's whole-region shape, the
  quoted bound (`off*mult+2 <= cap.length`) is correct, and
  `NOTIFY_ELEM_BYTES` survives only in `queue_notify`'s
  in-page bound. Single emit site: no other fn carries 4.
- The LINK_UP fix reaches the guest: `carrier=1` (:195551),
  `oper=up` (:196531), real TX counts at :208526. The
  linkwatch -> `dev_deactivate` -> `noop_qdisc` drop-below-
  `ndo_start_xmit` mechanism is the correct carrier-off path.
- All three virtio fns bound: net `vec=0x0,0x1,0x2` +
  `dec=11 msi=11`, blk `dec=1`, rng `dec=3`; net census
  `dok=1 qen=2 st=15`, status rd `0xf`.
- MSI: `w14 irq inject addr=0xfee00000`; exactly 11 net
  deliveries (`0x25` x1 + `0x26` x10) = census `irq=11
  msd=11`; `msi_delivered=15` = 11+3+1.
- Canonical integrity: sha256 `289dfdd63bdab0f7...`, 259,454
  lines, census tails verbatim.
- Bound honesty: SYNTHETIC/`W15_RX_FRAME` named in doc, pin,
  and TRACK-U; the guest ARP entry for `10.0.2.2` stays
  `INCOMPLETE` (flags `0x0`) verbatim at :213354.
- Scope: merge diff touches zero `kernel/src` bytes (only
  vmm_smoke + tools + tests + logs + docs + tracker).
- Suite: FAILED set at the merge tip is byte-identical to the
  pre-merge first parent's -- zero lane-caused reds verified;
  the +6 pass delta is exactly the new `r_w20_net_traffic`
  tests. The sidecar's literal `8772/510` is the lane-worktree
  snapshot union, labeled as such.

## Findings

| Finding | Class | Charge |
| --- | --- | --- |
| F-W20NT-REV-1 | m | The doc's root-cause section says the wedged guest "ran the whole vq-setup loop TWICE" -- the committed baseline carries THREE passes (two per-vq, one shared): q0 vec writes x3, q1 `0x2` x2 then shared `0x1`, three `0xffff` teardowns. Its own quoted census encodes the count (`noff=6`, `qsz=12`). |
| F-W20NT-REV-2 | m | The named bound attributes the `INCOMPLETE` ARP entry to fields that "do not satisfy" the solicitation; the reply's fields satisfy it exactly (`spa=10.0.2.2` is the who-has target). The real cause is ordering: the one-shot reply is served at :187926, before the first solicitation exists (:191405), and Linux drops unsolicited replies. The false claim also lives in the impl pin docstring ("pre-seeds the guest ARP cache"), the `net-init.c` comment ("completes the exchange"), and the TRACK-U row; the doc's named successor direction (matching spa/tpa) is a dead end. |
| F-W20NT-REV-3 | n | `npf=1 txk=0` is cited as measured/observed in doc, sidecar, and TRACK-U, but no committed artifact carries the intermediate state (every committed `dok=1` census reads `npf=2`). Accepted uncommitted-probe class, unmarked. |
| F-W20NT-REV-4 | n | The TRACK-U row's RX census quote reads `used=1`; the committed census reads `used=12`. |

Defect pins asserting the corrected states are expected-red by
design in `r_rev_w20_net_traffic.rs` until a corr lane edits
the lane files:

- `defect_m_w20nt_rev1_loop_ran_three_times`
- `defect_m_w20nt_rev2_arp_cause_is_ordering`
- `defect_n_w20nt_rev3_npf1_uncommitted`
- `defect_n_w20nt_rev4_used12_in_tracker`

## Bounds

- `txk`/`rxk` are doorbell-page NPF counts (one map per page);
  the frame/byte truth is `txc`/`txb`/`dsc` + `rxf`/`rxb` and
  the guest's own counters. Named in the bound section.
- The RX transport is real end to end (posted buffers, used
  ring, MSI delivery, guest stack accounting); only the frame
  content is authored. The SYNTHETIC label is accurate.
- This review joins no census table; zero `users` recount and
  zero sibling re-aims beyond the documented +1 row/+3 admits/
  +1 negation.
