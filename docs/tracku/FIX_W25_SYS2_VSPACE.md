# FIX_W25_SYS2_VSPACE -- lane `w25-sys2-vspace`

Base: `origin/wave1/integration` tip `1f5e79d42` (BASE_SHA pinned --
the tip moves hourly). Audit survey SHA ~`d03ae3ab4`; all three
findings re-located on this base. Grant: `kernel/src/syscall/mod.rs`
+ `kernel/src/mm/vmm.rs` only (plus pin/doc/records surfaces).

## F-SYS2-3 (P1) -- VSPACE_CREATE leaked the PML4 on registry-full

- **Defect**: `SYS_VSPACE_CREATE` allocated a PML4 via
  `create_new_vspace`, then `register_created_vspace` could refuse
  (128-slot CREATED_VSPACES registry full, or a tombstone covering
  the incarnation). The `None` arm logged and returned `u64::MAX`
  without reclaiming anything -- the PML4 frame plus the telemetry
  chain's PDPT/PD/PT frames leaked. User-loopable physmem leak.
- **Fix**: the `None` arm calls
  `crate::mm::vmm::reclaim_unregistered_vspace(handle.root)` before
  returning, and logs the table-frame count.
- **Needle** (r_fix_w25_sys2_vspace.rs): `reclaim_unregistered_vspace(handle.root)`
  between the `vspace destroyed before registration` refusal and the
  `u64::MAX` return; the reclaim's free order PT->PD->PDPT->PML4 and its
  telemetry/cap-owned leaf skips are pinned in destroy order.
- **Residual**: none on this door. `reclaim_unregistered_vspace`
  refuses (zeroed report) if the root is somehow registered -- it only
  serves never-registered fresh VSpaces. (The component-spawn
  `unwind_spawn` phys-only destroy arm -- refused by F-MM-1-9's
  generation gate -- is the same never-registered reclaim shape and a
  future lane could route through this primitive; out of grant here.)

## F-SYS2-4 (P1) -- .expect panic on telemetry-map OOM

- **Defect**: `create_new_vspace` ended the telemetry map with
  `.expect("[VMM] telemetry mapping: page table OOM during boot")`.
  Create is reachable from `SYS_VSPACE_CREATE` -- a user create under
  memory pressure panicked the kernel.
- **Fix**: the unsafe block's tail now yields `telemetry_mapped: bool`
  (`.is_ok()`); on failure the create runs
  `reclaim_unregistered_vspace(new_pml4_phys)` -- the PML4 plus whatever
  partial telemetry chain the map installed -- and returns `None`.
  All callers already handle `None` (door -> `u64::MAX`, component
  spawn -> `ManifestError::InternalInvariant`, A1 self-test -> logged
  FAIL). The boot-behavior expectation is preserved: a boot-time
  allocation failure still returns `None` to a boot caller that has
  no panic-free recovery either way; the removed `.expect` was the
  only reachable panic.
- **Needle**: no `.expect(` on the span from `let telemetry_phys`
  through `Some(VSpaceHandle`; `.is_ok()` present;
  `reclaim_unregistered_vspace(new_pml4_phys)` precedes `return None`.
- **Residual**: the direct-map-overflow `.expect`s on the same
  function's entry gates stay -- arithmetic invariants, not memory
  pressure.

## F-SYS2-2 (P1) -- last-binder scan <-> destroy non-atomic vs TCB_CONFIGURE

- **Defect**: `SYS_TCB_DELETE` captured the deleted thread's
  (vspace, generation), erased the thread, then ran the last-binder
  scan and `destroy_vspace` under separate acquisitions -- the
  documented 28-rev F-8 residual. A `SYS_TCB_CONFIGURE` consult could
  pass `vspace_is_registered_at` and commit its THREADS-side write in
  between, minting a dangling bound reference to freed tables (the
  switch path installs `tcb.vspace_root` into CR3 unchecked).
- **Fix chosen** (the smaller correct mechanism): an in-flight-bind
  set `VSPACE_BIND_PENDING` in vmm.rs. `SYS_TCB_CONFIGURE` marks the
  root inside its existing CAP_SPACE consult hold (after the liveness
  check + auto-provision, before the hold drops) and unmarks after
  `configure_user_thread` answers. `destroy_vspace` consults the set
  inside its own CAP_SPACE->EDIT hold, pre-tombstone, and refuses
  `"vspace bind in flight"`. Every interleaving resolves: committed
  binders are caught by the scan, in-flight binds by the mark,
  post-tombstone consults by the tombstone. The delete arm's shape --
  and the r28_7/r28_8 pinned literals -- are unchanged; the 28.8
  comment keeps its `NOT atomic` sentence and now records the closed
  outcome. The consult inside `destroy_vspace` also covers the exit
  reaper's destroy calls with no extra machinery.
- **Needle**: `mark_vspace_bind_pending(vspace_root)` inside the
  configure door's CAP_SPACE hold before `configure_user_thread(`;
  `unmark_vspace_bind_pending(vspace_root)` after it;
  `vspace_bind_is_pending(root)` inside `destroy_vspace` between the
  EDIT lock and `note_vspace_destroyed(`, refusing
  `"vspace bind in flight"`.
- **Residual**: the mark table is 16 slots -- ample (bounded by
  concurrent configures, i.e. CPUs); a full table refuses the
  configure fail-closed and releases the provisioned stack. The mark
  covers the bind-target root only; the exit-reaper's destroy gains
  the same protection via the shared in-hold consult.

## Discipline kept

- Grant honored: kernel/src bytes only in the two named files.
- `destroy_vspace`'s pinned body untouched in shape: the new refusal
  is a pre-tombstone `Err` arm (the pin-asserted CAP_SPACE -> EDIT ->
  tombstone -> frees ordering is preserved).
- All pinned literals preserved: `register_created_vspace(handle.root,
  caller_root, handle.generation)`, `vspace_registration_state_at(...)`,
  `destroy_vspace(bound_vspace, bound_generation)`, the
  `configure_user_thread(... frame.r9 ...)` call args, and the
  delete arm's `NOT atomic` wording.
- Sanctioned re-aims: r_ipc_fase1..6 END-decl chains each admit
  `pub mod r_fix_w25_sys2_vspace;` with a tagged
  `Re-aim (w25-sys2-vspace)` disjunct -- the same pattern every
  prior END-reaching lane appended.
- ABI-FREEZE record surfaces (docs/ring0/ABI-FREEZE-1.0.md sec.13
  row + gated manifest rebake) cover the SYS_VSPACE_CREATE +
  SYS_TCB_CONFIGURE body-sha drift -- record-class, zero wire drift.
- US-ASCII authored surfaces.

## Gates

- `cargo check -p veridian-kernel --target x86_64-unknown-none` -- clean.
- `bash tools/check-abi-freeze.sh` -- see `kernel/logs/fix-w25-sys2-vspace/abi-freeze.txt`.
- `rustfmt --edition 2021 --check` on the two granted files + pin file.
- Own pin suite: `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib r_fix_w25_sys2_vspace` -- green at lane head.
