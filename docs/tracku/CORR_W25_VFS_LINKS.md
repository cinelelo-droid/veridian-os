# CORR-W25 VFS-LINKS -- the corrective lane closing the findings of rev-w25-vfs-links

`corr/w25-vfs-links` closes the findings of the hostile
review `rev-w25-vfs-links`
(`docs/tracku/reviews/w25-vfs-links.md`, verdict REVISE --
0C/1M/0m/5nn; the review merged at `40e7101e4` on
`wave1/integration`, and this lane branched off the
integration tip `1bc1edf82e` carrying that merge plus the
integrator heal -- the review merge was already in, so no
fuse was needed). Five findings are lane-side record
surfaces: the falsified novelty claim on four surfaces
(F-W25VL-REV-1, major), the fabricated pair-probe claim in
the rnm leg (F-W25VL-REV-2, nn), the falsified sym/rlk path
literals (F-W25VL-REV-3, nn), the falsified disk.img
geometry (F-W25VL-REV-4, nn), and the stale lane-tip
stage_span cells on the TRACK-U impl row (F-W25VL-REV-5,
nn). The sixth (F-W25VL-REV-6, nn) is the integrator-owned
merge-cascade miss; it was healed at the review's own merge
(the armed-cell pins bind `limit: 4076`, the w10 census
re-counted 996 -> 997) and is verified green at base. The
frozen `defect_*_w25vl_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_vfs_links.rs` assert
the corrected states; this lane's fixes flip the five
lane-side pins green, and the lane's own pins re-derive
each healed state independently (the precedent carriers
live-scanned for their counted marks, the persona call
sites re-counted source-side, the wire facts + pack-rerun
evidence re-read verbatim, the loader's live armed literal
extracted, and the 24-file armed-literal census +
w10 base-count re-asserted).

Scope: the declared record surfaces plus the two declared
prologue fix-sites only. Zero kernel/src, shared,
libveridian, vmm_smoke, pm, or init bytes; the `tools`
delta is exactly `tools/linux-guest/src/w25-vfs-links-init.c`
and its changed lines are all prologue comment text; the
impl-pin delta is exactly
`kernel/tests/r01a-host/src/r_w25_vfs_links.rs`'s `//!`
prologue doc comments; the lane doc delta removes only the
falsified literals; the impl sidecar delta removes only the
fabricated path gloss + pair-probe claim; the rev pin,
carrier pair, rev sidecar, and both
`kernel/logs/{w25,rev-w25}-vfs-links/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-vfs-links)`; the TRACK-U
delta is the corrected `| w25-vfs-links |` impl row plus
the `| corr-w25-vfs-links |` END row; the lib.rs delta is
add-only admits (sorted MODS insert + pair-adjacent ROWS
insert + END decl); the .gitignore delta is add-only.

## Finding -> fix map

