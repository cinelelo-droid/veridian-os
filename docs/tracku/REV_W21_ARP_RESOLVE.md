# rev-w21-arp-resolve -- lane doc

Hostile independent review of `feat/w21-arp-resolve` (impl PR
#292 -> `wave1/integration`, head `fa43217be` over merge-base
`90844a1de`), verified at the fused rev tip. Every
load-bearing claim was re-derived from the committed carrier
log, the sibling committed logs, and the source diff -- never
from the impl lane's narration. The attribution re-run (w20
control + lane carrier on this independent host) is recorded
in the report and sidecar.

## Verdict

**REVISE -- 0c/0M/1m/2n.**

The mechanism is SOUND: `end_tx_frame` (`linux_leg.rs:4336`)
runs once per completed guest TX chain and stages NOTHING
until a solicitation is observed -- the ARP arm requires an
RFC-form who-has targeting `W21_GW_IP`, the ICMP arm an IPv4
echo request to it; both build wire-correct replies (ARP
op=2 via the verified `W15_RX_FRAME` template with the
solicitor swapped into dst/tha/tpa; ICMP echo reply with
eth+IP addrs swapped, ttl=64, both checksums recomputed,
id/seq/payload echoed). `pend[4]` queues the answers and the
`rx_epoch`/`rx_served` guard drains exactly one packet per
chain -- the REV-2 ordering defect (reply preceding the
solicitation, Linux dropping it unsolicited) is removed by
construction. Wire state moved off the domain stack into
`static mut W12_WIRE` with `rx_served` seeded `u64::MAX`;
`DOMAIN_STACK_BUDGET` mirror corrected `8*4096 -> 16*4096`.

The wedge attribution re-derives environment-level three
independent ways: (a) the lane's own triad -- identical
stall on 6 lane runs + untouched base + a rebuilt control
of `feat/w20-net-traffic@6e2ace3c5` on the impl box; (b)
committed logs that cannot contain this lane's diff --
`w20-pdptr-shadow`'s release log carries the identical
reset-served/ACK-served/DRIVER-never-arrives shape
(`dok=0`, zero `off=20 v=0x3`), committed before this lane
existed; (c) box-correlation -- `w21-console-open` (09:01)
and `w21-blk-write` (09:52) committed logs on their own
boxes ran the same probes to `v=0x3`+ / `status=0xf` on
newer code. The stall is provably guest-side of the model
boundary: the DRIVER-step status read at `:37080` returned
the correctly-served `v=0x1`; a model-side drop would
re-exit the same access -- the `v=0x3` write never issued
from the guest while the guest kept executing (18,218
`w8 msr w0x6e0` writes to end).

Independent re-run on this host (fresh box, /dev/kvm
nested=Y, payload rebuilt on-box): the w20 control
(`feat/w20-net-traffic@6e2ace3c5` + its own net-init
persona) is HEALTHY -- all three probes reached DRIVER and
DRIVER_OK (`v=0x3` x3, `status=0x0000000f` x3), matching
w20's committed-good shape and confirming the environment-
level attribution class by experiment (same code+payload
wedged on the impl box, clean here). The fused lane carrier
is HEALTHY and proves the mechanism end-to-end: one ARP
solicitation observed (`w21 arp sol`, :216280), one reply
staged (`w21 arp ans staged`), guest-side `w21 arp
REACHABLE flags=0x2` and `w21 ping rx n=1 ttl=64 len=68`
(+`n=3`), final census `asol=1 arep=1 ies=4 ier=4 pdr=0
dok=1`, clean `SYS_PROCESS_EXIT`. Both run logs committed
verbatim under `kernel/logs/rev-w21-arp-resolve/`.

Report: `kernel/logs/rev-w21-arp-resolve/REVIEW-W21-ARP-RESOLVE.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w21_arp_resolve.rs`
Sidecar: `kernel/logs/solo-integration/rev-w21-arp-resolve.cmd.txt`

