# audit-mm-1 — memory-management cluster adversarial audit

Lane `audit/mm-1`, the 32nd dedicated audit cycle. Base tree
`hoplite/parion-f1e092d0` (tip `2f12ca96`). Audit mode: adversarial
read-only — findings filed, nothing fixed.

## Scope

Census (measured at this head, `wc -l`):

| file | LoC | `unsafe` | `asm!` |
|---|---|---|---|
| kernel/src/mm/vmm.rs | 1,886 | 21 | 8 |
| kernel/src/mm/pmm.rs | 1,214 | 16 | 0 |
| kernel/src/mm/tlb.rs | 879 | 20 | 4 |
| kernel/src/mm/usercopy.rs | 323 | 3 | 2 |
| kernel/src/mm/user_range.rs | 24 | 0 | 0 |
| kernel/src/mm/tlb_protocol.rs | 194 | 0 | 0 |
| kernel/src/mm/tlb_targets.rs | 56 | 0 | 0 |
| kernel/src/mm/address.rs | 382 | 0 | 0 |
| kernel/src/mm/frame.rs | 150 | 2 | 0 |
| kernel/src/mm/mod.rs | 363 | 2 | 3 |
| **mm/ total** | **5,471** | **64** | **17** |

Consumers audited alongside: `kernel/src/cap/space.rs` (10,788 LoC —
the vspace/frame authority twins), `init/src/loader.rs` (4,156 — the
PT_LOAD staging contract), `kernel/src/syscall/mod.rs` (7,527 — the
map/unmap/protect/anon doors), `kernel/src/syscall/helpers.rs` (user-page
validation + vspace decode), `kernel/src/arch/x86_64/interrupts.rs` (#PF
consumers), `kernel/src/sched/scheduler.rs` (delete_thread provisioned-
stack reclaim, `tlb_stale` consume, `update_vspace_affinity` call site).

## Method

Full-file adversarial reads of every `mm/` source plus every authority
path that installs, removes, or re-flags PTEs; every alloc/free
counterpart traced; every TLB-invalidation decision traced to the
shootdown protocol; every user-VA arithmetic recomputed against the
canonical bounds. Prior audit cycles that already closed defects in this
cluster (a-mem-corr/mem-r1-corr F-MEM-1-1..7, F-22-13, F-LO-1-3,
C2-N1/C2-N2, F-ARCH-REV, i1-corr2/M-I1-1, a-sys-corr) were re-verified —
each fix-shape still holds at this head; none were re-filed.

## Verified-consistent candidates (not findings)

- **TLB shootdown protocol** (`tlb.rs:301-485`): coordinator-serialized
  batches; targets = (active ∪ pending CR3 match) + initiator; each
  target ACKs only the generation-exact request id (`ACK_FOR_ID`); the
  IPI handler performs a full `mov cr3, cr3` reload, so every size class
  (4K/2MiB/1GiB) is covered without INVLPG-class arithmetic;
  `mark_inactive_threads_stale` covers threads scheduled out under the
  target vspace; `tlb_stale` is consumed at the switch site
  (scheduler.rs:2121, `swap(false) → force_tlb_flush`). Timeout returns
  `Err` — never a silent drop.
- **PMM buddy** (`pmm.rs`): orders 0-10, intrusive free lists, managed-
  segment `NotOwned` oracle, alloc_map detector finalizing at
  `set_direct_map_ready`, `DoubleFree`/`Parked`/`DetectorOffline` arms
  all refuse; degraded-mode `free_list_contains` fallback; every free
  validated frame-aligned and in-extent.
- **`DIRECT_MAP_PHYS_EXTENT`** (vmm.rs:446): consistent because
  `calculate_total_physical` (mod.rs:506-527) pre-rounds coverage to
  whole GiB — the published extent equals the installed coverage.
- **`unmap_page`/`unmap_page_expect`** (vmm.rs:725-819): edit-lock +
  shootdown; phys-match refuses to clear a leaf that no longer maps the
  expected phys — the stale-bookkeeping case degrades to record-drop.
- **`destroy_vspace`** (vmm.rs:1561-1791): CAP_SPACE→EDIT lock order,
  generation-exact consults, tombstone-first ordering, `cap_owns_phys`
  leaf skip, honest `free_failures` count.
