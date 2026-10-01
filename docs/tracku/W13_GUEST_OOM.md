# W13 -- guest-memory deadlock (the boot frontier)

## Causal chain

1. `plan_layout` (`vmm_smoke/src/boot/consumer.rs`) derived `ram_size`
   from the payload footprint alone -- `max(pref_address + init_size,
   kernel_end) + initrd_end`, aligned -- with no working-set term.
   For the pinned Alpine pair that is `0x3400000` = 52 MiB.
2. The VMM provisioned and mapped exactly those 52 MiB of guest
   physical memory (eager `gmem_map_range` -- no demand-paging path
   exists; zero `ept violation` lines in the whole log).
3. The guest's own memory census reported the plan verbatim:
   `15640K/52860K available`, `36964K reserved` -> `managed` ~=
   16.3 MiB across DMA+DMA32.
4. Initramfs extraction and kworker/usermodehelper spawn traffic at
   ~248s guest-time legitimately exhausted the ~16 MiB managed pool;
   the OOM killer found no killable process and escalated to the
   designed-starvation panic.
5. **The QEMU `--memory 512` flag was never guest-visible** -- it sizes
   host RAM only. The starvation lived entirely inside the VMM's own
   plan arithmetic.

## Evidence (verbatim, `kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`)

```
L 5,107:   [vmm_smoke] w4 plan: ram=0x3400000 kernel=[0x100000,0xada000) initrd=[0x3200000,0x3400000)
L 5,133:   [vmm_smoke] w4 guest zeros=858 (+19x2MiB) frames in 1 windows
L 5,130:   [CAP] retype_into_slot: untyped failure source=12 dest_slot=244 requested_type=Frame size_bits=21 count=1 base=0x18800000 watermark=4194304 size=4194304 free=0 error=insufficient memory in Untyped region
L 50,734:  [guest] [  107.982488] Memory: 15640K/52860K available (12288K kernel code, 1744K rwdata, 8008K rodata, 2636K init, 2300K bss, 36964K reserved, 0K cma-reserved)
L 155,069: [guest] [  248.121705] kworker/u2:1 invoked oom-killer: gfp_mask=0x440dc0(GFP_KERNEL_ACCOUNT|__GFP_COMP|__GFP_ZERO), order=0, oom_score_adj=0
L 176,832: [guest] [  248.121705] DMA free:2384kB boost:2048kB min:2460kB low:2560kB high:2660kB reserved_highatomic:0KB active_anon:800kB inactive_anon:0kB active_file:0kB inactive_file:0kB unevictable:0kB writepending:0kB present:15996kB managed:13084kB mlocked:0kB bounce:0kB free_pcp:24kB local_pcp:24kB free_cma:0kB
L 180,224: [guest] [  248.121705] DMA32 free:84kB boost:0kB min:88kB low:108kB high:128kB reserved_highatomic:0KB active_anon:0kB inactive_anon:0kB active_file:0kB inactive_file:0kB unevictable:0kB writepending:0kB present:36864kB managed:3644kB mlocked:0kB bounce:0kB free_pcp:32kB local_pcp:32kB free_cma:0kB
L 189,838: [guest] [  248.121705] [  pid  ]   uid  tgid total_vm      rss pgtables_bytes swapents oom_score_adj name
L 190,449: [guest] [  248.121705] Out of memory and no killable processes...
L 191,220: [guest] [  248.121705] Kernel panic - not syncing: System is deadlocked on memory
```

- 2,385 `retype_into_slot: untyped failure` lines -- the bounded
  staging probe-walk, all before ~line 5,140 (watermarks at 0 on
  sources 12-14; then silence).
- 0 `ept violation` lines -- every guest page was eagerly committed
  at plan time.
- `managed:13084kB + 3644kB ~= 16.3 MiB` -- the real usable pool, far
  under the ~280 MiB an Alpine initramfs boot's working set needs
  through userspace handoff.

## Fix

- `consumer.rs`: `GUEST_RAM_FLOOR = 256 MiB`;
  `ram_size = max(aligned_need, floor)`.
- `syscall_abi.rs`: `AGENT_MEM_UNTYPED_SLOTS` 24 -> 72
  (24..28 + 1040..1058 + 1065..1112 -- U5-vintage, vacant since U11);
  pool 96 -> 288 MiB.
