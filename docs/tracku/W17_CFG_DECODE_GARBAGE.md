# W17 -- cfg-decode-garbage: the `0x83828e19` high dword was never a BAR

Lane `w17-cfg-decode-garbage`. Base `origin/wave1/integration`
@f86b3ae70 (rev-w17-inject-starvation merged). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w17-cfg-decode-garbage.cmd.txt`.

## The brief, verbatim

Root-cause and fix the garbage BAR the model serves in PCI config
decode: the guest prints `ioremap: invalid physical address
83828e1900000000` inside `__parse_discovery_table` ->
`uncore_discovery` -> `intel_uncore_init` -> `__ioremap` WARN, then
re-probe how far virtio driver bind gets on the fixed tree.

## Root cause -- settled, and it was never the decode

The brief's own evidence names the WARN site:
`__parse_discovery_table` calls `ioremap(addr, 0x20)` where `addr`
comes from `rdmsrq_safe_on_cpu(UNCORE_DISCOVERY_MSR = 0x201e)` -- an
MSR read, not a PCI config read. The `0x83828e19` high dword is the
guest's own deterministic pre-exit RDX value, read back as the high
half of the EDX:EAX answer because the leg's RDMSR reply wrote
`VCPU_REG_RAX = 0` for unmodeled MSRs and left RDX stale. The WARN
register dump in the old logs shows it directly:
`RBP: 83828e1900000000` (the `base` variable),
`RBX: 000000000083828e`. `base = stale_rdx << 32`.

`w17-producer-absence` (merged into this lane's base) fixed the
reply: it now writes `VCPU_REG_RDX, 0` after every RAX answer, with
the mechanism comment `rdmsr lands EDX:EAX ... base = stale_rdx <<
32` riding the fix. The "theory disproven" line in the brief came
from reading `kernel/logs/w17-inject-starvation/`'s canonical log --
but that lane's branch was cut BEFORE producer-absence merged
(`git merge-base` shows the RDX fix absent from 794f28019), so its
log still carries the WARN in the guest's printk-ring-buffer dump.
Every post-fix canonical log is clean.

## The decode audit -- every suspect is honest

The WORK item asked to enumerate which (bus,dev,fn,offset) reads
return which values. The enumeration, now pinned behaviorally:

* `PciCf8::route` serves the four mounted functions only
  (00:00.0 host bridge, 00:02.0 blk, 00:03.0 net, 00:04.0 rng);
  every other bus/dev/func routes `Absent` (0xFF dead fill), and a
  clear enable routes `Disabled`. The CF8 ext-register field
  (bits 27:24) folds onto the 256-byte image -- `reg()` masks to
  the low byte, so an ext-space read aliases the way a real
  i440fx CF8/CFC pair aliases it (the guest's
  `pci_ext_cfg_is_aliased` quirk exists for exactly this).
* `PciHostBridge` has no BARs: 0x10..0x28 reads 0, writes drop and
  count `ro_writes`. Identity/class/subsystem lanes are the seeded
  image; the IRQ-line byte is the one writable surprise lane.
* The virtio BAR surface: an implemented BAR reads back its written
  base OR'd with type bits (BAR0 `0x01` I/O, BAR1 `0x04` 64-bit);
  an unimplemented BAR (4,5) drops writes and reads 0; the 64-bit
  notify BAR's high dword is an honest separate slot via
  `bar_owner` (bar 2 -> owner 1); probe mode swaps in the size mask
  only while armed (full-dword all-address-bits write), and the
  mask's upper half is what the high dword serves -- never garbage.
* `w11_cfg_decode` names all four functions and `usize::MAX` for
  the rest; CFC reads compose `v |= w << lanes*8` and dead lanes
  past 0xCFF fill 0xFF.

No cfg-decode path can produce `0x83828e19`: it is not a BAR type
bit, not a size mask, not a seeded image byte, and not any fill.
The only producer of that dword is guest register state -- and
MSR answers are the path that used to leak it.

## Re-probe on the fixed tree

Fresh carrier run at the merged base: `grep -c "ioremap: invalid
physical address"` = 0 and `83828e19` appears nowhere -- the WARN
site is dead.

The frontier is past every prior w17 canonical: the guest boots
all the way into USERSPACE. The overlay init's pfprobe payload
(`pfprobe` cmdline gate, w16-pf-delivery) runs end to end:

    veridian-ldd guest: w16 pfprobe begin
    veridian-ldd guest: w16 pfprobe touch va=0x7fc7735b9000
    veridian-ldd guest: w16 pfprobe touched wr
    veridian-ldd guest: w16 pfprobe read va=0x7fc7735ba000
    veridian-ldd guest: w16 pfprobe touch2 va=0x7fc7735bb000
    veridian-ldd guest: w16 pfprobe touched wr2
    veridian-ldd guest: w16 pfprobe sink=0
    veridian-ldd guest: w16 pfprobe continued

and the census names it: `user_exits=963 init_exits=963
first_rip=0x40216f last_rip=0x479363`. The `w17 rodata bound`
that closed the producer-absence run never fires -- the guest
passes `Freeing unused kernel image` and the ptdump check on the
way to init, parks in idle (`park_polls=384955`,
`wake_deliveries=8191`), and the run closes at

    [vmm_smoke] w15 post-userspace bound: 8192 kernel exits,
    last user rip=0x479363

-- the natural end-of-evidence bound, not a defect bound.
`w4 run done: exits=14012 guest_bytes=1625 unsupported_msrs=0`.

Virtio driver bind, verbatim: the census tails say

    w13 pci done: cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9
                  blk=6 net=5 rng=5 absent=59 dis=0 mal=0 ro=0
    w15net done: cfg=5,0 io=0,0 dfeat=0 acc=0 st=0 ...

-- enumeration-only config traffic (87 latch writes, 84 data
reads across the whole probe sweep), zero I/O-port traffic, zero
driver-feature traffic on all three functions. The guest's
virtio drivers still do not bind: `rdinit=/init` reaches
userspace and idles, and nothing in the boot flow probes them
past the bus scan. The next frontier for a bind lane is not the
cfg decode -- it is whatever userspace init does after pfprobe
(driver probe is module/initramfs-side).

Two side observations named honestly: ten `No irq handler`
guest prints (vector 0.64 once, 0.32 once, 0.48 eight times --
stray deliveries the guest registered no handler for) and
`exc_lines=16` in the w15 done tail -- both bounded, neither
fatal to the run.

## Gates

Serial host suite + `tools/check-abi-freeze.sh` +
`cargo check -p vmm_smoke --target x86_64-unknown-none` +
rustfmt on the touched file -- tails in the sidecar.
