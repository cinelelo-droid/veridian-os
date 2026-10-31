# LANE-09 — SpawnGuard doomed-VSpace reclaim (SYS_VSPACE_DESTROY)

Resumed after a rate-limit kill. Prior session had staged the syscall
plumbing (abi 70, dispatch arm, `destroy_vspace_owned`, init/libveridian
wrappers) but the `init/src/loader.rs` SpawnGuard wiring existed only in
a stale tool view — re-applied it to disk.

## Change

- `shared/src/syscall_abi.rs`, `kernel/src/syscall/abi.rs`:
  `SYS_VSPACE_DESTROY = 70` (past the reserved R0.6 block 68–69).
- `kernel/src/syscall/mod.rs`: dispatch arm — `parse_vspace_root(RDI)` +
  `current_cspace_root()` → `vmm::destroy_vspace_owned(root, caller)`.
- `kernel/src/mm/vmm.rs`: `destroy_vspace_owned` = owner-exact
  `destroy_vspace_checked(root, Some(owner), require_record=true)` — same
  atomic claim as the orphan sweep (`claim_vspace_destroy`: record-present,
  owner-match, affinity-clear, `!destroying`, `walk_pins == 0`).
- `libveridian/src/syscalls.rs` + `init/src/runtime.rs`: `vspace_destroy`
  wrappers.
- `init/src/loader.rs`: SpawnGuard journals `vspace_root`; `Drop` step 7
  calls `SYS_VSPACE_DESTROY` LAST — strictly after every cap revoke —
  and reports `vspace-destroyed=1` / `vspace-leaked=1`.

## Ordering proof (child CNode owns the mapped frames)

`SYS_CNODE_REVOKE` → reclaim → `free_frame_object` →
`unmap_frame_translations` (cap/space.rs:5651) calls
`vmm::pin_vspace_walk(m.vspace_root)` — under one CREATED_VSPACES hold —
before walking the doomed tables, then `unpin`. `claim_vspace_destroy`
(vmm.rs:1387) refuses while `walk_pins != 0` or `destroying` — pin and
claim are mutually exclusive, both taken under the same registry hold.
So: destroy-first would race/flip leaf revokes to
`SYS_ERR_RECLAIM_RETAINED`; revokes-first leaves the record pinned-able
and the destroy then frees tables+PML4+record in one pass.
`destroy_vspace_reclaim` skips `cap_owns_phys` leaves (mapping dies with
the tables; `drop_dead_vspace_records` retires the stale mapping rows).

## Host coverage (r01a-host, mm_spawn_rollback §7)

- `failed_spawn_leaves_zero_vspace_records` — real `CapabilitySpace`
  revoke drives production `unmap_frame_translations` through the facade
  pin; owner-exact destroy then releases the record; x3 attempts → zero
  `CREATED_VSPACES` records (no quota drain on retry loops).
- `vspace_destroy_refused_while_walk_pinned` — pin/claim interlock:
  refused while pinned, record intact, succeeds after unpin.
- `vspace_destroy_verb_and_ordering_are_pinned` — ABI=70 both twins,
  dispatch arm wiring, Drop ordering (destroy after the frame-window
  revoke loop), marker arms.
- Facade: `vmm::destroy_vspace_owned` mirror in r01a-host lib.rs.

## Verification

- `cargo check` init (x86_64-unknown-none): clean.
- `cargo check --target x86_64-unknown-none` kernel: clean.
- `r01a-host`: 1561 passed / 0 failed / 19 ignored, neutral dir,
  `RUST_MIN_STACK=16777216` — `r01a-host-vspace-destroy.txt`.
  (One earlier run flaked `sec13_virtio_owner::destroy_cspace_handle_
  drain_point_sweeps_dead_owner` — passed isolated and on both full
  reruns; unrelated to this change.)

## Docs

- `docs/lane09-spawn-oom-audit.md`: residual bullet now RECLAIMED;
  fix list gains step-7 entry.
- `docs/ring0/SYSCALL_SURFACE.md`: row 70 added (new MM section).
- `docs/ring0/KERNEL_INVARIANTS.md`: CREATED_VSPACES row names the
  owner-driven teardown + sweep backstop.
