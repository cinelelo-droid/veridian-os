# rev-w25-fix-loader -- hostile re-verification of the F-LD fix chain

Lane `rev-w25-fix-loader`, branch `rev/w25-fix-loader`, cut from
`wave1/integration` at `0f28ff9fa0868c290316813493047f001a712ac0`.

## Chain under review

- Audit: `w25-audit-loader`, PR #733 (merge tip `b53d4eee`,
  pinned base `a98ea2543d233031a58caedf7c68d1422f0129c7`).
  Findings F-LD-1..5, ledger `docs/tracku/AUDIT_FINDINGS.md`
  rows ~:194-198.
- Fix: `fix-w25-loader` lane tip `9f8291d5b`, merged PR #735 at
  `1e6bee0e8dd33b90441b9c3678679d8fe346afc9` (parents
  `62d4475e9` + `9f8291d5b`). Fix doc `docs/tracku/FIX_W25_LOADER.md`,
  pin `r_fix_w25_loader.rs` (12 tests).
- Integrator re-aim: `0f28ff9fa` -- F-LD-1..5 OPEN->MERGED,
  `r_audit_loader` defect asserts flipped to healed shapes +
  lexical recount re-anchored (19,080 / .expect( 31 /
  checked_add 39 / NO_EXECUTE 10 / map_page 11 / let _ = 12 /
  saturating_ 52 / as u64 24 / as usize 244), merge26 census
  re-anchors (1,150/1,363/1,123/167,319/209), R0_14 total cell
  167,220 -> 167,319.

## VERDICT: CLEAN -- 0c / 0M / 0m / 2n

Every heal claim survives re-reading at the merged tip; both the
merge union and the re-aim are byte-honest and live-true. Two
nit-class records defects found (F-LDR-1..2 below), queued
`corr-w25-loader-rev`. No production-shape defect remains
reachable.

## Hostile method (nothing trusted)

- F-LD-1 re-read `kernel/src/loader/mod.rs` :182-267 at tip:
  absent-shape defaults `initramfs_user_va = 0` /
  `initramfs_size = 0` up front; `window_top =
  USER_STACK_TOPS[0] - USER_STACK_PAGES * PAGE_SIZE`;
  `honest_len` closure refuses `size == 0 || phys_start %
  PAGE_SIZE != 0`, then `size.checked_add(PAGE_SIZE - 1)`,
  `phys_start.checked_add(len)`,
  `INITRAMFS_USER_VA.checked_add(len)`, bounded by
  `phys_end <= (1u64 << 52) && va_end <= window_top`. Map loop
  `while mapped < pages` breaks on `map_page` Err;
  `if mapped == pages` exports, else a `for i in 0..mapped`
  `unmap_page` rollback + serial refusal. Zero `.expect(` in
  the leg -- the init arm of `init/src/main.rs` (:160
  `initramfs_size > 0`) consumes the absent shape honestly.
  Confirmed: no panic-on-map leg remains.
- F-LD-2 re-read: `tar_flags` at mod.rs :218-219 carries
  `PRESENT | USER | NO_EXECUTE`; `inventory.rs` :49 publish map
  carries the same triple; telemetry arm mod.rs :156-157 is the
  matching convention.
- F-LD-3 re-read: `consumer.rs` :651-664 `create_user_thread`
  call carries `STACK_TOP - 8` (:658) with the F-LD-3 comment;
  roottask reference arm `stack_top.0 - 8` intact at
  mod.rs :313; `STACK_TOP` = `0x7FFF_FFFF_F000` (:474).
- F-LD-4 re-read `elf.rs`: `let mut entry_in_exec_segment =
  false` :225; `if phdr.p_flags == 0 { continue; }` :257-259
  sits before the `segment_page_flags(phdr.p_flags)` mint
  :282; arm :314-318 `(phdr.p_flags & PF_X) != 0 &&
  header.e_entry >= phdr.p_vaddr && header.e_entry < end_vaddr`
  is a byte-range check (end_vaddr = `p_vaddr.checked_add(
  p_memsz)` :276); consult :460-463 `if !entry_in_exec_segment`
  -> serial + `None`.
- F-LD-5 re-read `elf.rs`: zero `.expect(` in the whole file;
  remap leg :353-359 `is_err()` -> serial + `None`; alloc leg
  :377-383 `let Some(frame) = ... else` -> serial + `None`;
  map leg :398-402 `is_err()` -> serial + `free(frame, 0)` +
  `None`. The surviving `.unwrap()` at :347 is a
  local-invariant unwrap on `loaded_pages[idx]` guarded by
  `existing_idx` -- not a panic-on-untrusted-input leg.
- Merge `1e6bee0e8` union honesty, independently re-derived via
  git (not trusted from the merge message): every file the
  merge touched vs parent1 `62d4475e9` is either byte-identical
  to lane tip `9f8291d5b` or a pure line-set union of the two
  parents. Foreign lines into the merge: ZERO across all 13
  touched files; parent1 lines lost: ZERO. The union files are
  exactly the three declared junctions (.gitignore /
  TRACK-U-NATIVE-USERLAND.md / lib.rs), chronological (fix row
  rides after `| w25-virtio-dev-rev |`; .gitignore carries both
  negation blocks; lib.rs END decls ordered rev-then-fix).
  kernel/src drift parent1->merge is confined to the declared
  four files (consumer.rs, elf.rs, inventory.rs, mod.rs). The
  integrator's "byte-honest union, zero foreign lines" claim:
  VERIFIED.
- Re-aim `0f28ff9fa` fidelity: the audit pin's defect asserts
  carry real healed-state needles (entry_in_exec_segment /
  STACK_TOP - 8 / NO_EXECUTE / unmap_page / checked_add /
  re-aim tags), not weakened presence checks. Own 62-file
  lexical recount (this lane's own SCOPE copy, not the audit
  pin's const): 19,080 lines and every re-anchored needle count
  exact (.expect( 31, checked_add 39, NO_EXECUTE 10, map_page
  11, let _ = 12, saturating_ 52, as u64 24, as usize 244).
  merge26 census anchors live-true under the pin's own wc
  convention: TRACK-U `| ` rows 1,150 (1,151 post-this-lane's
  row), `pub mod` decls 1,363 (1,364 post-decl), `fn defect_`
  sites 1,127 at base (+2 mine = 1,129 head), kernel/src loc
  167,319, arch 20,180, mm 6,804, `.expect(` 209, `unsafe {`
  657. R0_14 total cell 167,319 live-true.
- Records surfaces opened and cross-checked: TRACK-U rows,
  lib.rs x3 admits, .gitignore negations, both sidecars, fix
  evidence logs (own-pins 12/12, gate receipts incl.
  abi-freeze PASS), ledger MERGED flips.

## Findings

- **F-LDR-1 (n)** -- `docs/ring0/R0_14_TCB_STATEMENT.md` cluster
  table: the `loader/` cell reads 931 LoC and `component/`
  reads 18,050, but live recounts under the pin's wc convention
  are 1,027 and 18,053. The re-aim's own total-row comment
  claims "+99 loader/elf/component F-LD heal legs" -- that +99
  was applied to the total cell (167,220 -> 167,319, correct)
  but not to the two cluster cells it belongs to. Table covers
  12 of 22 top dirs, so the cells don't sum to the total by
  design; ambient pre-existing staleness in cells this chain
  did NOT touch: acpi +10, cap +43, ipc +24, pci +4, platform
  +16, virtio +41 (= +138, residual disclosure, not charged).
  Verdict-neutral records defect; pin
  `defect_n_ldrrev1_r014_cluster_cells_stale` asserts the
  corrected state (red until a corr leg re-derives the cells).
- **F-LDR-2 (n)** -- AUDIT_FINDINGS F-LD-4/F-LD-5 site cells
  name `component/elf.rs` -- a path that never existed at any
  revision (`git log --all --diff-filter=A` over it: zero; the
  real file is `kernel/src/loader/elf.rs`, and the audit doc
  `w25-loader.md` names it correctly -- only the ledger cells
  drifted). F-VR-2/F-M26-1 class. Pin
  `defect_n_ldrrev2_ledger_elf_path` asserts the corrected
  state (red until a corr leg rewrites the cells).

## Residuals

- F-LDR-1's charged cells are a strict subset of the table's
  drift: six sibling cells are stale by +138 LoC from earlier
  chains, and `kernel/src/vm/` (1 file, 363 LoC) is a live dir
  with no row -- a fuller re-aim pass belongs to the corr leg's
  call, not silently to this one.
- The audit pin's re-aimed asserts needle real healed shapes
  (verified above); no coverage was lost vs the audit-time
  asserts.
- `spawn_user_process` returns `InitThreadIndices` (no Err arm)
  -- degrade-to-absent is the honest-error path, matching the
  fix doc's own disclosure and init's `initramfs_size > 0`
  guard.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs` -- 9 green
re-derivation/bookkeeping pins + 2 expected-red `defect_n_ldrrev*`
pins asserting corrected states (red until `corr-w25-loader-rev`
heals the records). Gates, verbatim tails, paired-suite
attribution and evidence pointers live in
`kernel/logs/solo-integration/rev-w25-fix-loader.cmd.txt` +
`kernel/logs/rev-w25-fix-loader/`.
