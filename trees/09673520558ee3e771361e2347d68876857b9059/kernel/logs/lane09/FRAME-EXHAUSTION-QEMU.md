# LANE-09 physical frame-exhaustion boundary — live QEMU evidence

Closes the last OOM gap in `docs/lane09-spawn-oom-audit.md`: physical
memory exhaustion. The spawn-ceiling and rollback probes covered
*object* ceilings (dyn rows, VSpace records, caps); this probe proves
the **PMM/frame allocator itself** fails boundedly under pressure —
clean `None` refusal, consistent bookkeeping, live system, full
recovery — under real QEMU execution.

## How to reproduce

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/ci-boot-smoke.ps1 `
    -Markers lane09-frame-exhaust -KernelFeatures lane09-frame-exhaustion-probe
```

Kernel-only feature: `create-disk.ps1` forwards `-KernelFeatures`
verbatim to the kernel build; there is no init side. The probe is
`kernel/src/mm/exhaustion_probe.rs`, invoked from `main.rs` immediately
after `mm::init` — the one window where PMM + Direct Physical Map are
live, IRQs are unarmed, and the boot CPU is alone. Nothing concurrent
can allocate or observe the drained window; everything held is freed
before the probe returns, so the entire remaining boot is the
post-exhaustion liveness proof.

## What the probe does

`PMM::allocate(0)` — the order-0 path every `FrameAllocator` client
takes — until refusal. The ledger of held frames is written into the
frames themselves via the direct map (first 8 bytes = previous frame),
so no heap and no memory-size-dependent table is needed. Phases:

1. **Drain** — order-0 allocs to `None`; prints the count + residual.
2. **Boundary checks** — `free_frames()==0`, `verify_reservations(&[])`
   walks consistent (empty) lists, a still-drained retry refuses again.
3. **Alive under exhaustion** — marker printed while every frame held.
4. **Bounded recovery** — free 16, re-alloc 16 (`alloc-after-free`
   proof; re-threaded onto the chain).
5. **Free all** — full chain walk, `free_frames` must return to the
   pre-drain baseline and `verify_reservations` must pass again.
6. **Verdict** — `verdict=PASS`; `verdict=FAIL` sits in the global
   reject-marker list so any inconsistency fails the gate closed.

## Observed under QEMU (run: manual gate-equivalent, 19/19 markers)

Serial excerpt (`frame-exhaustion.serial.txt`, lines 79-85):

```
[LANE09] frame-exhaustion: begin baseline=25321
[LANE09] frame-exhaustion: alloc-until-refusal count=25321 residual=0
[LANE09] frame-exhaustion: refusal=clean re-refused=yes consistent-drained=yes
[LANE09] frame-exhaustion: alive post-refusal
[LANE09] frame-exhaustion: freed=16 realloc-ok=16
[LANE09] frame-exhaustion: recovered baseline=25321 free=25321 consistent=yes
[LANE09] frame-exhaustion: verdict=PASS
```

- **Alloc count observed: 25321** of a 25332-frame PMM pool
  (`[KERN] PMM: 25332 frames available (98 MiB usable)`; the 11-frame
  delta is consumed between the boot print and the probe by direct-map
  page tables, LAPIC/IOAPIC + framebuffer mappings, and PMM/VMM
  self-test residue).
- Post-refusal liveness: after `verdict=PASS` the boot continued
  through initramfs, `[LOADER] Process spawned and scheduled`,
  scheduler start, `[init] Initramfs loaded successfully at ring 3!`,
  and registry/llm_agent/vision_agent/console/shell bring-up — the
  spawn path and the whole syscall surface work after full exhaustion.
- Zero reject markers; no panic/halt/fault lines anywhere in the run.

## Host-side coverage

`kernel/tests/r01a-host/src/phase2_tests/pmm_frame_exhaustion.rs`
(drives the production `BuddyAllocator` via the `mm_s7a` #[path] mount,
identity mode over host buffers):

| test | assertion |
|---|---|
| `order0_exhaustion_boundary_clean_and_repeated_refusal` | drain to `None`, residual 0, `verify_reservations` consistent, still-drained retry refuses, free-all restores baseline |
| `alloc_after_free_at_boundary_succeeds` | free-one -> alloc returns the freed frame; boundary re-holds |
| `bounded_subset_recovery_and_second_drain_same_ceiling` | free 8 + realloc 8 -> boundary; free-all + second drain reaches identical ceiling |
| `descending_order_drain_exhausts_and_recovers` | orders 10..=0 each to refusal; per-order conservation; subset + free-all restore |
| `invalid_free_refused_regardless_of_pressure` | `PmmError::{NotInitialised,OrderOutOfRange}` typed refusals hold at/after the boundary |
| `lifo_free_scaling_diagnostic` | order-0 drain+LIFO free timing (evidence for the probe's drain-shape note; asserts correctness only) |

`cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --
pmm_frame_exhaustion` — 6/6 PASS.
