# W24 -- boot generation 3 characterized (`w24-boot-gen3`)

The brief: prove the THIRD boot generation reaches userspace
end-to-end and name which state survives across generations.
`w24-third-reset-bound` proved the door composes
`reqs=3/commit=3` with a gen-3 re-boot, but gen-3's actual guest
progress was unverified -- the carrier ended at
`w4 run done: exits=197859` after the third commit and the
gen-4 attempt landed `w19 bound: triple past reset door`.
This lane instruments the carrier (vmm_smoke only, zero
kernel/src bytes) so the third re-boot's progress and the
cross-generation state ledger read as verbatim evidence:
does the re-booted guest complete init again (probes,
`exec /bin/sh`, staged commands)? Which state survives -- guest
RAM contents, disk-image writes from gen-2, virtio device
state? Honest closure over a forced pass.

Canonical log:
`kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log`.

## Instrumentation (vmm_smoke only)

Two additions inside `vmm_smoke/src/linux_leg.rs`, both riding
machinery the triple-commit carrier already proved:

### 1. The per-generation marker slot `W24_GEN_SCRIPTS[4]`

A fourth staged input script, one entry per boot generation,
paced byte-at-a-time through the same single-wire-byte arm
every other probe uses. In FIFO order it sits behind the w20
shell probe and ahead of the generation's door write -- a
gen-2 disk write must reach the wire before its own reset, and
gen-3's readback stream must precede its reboot driver. Both
feed sites carry it: the main dispatch site and the parked
`W15Park` service (new `w24_script`/`w24_script_off` fields).
The door gate gains the appended term
`&& w24_script_off == w24_script.len()` (parked form
`&& *p.w24_script_off == p.w24_script.len()`) -- an addition,
not a rewrite: every pinned predecessor literal
(`w20_script_off == W20_SCRIPT.len()` first-clause at both
sites, `w17r_script_off </== W17_SCRIPT.len()`,
`*p.w17_script_off == p.w17_script.len()`,
`const W17_SCRIPT: &[u8]`, `const W21_DOOR_SCRIPTS: [&[u8]; 3]`
+ the verbatim door scripts) survives byte-exact.

Effective feed order: `w13 -> w15 -> w20 -> w24 -> door ->
w17 -> w14`.

- Gen-0/1: `b""` -- the vacuous feed, bit-identical to the
  predecessor's stream (the `w24 m fed gen=` latch still fires
  early like the door markers').
- Gen-2: `echo w24g2-mwr` / `devmem 0x50000 32 0x5747324d` /
  `echo w24g2-mwr-done`. The RAM marker is a word at GPA
  0x50000, inside the span the door re-POSTs, so its read in
  gen-3 doubles as the RAM-wipe witness. (The first attempt
  also wrote a marker sector -- `dd of=/dev/vda bs=512 seek=8
  conv=sync,fsync` -- and that is what NAMED the write bound
  below; the rerun keeps the RAM marker only.)