- **`create_new_vspace`** (vmm.rs:1063-1126): upper-half copy
  PML4[256..512] only; user half fresh.
- **SYS_FRAME_MAP / SYS_VSPACE_MAP_FRAME** (syscall/mod.rs:840-948,
  2821-3022): typed-cap READ, `validate_user_page_vaddr`, W^X decode,
  capacity pre-check, `vspace_is_registered` under CAP_SPACE,
  is_ram↔cap-type coherence.
- **SYS_FRAME_UNMAP** (mod.rs:949-1080): `selected[4]` bounded by
  `MAX_MAPPINGS` (=4, cap/space.rs:168), generation-exact
  `vspace_registration_state_at` consults, `unmap_page_expect` phys-match
  under the edit hold, `mark_mapping_pending` on ShootdownFailed so
  reclaim re-drives rather than drops.
- **SYS_VSPACE_MAP_ANON** (mod.rs:5263-5390): canonical bounds checked
  with `checked_add` (F-22-13), zeroing before map, mid-loop rollback
  that retains frames wedged by a failed shootdown (leak-over-corrupt).
- **`unmap_frame_translations` / `free_frame_object` / `reclaim_pins`**
  (cap/space.rs:9448+, 9549-9703, 9713+): generation-exact tri-state,
  shootdown re-drive on `shootdown_pending` records, phys-match, gmem
  interval unmap; unmap-then-free retain-on-fail.
- **`caller_has_tcb_write_cap_for_vspace`** (cap/space.rs:8051-8104):
  generation-exact + `active_pml4()` own-root exemption.
- **`delete_thread` provisioned-stack reclaim**
  (scheduler.rs:4150-4284): scheduler locks dropped before the VMM edit
  (no AB-BA vs the shootdown completion path), FPU-owner records retired
  on every core, generation-exact C2-N1 tri-state (Destroyed → skip —
  tables already reclaimed; NeverRegistered → defer, fail-closed;
  Registered → unmap-then-free, shootdown-failure keeps the frame).
- **Init loader staging contract**: `agent_staged_pages` measures real
  PT_LOAD demand (loader.rs:778-824); `spawn_driver_domain` preflights
  `stage_demand_fits(spec.stage_span, stage_demand)` at 2783-2784 where
  `stage_demand = elf_pages + DOMAIN_STACK_PAGES + 1`;
  `claim_span::stage_demand_fits` = `base.checked_add(demand) <= limit`
  (claim_span.rs:186-191); `check_window` enforces bounds/disjoint/
  reserved. The lane hint's `limit: 1424` / demand-84 pair does not exist
  at this head — the shell's window is `base: 1340, limit: 1405`
  (loader.rs:2477-2478) and `SHELL_STAGE_LIMIT = 1405` is pinned in
  `u5_spawn.rs:162`. Demand is measured, not surveyed — a neighboring
  minter can't violate it silently.
- **usercopy windows** (usercopy.rs:40-140): `validate_user_window` then
  `rep movsb` under the gs:[16]/gs:[96]/gs:[104] recovery window; only
  the copy itself can fault inside the window; `#PF`/`#GP` redirect at
  interrupts.rs handles it to `Faulted` w/ badge=0 forward.
- **`validate_user_window`** (usercopy.rs:249-314): U/S required at every
  walked level + leaf flags; walks run lock-free — sound because the
  active PML4 cannot be freed under a running CPU (the invariant F-MM-1-1
  weakens; see below).
- **PT_LOAD demand / agent_frame_budget** bounds every declared stage
  window (loader.rs:840-873, 865-866 clamps each band).

## Findings

