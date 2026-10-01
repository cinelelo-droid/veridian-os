# W13 -- guest-memory deadlock: the `System is deadlocked on memory` park (cause class a/c)

## Status

Landed -- `feat/w13-guest-oom` (carrier log
`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`).

## Context

The w13-self-ipi lane closed the guest's interrupt-delivery frontier;
the Alpine linux-virt guest then booted through `kernel_init_freeable`
and parked at ~248s guest-time on:

```
[guest] [  248.121705] kworker/u2:1 invoked oom-killer: gfp_mask=0x440dc0(GFP_KERNEL_ACCOUNT|__GFP_COMP|__GFP_ZERO), order=0, oom_score_adj=0
[guest] [  248.121705] Out of memory and no killable processes...
[guest] [  248.121705] Kernel panic - not syncing: System is deadlocked on memory
```

(`kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`
lines 155,069 / 190,449 / 191,220 -- the lane directory was absent
at the recorded base `00a3772a8` and landed on `wave1/integration`
at the union base `02672b72b`; the log rides the fused merge's
w13-self-ipi commit `06e1b4f11`.)

The work order's classes decomposed against the log's own census:

- **(b) VMM/kernel leak on the NPF/EPT path -- RULED OUT.** Zero
  `ept violation` lines in the 210,921-line log. There is no
  demand-paging path to leak: `vmm_smoke/src/linux_leg.rs` commits
  every guest page eagerly at plan time (`gmem_map_range` on the
  staged members plus the authored/zero runs) before the first
  `vcpu_run`.
- **(d) stuck allocation loop feeding (a) -- RULED OUT.** The 2,385
  `retype_into_slot: untyped failure` lines are the bounded staging
  probe-walk (dest_slots 244+, sources ~12-14/25/26, watermarks
  exhausted), and they all land before line ~5,140 -- 186k lines
  before the panic, with no growth thereafter.
- **(a) legitimate exhaustion via (c) wrong provisioning -- CONFIRMED.**
  The guest's own `Memory:` line reports exactly the plan's `ram_size`:

  ```
  [guest] [  107.982488] Memory: 15640K/52860K available (12288K kernel code, 1744K rwdata, 8008K rodata, 2636K init, 2300K bss, 36964K reserved, 0K cma-reserved)
  ```

  `52,860K` total -- matching the consumer's printed plan verbatim:

  ```
  [vmm_smoke] w4 plan: ram=0x3400000 kernel=[0x100000,0xada000) initrd=[0x3200000,0x3400000)
  ```

  `plan_layout` (`vmm_smoke/src/boot/consumer.rs`) derived `ram_size`
  solely from the payload footprint --
  `max(pref_address + init_size, kernel_end) + initrd_end`, aligned up
  -- with **no working-set term**. The pinned Alpine pair needs
  `0x3199000` -> 52 MiB, and the guest's e820 map therefore advertises
  exactly 52 MiB. After the kernel's own 36,964K reservation the
  buddy allocator sees `managed:13084kB` (DMA) + `managed:3644kB`
  (DMA32) ~= **16.3 MiB usable** -- the dump lines at the panic:

  ```
  [guest] [  248.121705] DMA free:2384kB ... present:15996kB managed:13084kB ...
  [guest] [  248.121705] DMA32 free:84kB ... present:36864kB managed:3644kB ...
  ```

  Initramfs extraction + kworker/usermodehelper spawns exhaust a
  ~16 MiB managed pool legitimately; the OOM killer's pid table
  (`[  pid  ]   uid  tgid total_vm ...`) then reports no killable
  process -- a designed-starvation panic, not a leak. The QEMU
  `--memory 512` flag was never the constraint: it sizes host RAM
  (the agent-mem carve rode 24 x 4 MiB of it), and the plan's
  `ram_size > free_bytes` refusal never even approached triggering --
  the guest never saw more than 52 MiB of it.

## Decision

Carry a working-set floor inside the plan, provisioned end-to-end:

1. **`GUEST_RAM_FLOOR = 256 MiB`** in `vmm_smoke/src/boot/consumer.rs`;
   `plan_layout` returns `ram_size = max(aligned_payload_need, floor)`.
   256 MiB is the honest bound the enlarged band carries end-to-end:
   the Alpine guest's boot working set (kernel + initramfs + page
   tables + slab + userspace) fits with real headroom, and the
   budget arithmetic closes -- 62,810 committed zero pages (245.27
   MiB backing) + ~10.7 MiB staged + authored objects inside a
   288 MiB pool (~=31 MiB slack), 979 zero-window caps of a
   16,384-slot window budget, ~4.5k live caps inside `MAX_CDT_NODES
   = 6,144`.
2. **`AGENT_MEM_UNTYPED_SLOTS` 24 -> 72** (`shared/src/syscall_abi.rs`)
   -- +1065..1112, the U5-vintage pool territory surveyed vacant since
   the U11 relocation (pm `spawn_pool.rs` census; fenced by the
   tmpfs band at 1130, below `SPAWN_POOL_BASE` 3760).
