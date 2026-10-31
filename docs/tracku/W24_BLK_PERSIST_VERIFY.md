# W24 blk-persist-verify -- boot-2 reads back the persisted sector

Lane `w24-blk-persist-verify` completes the e2e that w22-blk-persist
left PARTIAL (merged `ac2f5f631`): w22 proved backing-side
persistence host-side (`W22PRST`/`W22GEN` written, fsync, reset door,
writeback applied 9 sectors) but boot-2 never verified the data --
the second boot died on the `No irq handler for 0.48` storm at
`w4 ept repeat bound gpa=0x1000000c` with `w22 b2 in=0 rsec=0`.

This lane re-runs the identical w22 scenario byte-for-byte on the
merged tip (`f968a81f9`, which carries the three fixes that landed
after w22):

- **w23-irq-storm** -- vec30 fabrication removed; interrupt commits
  are outcome-gated (`w23 done: vec30=0` holds on this run).
- **w24-guest-tick** -- the LAPIC TSC-deadline comparator fires only
  on real guest-TSC expiry (`con::guest_tsc()`); jiffies are real
  (`due=11566 fires=7537` on this run).
- **w21-cf9-reset** -- reset-commit map hygiene (stale BAR3 routes
  unmapped, pins re-armed) proved gen-2/gen-3 reach userspace.

Verdict: **FIXED.** Boot-2's guest reads the persisted sector off
the virtio-blk disk and verifies its content -- the verbatim
evidence is below. Zero kernel/src/shared/init bytes; zero
vmm_smoke/tools bytes (the merged machinery already carries every
load-bearing piece; this lane adds evidence + pins + docs only).

## The run

```
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host \
  --smp 1 --memory 768 --release --run-root ~/.devin-files/w24bpv1 \
  --log kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log
```

Payload: buildroot-2026.08 kernel 7.1.13 `bzImage` +
`pack-blkpersist-initramfs.sh` output (newc cpio: `/init` =
`w22-blk-init.c`, `/disk.img` = deterministic 1 MiB image) at
`target/linux-guest/{bzImage,initramfs.cpio}`. Committed log:
`kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log`
(198,710 lines, sha256
`d25e335f85a0bdd70aa1a909af11beacaf582d27cb15ad68148da991d8a04e9e`).
Line numbers below are that file's.

## Boot-1 -- write + fsync + reset door (gen-1)

The image staging and door machinery are unchanged from w22:

```
:12541 [vmm_smoke] w22 img staged bytes=1048576 sectors=2048 off=0xff1e4
:12542 [vmm_smoke] w11 disk committed sectors=2048
```

The guest init discriminates on the attempt-ledger sector (24);
pristine zeros mean boot-1:

```
:69260 [guest] w22 blkinit att sec=24 rc=512 first=0000000000000000 att=0
:71609 [guest] w22 blkinit pre sec=16 n=4096 rc=4096 first=0000000000000000
:73482 [guest] w22 blkinit wr sec=16 n=4096 rc=4096 errno=0
:75214 [guest] w22 blkinit wratt sec=24 rc=512 errno=0
:76717 [guest] w22 blkinit fsync rc=0 errno=0
:79044 [guest] w22 blkinit rd sec=16 n=4096 rc=4096 first=5732325052535447
:80173 [guest] w22 blkinit match=1
:87108 [guest] w22 blkinit boot=1 crash=req
:88475 [guest] w22 blkinit cf9 ioperm rc=0
```

The 0xCF9 door write commits the reset; the b1 census freezes at
the commit:

```
:88488 [vmm_smoke] w17r reset req cf9 v=6 @exits=14086
:88497 [vmm_smoke] w17r reset commit n=1 @exits=14087 gen=1
:88498 [vmm_smoke] w22 b1 out=2 wsec=9 flush=1 in=4 rsec=25 dsc=27 chains=7
```

(`first=5732325052535447` = ASCII `W22PRST`+pattern head -- the
4 KiB pattern landed and read back inside boot-1.)

## Boot-2 -- THE GOAL: guest-side read-back of persisted data

Generation 2 boots, reaches userspace (@exit=19303 vs the w22 run's
death at `stage=console`), re-enumerates virtio-pci, binds vda, and
the same init binary takes its `att=1` branch -- the ledger sector
persisted:

```
:115426 [vmm_smoke] w15 userspace: rip=0x402960 @exit=19303
:142961 [guest] w22 blkinit att sec=24 rc=512 first=57323247454e0100 att=1
```

`first=57323247454e0100` = `57 32 32 47 45 4e` = `W22GEN` +
`01 00` = gen counter 1 -- boot-1's ledger write survived the
reset and was read back by the guest off the disk.

The guest then reads the persisted data window itself:

```
:145310 [guest] w22 blkinit pre sec=16 n=4096 rc=4096 first=5732325052535447
:146570 [guest] w22 blkinit boot=2 persist=1
:147616 [guest] w22 blkinit imgdelta=1
:153173 [guest] w22 blkinit done
```

- `pre sec=16 ... first=5732325052535447` -- sector 16 on the
  second boot reads back the `W22PRST` pattern head: the data is
  read back off the virtio-blk device by the guest, not staged or
  cached anywhere else (the commit restages only authored GPAs;
  the W11_DISK_VA frames persist like card RAM, and the guest has
  no path to them except the disk).
- `boot=2 persist=1` -- the init's own verdict: generation 2 saw
  the persisted content.
- `imgdelta=1` -- the guest compared the live vda probe window
  (`PROBE_SEC` 16, `PROBE_LEN` 4096 = the 8 sectors 0x10..0x17)
  against the pristine `/disk.img` member copy at the same window
  and detected the delta on those eight written sectors. The
  ninth written sector -- the 0x18 `W22GEN` ledger -- sits
  outside the compare's window; its divergence is proven by the
  `att` read-back above and the host-side `w22 img wb sec=0x18`
  dump below, not by this window-scoped memcmp.
- `blkinit done` -- the persist-verify path ran to completion.

## Host-side writeback census (unchanged channel)

```
:198672 [vmm_smoke] w22 b2 in=3 rsec=17 dsc=12 chains=3
:198673..198681 [vmm_smoke] w22 img wb sec=0x10 .. 0x18 <verbatim>
:198682 [vmm_smoke] w22 img delta_sectors=9 dumped=9
:198683 [vmm_smoke] w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9 b1_flush=1 b2_in=3 b2_rsec=17
```

`w22 b2 in=3 rsec=17` is now the LOGGED census (the w22 impl row's
would-be values, charged by rev-w22-blk-persist F-W22BP-REV-1 as
fabricated-then, are now the measured truth: 3 REQ_IN chains, 17
sectors incl. the ledger + window reads). Sector `0x10` dumps the
`W22PRST` pattern verbatim, `0x18` dumps `57323247454e0100...`
(`W22GEN`+1).

## Terminal boundary + resets

```
:198571 [vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last user rip=0x402ae2
:198661 [vmm_smoke] w4 run done: exits=34429 guest_bytes=4973 unsupported_msrs=0
:198700 [vmm_smoke] w17r done: reqs=1 kbd=0 cf9=1 triple=0 commit=1 defer=1 refused=0 gen=1 pending=0 script=90/90
:198701 [vmm_smoke] w19sb done: resets=1 stage=userspace exits=34429 scrubs=0
:198710 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

`stage=userspace` on the reset generation (w22's run:
`stage=console`). After `blkinit done` the init parks; the run
ends at the honest `w15 post-userspace bound: 8192` class (the
w23-post-userspace decomposition: post-goal kernel-rip churn, no
wedge) -> teardown.

## Residual irq classes (honest)

Two `No irq handler` guest lines total, both boot-1, both the w23
named residual classes -- NOT the storm that killed w22's boot-2:

```
:24626 [guest] No irq handler for 0.64   (section-7c contract probe keep)
:25027 [guest] No irq handler for 0.32   (guest-internal IDT[0x20] delivery)
```

`No irq handler for 0.48` = 0 hits (w22's log had 8 pre-commit +
the fatal post-commit storm). `w16intx done` reports `vec30=0
noirq=2` -- the fabrication is gone; the two hits are the named
keeps. One `w11 svc err` (:88513, `serr=1` in `w14 done`) -- the
known first-touch class on the fresh generation's queue, same as
w22's run.

## Census per-generation (the honest table)

| census | boot-1 | boot-2 |
|---|---|---|
| virtqueue | `out=2 wsec=9 flush=1 in=4 rsec=25 dsc=27 chains=7` | `in=3 rsec=17 dsc=12 chains=3` |
| userspace | `@exit=5468` | `@exit=19303` |
| `w14 done` | (pre-commit slice) | `in=7 out=2 flush=1 rsec=42 wsec=9 ok=10 ioerr=0 irq=10 serr=1` |

## Scope

- Evidence + pins + docs + bookkeeping only. ZERO
  kernel/src/shared/init/vmm_smoke/tools bytes -- the scenario ran
  unmodified because the merged machinery (img staging, cf9 commit,
  re-arm, tick, outcome-gated irqs) already carries it.
- `.gitignore` +1 negation `!kernel/logs/w24-blk-persist-verify/**/*.log`.
- Host pins `kernel/tests/r01a-host/src/r_w24_blk_persist_verify.rs`
  assert the FIXED state: verbatim log signature both generations,
  absent storm markers, per-generation census fields, machinery
  presence pins, docs/bookkeeping.