| id | severity | site | shape |
|---|---|---|---|
| F-MM-1-1 | **major** | kernel/src/mm/vmm.rs:1498 | `update_vspace_affinity` uses `try_lock` and drops the affinity set under contention |
| F-MM-1-2 | **major** | kernel/src/mm/vmm.rs:217 | `map_mmio_region` installs/splits/re-flags PTEs with zero TLB invalidation |
| F-MM-1-3 | minor | kernel/src/mm/vmm.rs:503 | `map_page_no_flush` has no PDPT-level PS-leaf check — a 1GiB leaf would be walked as a table |
| F-MM-1-4 | minor | kernel/src/mm/vmm.rs:1105 | per-vspace telemetry page mapped `P|U` without `NO_EXECUTE` |
| F-MM-1-5 | minor | kernel/src/mm/usercopy.rs:219 | `copy_to_user_in_vspace` checks leaf-only `W|U` vs `validate_user_window`'s every-level U/S |
| F-MM-1-6 | nit | kernel/src/syscall/mod.rs:5271 | `SYS_VSPACE_MAP_ANON` accepts unknown `map_flags` bits silently |
| F-MM-1-7 | nit | kernel/src/syscall/mod.rs:975,1114 | `selected[4]` magic bound rides `MAX_MAPPINGS=4` |
| F-MM-1-8 | nit | kernel/src/syscall/mod.rs:1164-1191 | FRAME_PROTECT unmap→map spans two EDIT-lock acquisitions |
| F-MM-1-9 | nit | kernel/src/mm/vmm.rs:1611 | `destroy_vspace` generation-0 arm destroys an untracked root on bare phys |
| F-MM-1-10 | nit | kernel/src/mm/usercopy.rs:53,114 | check-then-copy window: partial prefix writes possible before a racing unmap |

**Tally: 0c/2M/3m/5n** — `findings-filed`.

### F-MM-1-1 (major) — affinity set silently dropped under lock contention

`update_vspace_affinity` (vmm.rs:1497-1507) is

```rust
pub fn update_vspace_affinity(old_pml4: PhysAddr, new_pml4: PhysAddr, cpu: usize) {
    if let Some(mut registry) = CREATED_VSPACES.try_lock() {
        for entry in registry.iter_mut().flatten() { ... }
    }
}
```

