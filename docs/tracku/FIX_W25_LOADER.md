# FIX lane `w25-loader` -- F-LD-1..5

Branch `fix/w25-loader`, cut at `wave1/integration` tip
`5d2b61e440eeac18e75a289ef8b21f3baab82f79` (integrator merge
tip carrying the w25-audit-loader record lane). Closes the
five findings of `w25-audit-loader`
(`docs/tracku/reviews/w25-loader.md`, merged PR #733; ledger
rows F-LD-1..5 in `docs/tracku/AUDIT_FINDINGS.md`).

Scoped grant: `kernel/src/loader/*` + `kernel/src/component/*`
-- `loader/mod.rs`, `loader/inventory.rs`, `loader/elf.rs`,
`component/consumer.rs` edited. ZERO other `kernel/src`
production bytes; zero audit-pin re-aims (the audit module's
defect needles flip red on the heals naturally -- expected,
integrator re-aims them at merge). Evidence
`kernel/logs/fix-w25-loader/`; sidecar
`kernel/logs/solo-integration/fix-w25-loader.cmd.txt`; pin
module `kernel/tests/r01a-host/src/r_fix_w25_loader.rs` (12
tests).

## F-LD-1 (n) -- initramfs map leg: wrapping page count + unbounded expect-map

**Defect.** `spawn_user_process` computed the map extent as
`(size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize`
over the BootInfo-declared `initramfs_size` -- the addition
wraps in usize near u64::MAX -- then ran an unbounded page loop
that `.expect`ed every `map_page` (and `checked_add(...).expect`
advanced both cursors), so a device-declared size steered a
boot panic and the phys range could silently alias under
`PhysAddr::new`'s 52-bit truncation.

**Fix.** The window is validated once, up front: a page-rounded
extent under `checked_add`, a page-aligned phys base, a
non-wrapping phys range inside the architected 52-bit width,
and a VA end at or below
`USER_STACK_TOPS[0] - USER_STACK_PAGES * PAGE_SIZE` -- the first
loader-reserved band above the initramfs window, so the map can
never clobber a sibling window. A refused window exports 0/0
(the absent-initramfs shape; init already handles
`initramfs_info == None`) instead of panicking on a
cross-boundary value. The map loop itself counts `mapped`
pages and, on a mid-loop `Err`, rolls the partial window back
via `unmap_page` to the same absent shape rather than leaving
a truncated archive exported to init.

**Needle.** `let window_top = USER_STACK_TOPS[0] -
USER_STACK_PAGES * PAGE_SIZE;` + `size.checked_add(PAGE_SIZE - 1)`
+ `phys_start.checked_add(len)` +
`INITRAMFS_USER_VA.checked_add(len)` + `phys_end <= (1u64 <<
52)` + `phys_start % PAGE_SIZE != 0` gate; `while mapped <
pages` + `if mapped == pages` export gate +
`.unmap_page(VirtAddr(INITRAMFS_USER_VA + i * PAGE_SIZE))`
rollback; refusal serial lines
`[LOADER] Refusing initramfs window` / `[LOADER] Initramfs map
failed at page`. The wrapping `(size as usize + PAGE_SIZE as
usize - 1) / PAGE_SIZE as usize` literal and all three
`.expect(...)` sites are gone.

**Sibling audit.** The audit pin's F-LD-1 asserts (wrapping
literal + map `.expect`) flip red on the healed shape -- by
design; the integrator re-aims it.

## F-LD-2 (n) -- initramfs + inventory user maps R+X

**Defect.** The initramfs tar window mapped `PRESENT|USER`
with no `NO_EXECUTE`, and `inventory.rs::publish` mapped the
inventory page the same way -- read-only data windows that
were executable in user space, contrary to the tree's own
n-WAVE5-4 NX convention (the telemetry arm in the same file
carries `PRESENT|USER|NO_EXECUTE`, and every user stack is
NX).

**Fix.** Both maps now carry `NO_EXECUTE`: the initramfs
`tar_flags` reads `PRESENT | USER | NO_EXECUTE` (same shape
as the telemetry arm above it) and the inventory publish map
reads `PRESENT | USER | NO_EXECUTE`. The roottask/stack maps
were verified consistent -- they already carry `WRITABLE |
ACCESSED | NO_EXECUTE`.

**Needle.** `loader/mod.rs` now carries
`PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE`
at two sites (telemetry + initramfs); `inventory.rs` carries
`PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE,`;
neither file retains the two-flag literal.

**Sibling audit.** The audit pin's F-LD-2 asserts (the
two-flag literals in mod.rs + inventory.rs) flip red -- by
design; the integrator re-aims it.

## F-LD-3 (n) -- spawn_component initial RSP page-aligned verbatim