3. **Grant band `child_base` 208 -> 512, count 24 -> 72**
   (`init/src/loader.rs` + `consumer.rs` twins). The old base cannot
   grow past 32 slots: the child's zero-window cnodes at 240..243,
   work slot 244, and authored band at 245+ fence it. 512..584 is
   the first clean run.
4. **Kernel pool carve is probe-and-stop** (`kernel/src/cap/space.rs`)
   -- the first `PMM.allocate(FRAME_UNTYPED_ORDER)` miss prints
   `[CAP] agent-mem pool carve stopped: {n}/72 slots filled` and
   breaks instead of `ok_or`-panicking the boot. Small hosts keep a
   partial pool; consumers already fail closed on empty slots
   (`PayloadStage::Failed`), so a shortfall is the named staging
   bound, never a boot panic.
5. **Canonical run at `--memory 768`** -- 288 MiB carve + ~360 MiB
   kernel/buddy headroom + QEMU overhead. The host flag still sizes
   QEMU RAM only; the guest sees the plan's 256 MiB via e820.

## Alternatives rejected

- **Raise `--memory` only.** A category error -- QEMU RAM is host
  capacity; guest RAM comes from `ram_size`, which the plan pinned
  at the payload need. The guest would still see 52 MiB.
- **Drop init_size-based planning / clamp the plan to `need`.**
  `pref_address + init_size` is the kernel's own relocation bound --
  the plan must honor it; the floor rides on top.
- **Grow the band at 208.** Impossible -- 240+ is consumer machinery;
  any count >32 collides. 512..584 is surveyed free in the child
  radix.
- **Hard-fail carve.** Rejected for boot survivability -- a host
  profile smaller than the pool would panic during capability init
  with no recovery path. The probe-and-stop preserves the refusal
  contract (empty pool slot => typed staging refusal) at the leg,
  not at boot.

## Follow-on holes the floor surfaced (same lane, separate causes)

Enlarging the plan exposed two latent bounds the ~52-56 MiB plan
made silently; both were root-caused in the log before fixing
(evidence in `docs/tracku/W13_GUEST_OOM.md`):

6. **`GPA_BULK_BASE` 0x0400_0000 -> 0x4000_0000**
   (`vmm_smoke/src/main.rs`) -- r30-2's bulk-window self-test sat in
   a hole above the old plan but inside the floored RAM; its unmap
   leg retains intermediate EPT tables, so `pd[32]` stayed a live
   PT pointer and the zero-huge leg's 2MiB leaf refused
   (`BadEptMapping` -> `w4 zero-huge gmem_map failed`). The window
   now sits at 1 GiB, above guest RAM.
7. **`MAX_GMEM_MAPPINGS` 64 -> 192** (`kernel/src/vm.rs`) -- the
   interval tracker was an "honest cap for a ~56 MiB guest RAM";
   the floored plan needs ~121 disjoint 2MiB leaf intervals
   (pool-drawn leaves are not hpa-adjacent across 4 MiB pool
   boundaries, so coalescing cannot merge) plus ~50
   small/authored/residue extents. The SYS_GMEM_MAP door now
   prints the `OutOfMemory(kind)` payload instead of the flattened
   `vm backing allocation failed`.

## Consequences

- The guest's e820 advertises 256 MiB verbatim
  (`BIOS-e820: [mem 0x0000000000100000-0x000000000fffffff] usable`);
  the guest's own census is `222196K/261756K available` -- ~217 MiB
  managed vs. the 16.3 MiB that starved the m512 run.
- Canonical run's real tail: the guest boots through all of
  kernel init to the first HLT -- a census waypoint, not a
  designed stop (the halt arm prints `w4 guest halt after
  exits=31760`, calls `w9_halt_census`, and `continue`s). The
  census call then faults at the documented stack hazard --
  `[#PF-EMERG] cr2=0x7ffffffeb430` -> `[USERFAULT] ring-3 fault,
  no fault_handler -- parking thread 7 as Faulted`; zero `w9
  halt: rip=` census lines ever landed, and the runner's terminal
  marker never emitted. Last guest line `Freeing unused kernel
  image (initmem) memory: 2636K` at 867.456 s guest-time -- ~600
  s of stream past the former panic, no deadlock recurrence.
- The assistant's declared 96 MiB grant is unchanged and now a
  proper subset of the 288 MiB pool (`ASSISTANT_WEIGHT_BYTES`
  byte-identical; `<=` holds).
- `stage_span` re-aimed `3888..3964` -> `3888..3967` -- the carrier
  measured staging demand 79 (74 PT_LOAD + 4 stack + DDENV) on the
  fused-tip ELF, three pages over the w12-union band.
- abi-freeze: sec.13 amendment row `w13-guest-oom` names the frozen
  const move; manifest re-baked under `--amend`.