- `loader.rs` + `consumer.rs`: grant band `child_base` 208 -> 512,
  count 24 -> 72 (the old base is fenced at 32 by the 240+ zero/work/
  authored band).
- `kernel/src/cap/space.rs`: pool carve probe-and-stop --
  `[CAP] agent-mem pool carve stopped: {n}/72 slots filled` + break.
- `loader.rs`: `stage_span` `3888..3964` -> `3888..3967` (fused-tip
  ELF measures staging demand 79 = 74 PT_LOAD + 4 stack + DDENV).
- Canonical run: `--cpu host --smp 1 --memory 768 --release`.

Budget, closed: 62,810 committed zero pages (858x4 KiB + 121x2 MiB)
+ ~10.7 MiB staged + authored inside 288 MiB (~=31 MiB slack);
979 zero-window caps <= 16,384 slots; ~4.5k live caps < 6,144 CDT.

## Two latent holes the floor surfaced (each fixed at its own cause)

The floor fix alone was necessary but not sufficient -- the wider
guest-RAM plan exposed two latent assumptions the old ~52-56 MiB
plan made silently. Both were root-caused with gated serial prints
before the fix went in.

1. **`w4 zero-huge gmem_map failed` at `gpa=0x4000000` --
   r30-2 self-test residue.** `ept.map_leaf` returned
   `BadEptMapping` because `pd[32]=0x2bf77007` still held a PT
   pointer (bit7 clear): the r30-2 bulk-window self-test maps 937
   frames at `GPA_BULK_BASE = 0x0400_0000` (a hole above the old
   52 MiB plan, real RAM under the floor), and its unmap leg
   retains intermediate tables for teardown. The retained PD slot
   refused the zero-huge leg's 2MiB PD-PS leaf. Fix:
   `GPA_BULK_BASE` moved to `0x4000_0000` (1 GiB, above the plan's
   RAM); the map_leaf arm now prints
   `[VMX] map_leaf err={:?} gpa={:#x} hpa={:#x} bits={}` before
   flattening, and `map_ps_leaf` prints
   `[VMX] pd-ps leaf refused: pd[{}]={:#x} gpa={:#x}` before
   `BadEptMapping` -- the two prints are what made this a one-run
   diagnosis instead of a guess.
2. **`[VM] SYS_GMEM_MAP: vm backing allocation failed` at leaf
   ~60 -- interval tracker under-size.** `MAX_GMEM_MAPPINGS` was
   64 ("honest cap for a ~56 MiB guest RAM" verbatim). The floored
   plan needs ~121 disjoint 2MiB leaf intervals (pool-drawn frames
   are not hpa-adjacent across 4 MiB pool boundaries, so
   coalescing cannot merge them) plus ~50 small/authored/self-test
   residue extents. `VmmError::OutOfMemory("gmem mapping tracker")`
   surfaced flattened as `vm backing allocation failed`; the door
   print now carries the `(kind)` payload verbatim. Fix:
   `MAX_GMEM_MAPPINGS` 64 -> 192 (121 + ~50 + headroom).

Neither is a cap bump on the guest itself: (1) relocates a test
window that was only ever valid in a hole, (2) grows the VMM's own
interval bookkeeping to the plan's real shape.

## Post-fix run -- DONE; tail is the census waypoint + USERFAULT park

