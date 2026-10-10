# CORR-W25-LD2-BOOTINFO -- corrective leg closing F-LD2-1 + F-LD2-3

Lane `corr-w25-ld2-bootinfo` at `wave1-integration` tip
`5a3889006` (already carrying the `audit-w25-loader` merge) healing
the two `m` OPEN findings of the second-wave hostile audit of
`kernel/src/loader/` -- report
`docs/tracku/reviews/w25-audit-loader.md`, verdict
0c/0M/2m/3n. REAL heal: production-code changes in
`kernel/src/loader/mod.rs` + `kernel/src/main.rs`; the armed
review defect pins `r_audit_loader2::defect_ld2_1` /
`defect_ld2_3` flip green via real literals -- their asserts were
never edited. The three `n` findings (F-LD2-2 user-VA lower
bound, F-LD2-4 registry-refusal orphans, F-LD2-5 ustar prefix
blind) stay `fix lane pending` for the sibling corrective lane
and their defect pins stay armed red.

## F-LD2-1 (m) -- initramfs phys-window provenance

The initramfs map leg's `honest_len` gated only on arithmetic
(`phys_end <= (1u64 << 52)`, `va_end <= window_top`): a
BootInfo-declared phys range overlapping PMM-managed free pool or
kernel-resident frames was installed `PRESENT|USER|NO_EXECUTE`
into the SystemManager vspace -- a read-only alias whose later
contents leak to userspace.

### Heal

`kernel/src/loader/mod.rs` gains `declared_ramdisk_window_base`
(:127-175), a provenance gate shared by every boot-boundary
ramdisk alias: the BootInfo-declared `(decl_start, decl_size)`
pair must be non-empty and non-wrapping, and the claimed window
must sit inside the declared page span; the whole declared span
must be covered by the bootloader's explicit `reserved_ranges`
allocation journal (union-coverage walk over `reserved_count`
entries -- its own allocation record for the archive); the
declared span must be disjoint from the declared kernel-image
span; and `PMM.lock().free_list_overlaps(decl_start, decl_len)`
must be false -- a declared span overlapping a still-pooled
frame is refused even under a forged journal entry. The gate
returns the checked direct-map base (`win_start +
DIRECT_MAP_OFFSET`) or `None`, never a panic on BootInfo
geometry.

`honest_len` (loader/mod.rs:405-429) keeps the arithmetic leg
(the `(1u64 << 52)` phys bound and the `window_top` VA bound)
and then requires the provenance leg: the declared
`initramfs_start`/`initramfs_size` pair from `BOOT_INFO` must
pass the gate for the claimed `(phys_start, len)` window. A
refused window returns `None` -- the same absent-initramfs 0/0
export the malformed-window arm produces -- rather than
installing a user-readable alias into unowned frames.

## F-LD2-3 (m) -- spawn BootInfo trust boundaries

Both spawn legs trusted BootInfo initramfs geometry:
`.expect`/`panic!` on `phys + DIRECT_MAP_OFFSET` (panic on
untrusted input) and `from_raw_parts(base, size)` with `size`
unvalidated -- an inflated declared size extended the
ustar/collection/`load_elf` parse window into arbitrary
direct-mapped phys.

### Heal

`kernel/src/main.rs` now bounds the geometry before any
direct-map slice exists, in both legs:

* `initrd_len` usize-converts the declared size and requires
  `start + len <= u64::MAX - DIRECT_MAP_OFFSET` -- `base + len`
  can never wrap the physmap top.
* `base = declared_ramdisk_window_base(decl, win)` -- the same
  provenance gate supplies the direct-map base, so the slice
  can only span the BootInfo-declared archive the bootloader
  actually reserved.

Component-manifest leg (main.rs:1875-1955): the
`.expect("[CM] initramfs physical address overflow")` is gone --
a refused window parses as an empty archive (`&[][..]`) and
reaches `[CM] rejected reason=cm-manifest-missing`, the same
absent-archive rejection the tree already emits; the
`from_raw_parts(base, size)` slice literal is retained and now
spans only a provenance-gated window. Legacy leg
(main.rs:1978-2027): the
`panic!("[KERN] initrd physical address overflow with direct map offset")`
is gone -- a refused window prints
`[KERN] WARNING: initrd phys window refused (untrusted geometry). System will idle.`
and skips the spawn; `initramfs_info` and the F-LS-4
transaction-complete `spawn_user_process` commit point are
unchanged.

## Defect-pin flips (real literals, never edited asserts)

* `r_audit_loader2::defect_ld2_1` -- baseline red (the
  `honest_len` window carried no provenance source); post-heal
  GREEN: the 2500-char window after `let honest_len = (||` now
  contains `PMM` + `reserved`.
* `r_audit_loader2::defect_ld2_3` -- baseline red (both
  `.expect`/`panic!` BootInfo-geometry literals + the
  unvalidated legacy `from_raw_parts(direct_ptr, initrd_size)`);
  post-heal GREEN: all three literals absent from main.rs.