## What re-derives SOUND

- Solicitation gating exact (`linux_leg.rs:4336-4435`): ARP
  predicate = ethertype 0x0806 + htype/ptype 0x0001/0x0800 +
  hlen/plen 6/4 + op 0x0001 + tpa==W21_GW_IP; ICMP predicate =
  0x0800 + v4 + proto 1 + dip==W21_GW_IP + type 8 at ihl.
  `pend_n += 1` exists exactly once, inside a stage arm.
- Reply well-formedness: `a[0..6]/a[32..38] = f[6..12]`,
  `a[38..42] = f[28..32]` (ARP); `ans[0..6]/[6..12]`,
  `ans[26..30]/[30..34]` swaps, `ans[22]=64`, both checksums
  via `w21_cksum`, `ans[icmp_at]=0` (ICMP).
- Epoch guard airtight even under service_rx's two `rx_len`
  calls per chain (idle check + `want`): fills within one
  service call share the epoch; the stamp lands only when a
  head packet drains; a drained packet's successor is refused
  inside the same chain (`virtio/net.rs:500,544,552`).
- Committed log needles all verbatim (sha256 `ef5d5726...`,
  233,218 lines): per-fn `wr/rd/rd/wr/rd` status trace, ZERO
  `v=0x3`, `status=0x00000001` x3, `ifindex tries=600`,
  census `io=3,2 st=5 dok=0` + `asol=0 arep=0 ies=0 ier=0
  pdr=0`, ZERO REACHABLE/ping marks, `exits=28532` halt,
  `SYS_PROCESS_EXIT` teardown.
- Honesty: PR/doc/sidecar present the discriminated bound;
  wire-synthesized ICMP named; ledger zeros printed as zeros;
  pins grep the committed log's truth, not a hoped outcome.
- Gates: impl pins 9/9 green; abi-freeze PASS; `cargo check
  -p vmm_smoke` PASS; production scope = linux_leg.rs +
  net-init.c + loader stage_span 4003 (re-measured demand
  115); zero kernel/src + shared bytes.
- Guest-side machinery: net-init.c polls `/proc/net/arp` for
  ATF_COM on 10.0.2.2, then a SOCK_RAW/IPPROTO_ICMP echo
  round-trip with IHL-aware receive parse, id `0x7621`, seq
  match, 1 s timeouts -- a completed exchange proves both
  directions.

## Findings (charged)

- **F-W21AR-REV-1 (m)**: the committed `.cmd.txt` names run7
  (`--run-root /tmp/w21-run7`, `iter1_log_sha256=82d1e447`)
  while the committed `.log` is run8's (sha256 `ef5d5726`).
  The invocation record does not verify the artifact it
  accompanies; the log is verbatim-verified regardless.
  Pin `defect_m_w21ar_rev1_carrier_record_pairs_log`.
- **F-W21AR-REV-2 (n)**: the sidecar claims
  `r_w21_arp_resolve.rs` is rustfmt-clean; `rustfmt --check`
  reports one hunk at :233 (`assert!(diag < fail, ...)`
  rewrap). Pin `defect_n_w21ar_rev2_pin_file_fmt_clean`.
- **F-W21AR-REV-3 (n)**: doc :113-120 + sidecar flatly name
  "post-reboot nested-VMX state" as THE stalling mechanism.
  The evidence discriminates environment-level, not which
  host mechanism (no VM-entry failures measured; host
  contention/QEMU drift are equally consistent).
  Pin `defect_n_w21ar_rev3_attribution_scope_named`.

## Expected-red (this lane's own reds, classified)

- `defect_m_w21ar_rev1` / `defect_n_w21ar_rev2` /
  `defect_n_w21ar_rev3` -- assert FIXED states; red until a
  corr lane heals the charged surfaces.
- Head-relative recount/self-purity pins tripping on this
  lane's own bytes are integrator-owned drift -- classified,
  not chased.
