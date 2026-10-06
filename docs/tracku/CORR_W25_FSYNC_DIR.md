# CORR-W25 FSYNC-DIR -- the corrective lane closing the three findings of rev-w25-fsync-dir

`corr/w25-fsync-dir` closes the three findings of the
hostile review `rev-w25-fsync-dir`
(`docs/tracku/reviews/w25-fsync-dir.md`, verdict REVISE --
0C/1M/0m/2nn; the review merged at `6aa9cb563` on
`wave1/integration`, and this lane branched off that tip --
the review merge was already in, so no fuse was needed).
One finding is a major novelty mis-claim spread across the
impl doc, the TRACK-U `| w25-fsync-dir |` row, and the impl
sidecar (the headline "FIRST fsync(2)/fdatasync(2) on
DIRECTORY fds" was falsified by w25-file-mmap's `w dsy`
dirfsync precedent, compounded by a mis-attribution to
w24-fileio-persist and a "regular-fd flush" misread); the
two nits are a falsified growth antecedent inside the
`init/src/loader.rs` :2804 stage_span mega-line clause
("two pages / first LOAD 139 -> 141" -- the stale
w25-fadvise LANE-TIP measure; the unioned-upon tip
`487b25b25` already measures first LOAD 140) and a "7
tests" miscount on the TRACK-U row against the impl pin's
8 `#[test]` fns. The frozen `defect_*_w25fsd_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_fsync_dir.rs` assert
the corrected states; this lane's fixes flip all three
green, and the lane's own pins re-derive each healed state
independently (the w25fm `w dsy` precedent re-derived off
the committed `w25-fmmap.c` source + linux_leg census arms
+ the `| w25-file-mmap |` row, the true LOAD antecedent
re-derived off the review's frozen `stage-span-measure.txt`
page-span arithmetic, the test census re-counted off the
impl pin file).

Scope: the sanctioned F-2 loader clause annotation plus
record surfaces. Zero kernel/src, shared, libveridian,
vmm_smoke, pm, or tools bytes; the `init/` delta is exactly
`init/src/loader.rs`, itself confined to the :2804 mega-line
(the falsified antecedent clause amended in place -- the
armed literal `limit: 4074` did not move, it already covers
the post-syncfs demand 186; `base: 3888`, `Re-aim
(w25-fsync-dir union`, and the `168 PT_LOAD pages
(141+16+11)` measure all stand); the frozen review pin,
impl pin, carrier pair, and both
`kernel/logs/{w25,rev-w25}-fsync-dir/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-fsync-dir)`; the TRACK-U
delta is the healed `| w25-fsync-dir |` row plus the new
`| corr-w25-fsync-dir |` END row; the impl doc delta is
confined to the title block, the novelty paragraph, and the
stage_span tail note; the impl sidecar delta is confined to
the LANE descriptor block; the lib.rs delta is add-only
(sorted MODS admit + pair-adjacent ROWS admit + END decl +
lane comment block); the .gitignore delta is add-only. No
corrective carrier re-run is owed: nothing on the wire was
wrong -- only the record was.

## Finding -> fix map

