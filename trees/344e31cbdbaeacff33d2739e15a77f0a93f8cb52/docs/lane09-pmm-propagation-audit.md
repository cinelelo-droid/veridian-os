# Lane-09 — PMM `None` mid-allocation propagation audit

**Scope.** `952bb28`/`50ec030` proved the PMM's own boundary clean at
full exhaustion (25 321-frame drain → clean `None` → recovery). This
audit covers the layer **above** it: when `PMM::allocate*` returns
`None` *inside* a multi-frame operation — a syscall handler, spawn
pipeline, VSpace creation, CNode retype, or page-table walk — what
happens next? Every production PMM call site in `kernel/src` is
enumerated below with one of three dispositions:

* **(a) typed refusal** — `None`/`Err` propagates to an operation
  boundary that refuses (`u64::MAX` syscall return, `Option`/`Result`
  bail) with partial work rolled back or reclaimed by teardown.
* **(b) panic** — `.expect()`/`.unwrap()`/`panic!` under PMM pressure.
  Acceptable only where the path is provably boot-time- or test-only
  (no ring-3 reachability); each is listed with its reachability proof.
* **(c) silent corruption** — `None` swallowed: operation "succeeds"
  with missing resources, or the allocator leaks. **None found.**

## (a) Typed-refusal paths — syscall reachable

| Site | Disposition |
|---|---|
| `PageTableManager::alloc_zeroed_table` — `kernel/src/mm/vmm.rs:795` | Returns `Option`; every `map_page_no_flush` walk arm (`vmm.rs:443,450,461,476`) is `ok_or("page table OOM")?` → `map_page`/`map_page_no_flush` → `Err`. Single boundary covering every table allocation in every map path. |
| `create_new_vspace` PML4 alloc — `vmm.rs:833` | `pmm.allocate_with_color(0, color)?` → `None`. Callers: `SYS_VSPACE_CREATE` (`syscall/mod.rs:2860`, `None` → `u64::MAX`); `spawn_component` (`component/consumer.rs:481`, `ok_or(ManifestError)`); exhaustion probe. |
| `create_new_vspace` telemetry arm — `vmm.rs:872` | **FIXED THIS LANE.** Was `.expect("[VMM] telemetry mapping: page table OOM during boot")` — a kernel panic ring-3 reachable via `SYS_VSPACE_CREATE` and the manifest spawn path. Now: `is_err()` → `destroy_vspace(new_pml4_phys)` (unregistered-root teardown frees the partially-linked PDPT/PD/PT chain plus the PML4) → `return None`. The shared telemetry leaf is never installed by a failed walk (`map_page` writes the leaf PTE only after every table alloc succeeded) and never freed by the walk (`TELEMETRY_USER_VA` skip at `vmm.rs:1541`; PML4 free at `:1569`). |
| `SYS_TCB_CONFIGURE` auto-stack — `syscall/mod.rs:2086` | `match pmm.allocate(0)` → `None` → serial + `unpin_vspace_walk` + `u64::MAX`. Map failure at `:2101` frees the stack frame, unpins, `u64::MAX`. |
| `SYS_VSPACE_MAP_ANON` — `syscall/mod.rs:5357` | `match allocated` → `None` → `rollback_anon_user_pages` (helpers.rs:382) unmaps the per-page prefix and frees non-cap-owned frames → `u64::MAX`. Map failure additionally frees the never-linked data frame first (no PTE for the rollback walk). |
| `SYS_FRAME_MAP` — `syscall/mod.rs` | `MapError::Refused` → `"page table allocation failed"`; **`MapError::ShootdownFailed` → `"TLB shootdown failed; mapping rolled back"`** — the leaf was rolled back inside `map_page`; the cap-owned frame needs no release, so the R0.1D retain rule is satisfied. Mappings-table-full arm unmaps the fresh PTE rather than strand an untracked one. |
| `SYS_VSPACE_MAP_FRAME` — `syscall/mod.rs` | `Refused` → `unpin_vspace_walk` + `Err`; **`ShootdownFailed` → unpin + `"TLB shootdown failed; mapping rolled back"`**. |
| `SYS_FRAME_PROTECT` — `syscall/mod.rs` | `Refused` → `u64::MAX`. Practically unreachable for OOM: the just-unmapped VA's table chain still exists (`unmap_page_no_flush` never frees tables), so the re-map walk allocates nothing. **`ShootdownFailed` → `"TLB shootdown failed; page not re-mapped"`** — the page is left unmapped, the same end state as the shootdown-failed unmap arm; the stale mapping record dies lazily on the next pass's translate check. |
| `SYS_TCB_CREATE` — `syscall/mod.rs` | `create_managed_user_thread` → `Err` → `u64::MAX`; bind failure deletes the thread. |
| `SYS_TCB_CONFIGURE` auto-stack — `syscall/mod.rs` | `Refused` → serial log + `PMM.free` + unpin + `u64::MAX`. **`ShootdownFailed` → the frame is RETAINED (stale-remote contract), unpin + `u64::MAX`** — a bounded one-frame leak traded against a use-after-free through a stale remote translation. |
| `SYS_VSPACE_MAP_ANON` — `syscall/mod.rs` | `Refused` → free the just-allocated frame + `rollback_anon_user_pages` + `u64::MAX`. **`ShootdownFailed` → frame RETAINED (logged), prefix rolled back, `u64::MAX`.** |
| `SYS_RETYPE` → `retype_into_slot` — `cap/space.rs:1561` | Carves the untyped **watermark**, not the PMM — a `None` from the PMM cannot occur inside it. Registry-alloc failure restores `prior_watermark`; `insert_cap_slot` failure drops through `free_orphan` then restores only if the drop happened. Typed `Err` → `u64::MAX`. |
| `create_root_cspace` untyped pool allocs — `cap/space.rs:1387,1410,1433,1453` | `ok_or("failed to allocate …")?` → `Err(&str)` → callers handle (`spawn_component` → `ManifestError`; `spawn_user_process` boot `expect`). |
| `spawn_component` stack loop — `component/consumer.rs:538` | `let Some(frame) = … else { fail(…) }` — `fail()` frees the allocated-but-unmapped stack prefix (unreachable by VSpace teardown), then `destroy_vspace` + `destroy_cspace_handle` (L13-T1 order) → `ManifestError`. Map failure `:553` → same teardown with `mapped` bound. `load_elf` failure `:565` → `fail()` with all stack frames mapped (VSpace teardown reclaims them). |
| `load_elf` segment loop — `loader/elf.rs` | **FIXED THIS LANE.** Three `.expect()`s → `Option` refusals: frame alloc `None` → `return None` (already-mapped pages die with the doomed VSpace); `map_page` `Err` → free the never-linked frame → `return None`; remap `Err` → `return None` (old mapping intact). `spawn_component::fail()` and `spawn_user_process`'s boot `expect` are the two callers — see (b) for the latter. |
| `SYS_VIRTIO_DMA_MAP` / `dma_map_and_record` — `syscall/mod.rs:5804` | `validate_dma_window` + IOMMU record → typed `Err`. No PMM alloc (maps existing backing). |
| IOMMU page tables — `iommu/mod.rs:594` | `pmm.allocate(order).ok_or(IommuError::OutOfMemory)?`. |
| IOMMU self-test — `iommu/selftest.rs:75` | `ok_or(IommuError::OutOfMemory)?` — typed even though boot-time. |
| VMX/EPT/NPT paths — `arch/x86_64/vmx.rs:1276,1551,4606`, `svm.rs:510,820` | `ok_or(VmxError/SvmError/NptError::OutOfMemory)?`. Mid-loop leaks are covered by `Drop for Ept` (`vmx.rs:1518`) and `Drop for GuestMemory` (`vmx.rs:1633`) — a `?` inside `new_linux_128m` drops the partially-filled `regions` vec and frees every pushed chunk. Alignment rejects free the just-allocated frame (`vmx.rs:1279`, `svm.rs:513,823`). |

