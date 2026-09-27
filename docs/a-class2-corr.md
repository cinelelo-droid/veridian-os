# a-class2-corr — corrective for `docs/audit-class-2.md`

Lane: `corr/class-2` cut from `audit/class-2` @ `5750e517` (the
audit-class-2 tip, findings-filed **0c/0M/2m/5n**). All seven findings
closed in ONE commit `corr class-2: ×7`.

*Erratum (class2-r2, R-CLASS2-CORR-1-3): the header's commit tally is
wrong — the landed commit title is `corr class-2: ×1` (one commit,
seven closures); `×7` misreads the finding count as the commit title.*

## Scope

`init/src/loader.rs`, `kernel/src/{iommu/{mod,intel_ir}.rs,
syscall/{mod,abi}.rs, cap/space.rs, sched/scheduler.rs, pci/ecam.rs}`,
`shell/src/main.rs`, `userland_rt/src/toolcall.rs`. The audit's finding
pins in `r_class_audit2.rs` were converted in place to closure pins
(equal-or-stronger, `Re-aim (a-class2-corr)`); the new lane pins live
in `kernel/tests/r01a-host/src/r_class2_corr.rs` (`pub mod r_class2_corr;`
at lib.rs END, `successor_admits` MODS/ROWS extended). Frozen-surface
drift is §13-recorded in `docs/ring0/ABI-FREEZE-1.0.md` and the
manifest was regenerated through the gated `--amend` route.

## Closures — 7/7

- **F-CLASS-2-1 (minor) — closed.** `spawn_agent` now carries the
  sibling-hardened PT_LOAD shape: `phdr_table_in_bounds` refuses an
  out-of-bounds program-header table before `vspace_create` (the same
  verdict now also gates `agent_staged_pages`, `elf_load_pages`, and
  `spawn_driver_domain`); per-entry offsets use
  `phoff.checked_add(i.checked_mul(size_of::<Elf64_Phdr>()))`; the
  validator checks `p_filesz > p_memsz` and
  `p_vaddr.checked_add(p_memsz).and_then(|e| e.checked_add(0xFFF))`;
  every staging loop refuses `current_frame_slot >= frame_band_limit`
  (the agent band ceiling, `current_frame_slot + agent_frame_budget(..)`
  at entry); and all 48 failure edges run `agent_unwind`, which revokes
  provision stores ≥ `store_floor`, the mem grant, the staged frame band,
  LLM/VFS bands, the registry probe, the endpoint+scratch caps, and —
  once `tcb_bound` — the TCB itself before tearing its slots down.
- **F-CLASS-2-2 (minor-latent) — closed.** The IRQ sweep still evicts
  under `BOUND_INTERRUPTS`, drops the registry lock, then calls
  `quiesce_msi_route(&route)` on the captured copy — but the present-bit
  write is now gated on ownership: `IrteBand` gained
  `owner: [u64; 64]` + `stamp_seq`, `alloc_stamped` mints a per-allocation
  generation carried on `MsiRoute.irte_owner_tag`, and quiesce clears
  the IRTE only while `is_allocated(index) && owner(index) ==
  Some(route.irte_owner_tag)` inside the same `SMOKE_MANAGER` try-lock.
  A teardown+rebind in the window re-mints the slot under a new tag, so
  the stale route's write is refused. The vector can't serve as the
  token (teardown frees it inside the same window, so a vector-keyed
  stamp can alias); only a generation cannot. Lock order: no new edge —
  `SMOKE_MANAGER` stays a leaf (bare `try_lock` from the ISR context);
  the existing `BOUND_INTERRUPTS → SMOKE_MANAGER` edge (release inside
  `reap_dead`'s registry hold) is unchanged. `MsiRoute` is frozen ABI —
  §13 record-row amendment + manifest regen.
- **F-CLASS-2-3 (nit) — closed.** `is_address_in_usable_ram` computes
  `region_end` via `region.start.checked_add(region.size)`, skipping a
  wrapped bootinfo region instead of comparing against a wrapped sum.
- **F-CLASS-2-4 (nit) — closed.** Both kernel refusal sites derive the
  bound live: `serial_println!("... extra_words must be <= {}",
  MAX_MSG_WORDS - 1)` (rendered bytes unchanged — the arm bodies' new
  hashes are §13-recorded with the F-2-2 amendment). The shell's static
  refusal text keeps its frozen literal; `const _: () =
  assert!(SHELL_VARS_MAX == 16)` pins it to the owning const.
- **F-CLASS-2-5 (nit) — closed.** `door_msix_cap_offset` walks
  `capchain::MAX_STANDARD_CAP_HOPS` (48), same bound as every other
  standard-list walk; the literal `hops >= 32` is gone.
- **F-CLASS-2-6 (nit) — closed.** The three stale `:NNNN` cites now
  name their symbols (`spawn_agent` PT_LOAD loop,
  `mark_dying_commit_pending_exit`, `cap_names_live_object`) — a line
  edit can't silently stale them again.
- **F-CLASS-2-7 (nit) — closed.** `const _: () = assert!(TOOL_WIN_MAX <=
  u16::MAX as usize)` sits above `stage_lines`, so the `as u16`
  narrowing is compile-time tied to the bound it rides.

## Recount

`kernel/src` 246 .rs / 148,868 LoC / 574 unsafe / 138 `asm!` (+115 LoC:
iommu/mod +~60 quiesce ownership gate, intel_ir +~30 owner-tag
machinery, abi +~7, space +~5, syscall/mod +~8, ecam +~2, scheduler ±0
cite swaps). The 102 recount cells re-aimed in place with
`Re-aim (a-class2-corr)` markers; `spawn_agent_staging_loop`'s slice
cap follows the hardened block (4k → 12k chars).

## Gates

See `kernel/logs/solo-integration/a-class2-corr.cmd.txt`.
