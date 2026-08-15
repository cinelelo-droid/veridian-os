# S7 BLOCKER — boot gate RED: pre-existing PMM/VMM page-table corruption exposed by Phase 2 footprint

**Status:** S7 halted per operator enforcement (red run: stop, investigate, no
rerun shopping, no self-waiver). Non-boot gates are GREEN. Report to operator
filed; S8+ blocked.

## What is green at this halt point

- Kernel builds: `x86_64-unknown-none` default + `r02b-i3ar2-linearizable` — rc=0.
- `cargo fmt --check` — rc=0 (whole kernel workspace).
- Host suite (sealed C-3 invocation): **514 passed / 0 failed / 1 ignored**
  (226 baseline + 268 PM sandbox + 5 immutability + 3 broker + 12 S7
  golden/negative; zero deletions/renames).
- S7 wiring executes correctly in-kernel: serial marker
  `[PHASE2] platform manifest frozen nodes=3 cpus=2 ioapics=1 mask=0x3 installed=true`
  (smp2; mask matches the sealed Phase 1 golden vector 0x3; Phase 1 R2 markers
  intact in the same boots until the fault).
- Golden/negative host tests (12) prove MADT→builder→manifest correctness and
  fail-closed negatives (no CPUs, duplicate APIC ids, missing/double BSP).

## The fault

Deterministic in shape, layout-sensitive in detail: after the Phase 2 marker,
during post-freeze boot, a `#PF` storm destroys the run. Verified twice on
identical rebuilds (single `#PF` at fb page `0xffff8000800c8000` from
`FramebufferConsole::draw_glyph`), and in instrumented runs as a
`read_volatile::<u32>` storm at the LAPIC page (`0xffff8000fee00020`).
`verify-r02bi3ar2-log.sh` verdict: `FAIL: forbidden: #PF`.

## Bisect ledger (all boots WS4-CANON-1, smp2, one run each — no rerun shopping)

| # | Tree | Freeze | Install | Result |
|---|---|---|---|---|
| 1 | S6a commit 449be90 (pre-S7) | — | — | GREEN (0 #PF, verifier PASS) |
| 2 | S7 | disabled (`if false`; static compiled in) | no | GREEN |
| 3 | S7 | executes | dropped (no static write) | GREEN |
| 4 | S7 | executes | 37KB state into static | RED (single fb #PF, reproduced 2x) |
| 5 | S7 + PTE-walk diag | executes | executes | RED (LAPIC storm) — PTE for fb page was PRESENT at install time |
| 6 | S7, tiny 16-byte summary write; 37KB state dropped | executes | tiny | RED — corruption ALREADY at freeze-time (PTE walk: pde frame = 0xc1ec027, inside that boot's stack region; pte=0) |
| 7 | S7 + PMM boot-stack reservation fix | executes | executes | RED (LAPIC storm; direct-map PDPT frame at 0xc1f0000, entries zeroed before install) |

Note on #3 vs #6 (both stage the 37KB state on the boot stack and drop it):
outcomes differ — the fault is **layout/timing sensitive**, consistent with a
pre-existing memory-management landmine rather than a deterministic Phase 2
logic error. UEFI moves the kernel stack every boot (observed:
0xc1e5000-0xc225000, then 0xc1f1000-0xc231000), changing which frames the
colored PMM hands the VMM each run.

## Root-cause analysis (evidence-backed)

1. The kernel BSP boot stack is allocated by the bootloader via UEFI
   `allocate_pages(LOADER_DATA)`. The UEFI memory map handed to the kernel
   labels memory overlapping/adjacent to that stack as **Usable**
   (observed: stack 0xc1e5000-0xc225000 vs Usable region ending 0xc1ee000).
2. The kernel PMM therefore treats live/adjacent stack-region frames as free;
   `alloc_zeroed_table` (cache-colored) hands them to the VMM for page tables
   (PTE-walk evidence: direct-map PD at 0xc1ec000 — inside the stack region of
   that boot; PDPT at 0xc1f0000 one page below the next boot's stack base).
3. Result: page-table frames interleaved with the live boot stack and other
   Usable-adjacent frames; deep(er) stack usage and/or subsequent
   `alloc_zeroed_table` zeroing destroys live entries → LAPIC/fb/PM-timer
   mappings vanish → #PF storm. Phase 1's smaller footprint never dug that
   deep, so the sealed Phase 1 boots passed.
4. A defensive fix was implemented and kept (PMM now also reserves
   `boot_info.kernel_stack_top/size`): `init_with_reservations` +
   reservation clamp in `kernel/src/mm/pmm.rs`, caller in `kernel/src/mm/mod.rs`.
   It is correct as far as it goes but does NOT cure the fault class — the
   failing frames sit outside the exact stack range too (0xc1f0000 <
   stack_base 0xc1f1000), and at least one RED run corrupted with no bulk
   static write at all. The full class requires an audit of ALL
   bootloader/UEFI allocations vs the memory map (initrd, initramfs, boot PTs,
   BootInfo frame, UEFI pool) and a PMM double-allocation audit — kernel
   memory-subsystem work with architect-level blast radius.

## Why this stops here (operator decision required)

- The corruption is in Phase 1 memory-management code paths, not in the
  ported sandbox logic: the Phase 2 host-side proofs are green and the in-kernel
  wiring runs correctly up to the memory fault.
- A correct fix likely changes PMM allocation behavior globally (affects every
  Phase 1 invariant gate and the sealed-boot comparability story); doing that
  unilaterally mid-step, without architect review, would exceed the
  "adapt, do not rewrite" boundary the campaign operates under and risks
  self-waiving the very gates the operator set.

## Options for the operator

A. **Kernel-memory track (recommended):** authorize a dedicated PMM/VMM
   correction step (S7a) under Phase 2 gates: reserve ALL bootloader
   allocations passed via BootInfo (stack done; initrd, initramfs, kernel
   image done via __kernel_end; add boot-PT/BootInfo frames to BootInfo),
   audit `allocate_with_color` for double-allocation, add an alloc-canary
   self-test, then re-run the S3-style spot-check + S10 matrix.
B. **Reduce Phase 2 footprint:** restructure the wiring to avoid the 37KB
   by-value state entirely (e.g., build the manifest in place inside the
   static slot) — may dodge the trigger but leaves the landmine armed for any
   future deep-stack path; explicitly a workaround, not a fix.
C. **Architect escalation:** hand over this file + investigation logs for
   architect-directed repair (matches LEDGER-HYGIENE-1/DANGLING-13 pattern of
   architect-owned decisions).

## Evidence

- `investigation/RED-lapic-storm.log` (+ `.cmd.txt`) — instrumented RED run
  (fault storm + PTE diagnostics in-log).
- Earlier RED logs preserved in this report's bisect ledger; raw copies at
  `/tmp/p2-rr/logs/` (session-local; the committed storm log above is the
  canonical copy).
- Bisect scripts were removed after use (kept in git history if needed via
  this commit's tree state notes).
