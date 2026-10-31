# REVIEW: w21-arp-resolve (hostile independent verification)

Lane `rev-w21-arp-resolve`. Subject: `feat/w21-arp-resolve`
(impl PR #292 -> `wave1/integration`, head `fa43217be`, base
`90844a1de`). Reviewed at the fused rev tip
`origin/wave1/integration` + `feat/w21-arp-resolve`. Every
load-bearing claim was re-derived from the committed carrier
log, the sibling committed logs, and the source diff -- never
from the impl lane's narration. In addition this lane re-ran
the w20-tip control and the lane carrier on an independent
host (see "Attribution re-run").

## Verdict

**REVISE -- 0c / 0M / 1m / 2n.**

The mechanism is SOUND and the wedge attribution is
environment-level by the lane's own triad (6 lane runs + base
+ w20-tip control) AND by independent corroboration here:
w20-pdptr-shadow's committed release log carries the same
stall shape predating this lane, two post-w20 sibling lanes
(w21-console-open 09:01, w21-blk-write 09:52) ran the probes
to `v=0x3`+ on newer code on their own boxes, and the stall
is provably guest-side of the model boundary (the DRIVER-step
status READ was correctly served; a dropped emulation would
re-exit the same read -- the `v=0x3` write genuinely never
issued). The charged findings are bookkeeping/narration
defects only; no mechanism or production defect found.

## Claim-by-claim re-derivation

### 1. Solicitation-gated staging (`vmm_smoke/src/linux_leg.rs`)

`end_tx_frame` (`:4336`) runs once per completed guest TX
chain from `w12_service` (`:4516`, gated on `Ok(step)` +
`chain.is_some()`; the `Err` arm resets `tx_frame_len=0`).
The two stage arms are pure predicates over the observed
frame -- nothing stages by timer or at device-open:

- ARP arm: `f.len() >= 42`, ethertype `0x0806`, htype `0x0001`,
  ptype `0x0800`, hlen 6 / plen 4, op `0x0001`, and
  `tpa == W21_GW_IP` (10.0.2.2). Only an observed who-has for
  the named gateway stages a reply. VERIFIED.
- ICMP arm: ethertype `0x0800`, version nibble 4, protocol 1,
  `dip == W21_GW_IP`, ICMP type 8 at `ihl`. Only an observed
  echo request to the gateway stages a reply. VERIFIED.
- The REV-2 ordering defect (synthetic reply preceding the
  solicitation; Linux drops unsolicited replies) is removed
  BY CONSTRUCTION: the `pend` queue can only gain an entry
  inside these arms, which only run after a solicitation
  frame has fully streamed through `tx_write`. VERIFIED.

### 2. Reply well-formedness