A contended `CREATED_VSPACES` (registration consults run under it at
every frame door — `vspace_registration_state_at`,
`vspace_generation_of`, `vspace_is_registered`, `register_vspace_record`,
`destroy_vspace`'s gates) makes `try_lock` fail and the function returns
having recorded nothing. The CPU then installs the new CR3
(`publish_pending_vspace` → `mov cr3` at the fastpath exit,
arch/x86_64/syscall.rs:524-547 and scheduler.rs:4747-4859) — it is
running the vspace with `entry.affinity` clear for it.

`destroy_vspace`'s active check is exactly that mask
(vmm.rs:1621 `entry.affinity.load() != 0`) — the affinity miss makes a
running vspace present as inactive. The guard is the second barrier
behind the door-side binder scan, and the scan↔destroy pair is
documented non-atomic (syscall/mod.rs:1464-1467: a TCB bound+scheduled
into the vspace between scan and destroy "leaves a dangling bound
reference that the sweepers must tolerate"). With a dropped affinity
update, the residual becomes a wild page-table walk on reclaimed frames
— a PT frame the PMM has handed out again gets walked by the remote CPU,
so arbitrary bytes become PTEs (any phys, any flags) — the PTE-authority
mint class, reached through lifecycle ordering rather than bounds.

The same mask is the only thing protecting the lock-free reads in
`translate`/`inspect_page`/`validate_user_window` — they walk the
caller's tables without `PAGE_TABLE_EDIT_LOCK` precisely because a CPU-
active vspace cannot be destroyed. That invariant is exactly what the
try_lock hole undercuts.

Suggested closure: make the affinity set non-dropping — take the
lock (`lock()`, not `try_lock()`) in the switch path, or fold affinity
into the ACTIVE_VSPACES publish which is already a plain store; destroy
could also consult ACTIVE_VSPACES/PENDING_VSPACES directly (both are
atomic-published) rather than a spin-locked side registry.

### F-MM-1-2 (major) — `map_mmio_region` performs zero TLB invalidation

vmm.rs:200-222 loops `vmm.map_page_no_flush(virt, p, flags)` over every
4K page and never invalidates — no `invlpg`, no shootdown, no CR3
reload. `map_page_no_flush` *can* split a covering 2MiB direct-map leaf
(vmm.rs:510-528 splits a present+PS PD leaf) and rewrite leaf attrs from
WB to `NC|WT`. When a covered leaf is split, every CPU — including the
initiator — keeps the stale 2MiB translation: MMIO then runs with cached
WB semantics and the old coverage persists indefinitely. Reach: runtime
callers exist (virtio BAR mapping at virtio/boot_selftest.rs:112,414;
HPET via `map_hpet_mmio_pages` which "leaves TLB flush to caller" at
mm/mod.rs:478-500; LAPIC/IOAPIC installs at mm/mod.rs:335-343 — same
pattern). QEMU-TCG BARs sit in the PCI hole and dodge the stale case,
which is why it survives; the function itself carries no
covered-phys-free contract. Suggested closure: invlpg each installed
page (initiator-local, post-install) plus a shootdown batch when APs are
online, or a documented contract that callers pass only
never-covered phys ranges.

### F-MM-1-3 (minor) — PDPT-level PS leaf not checked in `map_page_no_flush`

vmm.rs:503-506: `if !PageTable::pte_present(pdpt.entries[pdpt_idx]) { ... alloc table ... }` then `let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));` — a present **1GiB leaf** (PS set) at PDPT is walked as a table pointer; `pte_addr` yields the leaf's phys base, so subsequent PD/PT writes land in whatever phys the leaf maps. The PD level below does check `pte_huge` and splits (510-528) — the asymmetry is one level up. Latent today: nothing mints PDPT leaves in-tree (the direct map uses 2MiB PD leaves), but the walker must not compose under any future/foreign minter of 1GiB leaves. Suggested closure: mirror the PD-level arm — refuse (or split) a present PDPT PS leaf.

### F-MM-1-4 (minor) — telemetry user page executable

vmm.rs:1105 `let pte_flags = PageFlags::PRESENT | PageFlags::USER;` —
the per-vspace telemetry page (`TELEMETRY_USER_VA`) is mapped without
`NO_EXECUTE` despite the "read-only" comment intent. Every vspace
carries one executable user page over a kernel-owned data frame.
Suggested closure: `| PageFlags::NO_EXECUTE`.

### F-MM-1-5 (minor) — explicit-vspace usercopy checks leaf-only U/S

usercopy.rs:219-221 gates `copy_to_user_in_vspace` on the leaf carrying
`WRITABLE|USER` (`REQUIRED_LEAF_FLAGS`), while `validate_user_window`
(284-296) requires U/S at every walked level. Under
`PageFlags::TABLE_FLAGS = P|W|U|ACCESSED` (vmm.rs:57-58) every
intermediate level is installed with U/S, so the two agree on all
in-tree tables — but the explicit-vspace door's own contract is
strictly weaker than its sibling's and would diverge under any
supervisor-level table install. Suggested closure: reuse the
every-level check in the consult arm.

### F-MM-1-6 (nit) — MAP_ANON ignores unknown flag bits

syscall/mod.rs:5271-5311 reads `frame.rdx` and masks WRITE/EXEC —
unlike `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME`, no `FRAME_MAP_KNOWN_BITS`
rejection exists, so unknown bits are silently accepted.

### F-MM-1-7 (nit) — `selected[4]` magic bound

syscall/mod.rs:975 and 1114 size the selected-mappings array with a
literal `4` that must equal `MAX_MAPPINGS` (cap/space.rs:168) forever;
a capacity bump turns the drain into a syscall panic.

### F-MM-1-8 (nit) — FRAME_PROTECT unmap→map is not one hold

syscall/mod.rs:1164-1191 runs `unmap_page_expect` and `map_page` as two
separate `PAGE_TABLE_EDIT_LOCK` acquisitions; CAP_SPACE serializes the
cap doors across the gap, but a non-cap kernel install racing into the
freed slot is silently overwritten by the re-map (map_page does not
refuse a present leaf at the PT level).

### F-MM-1-9 (nit) — phys-only destroy arm

vmm.rs:1601-1614: when a root was never registered and `generation ==
0`, `destroy_vspace` proceeds phys-only — no owner consult at all. All
current callers pass a bound generation; the arm remains a latent
any-phys destroy surface for internal misuse.

### F-MM-1-10 (nit) — usercopy check-then-copy window

usercopy.rs:53/114 validate, drop into `rep movsb`. A concurrent unmap
between validate and copy is covered by the fault-recovery window
(redirect → Faulted), but `copy_to_user` may have already written a
partial prefix — callers must not assume all-or-nothing; and for
`copy_from_user` a unmap+realloc can source bytes from a different frame
than the validated one (attacker-bounded).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — GREEN
- `bash tools/check-abi-freeze.sh` — PASS
- `cargo check -p veridian-kernel` — clean

Verbatim tails in `kernel/logs/solo-integration/mm_audit1.cmd.txt`.