- **F-W25VL-REV-1 (major)** -- the headline "none of the
  five name-inode ops was ever the measured object" was
  falsified by the w25-fsync-dir precedent (merged
  `70e263bfa`, an ancestor of this lane's base): its
  counted `w25fsd rnm`/`unl` marks bind rename(2) and
  unlink(2)'s own rcs plus dirent readbacks
  (`rc=0 ne=1 og=1` / `rc=0 ug=1 kp=1`), its census counts
  rnm=1/unl=1, and its ledger counts rn=1; readlink(2)
  outputs are the measured fields of w25-unshare's counted
  `w25un nsp`/`dif` marks, and symlink(2) rcs are the
  measured l1=/l2= fields of w25-openat2's counted
  `w25o2 set` mark (w25lk `unl` is fcntl F_UNLCK and w25kc
  `lnk` is KEYCTL_LINK -- excluded, as the review itself
  recorded). CLOSED: the TRACK-U impl row, the lane doc,
  the `w25-vfs-links-init.c` prologue, and the
  `r_w25_vfs_links` prologue all name the precedent
  honestly, and the lane's true firsts are rescoped to the
  link(2) door itself and the hardlink shared-inode
  identity proof; `corr_rev1_fsync_dir_precedent_named`
  live-scans all three foreign carriers for the counted
  marks and asserts the precedent needle on each of the
  four surfaces.
- **F-W25VL-REV-2 (nn)** -- the doc's rnm leg + the
  TRACK-U row recorded "both old names answer -ENOENT --
  b via open, s via readlink (en=2)". Fabricated: exactly
  one name was renamed (b -> c); s was never renamed and
  still resolves to a's target, so readlink(s) returns the
  target bytes, never -ENOENT. The persona's only
  post-rename probe is `w25_open(W25VL_B, ...)`; the
  mark's `en=2` is that single probe's errno magnitude.
  CLOSED: the doc, the impl sidecar, and the TRACK-U row
  now record the single b-name open probe and that s was
  never renamed; `corr_rev2_single_b_probe` re-counts the
  persona's rename/readlink call sites source-side (2/1)
  and asserts the fabricated literals are gone from all
  three surfaces.
- **F-W25VL-REV-3 (nn)** -- the doc's sym/rlk literals
  named `symlink("w25vl-a.txt", "/mnt/w25vl-s")` +
  `readlink("/mnt/w25vl-s", ...)`; the persona passes
  `w25vl_symlink(W25VL_A, W25VL_S)` with
  `"/mnt/w25vl-a.txt"` -> `"/mnt/w25vl-s.txt"`, and the
  wire's own `w25vl rlk n=16` proves the 16-byte absolute
  target (a relative "w25vl-a.txt" target is 11 bytes).
  CLOSED: the doc + sidecar name the real paths;
  `corr_rev3_real_paths` re-derives the persona defines +
  the wire fact and asserts the real literals on both
  surfaces.
- **F-W25VL-REV-4 (nn)** -- the doc's disk.img geometry
  was falsified three ways (F-W25FS-REV-2 class): "1 MiB,
  2048 sectors", "length 1920 sectors", "sectors
  128..2047". The pack-rerun own-parse
  (`kernel/logs/rev-w25-vfs-links/pack-rerun.txt`)
  re-derived the truth: the produced `disk.img` member is
  1,114,112 B = 2,176 sectors (the 1 MiB figure is the
  inner fs.img member), the MBR type-0x83 partition sits
  at LBA 128 with length 2048 sectors (the kernel's own
  wire `pz=2048` agrees), and the ext2 filesystem spans
  sectors 128..2175. CLOSED: the doc names the true
  geometry and drops all three falsified literals;
  `corr_rev4_true_geometry` re-reads the pack-rerun
  evidence and asserts the true figures on the doc.
- **F-W25VL-REV-5 (nn)** -- the TRACK-U impl row's pin
  column recorded the stale lane-tip measure
  4075/187/170 PT_LOAD + sha `f743e005` and its re-aim
  cell `limit: 4074 -> 4075` -- both pre-union figures;
  the row's own evidence cell already carried the true
  merged-tip figures. CLOSED: the cells record the
  merged-tip measure (4076/188/171 PT_LOAD + ELF sha
  `35c2233c..` + `init/src/loader.rs` `limit: 4075 ->
  4076`); `corr_rev5_merged_tip_cells` extracts the live
  armed literal and asserts the window carries the
  merged-tip figures and none of the stale literals.
- **F-W25VL-REV-6 (nn)** -- integrator-owned; healed at
  the review's merge `40e7101e4` (every armed-cell pin
  binding `limit: 4075` now also binds `limit: 4076`;
  `r_rev_w10_guest_tick`'s TRACK-U census arm re-counted
  996 -> 997). CLOSED at base, verified by
  `corr_rev6_integrator_healed_at_base` (the 24-file
  armed-literal census re-asserted + the w10 arm equals
  the merge-base ledger's `|` row count). Disclosed: this
  lane's own +1 END row re-arms the live census to 998 at
  head -- the same END-row cascade class, re-healed by
  the integrator at this lane's merge.

## Verification

- Own module: `r_corr_w25_vfs_links::tests::*` -- 8 pins,
  all green at head (per-finding healed-state
  re-derivations + defect pins/finding ids verbatim +
  addendum CLOSED == 6 + scope guard + bookkeeping).
- Paired suite base-vs-head
  (`kernel/logs/corr-w25-vfs-links/`): the five lane-side
  `defect_*_w25vl_rev*` pins FAILED at base -> ok at head;
  the only head-only reds are the sanctioned
  integrator-owned classes (frozen sibling scopes reading
  this lane's committed bytes, the END-row census cascade
  this lane's own +1 row re-arms -- including the finding's
  own `defect_n_w25vl_rev6` -- and the stale literal arms),
  named verbatim in
  `kernel/logs/solo-integration/corr-w25-vfs-links.cmd.txt`.
- `cargo check -p vmm_smoke` + `cargo +nightly-2026-09-02
  check -p init`: record-surface edits carry no compiled
  delta; both gates green.
- `bash tools/check-abi-freeze.sh`: PASS (record surfaces
  + comment-only prologue edits carry no ABI bytes).
- `rustfmt --edition 2021` on the pin file; US-ASCII clean
  on every authored/appended surface.