- Gen-3: `echo w24g3-alive` / `cat /proc/version` /
  `devmem 0x50000 32` / `ip link set eth0 up` /
  the net sysfs reads / `cat /sys/block/vda/size` /
  `echo w24g3-done`. Every command bounded and never blocking
  on an I/O completion: the DHCP/ping legs are out because RX
  never delivers (attempt 2's bound), and the `dd` sector
  read is out because a completed chain's guest-side reap
  never runs (attempt 3's bound) -- both pinned off their own
  verbatim logs below.

The `w24 m fed gen=N` completion latch prints beside
`w24 door fed`/`w24 s17 fed` so a parked run names which bytes
reached the wire before the bound.

### 2. The surviving-state ledger `w24g3`

Printed at every reset commit, on both sides of
`w19sb_rambo` -- the point where the ended generation's state
is still observable and where the new generation's starting
state is provable:

- `w24g3 rampre g<N> gpa=0x.. nz=<nonzero bytes> head=<16B>`:
  census of three pinned pages inside the wiped spans --
  0x50000 (the devmem marker site), 0x100000 (inside the
  uncompressed kernel image every boot unpacks), 0x400000
  (arbitrary committed RAM) -- plus `gpa=0x..(initrd)` as the
  preserved-span control.
- `w24g3 rampost g<N> ...`: the same pages after
  `w19sb_rambo` + `w19sb_snap_restore` -- the RAM-freshness
  claim as evidence (nz=0 on POST spans, nz>0 on initrd).
- `w24g3 disksec g<N> s=8 nz=<n> head=<16B>`: marker sector
  8's backing bytes read directly through `W11_DISK_VA` --
  the VMM-private disk frames survive the commit by design,
  so this is exactly what the next boot's driver reads.
- `w24g3 vstate g<N> blk st=.. feat=.. net st=.. feat=.. rng
  st=.. feat=..`: the virtio transports' negotiated state the
  commit leaves live in-model (device_status +
  features_accepted).

## Evidence

Three carrier runs, all verbatim in `kernel/logs/w24-boot-gen3/`:

- `carrier-release.host-smp1-m768.log` -- the canonical run:
  four generations booted (`w24 m fed gen=0..3`), `reqs=3 /
  commit=3 / gen=3`, the third generation's guest re-ran the
  full /init probe pass and consumed the staged readback
  stream, then issued the FOURTH reset request -- landing the
  predecessor's `w19 bound: triple past reset door`. Gen-3
  reaches userspace end-to-end: kernel banner, /init probes
  (`conprobe done` on every generation's stream), `exec
  /bin/sh` (transitively proven -- the staged readback stream
  was consumed in full and `reboot -f` executed; no
  contiguous `exec`/`/bin/sh` line exists in the com1
  stream, the typed-echo drop convention), the staged
  commands, and the reboot driver.
- `carrier-release.gen2-write-bound.log` -- attempt 1. Its
  gen-2 script also wrote a marker sector via `dd
  conv=sync,fsync`; the virtio-blk WRITE path dead-ends in a
  re-booted generation: reads land on the live ring (`w11 svc
  type=0 sector=0x0`/`0x8`, `ai=2` in the `w21 blk ring`
  dumps) but the write bio never publishes -- `sec_w=0`
  model-side for the whole run, `req_out=0`. Writeback wedges
  the shell (`w17 task ... comm=kworker/R-sync_`), the reset
  driver never executes, and the carrier ends at `w15 park
  bound: 2048 polls` with `reqs=2 commit=2 gen=2`. This bound
  IS the disk-write answer: a guest-visible write to the
  disk image cannot land from a re-booted generation.
- `carrier-release.gen3-rx-bound.log` -- attempt 2. With the
  write dropped, gen-2 rebooted cleanly and gen-3 booted,
  probed, and consumed the staged stream (`w24 m fed gen=3`,
  `rd=461`). The net leg left its marks: `etx=1`/`txb=1116`
  (the guest's DHCP/ARP frames were consumed model-side) but
  `erx=0` -- no RX completion is ever delivered, in ANY
  generation -- and the guest's armed LAPIC TSC-deadline
  produced no deliverable vector for 2048 polls. The shell's
  network leg blocked past the w17 driver's feed; `reboot -f`
  never executed; the fourth request never came -- terminal
  `w15 park bound`, not `w19 bound`. The RX path dead-ends
  the same way the write path does.
- `carrier-release.gen3-blk-read-bound.log` -- attempt 3.
  RX legs dropped, staged sector-8 READ kept. The read's
  chain landed and COMPLETED model-side (`w11 svc type=0
  sector=0x8 bytes=4096 status=0`, used idx mirrored into
  guest memory `um=2`, `w10 inject vec=0x22 ok=1`, blk census
  `chains=5 ok=5 wsec=0`) -- yet the guest-side reap never
  ran: `dd`/`od`/`head` in the task census, `dd` in st=0x102
  killable bio-wait, `reboot -f` fully fed (`s17=90`) but
  never executed -- terminal `w15 park bound`, not
  `w19 bound`. Completion-into-guest reaps dead-end in a
  re-booted generation for blk the same as for net-RX.

### The state ledger (from the canonical run)

`w24g3` prints at each commit, both sides of `w19sb_rambo`:

- `rampre g3 gpa=0x0x50000 nz=4 head=0x4d:0x32:0x47:0x57:...`
  -- gen-2's devmem marker `0x5747324d` verbatim in the ended
  generation's RAM; `rampost g3 gpa=0x0x50000 nz=0` -- POST
  wipes it. Guest RAM does NOT carry across a reset.
- The authored spans (0x100000 the kernel image, 0x400000)
  read identical nz/head pre and post -- re-instantiated from
  image bytes, not guest-writable residue. The initrd span
  (0xfc00000) persists nonzero across every commit -- the
  preserved-span control.
- `disksec g<N> s=8 nz=0` -- the VMM-private backing is
  readable at every commit; the marker sector stays zeroed
  because no write can land (the write bound).
- `vstate g1/g2 ... st=0x0f feat=0x130000200/...` -- at
  commits 1 and 2 the ended generation's transports are still
  negotiated in-model (DRIVER_OK); `vstate g3 ... st=0x0
  feat=0x0` -- gen-2's orderly shutdown cleared status before
  the door write. Negotiated device state survives only
  insofar as the ended generation leaves it.

## Honest residuals

- Guest RAM never survives a reset (POST wipes non-authored
  spans; authored spans re-instantiate to image bytes) --
  FIXED, this is the re-boot contract.
- Disk-image writes from a re-booted generation cannot land:
  the write bio never reaches the avail ring -- PARTIAL,
  pinned off the write-bound log.
- Net RX never delivers in any generation (`erx=0`): the
  guest can TX but nothing answers; any RX-blocking command
  wedges the shell -- PARTIAL, pinned off the rx-bound log.
- A blk-chain completion reaches guest memory model-side but
  the guest-side reap of it never runs: any command waiting
  on an I/O completion (dd read or write, DHCP reply)
  wedges the shell past the fed `reboot -f` -- PARTIAL,
  pinned off the blk-read-bound log (the write path parks
  earlier -- the bio never publishes at all).
- The LAPIC TSC-deadline delivery dead-ends alongside: a
  guest that sleeps on a deadline never wakes -- same park
  bound family.
- Gen-3's reboot works (canonical run lands `w19 bound` on
  the fourth request); a fourth re-boot is architecturally
  out by design -- `W17R_MAX_RESETS` names it.

## Expected-red drift (integrator-owned)

None beyond the usual sibling-lane expected-reds: the pin
file only ADDS `r_w24_boot_gen3` MODS/ROWS/END decl; all
pinned predecessor literals (`w20_script_off ==
W20_SCRIPT.len()` first-clause at both feed sites, the
`w17r`/`w21` gate literals, `W17_SCRIPT`, `W21_DOOR_SCRIPTS`
+ verbatim door scripts) are byte-preserved and re-verified
in `feed_order_and_gates_at_source`.
