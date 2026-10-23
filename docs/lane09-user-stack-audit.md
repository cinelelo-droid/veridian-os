# Lane-09 — Userland Stack Safety Audit (`run`-spawned components)

**Scope.** How much stack does a `run`-spawned child get, is there a
guard page below it, and does `pf_decode` classify an underflow
honestly? Live probe: `deeprec` (unbounded recursion → real #PF →
`[FAULT]` decode). Branch `lane/09-memory-mm`, QEMU `-smp 4` TCG
debug build.

## Answers

### 1. Stack size: 4 pages (16 KiB), fixed by the loader

`spawn_component` maps **4 pages (16 KiB) RW+NX** at the canonical
user top — `[0x7FFF_FFFE_C000, 0x7FFF_FFFF_0000)` —
`init/src/loader.rs` (`stack_pages = 4`, `stack_top = 0x7FFF_FFFF_0000`),
quota-accounted as `frameut::STACK_PAGES = 4`
(`init/src/frameut.rs:88`). `DYN_HEAP_PAGES = 64`
(`init/src/main.rs`) is the *heap* grant — 256 KiB at
`AGENT_HEAP_BASE = 0x5000_0000_0000` — unrelated to the stack.

The shell is **not** on a dedicated 8-page stack in this tree:
`init/src/main.rs` passes `user_stack_top = 0` for `CPTR_SHELL_TCB`,
so the kernel **auto-provisions a single 4 KiB page**
(`kernel/src/syscall/mod.rs`, `SYS_TCB_CONFIGURE` arm) at a
deterministic per-thread VA (`0x7FFE_FFFF_0000 - idx*0x2000`, i.e.
**1 page stack + 1 page VA guard spacing per thread**). The only
dedicated explicit stacks are the spawn-srv thread's 16 pages
(`SPAWN_SRV_STACK_PAGES`, 64 KiB at 0x9500_0000) and the GCP agent's
16 pages. The boot-time agents (`spawn_agent`, `spawn_virtio_driver`
in loader.rs) use the same 4-page layout as `run` children.

### 2. Guard band: yes — a ~256 MiB structural moat, already effective

No guard *frame* exists (nothing is retyped or quota-charged for
one — an unmapped page IS the guard). But the child's fixed VSpace
layout leaves **nothing mapped** between
`CHILD_ARGV_VADDR + 4096` (`0x7FFF_F000_1000`) and the stack floor
(`0x7FFF_FFFE_C000`): a **65,515-page (~256 MiB) unmapped band**.
A descending stack therefore always #PFs on the page directly below
the floor — it cannot reach any other live page:

* the argv page (mapped only when `run` passes args) is ~256 MiB
  below the floor;
* the heap window is at `0x5000_0000_0000`;
* the ELF image sits at `0x400000..`.

Detection is doubly covered by `pf_decode::classify`
(`kernel/src/mm/pf_decode.rs`):
`StackUnderflow` when the faulting access is within
`STACK_PROXIMITY` (8 KiB) of the live user RSP — the recursion case —
and `BelowMappingGuard` when a non-RSP-proximate store lands in the
first band page (the kernel walk finds the live stack floor one page
up; `decode_user_pf_cause` in `kernel/src/arch/x86_64/interrupts.rs`
supplies both leaf walks under the faulting CR3).

**Residuals (documented, bounded):**

* A single access >0xFFEB000 below RSP could skip the whole band and
  land on the argv page (writable → silent corruption, no fault).
  Unreachable from sequential frames; only a pathological one-shot
  offset (e.g. `mov [rsp-0x100_0000]`).
* The kernel's **auto-provisioned** stacks (shell, serial driver,
  spawn-srv-adjacent threads) are tighter: 2-page stride means the
  *next* thread's stack top sits exactly 2 pages below this thread's
  floor, so a >4 KiB single-access skip lands on a *live* neighbor
  stack (silent cross-thread corruption). Same unreachable-from-
  recursion bound applies. Widening the stride is a kernel policy
  change — out of scope, flagged here.
