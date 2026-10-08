# FIX lane `w25-ucv-aliasing` -- F-PU-2 + F-PU-3 + F-PU-4

Branch `fix/w25-ucv-aliasing`, cut at `wave1/integration` tip
`1f5e79d42` (merge corr-w25-enosys-frontier PR #709). Closes three
confirmed P1 unsafe-invariant violations from the ultra-mega audit
(`docs/tracku/AUDIT_FINDINGS.md` rows F-PU-2/F-PU-3/F-PU-4), all on
the usercopy / fault-recovery / page-table boundary.

Scoped grant: `kernel/src/arch/x86_64/interrupts.rs` +
`kernel/src/mm/usercopy.rs` + `kernel/src/arch/x86_64/syscall.rs` +
`kernel/src/mm/vmm.rs` only. `kernel/src/syscall/mod.rs` and sched
files are sibling-owned -- untouched. One grant-adjacent edit is
disclosed below (idt.rs dispatch contract).

## F-PU-2 (P1) -- #GP/#PF handlers mutated `InterruptFrame.rip` via a shared-ref `*mut` cast

**Defect.** Both handlers received `frame: &InterruptFrame` -- a
live shared reference -- and wrote `frame.rip` through
`frame as *const InterruptFrame as *mut InterruptFrame` +
`(*mutable_frame).rip = recover_rip` (interrupts.rs, two sites).
Creating a `*mut` from a live `&` and writing through it is a
stacked-borrows violation: UB in the Rust model even though the
underlying stack bytes are handler-owned.

**Fix.** Mutability is real end-to-end:
`general_protection_handler` and `page_fault_handler` now take
`frame: &mut InterruptFrame`; the redirect arm writes
`frame.rip = recover_rip;` directly. Exclusive provenance enters
ONCE at the asm boundary: `interrupt_dispatch` (idt.rs) now takes
`&mut InterruptFrame` with the dispatch contract documented at the
signature -- `isr_common_stub` pushes the frame onto this interrupt
entry's stack and passes its address exactly once (`mov rdi, rsp`),
so no other code path can hold a reference. Read-only callees
(`handle_user_fault`, `park_faulted`, `bounded_stack_dump`,
`r01e_note_page_fault`, all other exception handlers) keep `&` --
each receives an auto-reborrow of the `&mut`.

**Needle.** Zero `*const InterruptFrame as *mut` and zero
`mutable_frame` in interrupts.rs; both handler signatures carry
`&mut InterruptFrame`; `interrupt_dispatch` carries `&mut`; the
`13 =>` / `14 =>` dispatch arms keep their call shape.

**Residual disclosure.** `idt.rs` is one line outside the literal
grant (`frame: &mut InterruptFrame` + the contract comment); the
fix shape prescribes it ("exclusive ownership established at the
asm boundary ... documented in the dispatch contract") -- taking
the signature to `&mut` anywhere else would re-derive `*mut` from
the live `&`, the exact violation closed here. Re-aimed sibling
pins: none needed -- the dispatch-arm needles
(`13=>general_protection_handler(frame)`, `handle_user_fault`'s `&`
signature) are textually unchanged.

## F-PU-3 (P1) -- usercopy recovery metadata: cross-core race + torn record

**Defect.** `usercopy_redirect_target` read every CPU's
`CPU_LOCAL[..].usercopy_recover_rip / _start_rip / _end_rip` as
plain `u64` through `&*(&raw const CPU_LOCAL)` while copy routines
on other CPUs published them via `mov gs:[16]/[96]/[104]` asm
stores -- a cross-core data race on non-atomic Rust fields, and a
torn record: `recover_rip` stored FIRST meant a remote reader
could observe the armed sentinel with stale bounds.

**Fix.** (a) Each field is `UsercopyRecoveryCell`, a
`repr(transparent)` newtype over `AtomicU64`; every Rust access
goes through `load`/`store` with an explicit `Ordering`. Layout is
byte-identical (AtomicU64 is itself transparent over u64):
const-evaluated `offset_of!` asserts pin offsets 16/96/104 and
`size_of::<CpuLocal>() == 14*8`. The GS asm stores keep writing
the same addresses -- an aligned `mov` on x86_64 is already an
atomic machine store; the atomic typing makes the Rust model
honest. (b) Publication order: the arm now stores bounds
(gs:[96], gs:[104]) FIRST and `recover_rip` (gs:[16]) LAST -- TSO
gives the release semantics the reader pairs with its
`load(Ordering::Acquire)` on recover, then bounds; `recover==0`
remains the disarmed sentinel (disarm clears it first). The
all-CPU scan is unchanged per F-ARCH-1-6 (migrated threads).
`usercopy_recovery_self_test` (bringup-self-tests) loads/stores
through the cells and arms in the same bounds-then-recover order.
The sibling-owned `kernel/src/syscall/mod.rs` B-011 asserts
(`assert_eq!(cl.usercopy_*, 0)`) keep compiling untouched via
`PartialEq<u64>`/`Debug` impls that read through a Relaxed load --
that file was off-grant.

**Needle.** `structUsercopyRecoveryCell(AtomicU64)`; three
`pub usercopy_*: UsercopyRecoveryCell,` decls; three `offset_of!`
asserts; reader orders `recover.load(Acquire)` before both bounds
loads; per-copy-fn `mov gs:[96]`/`mov gs:[104]` precede
`mov gs:[16]` (x2 sites each).

**Residual disclosure.** The `&*(&raw const CPU_LOCAL)` shared-ref
provenance over the `static mut` array is unchanged -- it is the
documented F-ARCH-1-6 mechanism shape; atomic-typed fields are
what make cross-core access defined. `static mut CPU_LOCAL`
itself and the other `target_*`/`user_rsp`/`kernel_rsp` fields are
out of scope (sibling lanes own syscall_entry's other GS offsets).
Remote CPUs can still read a slot mid-DISARM sequence (recover
cleared first by design), but a partially disarmed record always
reads as disarmed-or-stale-coherent -- never armed-with-wrong-bounds.

## F-PU-4 (P1) -- `table_at` returned `&'static mut PageTable` for read-only walks

**Defect.** `unsafe fn table_at(phys) -> &'static mut PageTable`
served every walker, including the pure readers `inspect_page`
and `translate` on `&self` -- concurrent `&self` walks over the
same VSpace produced overlapping `&'static mut` to the same table
memory: an aliasing violation even though only reads happened.

**Fix.** Split the helper at the same checked direct-map
computation:

- `table_at(phys) -> &'static PageTable` -- reader variant; many
  overlapping shared refs are legal.
- `table_at_mut(phys) -> &'static mut PageTable` -- writer variant.
  SAFETY: every `table_at_mut` site runs under
  `PAGE_TABLE_EDIT_LOCK` (held by `map_page` / `map_huge_page` /
  `map_gigantic_page` / `unmap_page` / `unmap_page_expect` /
  `reprotect_page_expect`, and by the `pci/ecam.rs` caller around
  the `*_no_flush` twins), so the returned `&mut` is the only live
  `&mut` to that table for the lock's hold interval. The `*mut` is
  derived from the checked direct-map address -- never re-derived
  from a live shared ref.

### Call-site census -- all 38 sites audited

Writer sites (`Self::table_at_mut`, 21):

- `map_page_install` (5): pml4, pdpt, pd, split-PT fill (`new_pt`),
  leaf pt -- each binds a table it then stores `.entries[..] =`.
- `map_huge_install` (3): pml4, pdpt, pd (leaf write).
- `map_gigantic_install` (2): pml4, pdpt (leaf write).
- `unmap_page_no_flush` (3): pdpt/pd/pt -- huge-leaf clear or PTE
  clear; pml4 stays shared (presence-check only).
- `unmap_page_expect` (3): pdpt/pd/pt same arms.
- `reprotect_page_expect` (3): pdpt/pd/pt same arms.
- `rollback_install` (2): the leaf write-back and the parent-slot
  unlink; the three descent reads stay shared.

Reader sites (`Self::table_at` returning `&'static PageTable`, 17):

- `translate` (4): pml4/pdpt/pd/pt -- reads only.
- `inspect_page` (4): the cited defect caller -- reads only.
- `audit_active_tables_vs_free_list` (3): pml4/pdpt/pd -- reads.
- `unmap_page_no_flush` (1): pml4 presence check.
- `unmap_page_expect` (1): pml4 presence check.
- `reprotect_page_expect` (1): pml4 presence check.
- `rollback_install` (3): pml4/pdpt/pd descent reads.

**Needle.** `unsafe fn table_at(phys: PhysAddr) -> &'static
PageTable` + `unsafe fn table_at_mut(phys: PhysAddr) -> &'static
mut PageTable` present; inspect_page window carries 4 shared
`Self::table_at(` and zero `table_at_mut`; census 17/21.

**Residual disclosure.** Other `&'static mut`-from-phys sites in
vmm.rs NOT touched by this lane (same class, different mechanism --
documented honestly): `setup_direct_map` builds table entries via
`*mut` page writes and `&mut *(virt as *mut PageTable)`-style
derefs during boot (single-core, pre-SMP window -- the aliasing
case does not arise but the shape survives); `destroy_vspace`'s
walk derefs `(phys + DIRECT_MAP_OFFSET) as *const PageTable`
directly (shared, not `&mut` -- honest already); `phys_to_ptr`
helpers in the direct-map path carry the same raw-deref shape.
A malformed table pointing at its own frame could alias a held
`&`/`&mut` pair within one walk -- that malformed-table caveat is
independent of this split and predates it.

## Re-aims (sibling pins whose frozen needles pointed at pre-fix shapes)

- `r_arch_corr::f_arch_1_6_redirect_scans_all_slots` -- needle
  `cl.usercopy_recover_rip != 0` -> `.load(Ordering::Acquire)`.
- `r_arch_audit1::f_arch_1_6_usercopy_window_is_per_cpu` -- field
  decl needles `pub usercopy_*: u64` -> `UsercopyRecoveryCell`.
- `r_mm_audit1::f_mm_1_3_pdpt_ps_leaf_walked_as_table` -- flat pair
  `letpd=Self::table_at(...)` -> `letpd=Self::table_at_mut(...)`.

## Ambient reds touched but not healed (pre-existing at BASE)

The census/window pins in `r_pdpt_corr` (2), `r_pdpt_rev1` (5),
`r_mm_rev1` (4), `r_lo_audit1` (4), `r_mm_audit1` (2) were already
red at base `1f5e79d42` (their `pub fn map_page_no_flush(` /
`map_huge_page` windows lost the walk to the F-VMM-2
`*_install` split). They stay red; a few carry `table_at` needles
whose counts drifted further under the rename -- classified
ambient/frozen-collateral in the sidecar, not healed here.

## Evidence

`kernel/logs/fix-w25-ucv-aliasing/` -- paired suite tails
(base vs head), cargo-check + abi-freeze receipts, re-aim diff.
Sidecar `kernel/logs/solo-integration/fix-w25-ucv-aliasing.cmd.txt`.