Canonical log
`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`
(164,434 lines; command sidecar
`kernel/logs/solo-integration/w13-guest-oom.cmd.txt`; run record
`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt`
-- regenerated honestly under corr-w13-guest-oom).
The guest boots through all of kernel init and reaches the first
HLT. The consumer's halt arm is a census waypoint, not a designed
stop: it prints `w4 guest halt after exits=31760`, calls
`w9_halt_census`, and `continue`s -- the leg's real bounds are
the 48-exit halt streak, VCPU_RUN_EXIT_SHUTDOWN,
MAX_CONSUMER_EXITS, or the runner's wall bound. No `System is
deadlocked on memory` anywhere in the stream, ~600 s of guest
stream past the former 248 s panic point. The committed tail is
then the documented `w9_halt_census` stack hazard firing: the
census call faults on a user WRITE at stack-proximate
`cr2=0x7ffffffeb430` (`[#PF-EMERG]`) and escalates to
`[USERFAULT] ring-3 fault, no fault_handler -- parking thread 7
as Faulted` -- the designed `w9 halt: rip=` census lines never
landed (0 hits), and the runner's terminal marker
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` never
emitted. Guest-visible memory census, verbatim:

```
L 11,636:  [guest] [    0.000000] BIOS-e820: [mem 0x0000000000100000-0x000000000fffffff] usable
L 50,180:  [guest] [  190.784554] Memory: 222196K/261756K available (12288K kernel code, 1744K rwdata, 8008K rodata, 2636K init, 2300K bss, 39304K reserved, 0K cma-reserved)
```

~217 MiB managed vs. the ~16.3 MiB that starved the m512 run --
the fix's own arithmetic showing in the guest's own census.

Head (first lines, verbatim):

```
BdsDxe: failed to load Boot0001 "UEFI QEMU DVD-ROM QM00003 " from PciRoot(0x0)/Pci(0x1,0x1)/Ata(Secondary,Master,0x0): Not Found
BdsDxe: loading Boot0002 "UEFI QEMU HARDDISK QM00001 " from PciRoot(0x0)/Pci(0x1,0x1)/Ata(Primary,Master,0x0)
BdsDxe: starting Boot0002 "UEFI QEMU HARDDISK QM00001 " from PciRoot(0x0)/Pci(0x1,0x1)/Ata(Primary,Master,0x0)
[ INFO]: bootloader/src/main.rs@101: [BOOT] VeridianOS Bootloader v0.1.0
[ INFO]: bootloader/src/main.rs@104: [BOOT] Loading kernel...
```

Tail (last lines, verbatim -- the halt waypoint, then the
USERFAULT park of thread 7):

```
[guest] [  867.456102] Freeing unused kernel image (initmem) memory: 2636K
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff819d2a1e -> stop
[HYP] VM-entry returned status=0x0
[vmm_smoke] w4 guest halt after exits=31760

[#PF-EMERG] cr2=0x00007ffffffeb430 rip=0x0000000000410092 rsp=0x00007ffffffeb408 err=0x0000000000000006
[#PF DEBUG] addr=0x7ffffffeb430 RIP=0x410092 CS=0x23 err=0x6 RSP=0x7ffffffeb408
[USERFAULT] ring-3 fault, no fault_handler -- parking thread 7 as Faulted (vector=14 rip=0x410092)
```

Census lines the pins assert verbatim:

```
L 5,112:  [vmm_smoke] w4 plan: ram=0x10000000 kernel=[0x100000,0xada000) initrd=[0xfe00000,0x10000000)
L 5,240:  [vmm_smoke] w4 guest zeros=858 (+121x2MiB) frames in 1 windows
L 5,243:  [vmm_smoke] w4 gmem committed: kernel+initrd+zeros+authored
```

The heavy `[HYP] VM-exit reason=0x1e` traffic is the guest's own
port traffic, not a fault path: 0x1e is the I/O instruction exit
class (EPT violation is reason 0x30 -- 0 hits verbatim), the live
count is 31,105 exits, and the qualification field carries the
port, not a gpa -- 29,929 on the COM1 register file 0x3f8..0x3ff
(port 0x3F8 serial writes + 0x3FD LSR polls), 1,114 on the
CF8/CFC PCI-config door, 42 on RTC ports 0x70/0x71, and a
20-exit tail on the other 8250 probe ports + misc. Every exit is
serviced and the guest re-enters; guest-time keeps advancing
through init. Not a leak: the gmem interval census stayed inside
the raised bound.

## Kernel-diff shape (disclosure, corr-w13-guest-oom)

The lane's kernel/src commit `885c07049` carries ~4.2k diff lines
of rustfmt/comment-dash reflow across `cap/space.rs` (2,471),
`syscall/mod.rs` (1,276) and `vm.rs` (487) around ~20 semantic
lines (the probe-and-stop carve, the two gated prints, the
`MAX_GMEM_MAPPINGS` raise) -- disclosed so the reflow is not read
as semantic surface. The SYS_CALL body-sha drift it caused is
re-baked in the abi-freeze amendment (sec.13 row) and the
`r_class*`/`r_class2*` re-aims to `5a2762cf98eb04bf`.