- ARP: built on `W15_RX_FRAME` (`:4229`, a verified ARP
  reply template, op `0x0002`, sha/spa `52:55:0a:00:02:02` /
  10.0.2.2); `a[0..6] = f[6..12]` (eth dst = solicitor),
  `a[32..38] = f[6..12]` (tha = solicitor MAC),
  `a[38..42] = f[28..32]` (tpa = solicitor's spa). Field-for-
  field a correct RFC 826 answer honoring the observed
  who-has. VERIFIED.
- ICMP: `ans[0..6]/ans[6..12]` swapped (eth), `ans[26..30]/
  ans[30..34]` swapped (IP addrs), `ans[22]=64` (ttl),
  `ans[10..12]` zeroed + recomputed via `w21_cksum` (IP),
  `ans[icmp_at]=0` (echo reply type) + icmp checksum zeroed
  and recomputed over the whole message. Id/seq/payload are
  echoed verbatim from the request (the reply is built on the
  request buffer). Wire-correct echo reply. VERIFIED.
- Staging: `pend: [[u8;256];4]` + `pend_n` + `pend_drop`
  (`:4278-4281`); drops count to `pdr`, no wrap corruption.
  VERIFIED.

### 3. One-packet-per-chain draining (REV-2 ordering arm)

`rx_len` (`:4461`) bumps `rx_epoch` on EVERY `service_rx`
query and reports `pend_len[0] - rx_off` iff `rx_armed &&
pend_n>0`. `rx_fill` (`:4473`) refuses the second drain of
one service call (`rx_served == rx_epoch.get()` -> return 0),
pops the head only on chain drain, then stamps
`rx_served = epoch`. Net effect: at most one staged packet
enters the virtqueue per guest chain -- two queued replies
can never coalesce into one buffer train, and a reply can
never precede the solicitation that produced it. The virtio
side honors it: `service_rx` (`virtio/net.rs:544-...`) sizes
each chain by `rx_len()` and drains one chain per call.
VERIFIED.

### 4. Wire-state placement + budget mirror

`W12_WIRE` moved to `static mut` zeroed (`:4758`), referenced
via `addr_of_mut!` at `:5851`; `rx_served` initialised to
`u64::MAX` so the epoch guard does not fire before the first
query. `DOMAIN_STACK_BUDGET` corrected `8*4096 -> 16*4096`
(`:1813`) -- matches the real w19-era provision (the stale
literal had tripped `w9_halt_census` on early halt). VERIFIED
against the pin `stack_home_and_budget_mirror` (green) and
the fused ELF (measured demand 115 = 98 PT_LOAD + stack +
slack; `stage_span` 4003 covers it -- independently
re-measured via readelf on the lane vmm_smoke.elf).

### 5. Committed carrier log -- escape hatch verbatim

`kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.log`
sha256 `ef5d5726...`, 233,218 lines:

- All three virtio functions show `wr off=20 v=0x0` -> `rd
  v=0x0` -> `rd v=0x0` -> `wr v=0x1` -> `rd v=0x1` and NOTHING
  further (blk `:30514-:35802`, net `:31307-:37080`, rng
  `:32003-:38358`). ZERO `io wr off=20 n=1 v=0x3` anywhere in
  the file. VERIFIED verbatim.
- Guest diag reads `status=0x00000001` on virtio0/1/2
  (`:37013`, `:38291`, `:39569`) -- reset+ACK landed, DRIVER
  never did. VERIFIED.
- `w19 netinit fail ifindex tries=600` (`:188111`) -- the
  widened 60 s bound exhausted, honest fail not a false pass.
- Final census `w15net done: ... io=3,2 st=5 dok=0 ... asol=0
  arep=0 ies=0 ier=0 pdr=0` (`:160466`, `:233204`) -- the new
  ledger is honestly zero; `io=3,2` = 3 status reads + 2
  status writes, matching the trace exactly; `st=5` = five
  status accesses. VERIFIED.
- ZERO `w21 arp REACHABLE` / `w21 ping` marks -- no mark
  fabrication. VERIFIED.
- Guest stays alive to the end (18,218 `w8 msr w0x6e0`
  writes; `w4 guest halt after exits=28532` at `:160462`;
  clean `SYS_PROCESS_EXIT` teardown at `:233218`). The guest
  was executing normally around the stall -- this is a
  probe-specific wedge, not a hung VM. VERIFIED.

### 6. Attribution -- wedge is environment-level

The lane's discriminating evidence: identical stall on 6 lane
runs, the untouched base worktree, and a control run of
`feat/w20-net-traffic@6e2ace3c5` (code+payload that produced
w20's committed-good log) -- all on the impl box. Independent
corroboration here:

- `w20-pdptr-shadow`'s committed release log (a different
  box, committed ~07:45 -- predating this lane) carries the
  SAME shape: reset+ACK on all three functions, zero `off=20
  v=0x3` writes, `dok=0`. The wedge predates the lane on
  evidence that cannot contain this lane's diff.
- Two post-w20 sibling lanes on their own boxes ran the same
  probes to `v=0x3`+ healthy within hours of the impl's
  stalled runs: `w21-console-open` (log stamped 09:01) and
  `w21-blk-write` (09:52) each carry three `v=0x3` status
  writes and `status=0xf` reads. Code newer than w20 is not
  systematically broken -- the wedge correlates with the BOX,
  not the code.
- Boundary analysis: the last net-function io access is the
  status READ at `:37080` returning `v=0x1` -- correctly
  served. A model-side regression (dropped write, mis-served
  status) would appear in the io trace; the `v=0x3` write
  never issued from the guest. The wedge is guest-side of
  the model boundary, consistent with host-level starvation/
  nesting state rather than model code.
- This lane's own re-run: see "Attribution re-run" below --
  the w20-tip control was rebuilt and re-run on this host.

One honest limit: the evidence discriminates
code-vs-environment; it does not isolate WHICH host
mechanism. "Post-reboot nested-VMX state" is a consistent
hypothesis, not a measured one (the same facts would follow
from e.g. host CPU contention -- the impl's own cmd.txt
records load_avg ~3 -- or QEMU/KVM drift). See F-W21AR-REV-3.

### 7. Honesty / overclaim audit

- PR body, doc, sidecar all present the outcome as the
  discriminated bound: "the wire answers on demand" is the
  shipped mechanism; the REACHABLE/ping marks are named as
  successor evidence on a healthy host, not claimed here.
- ICMP is named "wire-synthesized, the task's named option" --
  no pretense of a real stack. VERIFIED.
- Named bounds are honest: non-echo ICMP and non-gateway ARP
  observed-but-unanswered; frames past the 256 B staging
  buffer cannot stage; ledger zeros printed as zeros.
- The impl pin `log_records_discriminated_bound` asserts the
  stall needles and the absence of `v=0x3` -- it greps the
  truth, not a hoped-for outcome. VERIFIED.
- `guest_proves_resolution` greps net-init.c machinery
  needles (the probes exist in source), not log marks the
  log cannot carry. VERIFIED -- no circular evidence.

### 8. Gates

- 9/9 `r_w21_arp_resolve` pin tests green (re-run here).
- `bash tools/check-abi-freeze.sh`: PASS (re-run here).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  PASS (re-run here).
- Production scope: `init/src/loader.rs` (sanctioned
  stage_span re-aim only), `tools/linux-guest/src/net-init.c`,
  `vmm_smoke/src/linux_leg.rs`. ZERO `kernel/src/` and
  `shared/` bytes. VERIFIED via diff file list.
- US-ASCII authored bytes: clean on the pin file, doc,
  sidecar, net-init.c, cmd.txt. The linux_leg.rs added
  comments carry the file's own em-dash convention (the file
  is non-ASCII-native; the sidecar names this) -- sanctioned,
  not charged.
