# W25-EXIT4713-WEDGE: the featured-carrier freeze at exits=4712/4713 -- verification + record

Branch: `fix/w25-exit4713-wedge`. Scope: verification + record only --
the mechanism fix landed on tip ahead of this lane inside the
w25-quotactl merge (`01e6f1de1`, `domain_stack_pages` 16 -> 20 for
`vmm_smoke.elf` + `DOMAIN_STACK_BUDGET` + armed `limit: 4094`); the
integrator's relay assigns this lane the verification and the record,
not a second fix.

## The wedge, reproduced

`VMM_SMOKE_FEATURES=w22-virtio-console` carrier invocation
(`tools/run-w3-linux-guest-r2.sh --release --cpu host --memory 768
--smp 1 --timeout 300`): the featured union ELF wedges deterministically
at exits=4712/4713 (~5.15s guest-time), QEMU burns 100% CPU, zero
further exits; the stall detector logs `w25 stall exits=4713
quiet_us=5015884`. Payload-independent (6/6 repro by w25-bpf including
the sibling mincore payload). The featureless build completes
marker-complete.

This lane's own repro on the pre-fix tree (log
`kernel/logs/w25-exit4713-wedge/carrier-release.host-smp1-m768.wedge.r1.log`,
iteration 1 at :29740-42):

```
[#PF-EMERG] cr2=0x00007ffffffdffa0 rip=0x0000000000406a97 rsp=0x00007ffffffdffa0 err=0x6
[USERFAULT] ring-3 fault, no fault_handler -- parking thread 7 as Faulted (vector=14 rip=0x406a97)
```

Identical prelude in the w25-bpf r1 log (:28939-41,
cr2=0x7ffffffdffe0), the w25-aio r1 log (:28944), and w25-perf-event
run-1 (cr2=0x7ffffffdff80) -- same fault, cr2 varying by tens of bytes
per union.

## Root cause at line resolution

`0x406a97` resolves byte-exact to
`virtio::queue::SplitQueue::pop_avail+0x20` in both the debug and
release featured ELFs: the SECOND `movq $0,(%rsp)` probestack write
after two `sub $0x1000,%rsp` -- pop_avail's frame is `0x2078`
(~8.2 KiB), essentially all of it `walk_chain`'s inlined
`visited: [u64; VISITED_WORDS]` bitmap
(`VISITED_WORDS = 1024 = MAX_INDIRECT_ENTRIES/64`).

The chain at fault (thread 7, the run strand): `linux_leg::run`'s
loop-live frame (~31.5 KiB since w19) + exit-service + w22 console
service + `pop` + `pop_avail` -- at `pop_avail` entry only ~8.1 KiB
remained above the 16-page floor (`0x7ffffffe0000`); the frame commit
needed ~8.4 KiB, overshooting by ~0x20-0x80 B depending on union. The
implicit unmapped guard page took the write, the kernel parked thread
7 as Faulted, the virtio door (SYS_RECV ep) starved, the exit stream
died at the census boundary, and the stall detector printed
`w25 stall exits=4713 quiet_us=~5.0e6` -- the 4713 count is downstream
of the parked strand, not an exit-count budget boundary (the IPC
timeout flood is downstream too). Measured live demand at the faulting
frame commit: ~16.02-16.03 pages across the three unions that record
it (worst observed overshoot 0x80 B past the floor; w25-quotactl's own
persona measured 8 B past = "~17 pages wanted" in its loader comment).

## The fix (landed by w25-quotactl, PR #625)

`init/src/loader.rs`: `domain_stack_pages("vmm_smoke.elf")` 16 -> 20
(80 KiB), `DOMAIN_STACK_BUDGET` re-aim, armed `limit: 4094` for the
union demand 206 (= 185 PT_LOAD + 20 stack + 1 DDENV; band
3888..4094 inside the ..4096 fence -- 32 pages would have wanted 218 >
the 208-page window and refused spawn outright). w25-quotactl measured
the identical `rip 0x406a97` signature on its own persona
(exits~5537, rsp 0x7ffffffdfff8 / cr2 0x7ffffffdfff0, 8 B past the
16-page floor) on stock cpio + base harness -- provision deficit, not
lane code. Its carrier ran 15/15 green.

## This lane's verification

(a) The 16->20 bump IS the true root cause for the other personas'
4713 signature. pop_avail still carries the same 0x2078 frame on the
fixed tree (verified: prologue `push rbp/r15/r14/r13/r12/rbx; sub
$0x1000; movq $0,(%rsp); sub $0x1000; movq $0,(%rsp); sub $0x78` at
`0xffffffff80006aaf` in the union ELF) -- the mechanism did not shrink
the frame, it moved the floor 4 pages deeper. At the same chain entry
the second probe write now lands ~0x13fd0 (~16 KiB) above the new
floor instead of ~0x60 below the old one: the fault is structurally
impossible on this chain until union demand grows ~4 more pages of
frame.