* `r_audit_loader2::defective_sites_verbatim_at_pin` -- kept
  GREEN: `let honest_len = (|| {`, `phys_start % PAGE_SIZE != 0`,
  `PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE`,
  the CM-leg `core::slice::from_raw_parts(base as *const u8, size as usize)`
  literal, `component registry install refused`, and the
  consumer/ustar needles all stand.
* `r_audit_loader2::honest_negatives_hold` -- kept GREEN:
  `initramfs_size = size;` and the residual-shape needles stand.
* `defect_ld2_2` / `defect_ld2_4` / `defect_ld2_5` -- stay armed
  red (sibling lane's seats).

## Ambient reds at the lane tip (not this lane's findings)

* `r_audit_loader2::lexical_spine_recount` -- the loader/ spine
  grew (mod.rs 477 -> 565); the pinned per-file cells are the
  every-lane census re-aim class the integrator fuses at merge.
* `r_audit_loader2::census_re_derived_at_pin_point` -- rows
  1_244 -> 1_245 / decls 1_458 -> 1_459 (+1/+1 own admits) and
  `dir_loc("kernel/src")` 174_805 -> 174_942 (+137 heal legs) re-aim
  its literal cells ambient-red; its `sites` arm stays green
  (this pin carries ZERO `fn defect_` text -- the census needle
  is assembled, no `defect_` pins minted on a corr lane).
* `r_rev_corr_lsr_rev1::lsr_rev1_heal_positional_cells_rederived`
  -- its `POSITIONAL` loader/ literal `1_190` re-aims ambient-red
  (the doc cell is re-aimed to the live 1,278 bare-first; the
  stored-literal arm turns red either way -- the frozen-needle
  class, integrator-owned).
* Sibling live-census pins across the suite (rows/decls/dir_loc
  literal cells) are red at base identically or made redder by
  the same class -- integrator-owned expected-reds, never this
  lane's findings.

## Bookkeeping

* Ledger `docs/tracku/AUDIT_FINDINGS.md` F-LD2-1 / F-LD2-3 rows:
  fix-lane `fix lane pending` -> `corr-w25-ld2-bootinfo`, status
  stays `| OPEN |` (integrator flips to MERGED); the ledger
  delta is exactly those two lines.
* Review doc `docs/tracku/reviews/w25-audit-loader.md`:
  append-only `## Corrective addendum (corr-w25-ld2-bootinfo)`
  at file END, `| F-LD2-1 | CLOSED |` + `| F-LD2-3 | CLOSED |`
  rows; frozen content verbatim.
* R0_14 `docs/ring0/R0_14_TCB_STATEMENT.md` live-binding cells:
  `loader/` 1,190 -> 1,278 (bare-first positional form kept) /
  unsafe 10 -> 12 / `mod` 4 -> 6 composition; `top-level`
  8,296 -> 8,345; `**total**` 174,805 -> 174,942 / unsafe
  830 -> 832 -- each cell carrying `Re-aim (corr-w25-ld2-bootinfo)`
  provenance newest-first.
* Pin module `kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs`:
  healed-literal re-derivations + frozen review-pin verbatim +
  window identity + records-declared-scope + LIVE census cells
  (rows 1,245 / decls 1,459 / sites 1,539+0 / dir_loc 174,942 /
  arch 21,661) + corr bookkeeping + US-ASCII; ZERO `fn defect_`
  occurrences (assembled needles), ZERO defect_* pins minted.
* TRACK-U +1 END row `| corr-w25-ld2-bootinfo |`; lib.rs x3
  (sorted MODS `r_corr_w25_landlock` < `r_corr_w25_ld2_bootinfo`
  < `r_corr_w25_lsr_doccell` + pair-adjacent ROWS after
  `| audit-w25-loader |` + END `pub mod` decl + lane comment);
  `.gitignore` negations `!kernel/logs/corr-w25-ld2-bootinfo/**/*.{log,txt}`
  (+ unbraced twins) +
  `!kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt`.
* Evidence `kernel/logs/corr-w25-ld2-bootinfo/` + sidecar
  `kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt`
  carrying verbatim command tails.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_ld2_bootinfo` -- own pins green.
* `cargo test --lib r_audit_loader2` -- defect_ld2_1 +
  defect_ld2_3 flip green via real literals; ld2_2/4/5 stay
  armed red; the census/spine re-aim class disclosed above.
* `cargo check -p veridian-kernel` (default legs) +
  `cargo check -p veridian-kernel --features component-manifest
  --target x86_64-unknown-none` (CM leg) -- clean.
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the own pin file only.
* Marker scan `^(<{7}|>{7}|\|{7})` empty on touched files.
* US-ASCII on every authored file.

PR base `wave1-integration`; the lane does not merge its own PR.