- **F-W25FSD-REV-1 (major)** -- the headline "FIRST
  fsync(2)/fdatasync(2) on DIRECTORY fds" novelty claim
  was falsified: fsync on a directory fd was already the
  measured object in w25-file-mmap's `w dsy` stage
  (`tools/linux-guest/src/w25-fmmap.c` :305-307 opens the
  parent dir `O_RDONLY|O_DIRECTORY` and fsyncs the dirfd,
  emitting the counted census mark `w25fm w dsy rc=`; the
  linux_leg census arms it at three sites; TRACK-U
  `| w25-file-mmap |` documents "directory fsync `w dsy
  rc=0` (commits the `fmap.bin` dirent)"). The impl's
  novelty paragraph compounded it twice -- mis-attributing
  `w dsy` to w24-fileio-persist and misdescribing it as a
  regular-fd flush (`w fsy` is the regular-fd fsync in the
  same leg; `w dsy` IS the dirfsync). CLOSED: the impl doc
  title + novelty paragraph, the TRACK-U row, and the impl
  sidecar's LANE line now name the w25fm `w dsy` precedent
  verbatim and carry the lane's true firsts -- fdatasync(2)
  (zero hits across the linux_leg + tools tree at base P1),
  the dirent-delta getdents64 readback proofs of
  create/rename/unlink, and the pair's refusal taxonomy
  (-EBADF closed dirfd, -EINVAL not -ESPIPE on a pipe end,
  -EROFS on the MS_RDONLY mount).
- **F-W25FSD-REV-2 (nn)** -- the grafted loader clause
  recorded "grew the union ELF two pages (first LOAD 139 ->
  141)": the unioned-upon tip (lane base `487b25b25`)
  already measures first LOAD 140 (union ELF sha256
  `fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1`
  rebuilt byte-exact by the review -- `stage-span-measure.txt`
  `base:` line re-parses 0x08c000/4096 = 140 + 16 + 11 = 167
  PT_LOAD pages, demand 184); the true growth is ONE page and
  "139" is the stale w25-fadvise LANE-TIP measure. CLOSED:
  the clause is amended in place -- "grew the union ELF one
  page (first LOAD 140 -> 141; F-W25FSD-REV-2 corr
  annotation: ...)" inside the same mega-line -- and the
  TRACK-U row + `W25_FSYNC_DIR.md` stage_span note record
  the same corrected measure. The armed literal `limit:
  4074` did not move (post-syncfs it already covers demand
  186); the `base: 3888`, `Re-aim (w25-fsync-dir union`,
  lane-tip sha `970c9dc8..`, and merged-tip sha `6a19e8f4..`
  premises stand verbatim.
- **F-W25FSD-REV-3 (nn)** -- the TRACK-U `| w25-fsync-dir |`
  row recorded "7 tests" against the committed impl pin
  file's 8 `#[test]` fns (the F-W25FA-REV-4 class, second
  instance). CLOSED: the row's pin cell records "8 tests";
  re-counted in-pin off `r_w25_fsync_dir.rs`.

## Discipline kept

- Zero kernel/src, shared, libveridian, vmm_smoke, pm, or
  tools bytes authored. The sole production-byte delta is
  the loader mega-line clause annotation for F-2 -- the
  sanctioned surface.
- The frozen review pin file, the impl pin file, the
  carrier pair, and both `kernel/logs/{w25,rev-w25}-fsync-dir/`
  evidence dirs are byte-identical to base.
- The review doc delta is append-only (`## Corrective
  addendum (corr-w25-fsync-dir)` at END; zero deletions);
  the findings stand verbatim.
- US-ASCII on every authored surface; the loader mega-line's
  amended clause is pure ASCII (line-level check).
- The scope pin's diff window is the literal
  `6aa9cb563..HEAD` -- this lane branched off the
  integration tip carrying the review merge, so the
  merge-base IS the literal tip (no `git merge-base HEAD`
  computation); the integrator pins the head literal at
  merge per convention.
- No corrective carrier re-run owed: all three findings
  were record/provenance-layer; the frozen wire was right.

## Gates

- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR): base
  (detached `6aa9cb563` worktree) vs head -- verbatim tails
  and the sorted FAILED-name comm attribution under
  `kernel/logs/corr-w25-fsync-dir/`; the three
  `defect_*_w25fsd_rev*` pins flip base-red -> head-green,
  all corr pins green at head, remaining head-only reds are
  the sibling frozen-scope/self-purity classes incl. the
  enlarged zero-production-bytes class (the loader clause is
  a real production byte).
- `cargo test --lib -- r_corr_w25_fsync_dir
  defect_M_w25fsd_rev1 defect_n_w25fsd_rev2
  defect_n_w25fsd_rev3`: module green + the three defect
  flips.
- `cargo check -p vmm_smoke` and
  `bash tools/check-abi-freeze.sh`: the loader edit is a
  comment byte on a non-manifest surface; freeze PASS.
- `rustfmt --edition 2021` on the pin file: clean.
- US-ASCII scan on all authored files: clean.