## (b) Panic paths — all boot-only or test-only (unchanged, documented)

| Site | Why it is not a ring-3 hazard |
|---|---|
| `PageTableManager::setup_direct_map` PDPT/PD `expect`s — `vmm.rs:345,362` | Runs inside `mm::init` before the direct map exists (writes via identity map). PMM was just seeded with the whole usable map; exhaustion here means the machine cannot boot at all — fail-closed halt is the existing boot style. |
| `map_mmio_region` — `vmm.rs:208` | Only callers are `virtio/boot_selftest.rs:114,222` (phase-11a attach self-test, boot). `return`s silently on malformed input; a page-table `OOM` panic is boot-only. |
| Framebuffer direct-map loop — `mm/mod.rs:157` | `mm::init`, boot-only. |
| `init_telemetry_page` — `syscall/telemetry.rs:13` | Boot-only, before the probe; a PMM that cannot pay one frame cannot boot. |
| `spawn_user_process` + `map_user_stack` — `loader/mod.rs:35,48,71,122,161,183,191` | Boot init spawn, called once at `main.rs:1104`. Its `expect`s now sit on the typed boundaries (PML4 alloc, `load_elf` `None`, stack/telemetry/initramfs map `Err`) — a refusal becomes a boot panic at a single audited point instead of mid-walk. |
| `create_user_thread` slot `expect` — `sched/scheduler.rs` | **Pinned boot-only invariant** (now source-documented above the site): thread-slot pool exhaustion (fixed `MAX_THREADS` array), **not** a PMM path. Its only callers are `loader::spawn_user_process` (init load) and `component::consumer::spawn_component` (embedded-manifest spawn — "there is no SYS_SPAWN"). The ring-3-reachable path `SYS_TCB_CREATE` → `create_managed_user_thread` already refuses typed (`ok_or("no free thread slots")` → `u64::MAX`). Exhaustion at boot means >252 threads in the init+manifest set — a boot-config defect; the fail-closed halt is the established boot style. |
| PMM/VMM/T6/TLB self-tests — `pmm.rs:713+`, `vmm.rs:966+`, `syscall/mod.rs:6647+`, `mm/tlb.rs` r01d fixtures, `vmm.rs:1730` `a1_vspace_destroy_self_test` | `bringup-self-tests`/`r01d-tlb-ack`-gated or boot self-test code; never syscall-reachable. |

