# FIX-W25-VSPACE-MEMORY -- heal F-VS-1..10 (audit-vspace-memory)

Lane `fix-w25-vspace-memory`, branch `fix/w25-vspace-memory`,
base `wave1/integration` @ `ecb33d768` (post PR #777 merge).
Heals the ten OPEN findings recorded by the merged audit doc
`docs/tracku/AUDIT_VSPACE_MEMORY.md` / ledger rows
`docs/tracku/AUDIT_FINDINGS.md` F-VS-1..10. Host pin:
`kernel/tests/r01a-host/src/r_fix_w25_vspace_memory.rs`.
Evidence: `kernel/logs/fix-w25-vspace-memory/`; sidecar
`kernel/logs/solo-integration/fix-w25-vspace-memory.cmd.txt`.

## Heals

### F-VS-1 (M) -- kernel-half divergence

`create_new_vspace` snapshot PML4[256..512] once from the
caller's `active_pml4()`; post-boot kernel-half installs landed
only on the boot root -> new vspaces diverged.

Heal: `KERNEL_PML4_ROOT` stamps the canonical boot PML4 at
`init_from_current`; `kernel_root_pml4()` is the authoritative
source (pre-stamp boot paths fall back to `active_pml4()`).
`create_new_vspace` copies from it. `propagate_kernel_half()`
takes `PAGE_TABLE_EDIT_LOCK` and mirrors PML4[256..512] from the
canonical root into every registered VSpace (`_locked` variant
for callers already holding EDIT). Wired at every kernel-half
install commit point: `map_mmio_region` tail, `map_ecam_page`
`if changed` arm, `map_page`/`map_huge_page`/`map_gigantic_page`
when `self.pml4_phys == kernel_root_pml4() && pml4_idx >= 256`,
mm/mod.rs MMIO helpers, amd_vi + intel_vtd installs.
`register_vspace_record` re-syncs a root created before the
latest install (`sync_kernel_half_to`). Kernel-half tables are
shared, so only fresh PML4E publishes ever diverge -- the mirror
is exactly the fix for that. A full-CR3 reload on next use
invalidates stale negative paging-structure caches.

### F-VS-2 (m) -- ShootdownFailed dropped the frame

The variant cleared the PTE then returned `Err` without naming
the phys; seven `let _ = vmm.unmap_page(...)` teardown sites
discarded the outcome entirely.

Heal: `ShootdownFailed(PhysAddr, TlbShootdownError)` carries the
cleared leaf's phys from all three construction sites
(`unmap_page`, `unmap_page_expect`, `reprotect_page_expect`).
Every discard site now re-drives `retry_vspace_shootdown` once;
on a still-wedged remote it keeps/re-marks the mapping record
pending (`mark_mapping_pending`) so the next sweep re-drives it
-- no frame is silently freed unproven-remote. Match arms across
cap/space.rs and syscall/mod.rs updated to the two-field variant.

### F-VS-3 (m) -- reclaim walked Destroyed roots

`reclaim_unregistered_vspace` refused only `Registered`; a
`Destroyed` root (freed tables, reissued phys) was walked anyway.

Heal: refuse anything but `VSpaceRegistration::NeverRegistered`
before walking.

### F-VS-4 (m) -- PMM free never verified recorded order

`free(addr, order)` validated range/allocated/alignment but not
the block's recorded order; `free(interior, 0)` inside a live
allocation double-issued.

Heal: the detector stores a nibble per populated frame
(0=free, 1..=11=order+1, 15=unknown). `free` requires the
recorded order to match (pre-finalize allocations keep the
unknown-order posture) and refuses mismatches with
`PmmError::OrderMismatch`.

### F-VS-5 (m) -- usercopy arm had no save/restore

The per-CPU armed window (gs:[16] + gs:[96]/[104]) was set and
cleared unconditionally; a nested copy on the same CPU disarmed
the outer window.

Heal: `copy_from_user`/`copy_to_user` save the prior armed
triple into `prior_arm` before arming and restore it after the
rep movsb block on both exit paths. F-PU-3 publish order
(bounds first, recover_rip last) and the `mov gs:[16], rdx`
cell representation are preserved.

### F-VS-6 (n) -- unbounded free-list walks

`remove_free`/`print_stats` walked intrusive lists unbounded; a
corrupt cycle wedged the CPU under PMM.lock().

Heal: both walks carry the diagnostic hop bound
(`hops > free_frames + 1`) and bail loudly on a cycle.

### F-VS-7 (n) -- intermediate tables never reclaimed

Unmap cleared leaf PTEs only; emptied PT/PD/PDPT frames
survived until VSpace destroy.

Heal: `unmap_page_no_flush` walks upward after each leaf clear
and `pmm.lock().free`s emptied tables, gated on
`pml4_idx < 256` -- kernel-half tables are shared by every
VSpace and must never be freed there.

### F-VS-8 (n) -- stale-sweep arm ordering + ring wrap

`arm_stale_sweep` stored the slot before
`PENDING_STALE_COUNT.fetch_add`, and a wrapped cursor could
overwrite a live armed slot.

Heal: count lands before the slot store; the consult
(`stale_sweep_pending_for`) gates on the armed bit instead of
the `COUNT==0` gap; the cursor probes for a clear slot and a
full ring is a loud counted drop, never a silent overwrite.

### F-VS-9 (n) -- per-page locked diagnostics

`validate_user_window` ran a locked `serial_println!` per bad
page (~262K per call).

Heal: the first failure's detail is captured and emitted once;
the return value is unchanged.

### F-VS-10 (n) -- detector designed-off above ~4GiB

`finalize_detector` sized one bitmap by the raw span's frame
order and disabled at `order >= MAX_ORDER`.

Heal: per-IMPORT-segment coverage (`cover[]` entries sized on
populated pages, nibble map per segment); holes and huge spans
no longer defeat coverage. A segment whose carve overflows
stays uncovered and degrades to the recorded free-list walk --
explicit, never a silent disable. `alloc_map` now reports the
first carved segment map (the `DetectorOffline` arm's sentinel
semantics are preserved verbatim).

## Scope

Production edits confined to `kernel/src/{mm/{vmm,pmm,tlb,
usercopy,mod},cap/space,syscall/mod,pci/ecam,iommu/{amd_vi,
intel_vtd}}.rs`. Records surfaces: this doc,
AUDIT_FINDINGS.md F-VS-* assignee cells, TRACK-U END row,
lib.rs admits, .gitignore negations, pin file.