* The band is loader convention, not enforced: a future mapping verb
  granted to children (e.g. `SYS_VSPACE_MAP_ANON`, currently
  feature-off) must keep the `(CHILD_ARGV_VADDR + 4096, stack_start)`
  gap clear or the guard silently ceases to exist. The pinned test
  `loader_stack_geometry_is_pinned` refactors loudly if the floor,
  top, or argv VA ever moves.

### 3. `deeprec` decode: `StackUnderflow` — honest, not misleading

`deeprec` (new initramfs probe, `deeprec/src/main.rs`) recurses
without bound: `#[inline(never)]` + a non-tail `wrapping_add` on a
volatile stack cell defeats TCO at opt-level=s+LTO — verified in the
built ELF: `rec` is `pushq %rax; movq %rax,(%rsp); callq rec;
addq (%rsp),%rax; popq %rcx; retq` ≈ 16 B/frame, ~1024 levels to the
floor. No fault handler → `park_unhandled_user_thread` decodes.

Live QEMU result (`tools/lane09-deeprec-evidence.py`, 4/4 steps):

```
veridian> run deeprec
[DR] deeprec alive -- unbounded recursion into the 16KiB child stack
[#PF DEBUG] addr=0x7ffffffebff8 RIP=0x400000 CS=0x23 err=0x6 RSP=0x7ffffffec000
[FAULT] unhandled ring-3 #PF rip=0x400000 fault_addr=0x7ffffffebff8
        rsp=0x7ffffffec000 err=0x6
        reason=stack underflow (unmapped access within 8KiB of live rsp)
        — thread "tcb-child" tid=34 (idx=17) parked (Faulted)
run-spawned tasks (1/4 rows in use):
  [0]  deeprec  tcb_slot=251  faulted vec=14 rip=0x400000
```

`fault_addr = 0x7FFF_FFFE_BFF8` — 8 bytes below the floor in the first
band page; saved `rsp = 0x7FFF_FFFE_C000` = the floor itself (the
faulting instruction is `rec`'s entry `pushq`, faults are
pre-instruction). `err=0x6` = U|W, P=0. The `tasks` row renders
`faulted vec=14` and `kill 0` reclaims the row cleanly — park, probe,
and reap all agree.

### 4. Guard band change: none needed — pinned instead

A detectable band already existed by construction; adding a "guard
page" object would only waste a frame and a quota page for zero new
safety. What was missing was *documentation and a pin*:

* `init/src/loader.rs`: the argv comment claimed the stack was
  `0x7FFF_FFFE_0000..` (a 16-page range — wrong for `stack_pages=4`);
  corrected to `0x7FFF_FFFE_C000..` and both comments now name the
  below-floor moat a deliberate invariant ("nothing may ever be
  mapped here").
* `kernel/tests/r01a-host/src/lane09_pf_decode.rs`: three new tests —
  `loader_stack_geometry_is_pinned` (floor/top/argv constants +
  65,515-page band pinned), `deeprec_underflow_decodes_as_stack_underflow`
  (the three live fault shapes: floor-adjacent push, post-`sub` cell
  touch, multi-page-frame descent — all `StackUnderflow`), and
  `below_stack_band_semantics_are_bounded` (the guard class covers
  only the first page below a live mapping; deeper non-proximate
  band hits honestly degrade to `UnmappedWrite`, never a fabricated
  "guard").

### Evidence summary

* Host: `cargo test -p r01a-host-invariants` → **2158 passed / 0
  failed**; `init/tests/exec-loader-host` → 86/86.
* QEMU: `python tools/lane09-deeprec-evidence.py` → PASS (log:
  `target/ci/lane09-deeprec.serial.log`); 4/4 shell steps, 1 decoded
  `[FAULT]` line, `reason=stack underflow`, fault_addr in
  `[0x7FFF_FFFE_B000, 0x7FFF_FFFE_C000)`.
* One transient boot flake observed on the first run: the
  serial-input thread's auto-provisioned stack map hit a TLB
  shootdown timeout under `-smp 4` TCG (`target_mask: 9,
  acknowledged_mask: 8`) and its spawn was skipped — unrelated to
  this audit (boot-time IPI timing), cleared on re-run.