## (c) Silent corruption — none found

Every PMM `None` either propagates a typed refusal or hits a
documented boot/test `expect`. No path swallows `None` and reports
success.

**Adjacent residual — FIXED THIS LANE.** `map_page` used to panic when
the *post-map TLB shootdown* failed (`vmm.rs`, formerly :501) —
guarding exactly the `TimedOut`/`UnsupportedCpu` arms of
`flush_vspace_invalidations_batched`, not a single-CPU path. It was
ring-3 reachable on SMP: the map verbs (SYS_FRAME_MAP,
SYS_VSPACE_MAP_FRAME/ANON, SYS_FRAME_PROTECT's re-map,
SYS_TCB_CONFIGURE's stack provision) edit VSpaces that can be ACTIVE
on another CPU, and a target CPU parked inside an IRQ-off IrqMutex
hold cannot service the IPI for the whole ACK window. Fix:
`map_page` → `Result<(), MapError>`; on shootdown failure it rolls the
leaf back (`unmap_page_no_flush`) and returns
`MapError::ShootdownFailed`; per the R0.1D stale-remote contract the
kernel-allocated frames on the stack/anon arms are RETAINED (bounded
leak), never freed — identical to `UnmapError::ShootdownFailed`'s
reclamation rule. Guest-reachable evidence: the
`lane09-map-shootdown-probe` feature withholds AP3's ACK on a real
post-map shootdown (`mm::tlb::run_lane09_map_shootdown_probe`,
hooked in `main.rs` after SMP bring-up) and asserts the typed refusal
+ rollback + continued boot — marker profile
`lane09-map-shootdown` in `tools/ci-boot-smoke.ps1`, pair with
`-KernelFeatures lane09-map-shootdown-probe -Smp 4`. Host pins:
`kernel/tests/r01a-host/src/mm_map_shootdown_refusal.rs` (6 tests:
rollback/retention model + source pins for the `MapError` wiring, the
five syscall arms, the boot-only `create_user_thread` invariant, and
the probe wiring).

## Proof

* **Host model** — `kernel/tests/r01a-host/src/phase2_tests/pmm_mid_op_refusal.rs`:
  the `create_new_vspace` footprint (PML4+PDPT+PD+PT = 4) mirrored on
  the real `BuddyAllocator` (`mm_s7a` `#[path]` mount, identity mode).
  `mid_op_refusal_ladder_restores_pool_at_each_rung` drains the pool,
  frees K∈{0..3}, asserts refusal with the pool back at exactly K per
  rung plus a realloc probe and `verify_reservations`; the K=4 control
  must succeed and tear down fully; a second drain reaches the same
  ceiling. `mid_op_refusal_does_not_touch_live_footprints` proves a
  refused create cannot reclaim frames two live creates own. Two
  `*_pinned_by_source` tests read `vmm.rs`/`elf.rs`/`syscall/mod.rs`
  and fail if the `expect` returns, the teardown is dropped, the
  free-before-refuse is lost, or the `SYS_VSPACE_CREATE` `None`→
  `u64::MAX` arm is rewired.
* **Live QEMU** — `kernel/src/mm/exhaustion_probe.rs` Phase 1.5 (feature
  `lane09-frame-exhaustion-probe`, default off): after the order-0
  drain, freeing K = 1..3 frames and calling the real
  `create_new_vspace` must refuse 3/3 with the pool restored to K each
  rung (`mid-op-refusal refused=3/3 restored=yes`); the K = 4 control
  must create + destroy with all 4 frames back (`mid-op-recovery
  create-ok=yes restored=yes`). Ordered into the `lane09-frame-exhaust`
  marker profile in `tools/ci-boot-smoke.ps1`. Probe placement moved
  **after** `init_telemetry_page` (`main.rs`) so the telemetry arm —
  the arm under test — is live when the ladder runs.