- Suite pair: see sidecar for the base-vs-head FAILED-name
  `comm` diff; head-only delta confined to the classified
  expected-red family.

## Findings (charged)

### F-W21AR-REV-1 (m): carrier invocation record does not pair with the committed log

`kernel/logs/w21-arp-resolve/carrier-release.host-smp1-m768.cmd.txt`
records `iteration=1 of 1`, `--run-root /tmp/w21-run7`, and
`iter1_log_sha256=82d1e4471d...`. The committed `.log` it
names has sha256 `ef5d5726...`, and the lane's own sidecar
calls the committed log "the run-8 carrier log". The
invocation record committed beside the evidence describes a
different run; the recorded hash cannot verify the committed
artifact (run8's own record was never committed). The log
itself is verbatim-verified, so this is an evidence-chain
defect, not a claims defect. FIXED state: the committed
`.cmd.txt`'s `iter1_log_sha256` equals sha256 of the
committed `.log`.

### F-W21AR-REV-2 (n): sidecar claims the pin file is rustfmt-clean; it is not

The sidecar's gates section claims `rustfmt +nightly-2026-09-02
--edition 2021` clean on `r_w21_arp_resolve.rs`. Re-running
`rustfmt --check` here reports one hunk at `:233` --
`assert!(diag < fail, "the bind failure must follow the
stalled probe");` must rewrap. Trivial, but the gate claim is
false as written. FIXED state: the file is rustfmt-clean (or
the claim corrected).

### F-W21AR-REV-3 (n): attribution names a specific host mechanism the evidence does not isolate

`docs/tracku/W21_ARP_RESOLVE.md:113-120` and the sidecar
assert flatly that "the host's post-reboot nested-VMX state
stalls the nested guest's virtio probes deterministically".
The discriminating evidence (identical stall on base + w20
control; stall absent on sibling lanes' boxes; wedge
guest-side of the model boundary) establishes environment-
level -- it does not establish WHICH host mechanism. VM-entry
never fails in the log (`status=0x0` throughout) and no vmcs/
vmread anomaly is measured; host CPU contention or QEMU/KVM
drift are equally consistent. The class is right; the named
mechanism should be carried as hypothesis, not fact. FIXED
state: the attribution names the environment-level class and
qualifies the mechanism (or binds it to a measurement).

## Attribution re-run (this host)

Payload rebuilt from `tools/linux-guest/build.sh` on this box
(buildroot linux 7.1.13 bzImage + per-worktree net-init cpio);
the control `feat/w20-net-traffic@6e2ace3c5` worktree ran the
canonical carrier command against w20's own net-init persona,
and the fused lane worktree ran it against w21's.

CONTROL OUTCOME -- HEALTHY: on this box (fresh boot
~11:22 UTC 2026-10-03, /dev/kvm, kvm_intel nested=Y) the w20
control produced all three probes reaching DRIVER and
DRIVER_OK: `io wr off=20 n=1 v=0x3` x3 and
`w19 diag virtio0/1/2 status=0x0000000f` -- matching w20's own
committed-good log shape exactly. The same code+payload that
wedged on the impl host (6 lane runs + base + identical
control per the impl's triad) runs clean on a differently-
stated host. This is the decisive code-vs-environment
discriminator: the add_status(DRIVER) stall is HOST-STATE,
not code. The impl's environment-level attribution class is
confirmed by independent experiment; only its named mechanism
(post-reboot nested-VMX state) remains unisolated (finding 3).

LANE CARRIER OUTCOME -- HEALTHY, MECHANISM PROVEN END-TO-END:
the fused rev worktree + w21 net-init persona ran the same
canonical carrier; the wire observed exactly one ARP
solicitation (`w21 arp sol ... spa=0xa0x00x20xf` :216280,
the guest 10.0.2.15 asking for the gateway) and staged
exactly one reply (`w21 arp ans staged` :216281). The guest
accepted it: `w21 arp REACHABLE flags=0x2` (:245220,
serial-interleave garbled but verbatim) and `w21 ping rx
n=1 ttl=64 len=68` (:250936) plus `n=3` (:256833) -- the
guest's own ICMP socket validated ttl=64 + id/seq echo. The
final census binds the invariant: `asol=1 arep=1 ies=4 ier=4
pdr=0 dok=1` (:321435) -- one solicitation answered by one
reply, four ICMP echoes mirrored, zero pend drops, clean
SYS_PROCESS_EXIT (:321450). The impl could not produce this
outcome on its wedged box; on healthy hardware the
escape-hatch description undersells what the lane actually
does: the reachable outcome the lane doc predicts emits
verbatim. Both run logs are committed under
kernel/logs/rev-w21-arp-resolve/ as verbatim evidence
(carrier-w20-control-healthy.log, carrier-lane-healthy.log).

## Corrective addendum (corr-w21-arp-resolve)

All three findings are addressed on `corr/w21-arp-resolve`
(branched off the wave1/integration tip carrying this
review's merge, be50377a1). Finding text above is
unchanged; each row names where the correction landed.
corr (w21-arp-resolve): this leg is doc-side only --
every fix is a record/narration correction on the
arp-resolve lane's own report machinery (the carrier
`.cmd.txt`, the impl pin file's formatting, the impl
sidecar, the impl doc, and the impl TRACK-U row). Zero
`kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` production
bytes. No corrective carrier re-run is owed: all three
findings are record/narration defects, and the committed
canonical log stays the runtime evidence (byte-identical
under the frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W21AR-REV-1 | CLOSED | the committed `.cmd.txt`'s `iter1_log_sha256` now equals sha256 of the committed `.log` (`ef5d57263718d7f4...`, re-derived live off the artifact in `corr_rev1`); the `command=` line names `/tmp/w21-run8`, and run8's never-committed record is honestly reconstructed -- timestamps, load average, and the per-run OVMF VARS suffix are marked `unrecorded` rather than carried over from run7's record. |
| F-W21AR-REV-2 | CLOSED | `r_w21_arp_resolve.rs` is rustfmt-clean -- the :233 single-line `assert!(diag < fail, ...)` is rewrapped to the formatter's emission (formatting-only edit on the lane's own pin file; zero other hunks, `rustfmt +nightly-2026-09-02 --edition 2021 --check` reports no diff). The sidecar's fmt-clean claim is corrected to the honest record. Re-derived in `corr_rev2`. |
| F-W21AR-REV-3 | CLOSED | the attribution on all three lane-owned surfaces (impl doc, impl TRACK-U row, impl sidecar) names the discriminated class -- environment-level, a guest-side probe stall, host-state -- with the specific host mechanism carried as unresolved: post-reboot nested-VMX a consistent hypothesis, host CPU contention/QEMU-KVM drift equally consistent; no VM-entry failure or vmcs/vmread anomaly is measured. Re-derived in `corr_rev3`. |

Defect pins: `defect_m_w21ar_rev1_carrier_record_pairs_log`,
`defect_n_w21ar_rev2_pin_file_fmt_clean`, and
`defect_n_w21ar_rev3_attribution_scope_named` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w21_arp_resolve.rs`.