**Defect.** `spawn_component` passed the page-aligned
`STACK_TOP` verbatim as the thread's initial RSP, so the first
function entry in a spawned component ran at `RSP % 16 == 0`
-- one slot off the SysV ABI contract -- while the roottask
arm in `loader/mod.rs` uses `stack_top.0 - 8` ("ABI expects
RSP % 16 == 8 on function entry, simulating a pushed return
address").

**Fix.** The component arm now passes `STACK_TOP - 8` with
the same ABI-adjustment comment, matching the roottask path.

**Needle.** Inside `fn spawn_component`, the
`create_user_thread(` call window carries `STACK_TOP - 8`
and no bare `STACK_TOP,`; `loader/mod.rs` keeps the
`stack_top.0 - 8` reference arm; the pin re-derives the
arithmetic (`(0x7FFF_FFFF_F000 - 8) % 16 == 8`).

**Sibling audit.** The audit pin's F-LD-3 census
(`call.contains("STACK_TOP,") && !call.contains("STACK_TOP - 8")`)
flips red -- by design; the integrator re-aims it.

## F-LD-4 (n) -- page-granular e_entry + p_flags=0 readable widening

**Defect.** The post-load `e_entry` check accepted the entry
when it landed in ANY mapped page of ANY loaded segment -- NX
pages, W pages, and the alignment-slack zeros before
`p_vaddr` all passed, deferring the refusal to a first-fetch
page fault. Separately, a PT_LOAD declaring `p_flags == 0`
(ELF "no access") ran through `segment_page_flags`'s base arm
and silently mapped readable.

**Fix.** The phdr loop now arms `entry_in_exec_segment` only
when a segment declares `PF_X` AND `e_entry` falls inside its
byte range `[p_vaddr, p_vaddr + p_memsz)`; the post-loop gate
requires that flag. A `p_flags == 0` PT_LOAD is skipped before
the flags mint -- its bytes stay uncopied and its VA range
unmapped, matching "no access" literally.

**Needle.** `(phdr.p_flags & PF_X) != 0` +
`header.e_entry >= phdr.p_vaddr` + `header.e_entry < end_vaddr`
arming inside the PT_LOAD arm; `if !entry_in_exec_segment` ->
`[ELF] Entry point outside every executable PT_LOAD byte
range` after the loop; `if phdr.p_flags == 0 { continue; }`
precedes `segment_page_flags(phdr.p_flags)`. The
page-granular literals `header.e_entry >= p.vaddr_page` and
`p.vaddr_page.saturating_add(PAGE_SIZE as u64)` are gone; the
`segment_page_flags` base arm keeps
`USER | PRESENT | ACCESSED` for real flags.

**Sibling audit.** The audit pin's F-LD-4 asserts (both
page-granular literals) flip red -- by design; the integrator
re-aims it.

## F-LD-5 (n, SUSPECT) -- expect-panics inside load_elf on initrd bytes

**Defect.** `load_elf` `.expect`ed the remap, the PMM frame
allocation, and the fresh map inside the per-segment loop --
panic-on-alloc reachable on unauthenticated initrd bytes (the
audit filed it SUSPECT: it needs a real OOM/allocation failure
to trip, but a parser must not panic at all).

**Fix.** All three sites are now honest `return None` refusals
carrying the same message text on the serial line (`[ELF]
Failed to remap/allocate/map ELF segment page`). The map arm
additionally returns the allocated-but-never-mapped frame to
the PMM via `PMM.lock().free(frame, 0)` -- that frame is
unreachable by any destroy walk (it never entered
`loaded_pages`), matching the consumer stack leg's own
rollback idiom.

**Needle.** Zero `.expect(` inside `load_elf`; the three
`[ELF] Failed to ...` serial strings kept on `return None`
arms; `crate::mm::pmm::PMM.lock().free(frame, 0)` present.

**Sibling audit.** The audit pin's F-LD-5 asserts (all three
`.expect` literals) flip red -- by design; the integrator
re-aims it.

## Discipline kept

- Grant: `kernel/src/loader/*` + `kernel/src/component/*`
  only -- `loader/mod.rs`, `loader/inventory.rs`,
  `loader/elf.rs`, `component/consumer.rs` edited. ZERO other
  `kernel/src` bytes, ZERO audit-pin re-aims (all nine defect
  needles flip naturally on the heals).
- `docs/tracku/AUDIT_FINDINGS.md` F-LD rows stay
  `OPEN -> fix-w25-loader` -- the integrator flips ledger
  status post-merge; the lane does not.
- US-ASCII on every authored surface (this doc, the pin
  module, the sidecar, the TRACK-U row); comments inside the
  edited production files match each file's own style (all
  four already carry em-dashes).
- rustfmt ran on the pin module only; the production files
  keep their established formatting.
- `spawn_user_process` cannot return `Err` (its signature
  returns `InitThreadIndices`), so F-LD-1's "honest error
  path" is the degrade-to-absent export (0/0) plus rollback --
  documented in code.
- The `load_elf` reserved-window parameter still receives the
  RAW declared `initramfs_size` -- a refused/oversized window
  keeps its VA range reserved (defense-in-depth, unchanged
  behavior).
- The one surviving `.unwrap()` inside `load_elf`
  (`loaded_pages[idx].as_mut().unwrap()`) indexes a slot the
  same statement just located -- a local invariant, not a
  device-size panic; left per minimal-diff discipline.

## Gates

1. `cargo check -p veridian-kernel --target
   x86_64-unknown-none` -- PASS (pre-existing ambient warnings
   only); `--features component-manifest` PASS covers the
   gated `mod spawn` arm in consumer.rs.
2. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_fix_w25_loader` -- PASS (12/12).
3. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_audit_loader` -- `defect_state_pins`
   flips red on all five findings as required (flip tails in
   `kernel/logs/fix-w25-loader/`); the
   `lexical_recount_matches_doc` pin goes red by construction
   (the doc's census counted pre-fix text -- expected-red,
   integrator re-aim class).
4. `bash tools/check-abi-freeze.sh` -- PASS.
5. US-ASCII gate on the authored surfaces -- PASS.
