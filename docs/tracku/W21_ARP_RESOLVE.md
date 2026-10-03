# w21-arp-resolve -- close the net-traffic successor bound

Successor of `w20-net-traffic`, dispatched on `feat/w21-arp-resolve`
off `wave1/integration`. The w20 review (rev-w20-net-traffic,
REV-2) corrected the attribution of the surviving bound: the
guest's ARP entry for 10.0.2.2 stayed INCOMPLETE because the
wire's staged reply was served **one-shot at device-open, before
any solicitation existed** -- Linux drops unsolicited ARP replies
and creates no neighbour entry. The defect was **ordering**, not
fields: the reply's `spa=10.0.2.2` already satisfied the eventual
who-has. The review named the successor direction --
**answer-on-demand injection** -- and this lane ships it.

## Mechanism

Wire side (test-domain, `vmm_smoke` -- zero kernel/src bytes):

- `W12Wire` accumulates each guest TX chain into a whole L2
  frame (`tx_frame`, <=2048B); `end_tx_frame` runs once per
  completed chain (the `Ok`/`chain.is_some()` arm of
  `w12_service`; the `Err` arm drops partial accumulation so it
  can never splice).
- `end_tx_frame` classifies:
  - **ARP who-has** -- ethertype 0x0806, htype=1, ptype=0x0800,
    hlen=6, plen=4, op=1, target proto addr `10.0.2.2` -- stages a
    well-formed reply: op=2, sha=`52:55:0a:00:02:02` (the
    model's serving MAC), spa=10.0.2.2, tha=the solicitor's MAC,
    tpa=its protocol address. Built on `W15_RX_FRAME`'s
    gateway-answer shape with the solicitor swapped in.
  - **ICMPv4 echo request** (ethertype 0x0800, v4, proto 1,
    dst 10.0.2.2, type 8) -- stages the reply: eth dst/src
    swapped, IP src=10.0.2.2 dst=requester, ttl=64, IP checksum
    recomputed, ICMP type->0 and checksum recomputed;
    id/seq/payload echoed.
- Staged answers queue in `pend[4]` (drops counted in `pdr`,
  never silent). `rx_len` bumps `rx_epoch` at each query;
  `rx_fill` stamps `rx_served` when a head packet completes and
  refuses a second packet on that epoch -- one packet per guest
  chain, so two staged answers can never merge at a buffer
  boundary. The rxq poll fires only while `rx_len() > 0` -- an
  empty queue costs nothing.
- `rx_armed` still gates service (first rxq doorbell arms the
  receive path), but nothing is staged until a solicitation is
  observed -- the ordering defect is removed by construction.
- `W12_WIRE` is a `static mut` (zeroed, `rx_served` stamped
  `u64::MAX` after the borrow): the ~3 KiB of answer machinery
  stays off the domain stack the halt-path census chain asserts
  against -- the same off-stack home `W15_CEN` already uses.
  `w9_halt_census`'s `DOMAIN_STACK_BUDGET` literal is corrected
  to the loader's live 16-page provision (w19's underrun fix
  doubled it; the stale 8-page mirror tripped the census assert
  on this lane's first early-halt run).

Guest side (`tools/linux-guest/src/net-init.c`, static init):

- The w19 `ifindex` wait bound is widened 100 -> 600 tries
  (60 s): the nested guest's virtnet probe wall-time ran ~33 s on
  the w20 committed run, and the 10 s bound raced it -> `goto
  park` before the driver bound on two w21 runs.
- After the w19/w20 dumps, a bounded `/proc/net/arp` poll (60 x
  250 ms) watches the 10.0.2.2 row's Flags field for `0x2`
  (ATF_COM -- a completed mapping = REACHABLE), prodding the
  resolver with another UDP datagram every ~2 s.
- Then a `SOCK_RAW`/`IPPROTO_ICMP` echo request to 10.0.2.2 and
  up to four 1 s receives per sequence -- the reply must carry
  type 0 + our id/seq. `w21 ping tx` / `w21 ping rx` mark each
  direction.
- Final `w21 arp2` + `w21 netdev2` re-dumps show the post-
  exchange neighbour entry and counters.

Honesty: the ICMP echo reply is **SYNTHESIZED by the wire's
answer-on-demand service** (the task's named option) -- not
loopback, not a real NIC. The ARP reply's fields are the genuine
solicited answer derived from the observed request.

## Evidence -- discriminated bound

Canonical log:
`kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.log`
(sha256 `ef5d57263718d7f4...`, 233,218 lines; release,
`--cpu host --smp 1 --memory 768`; command verbatim in the
sidecar).

**Outcome: BOUND DISCRIMINATED ONE LEVEL DEEPER.** The
answer-on-demand machinery ships complete and pinned at source,
but the committed run could not exercise it: the guest's
virtio probes stall before any TX frame exists, so no ARP
solicitation is ever issued for the wire to answer.

The committed log carries the discrimination verbatim:

1. `w15 io wr off=20 n=1 v=0x0` -> `v=0x1` -- the device reset
   and ACKNOWLEDGE writes are served on the net function's
   BAR window (all three virtio functions identical).
2. NO `w15 io wr off=20 n=1 v=0x3` appears anywhere in the
   233,218-line log -- the DRIVER write inside the guest's
   `add_status` never reaches the model. (Observed: the guest
   vCPU keeps cycling TSC-deadline idle work and clean
   userspace runs; inferred: the probe task blocked inside
   virtio-pci's initcall and was never rescheduled -- no
   guest-visible fault or oops line exists.)
3. `veridian-ldd guest: w19 diag virtio0 status=0x00000001`
   -- the guest's own klog diag reads ACK-only (vs the
   `0x0000000f` feature-negotiated value on w20's committed
   run); no `virtio_blk`/`virtio_net` claim, no `if=eth0`.
4. `w19 netinit fail ifindex tries=600` -- the widened 60 s
   bound ran its full course; eth0 never exists, so net-init
   parks before the w21 ARP/ICMP phase.
5. Last `w15net done:` census: `st=5 dok=0 qen=0 txk=0 rxk=0`
   and the new ledger honestly zero -- `asol=0 arep=0 ies=0
   ier=0 pdr=0`. Clean leg teardown via `SYS_PROCESS_EXIT`.

**Attribution: environment, not this lane and not the base
code.** The identical stall reproduces on every attempt here --
six lane runs, one untouched-base-worktree run, and a control
run of `feat/w20-net-traffic`'s own tip `6e2ace3c5` (the exact
code + payload that produced w20's committed-good log, rebuilt
and rerun on this host) -- all wedge at `status=0x00000001`
with `io=3,2 dok=0`. The stall is a guest-side probe stall --
host-state at the environment level, with the specific host
mechanism not isolated by this evidence: post-reboot
nested-VMX state is a consistent hypothesis, and host CPU
contention or QEMU/KVM drift are equally consistent (no
VM-entry failure and no vmcs/vmread anomaly is measured in
the log). w20-pdptr-shadow's committed log carries the same
stalled census shape from a lane that did not need the bind.

Successor: rerun the canonical command on a healthy host --
the wire answers the first who-has on demand and the guest's
poll/`w21 ping` phase emits the REACHABLE + round-trip marks
the pin greps for.

## Expected-red

`r_corr_w20_net_traffic::corr_rev2_arp_cause_is_ordering`
asserts the frozen one-shot mechanism literal
(`W15_RX_FRAME.len() - self.rx_off` as the blind-inject drain);
the answer-on-demand wire supersedes that mechanism by design --
integrator-owned expected-red, classified in the sidecar.

`r_corr_w14_userfault_thread7::corr_rev1_depth_bound_mechanical`
asserts the frozen budget literal `8 * 4096`; w19 doubled the
vmm domain's provision to 16 pages and the literal now lies
about the mirror it names -- the correction flips that pin,
same integrator-owned class.

## Scope

`vmm_smoke/src/linux_leg.rs` (wire model + census + the stale
budget mirror) + `tools/linux-guest/src/net-init.c` (guest
evidence phase) + `init/src/loader.rs` (stage_span re-aim for
the union ELF's 115-page staging demand -- the same sanctioned
class w20-pdptr-shadow carries) + pin/doc/bookkeeping files.
Zero kernel/src bytes.
