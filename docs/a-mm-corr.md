# a-mm-corr — corrective for `docs/audit-mm-1.md`

Lane: `corr/mm-1` cut from `origin/hoplite/parion-f1e092d0` @ `036d2bfb`.
Source audit: the 32nd dedicated cycle — mm/vmm/pmm/tlb cluster, verdict
`findings-filed` **0c/2M/3m/5n**. Sanctioned shapes per the audit doc;
census-first on every claim. ONE commit `corr mm-1: ×1`.

## Scope

All ten filed findings, F-MM-1-1 through F-MM-1-10, in
`kernel/src/mm/{vmm,tlb,tlb_targets,usercopy}.rs`,
`kernel/src/syscall/mod.rs`, `kernel/src/sched/scheduler.rs`,
`kernel/src/arch/x86_64/syscall.rs`, `kernel/src/cap/space.rs`. Host pins
in `kernel/tests/r01a-host/src/r_mm_corr1.rs` at lib.rs END; prior lane
pins flipped by the fixes were re-aimed equal-or-greater
(`// Re-aim (a-mm-corr)`).

## Method

Per-finding census of every caller/consult before the fix; the audit's
sanctioned shape applied verbatim where offered, the minimal choke
otherwise. Host pins assert the fixed shapes on their verbatim needles;
the suite itself enumerates every prior-lane pin the changes trip.

## Closures — 10/10

- **F-MM-1-1 (major) — closed.** The droppable affinity machinery is
  removed outright rather than repaired: `update_vspace_affinity`, the
  `VSpaceRecord.affinity` field, the `CpuMask` import, and all three
  call sites (fastpath CALL arm, fastpath REPLY arm,
  `execute_switch`) are gone — a `grep` census over `kernel/src` finds
  zero remaining references. `destroy_vspace`'s active-consult now
  calls `tlb::vspace_recorded_live(root)`, which unions the atomic
  `ACTIVE_VSPACES`/`PENDING_VSPACES` per-CPU CR3 records. Every
  CR3-install path publishes unconditionally — pending before the
  install, active after it, `synchronize_current_vspace` at each
  syscall entry — so a live CPU can never read inactive (the
  try_lock-drop hole), and a stale PENDING bit only conservatively
  defers a destroy until the next entry re-syncs (the stale-clear
  false-refuse leak also dies). This is the audit's "destroy consults
  ACTIVE/PENDING_VSPACES directly" sanction, folded into the existing
  atomic publish contract.

- **F-MM-1-2 (major) — closed.** `map_mmio_region` now installs in
  bounded 32-page chunks and runs ONE acknowledged
  `tlb::flush_kernel_mappings_batched` per chunk: initiator-local
  `invlpg` per installed page inside the batch, plus a broadcast to
  every online tracked CPU via the new
  `tlb_targets::shared_kernel_shootdown_targets` — the direct-map
  upper half is shared by every VSpace, so a CR3-matched subset would
  leave stale translations on CPUs running other vspaces. The IPI
  handler's full `mov cr3,cr3` reload covers the remote side; a
  scheduled-out thread's later CR3 switch flushes the non-global
  direct-map entries, so no stale-mark sweep is needed. The VMM guard
  drops before each shootdown; a timed-out shootdown is fail-closed
  (`.expect`, the same posture as the install's OOM). Census of
  callers: `virtio/boot_selftest.rs` ×2 (BAR windows) now covered
  in-function; the HPET door (`map_hpet_mmio_pages` →
  `map_page_no_flush` directly) keeps its documented
  flush-to-caller contract, and its sole caller
  (`arch/x86_64/pre_if_hpet.rs`) complies with per-page `invlpg` —
  both pinned.

- **F-MM-1-3 (minor) — closed.** `map_page_no_flush` refuses a present
  PDPT PS leaf verbatim: `return Err("present 1 GiB PDPT leaf
  (unsupported)")` placed after the alloc arm so a pre-existing 1 GiB
  leaf can never route PD/PT writes into its phys base — mirrors the
  PD-level arm.

- **F-MM-1-4 (minor) — closed.** The telemetry page installs
  `PRESENT | USER | NO_EXECUTE`.

- **F-MM-1-5 (minor) — closed.** `copy_to_user_in_vspace`'s consult
  now requires U/S at every walked level via the new
  `inspection_all_levels_user` helper — the same helper
  `validate_user_window` calls — with the leaf `W|U` check retained.

- **F-MM-1-6 (nit) — closed.** `SYS_VSPACE_MAP_ANON` rejects
  `map_flags & !FRAME_MAP_KNOWN_BITS` before decoding, parity with the
  sibling frame doors.

- **F-MM-1-7 (nit) — closed.** `MAX_MAPPINGS` is `pub(crate)` in
  `cap/space.rs`; both `selected` arrays size themselves from it.

- **F-MM-1-8 (nit) — closed.** New
  `PageTableManager::reprotect_page_expect(virt, expected, new_flags)`:
  phys-match and leaf flag-swap under ONE `PAGE_TABLE_EDIT_LOCK` hold
  with a single acknowledged `ShootdownOperation::Protect` shootdown
  inside the same hold. The VA never presents an unmapped instant and
  the swap cannot OOM (the leaf exists) — the old unmap→map pair's
  race window and its map-failure arm are both gone. FRAME_PROTECT's
  arms are otherwise unchanged (Absent/PhysMismatch → drop stale
  record, ShootdownFailed → mark pending + typed error).

- **F-MM-1-9 (nit) — closed.** `destroy_vspace` refuses
  `generation == 0` at the entry gate. Every in-tree caller binds an
  incarnation (spawn rollback, SYS_TCB_DELETE last-binder,
  consumer/exit reapers, the selftest), so the phys-only arm is
  deleted rather than documented: the registry `None` branch's
  tombstone match is now incarnation-exact and an unmatched request
  refuses `vspace incarnation unknown` unconditionally.

- **F-MM-1-10 (nit) — closed (contract).** The validate-then-copy
  window is documented on both `copy_from_user` and `copy_to_user`:
  the fault-recovery window covers safety (no ring-0 fault), not
  atomicity — a racing unmap can still commit a partial prefix;
  callers needing all-or-nothing must serialize the mapping.

## Carry (honestly bounded)

- `map_huge_page`'s PDPT walk has the same no-PS shape as the
  F-MM-1-3 hole (a present 1 GiB leaf there would route PD writes
  into the leaf's phys base). Latent — nothing in-tree mints PDPT
  leaves, the same classification the audit gave the finding it
  filed — so the arm was scoped to the sanctioned site and recorded
  here instead of silently expanded.
- TCG was not run: no TCG-exercisable surface changed — the fixes are
  correctness-internal (locks, flags, consults) pinned on the host
  suite, the lane's evidence class per convention.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — **GREEN**
- `bash tools/check-abi-freeze.sh` — **PASS**
- `cargo check -p veridian-kernel` — **clean** (warnings net-down vs
  base; the droppable-mirror removal takes two never-read sites with it)

Verbatim gate tails: `kernel/logs/solo-integration/a-mm-corr.cmd.txt`.