(b) The bump covers the worst measured chain, not just quotactl's.
Deepest measured chain across personas: the virtio-console door leg
above, ~64.7 KiB live at frame commit (~16.03 pages); w25-quotactl's
own door leg measured "~17 pages wanted" the same way; the
SYS_VM_RESET commit chain (the previous deepest, w19's measure) is
~33.8 KiB live -- under half. Margin under 80 KiB: ~15.3 KiB (~3.7
pages) against the worst observed persona union; census-arm growth per
lane has been ~+0.5 KiB of run() frame at worst, so the headroom is
not a coin-flip.

(c) Proof runs on the previously-wedging invocation, post-merge tip:
SEE SECTION "Carrier proof" below.

## Union-growth aftermath: the armed window caps at 208 slots

Verified on merged tip `01e6f1de1`: the w25-aio union merged on top
of quotactl's re-aim grew the FEATURED union ELF to 188 PT_LOAD
pages (160+17+11 on this tree's agent.ld-linked build) vs the 185
quotactl measured on its own branch. Staging demand on merged tip is
therefore `188 + 20 stack + 1 DDENV = 209` -- over not only the armed
`3888..4094` band (206 slots) but the `..4096` radix fence itself
(208 slots). The featured carrier now refuses at preflight:
`[loader] staging demand 209 exceeds declared span 3888..4094;
denied` (`rel2` iter-1 `terminal_marker=absent` is this spawn-denial
signature -- a 225-line boot log, not a wedge). No `limit` re-aim can
admit 209 at `base: 3888` (`3888+209 = 4097 > 4096`).

This is a NEW defect surfaced by union growth -- the window-capacity
bound, orthogonal to the stack-floor mechanism the merge fixed.
Escalated to the integrator with options (stack 20->18 + `limit:
4095` for demand 207 -- ~7.3 KiB stack margin preserved; or
`stage_span.base` re-aim keeping 20 pages -- base doubles as the
next-band budget bound at loader.rs:912; or union PT_LOAD shrink --
integrator-owned). The dispatch's own stage_span gate anticipated the
armed-window case but a `limit`-only re-aim cannot clear 209, so the
repair selection is the integrator's call; this lane lands whatever
repair unblocks the carrier proof and records it here.

## The demand-side alternative (prototyped, not landed -- recorded)

This lane independently reached and verified a demand-side fix that
removes the wedge's fat frame rather than resizing the stack:
`walk_chain`'s `visited` bitmap is redundant state --
`push_desc` already records `ValidatedDesc{index, table}` per visited
descriptor into `out`, so the `out[..count]` prefix IS the visited
set. Rewriting `mark_visited` to rescan `out[..count]` for a
`(table, index)` pair (O(count) per descriptor, O(qsize^2) per walk --
the same `qsize` bound already capping the walk) deleted the bitmap
entirely: pop_avail's frame dropped to `sub $0x98` (0x98 + pushes),
the probestack vanished, and the featured carrier sailed past 4713 to
a clean `w4 guest halt after exits=4871` + full census on the
pre-merge tree. It was reverted per the integrator's relay: the merge
wins the mechanism slot, and the rescan remains a candidate cleanup
for a future demand-side lane (it also removes ~8 KiB of stack demand
per walk, which would deepen the 15.3 KiB margin to ~23.5 KiB for
free). A queue-owned `RefCell<[u64; 1024]>` scratch alternative was
also prototyped and rejected -- its ~5 pages of .bss across
device-owned queues pushed staging demand to 207 over the pre-merge
armed 4091 (`staging demand 207 exceeds declared span
3888..4091; denied`), i.e. bitmap-in-device-state is impossible
without a loader re-aim the owning lane already claimed.

## Carrier proof

Repair landed by this lane (post-merge tip + the window-capacity
repair): `domain_stack_pages(vmm_smoke.elf)` 20 -> 18 (72 KiB --
demand 207 = 188+18+1 against band 3888..4095 inside fence
headroom 4095..4096). Verified on the lane's own tree: the
previously-wedging invocation completes marker-complete 3x
(`kernel/logs/w25-exit4713-wedge/carrier-release.host-smp1-m768.r{1,2,3}.log`
+ `.rN.cmd.txt` sidecars):

- iteration 1: zero `#PF-EMERG`/`USERFAULT`/`w25 stall`;
  `w4 guest halt after exits=4869` -> census ->
  `w4 run done: exits=13060` -> `exiting; teardown via
  SYS_PROCESS_EXIT`; `terminal_marker=observed`.
- iteration 2: `w4 guest halt after exits=4872` ->
  `w4 run done: exits=13063` -> teardown;
  `terminal_marker=observed`.
- iteration 3: same shape; `terminal_marker=observed`;
  `overall terminal-marker misses=0`.
- pre-verification of the same repair shape on the merged-tip
  union (18 pages, demand 207): `w4 guest halt after
  exits=4871` -> `w4 run done: exits=13062` ->
  `terminal_marker=observed`, zero faults.
- featureless control (`--features` absent): marker-complete,
  no regression (log `carrier-release.featureless.r1.log`;
  `w4 run done: exits=12513`, `terminal_marker=observed`).

The stack margin under 18 pages still bounds the wedge class:
the deepest observed live chain (~16.03 pages, ~65.7 KiB at
the pop_avail frame commit across the bpf/aio/this-lane
unions, worst overshoot 0x80 B past the old 16-page floor)
sits ~1.9 pages (~7.7 KiB) below the 18-page provision; the
faulting write now lands ~0x1e98 above the floor instead of
~0x60 below the old one.

## Zero other surfaces

- Production bytes on this lane are limited to the loader.rs
  provision-window repair the dispatch's stage_span gate carves
  out: `domain_stack_pages(vmm_smoke.elf)` 20 -> 18 + armed
  `limit: 4094` -> `4095` (the FEATURED union ELF's 209-page
  staging demand forced it; the repair was escalated to the
  integrator with the three candidate repairs and landed as
  the minimal one after verification).
- Zero `kernel/src` bytes; zero `vmm_smoke/src` bytes; zero
  `tools/` bytes on this lane's tip commit (the rescan
  prototype was reverted after verification; the scope pin
  asserts the diff window).
- Stall detector untouched (`w25 stall` still armed and
  observed counting in the wedge repro and healthy runs).
- `.gitignore` +2 negations for
  `kernel/logs/w25-exit4713-wedge/`; pins
  `r_w25_exit4713_wedge.rs`; TRACK-U END row; abi-freeze PASS.
