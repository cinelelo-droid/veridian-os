# REVIEW-W19-NET-TRAFFIC-EVIDENCE: re-derived evidence for the
# hostile review of `feat/w19-net-traffic` (PR #262)

Lane: `rev-w19-net-traffic` (branch `rev/w19-net-traffic`)
Subject merge: `64bcf1513` on `wave1/integration`
Doc under review: `docs/tracku/W19_NET_TRAFFIC.md`
Sidecar under review:
`kernel/logs/solo-integration/w19-net-traffic.cmd.txt`
Canonical log under review:
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`
(84,691 lines committed)

Every row below was re-derived independently of the impl lane's
own writeup -- from `git` object reads, the committed logs, and
fresh runs on this review's own worktrees. Nothing below quotes
the impl doc's numbers without re-checking them against source.

## E-1 Window enumeration (re-derived)

`git merge-base acb2fecc9 f4cf74778` = `acb2fecc9` (the left
endpoint is a strict ancestor -- the interval is a real
regression window, not a fork ambiguity).

`git rev-list --count acb2fecc9..f4cf74778` = **33 commits**.
`--first-parent` = 11 commits: 10 merges + heal `bb51ff1de`.
Non-merge commits touching `vmm_smoke/`: exactly two --
`e23461e68` ("w17-clean-reboot" impl) and `bb1a49ad4`
("corr-w17-clean-reboot"). Non-merge commits touching
`kernel/src`, `shared/`, `tools/`, `libveridian/`: **zero**.
The attribution "the w17-clean-reboot pair is the only
leg-mechanism delta inside the window" re-derives **exactly** --
no skipped commits.

## E-2 Endpoint claims vs committed logs

GOOD endpoint (acb2fecc9-era). The committed
`kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`
carries the teardown census `io=57,113` at :95175 and, on the
same run: `bar3 committed` x3 (w11 blk gpa=0x10003000 :34125,
w12 net gpa=0x10004000 :34146, w13 rng gpa=0x10006000 :34237),
clean teardown census, `halt_entries=8440 wake_deliveries=8191`
at :95169, `entered=752` (NOT `inj=752` -- see E-8) inside the
`w16intx done` line at :95173. The w17 sidecar records the run
as made at the w17 feat head under the same carrier recipe.

BROKEN endpoint (f4cf74778-era = tip shape). The committed
canonical log carries, verbatim, at :36731:

    w15net done: cfg=172,18 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0
    qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 qsel=0 qsz=0 noff=0 qnd=0
    rst=0 npf=0 atx=0 arx=0 dsc=0 etx=0 erx=0 txk=0 rxk=0 rxp=0
    txc=0 txb=0 arm=0 rxf=0 rxb=0 used=0 irq=0 held=0 msd=0 serr=0
    scq=0 b0=0x1400 b1=0x0 cmd=0x1 nrst=0

`cfg=172,18 io=0,0 ... b1=0x0 cmd=0x1` matches the doc's quoted
block byte-for-byte (wrapping elided here). `nrst=0` is the
NEEDS_RESET latch at print time (linux_leg.rs ~:4255 comment) --
a latch, not a reset count.

Cross-check: the sibling census `w13 pci done ... net=190`
(:36729 region) counts 190 net-slot CFC accesses = 172 reads +
18 writes -- the census arithmetic is internally exact.

## E-3 Exit-level proof the model was never asked

`grep 'VM-exit reason=0x1e'` (io exits): 5,514 lines. Every
target port is RTC/serial/PCI-config class; **zero** io exits
address the 0x1400..0x143f window the guest assigned at
BAR0=0x1401. "The model never saw a datapath touch" is verified
at the VM-exit level, not inferred.

## E-4 The 18 cfg writes -- byte-exact transcript

`w15 cfg wr` lines on the net slot, in order (:31591..35674):

    off=4  n=2 v=0x400      (INTx_DISABLE set)
    off=4  n=2 v=0x0        (command cleared)
    off=16 n=4 v=0xffffffff / v=0x1        (BAR0 probe+restore)
    off=20 n=4 v=0xffffffff / v=0x4        (BAR1 probe+restore)
    off=24 n=4 v=0xffffffff / v=0x0        (BAR2 probe+restore)
    off=28 n=4 v=0xffffffff / v=0x0        (BAR3 probe+restore)
    off=32 n=4 v=0xffffffff / v=0x0        (BAR4 probe+restore)
    off=36 n=4 v=0xffffffff / v=0x0        (BAR5 probe+restore)
    off=48 n=4 v=0xfffff800 / v=0x0        (expansion ROM probe+restore)
    off=16 n=4 v=0x1401     (:35053 -- BAR0 io assignment)
    off=4  n=2 v=0x1        (:35674 -- command = IO enable)

18 writes, matching `cfg=*,18` exactly and matching the sidecar's
decomposition. Every mmio BAR (BAR1+) was size-probed and then
restored to its declaration -- **no address write ever landed on
BAR1-5 or the ROM BAR**. BAR0 alone got an address (0x1401, io
class, at :35053) and IO-enable (:35674). On the good run the
guest committed three mmio BARs (`bar3 committed` x3 above); at
tip it committed **zero**.

## E-5 The cap-walk transcript (re-read, field-accurate)

Capability chain as read back: @64 `v=0x5011` = MSI-X id=0x11
next=0x50=80; @80 `0x6009` vendor next=0x60=96; @96 `0x7409`
vendor next=0x74=116; @116 `0x8409` vendor next=0x84=132;
@132 `0x0009` vendor next=0.

Vendor-cap field reads: `+3` (cfg_type) then `+4` (bar) then
`+1` (next ptr) per position -- @80: 83->v=0x1 (COMMON_CFG),
84->v=0x0 (BAR0); @96: 99->v=0x2 (NOTIFY_CFG), 100->v=0x1
(BAR1); @116: 119->v=0x3 (ISR_CFG), 120->v=0x0 (BAR0); @132:
135->v=0x4 (DEVICE_CFG), 136->v=0x0 (BAR0). Reads of `+8`
(offset) and `+12` (length) **never appear** in the transcript
-- consistent with `virtio_pci_find_capability` skipping a cap
whose `pci_resource_len(pdev, bar)` is 0: the +3/+4 read shows
the cap's BAR index first, an unassigned BAR short-circuits the
cap before its offset/length fields are ever read. The doc's
narration "the virtio_pci_find_capability field pattern:
cfg_type@+3, bar@+4, offset@+8, length@+12 per position"
describes the function's full read set, not what the transcript
shows -- the transcript carries only the first two fields plus
the next-pointer. ~10 walk cycles total (the doc's "three-plus"
is satisfied).

Post-cmd=1 tail: 41 more `cfg rd` lines (:35685..36125), same
+3/+4/+1 pattern, ending on a command read-back `off=4 v=0x1`.
Then nothing on the net slot again -- the probe went quiet with
every vendor cap either rejected (BAR1 unassigned: notify@96) or
satisfiable only via common/isr/device caps that read BAR0 --
but the common-cfg io window was never touched (io=0,0).

## E-6 The halt-wedge state (what the guest actually did)

`w4 guest halt after exits=4809` (:36726 region). Post-halt w9
postmortem (:36733+): `rip=0xffffffff822b56cf
rflags=0x206 if=1`, `idt=0xfffffe0000000000`,
`vectors_present=0`, `logbuf: no marker in first 64MB`. The
halted vCPU has **IF=1** -- it can take an external interrupt.

Interrupt ledger around the halt: `w10 inject vec=0xec` fires
16 times ok=1 through exit ~4829, then three ok=0 refusals at
exits 5465 / 5610 / 7339 (the print gate emits the first 16 then
every failure, so 3 refusals is the committed count). Per the
leg's own comment, ok=0 is a refused *door*: a previously
staged vector is still in flight, so the due latch is re-offered
and refused, not consumed (`w16_deferred` leg, linux_leg.rs
~:6795). The postmortem LAPIC page dump shows LVTT +0x320 =
0x400ec still armed/unmasked and TSC-deadline re-arms
(`w8 msr w0x6e0=...`) continuing in the halt loop -- the guest
keeps arming ticks that never land.

So the wedge signature is sharper than "probe stopped": the
vCPU sits halted IF=1 with an armed LAPIC timer while the
inject door holds a delivery that never drains -- a host-side
delivery backlog under a guest that is idle-waiting, i.e.
exactly the "slept and never woke" class at the guest
boundary.

## E-7 Mechanism-location audit (what actually executed)

The canonical run is a **single first boot**: zero reset doors
fired -- no `w17` reset-door/commit prints, no kbd/cf9
reset-path writes on the run, `nrst=0`. The reset-commit deltas
the doc's label points at (drain-on-commit, `pcihost::reset`,
the triple latch reset path) provably never executed in this
log.

The in-window pair's deltas that DO execute on a first boot:

- `w17r_reserve_payload` (linux_leg.rs :2902, called at :5073
  and :5965) appends two e820 RESERVED entries covering the
  bzImage/initrd spans to the guest's zeropage map -- a
  guest-visible first-boot memory-map delta absent at
  acb2fecc9.
- KBD/CF9 intercept ports and the W17_SCRIPT/starve-bound
  instrumentation (host-side machinery active pre-IDT).
- bb1a49ad4's probe-skip-gate drop is a **no-op differentiator**:
  acb2fecc9's `main.rs` has no such gate either --
  `vm_inject_interrupt(vm_cptr, 0x40)` is unconditional at both
  endpoints (one `accepted vector=0x40` line in each log).
- DSDT exoneration verified: `DSDT_AML` is `[u8; 155]` at
  acb2fecc9, 29173d78c, 4652a1706, f4cf74778 and tip; `[u8; 7]`
  (empty scope) at 5087c9bb0 and both its parents. The 155B
  PCI0 table is present at both endpoints, so the DSDT delta
  cannot explain the endpoint flip -- consistent with the doc.
- The strongest remaining guest-visible discriminator inside
  the window is the first-boot e820 reserve pair; the
  trace-visible bound is that PCI mmio resource assignment
  never ran for this function (E-4). Whether the allocator ran
  and failed (window exhaustion / map conflict) or never ran
  (the context that owns it starved) is decidable only by
  guest-side dmesg/iomem evidence -- the diag sweep built for
  exactly this is uncommitted (E-9).

## E-8 Sidecar misquote (byte-accuracy defect)

Sidecar :59 reads
`(halt_entries=8440 wake_deliveries=8191 inj=752)`. The
committed w17 log (:95169, :95173) carries
`halt_entries=8440 wake_deliveries=8191` in `w15 done` and, in
the separate `w16intx done` line, `inj=0` AND `entered=752` --
the sidecar fused `entered=752` under the name `inj`, whose
real value on that line is 0. A verbatim-citation defect with
semantic distortion (entered counts leg entries; inj counts
injections -- on that line they differ).

## E-9 Uncommitted evidence audit

Repo-wide search for the guest-diag needles (`driver=none`,
`netinit`, `ndrv`, `enable=`, `virtio` sysfs reads): the only
hit under `kernel/logs/` is the sidecar itself. The sidecar's
asserted runs -- the net-init diag (virtio EMPTY, ndrv/vp,
pci3 enable=0, driver=none, net=lo), the intermediate bisect
re-runs (5087c9bb0 cfc_wr=0 enumeration wedge, 4652a1706
io=0,0, 29173d78c GOOD), the acb2fecc9 io=57,113 re-run, and
the unmodified-tip net-init run -- have **no committed log
artifacts**. Only the tip canonical log exists. These claims
are therefore unverifiable from the tree alone and are
re-derived on this lane's own runs below (E-11).

Consistency note (re-derived, resolves an apparent paradox): the
sidecar's `enable=0` is the sysfs *driver-enable* count, not the
COMMAND register -- it is consistent with `cmd=0x1` in the host
trace because the BAR0/core-side enable writes during enumeration
do not require a bound driver. No contradiction; the values as
asserted are coherent.

## E-10 Apparatus verification

- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean
  (nightly-2026-09-02; pre-existing core future-incompat note
  only). The lane's +160/-17 diff verified: field-split arms
  `_ if off == 0x16/0x18/0x1E/0x38/0x3A` sit before the range
  arms in `w15_io_class`; ledger `cen.atx/arx/dsc/etx/erx` and
  the bounded-2 `w19 tx frame=`/`w19 rx frame=` prints and the
  `wire.tx_head_len = 0` reset exist; `tx_head: [u8; 64]` rides
  `W12Wire::tx_write`; the doorbell order
  `w15_cen.npf += 1 -> page_bit -> page == nb2 + 0x1000 -> txk ->
  w19 bell q=1 -> w12_service( -> rxk -> w19 bell q=0 ->
  rx_armed=true -> w12_service_rx(` verified verbatim;
  `static mut W15_CEN` + `addr_of_mut!` present; tr_cfg 16->256,
  tr_io 24->256; the done-line additions `qsel qsz noff qnd rst
  npf atx arx dsc etx erx` + `msd=` + `b0/b1/cmd` latches all
  present and printed by the run (E-2).
- `tools/linux-guest/src/net-init.c` compiles `gcc -static` clean
  except bounded `-Wformat-truncation` warnings on the 256-byte
  `line` buffer (intentional truncation for the klogctl sweep);
  `tools/linux-guest/pack-net-initramfs.sh` emits a valid newc
  070701 cpio (dev/sys/proc/tmp + init + console(5:1) + null(1:3)
  + ttyS0(4:64) + TRAILER + 512-pad) matching the pin file.
- Pin file `r_w19_net_traffic.rs`: 6/6 tests green at tip (own
  targeted run).
- `bash tools/check-abi-freeze.sh`: PASS (frozen surface
  identical to committed manifest; provenance walk empty).
- lib.rs admits verified: `"r_w19_net_traffic"` in MODS,
  `"| w19-net-traffic |"` in ROWS, `pub mod
  r_w19_net_traffic;` at END with the merge heal note; the two
  previously-duplicated bare decls (r_w18_syscall_census,
  r_rev_w17_userspace_bind) are single at tip (2x each at base
  `50da743d9`, 1x each now) -- the "heal" claim re-derives.
- TRACK-U row `| w19-net-traffic |` present at END position;
  `.gitignore` carries `!kernel/logs/w19-net-traffic/**/*.log`.
- Committed payload `kernel/payloads/linux/bzImage` is Alpine
  `6.6.14-0-virt` (verified via embedded version string); its
  initramfs is newc format.

## E-11 This lane's own re-runs (re-derived bisection + diag)

All runs use the recorded recipe:
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release --run-root /tmp/<run> --log <log>`,
feature set `r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`,
KVM `-cpu host` backend. Payloads: "buildroot" =
`target/linux-guest/{bzImage,initramfs.cpio}` as built by
`tools/linux-guest/build.sh` (linux 7.1.13 -- the payload the
committed endpoint logs themselves ran, per their `Linux version
7.1.13` guest banners); "alpine" = committed
`kernel/payloads/linux/` (6.6.14-0-virt); "netdiag" = the lane's
own `tools/linux-guest/pack-net-initramfs.sh` output (sha256
10b20bf3d0e9d20e2c20685061afcd99dfccf96b21ed9f41c645a544e47d2143)
as the initramfs member.

| run | commit | payload | outcome |
|-----|--------|---------|---------|
| R1  | acb2fecc9 (worktree) | buildroot | net `cfg=228,40 io=57,113` at :95175 (byte-identical census to the committed w17 log), blk `io=21,34`, marker observed, `exiting; teardown via SYS_PROCESS_EXIT`. Early `w4 guest halt after exits=4848` + first census `cfg=201,25 io=2,2` at :36802 -- the same early-halt shape the w17 log itself carries. GOOD endpoint VERIFIED on the impl's own payload. Log: `carrier-acb2fecc9-buildroot.log` |
| R2  | acb2fecc9 | alpine | `cfg=174,25 io=2,2` at BOTH census dumps (:31934/:77083), marker observed, clean teardown -- probe did 2 io ops, datapath never bound. |
| R6  | acb2fecc9 | alpine (zero QEMU contention) | identical to R2 (halt exits=5248, `cfg=174,25 io=2,2`, teardown) -- the no-bind is reproducible, not a contention artifact. |
| R3  | f4cf74778 | alpine | `cfg=145,18 io=0,0` at :31699 AND :76847 (never moves), marker observed, clean teardown. |
| R3b | f4cf74778 | buildroot | `cfg=172,18 io=0,0` at :36559 AND :91983 -- byte-identical census values to the committed tip log; `w4 guest halt after exits=4808` (committed: 4809); marker observed, clean teardown at :91988. BROKEN endpoint VERIFIED on the impl's own payload. Log: `carrier-f4cf74778-buildroot.log` |
| R4a | 64bcf1513 (tip) | buildroot | `[loader] staging demand 111 exceeds declared span 3888..3998; denied` at :213-214, then SYS_CNODE_MINT retry spam; the Linux guest never launches; QEMU spins at 100% CPU past the nominal 300s window. |
| R4b | 64bcf1513 (tip) | buildroot (zero contention) | identical denial at :213 -- deterministic. Tip cannot boot the canonical recipe at all. Log: `carrier-tip-alpine-stall.log` (misnamed: payload is buildroot; the stall is payload-independent -- it is the vmm_smoke ELF vs the declared span). |
| R5  | f4cf74778 | netdiag initramfs + alpine kernel | guest-side diag re-derived: `w19 netinit begin`, `mounts=0`, `sysfs begin`, ZERO `virtioN status=` prints (i.e. /sys/bus/virtio/devices EMPTY), `pci3 enable=0`, `ndrv=9 vp=1` (virtio-pci registered), `pci2/pci3/pci4 en=0`. Run harvested while the klogctl replay was still draining (`w19 dmesg begin` at :39980; `driver=`/`net=` markers not yet reached). Log: `carrier-f4cf74778-netdiag.log` |

Re-derived readings the ledger supports:

- **Same-payload endpoint pair verifies byte-exact**: acb2fecc9
  -> `io=57,113` with teardown (R1, identical census values to the
  committed w17 log) and f4cf74778 -> `io=0,0` (R3b, identical
  census values to the committed tip log: net 172,18 / blk
  173,18 / rng 172,18). The flip is real.
- **The wedge is virtio-CLASS-wide, not net-specific**: at
  f4cf74778+buildroot all three devices -- net, blk, rng --
  hold `io=0,0` through teardown. The committed tip log shows
  the same (blk 173,18 / rng 172,18). The lane framed it as net
  traffic; the defect starves every virtio-pci function. (The
  guest still boots to marker because the initramfs root needs
  no block device.)
- **"Slept and never woke" is bounded**: the same io=0,0 wedge
  shape at f4cf74778 reaches `exiting; teardown` at ~92k lines.
  The guest is not dead -- it completes the boot and exits with
  the probe permanently stalled. The committed tip log's
  non-teardown is a 300s-window truncation shape, not proof of
  an unbounded hang; the refused-inject stream (`ok=0`,
  vec=0xec) also appears mid-run at f4cf74778 (:41403, :41412+)
  before the guest proceeds.
- **Guest-side corroboration re-derived** (R5): registered-but-
  never-bound -- `vp=1` kills the "driver never registered"
  alternative; empty virtio bus + `en=0` on every pci slot match
  the host-side `io=0,0`. This also confirms the doc's `enable=0`
  reading (driver-enable count, not COMMAND bits).
- **Bind is payload-sensitive, wedge is payload-independent**:
  acb2fecc9 binds under buildroot (57,113) but completes
  unbound under alpine (2,2 -- the probe reaches io then stops);
  f4cf74778 never reaches io under either payload (0,0 both).
  The window's real discriminator is "probe reaches io" vs
  "probe never reaches io"; the io count magnitude is payload-
  dependent and single-sample.
- **Merged tip is unbootable (F-W19NT-REV-6)**: the union ELF's
  PT_LOAD footprint grew to 94 pages at the merge (feat head
  802501594: 92 pages -> demand 109 vs band 110 -- fits; merged
  tip: demand 111 > 110 -- denied). The loader's denial path
  retries silently forever instead of failing the run. The
  committed canonical log was necessarily produced pre-merge;
  at tip, the recipe dead-boots before the guest launches.

Re-run artifacts committed beside this doc:
`carrier-acb2fecc9-buildroot.log`, `carrier-acb2fecc9-alpine2.log`,
`carrier-f4cf74778-buildroot.log`, `carrier-f4cf74778-alpine.log`,
`carrier-f4cf74778-netdiag.log`, `carrier-tip-alpine-stall.log`
plus the runner-emitted `*.cmd.txt` siblings where produced.

## E-12 Pre-existing wedge corroboration (committed)

The wedge shape is not new at this lane's merge: the committed
`kernel/logs/w19-vm-reset-op/` and `kernel/logs/w19-reset-stack-underrun/`
carrier logs already carry `cfg=145,18 io=0,0`, and
`kernel/logs/corr-w19-reset-trampoline/` carries
`cfg=172,18 io=0,0` -- all predating or independent of this
lane's merge. The earlier w18-era logs carry a different,
deeper-dead shape (`cfg=4,0` -- enumeration itself absent).
This re-derives the doc's "lane-independent tree regression"
framing with committed evidence and shows the wedge pattern has
been drifting (145 -> 172 cfg reads) as surrounding machinery
accumulated.
