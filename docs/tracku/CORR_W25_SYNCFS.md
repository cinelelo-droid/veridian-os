# CORR-W25 SYNCFS -- the corrective lane closing the findings of rev-w25-syncfs

`corr/w25-syncfs` closes the findings of the hostile review
`rev-w25-syncfs` (`docs/tracku/reviews/w25-syncfs.md`,
verdict REVISE -- 0C/0M/0m/5nn; the review merged at
`b7ff9f4ed` on `wave1/integration`, and this lane branched
off that tip -- the review merge was already in, so no fuse
was needed). Four findings are lane-side record surfaces --
the fabricated census offsets on the impl sidecar
(F-W25FS-REV-1, nn), the falsified disk.img geometry on the
lane doc (F-W25FS-REV-2, nn), the falsified 'merged-tip'
provenance label on the grafted loader clause
(F-W25FS-REV-3, nn), and the unqualified foreign-census
sweep on the sidecar (F-W25FS-REV-4, nn). The fifth
(F-W25FS-REV-5, nn) is the integrator-owned merge-cascade
miss; it was healed at the review's own merge `b7ff9f4ed`
(the mremap pin's arm-site literals re-derived to the
post-union sites, the w10 pin's TRACK-U census re-counted
984 -> 990) and is verified green at base. The frozen
`defect_*_w25fs_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs` assert the
corrected states; this lane's fixes flip the four lane-side
pins green, and the lane's own pins re-derive each healed
state independently (live carrier re-scan, a live re-run of
the pack script with the produced member's MBR fields
decoded, the loader's live armed literal extraction, and the
sidecar sweep window scanned for the named exceptions).

Scope: the declared record surfaces only. Zero kernel/src,
shared, libveridian, vmm_smoke, pm, or tools bytes; the
`init` delta is exactly the stage_span mega-line at
init/src/loader.rs:2804 in place (the falsified provenance
label broken + the corr heal clause appended to the chain
END, +0 lines); the lane doc delta is exactly the falsified
pack-geometry literals re-stated; the impl sidecar delta is
exactly the fabricated census offsets re-paired + the sweep
claim scoped and the exceptions named; the rev pin, impl
pin, carrier pair, rev sidecar, and both
`kernel/logs/{w25,rev-w25}-syncfs/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-syncfs)`; the TRACK-U
delta is exactly the `| corr-w25-syncfs |` END row; the
lib.rs delta is add-only admits (sorted MODS insert +
pair-adjacent ROWS insert + END decl); the .gitignore delta
is add-only.

## Finding -> fix map

- **F-W25FS-REV-1 (nn)** -- the sidecar's ambient-census
  block paired each foreign `done:` row with offsets seven
  lines early (:117620/:117621/:117622, the w15 blk / w22
  b2 staging / w22 img wb rows); the quoted census values
  were verbatim. CLOSED: the block re-pairs w22 :117627
  (`img=1 sectors=2176 b2_in=40 b2_rsec=2058`), w25 :117628
  (`img=1 out=6 wsec=12 flush=7 wb=4`), w14 blk :117629
  (`en=1 vprog=2 dec=22,0,0,0`) -- each offset re-derived
  live against the committed carrier by the corr pin
  (`corr_rev1_census_offsets_real` scans the log, finds
  each census row, and asserts the sidecar pairing string
  `:{off} <mark>` exists), and a
  `(heal corr-w25-syncfs, F-W25FS-REV-1: ...)` annotation
  records what was wrong.
- **F-W25FS-REV-2 (nn)** -- the lane doc claimed `disk.img`
  is "1 MiB, 2048 sectors" with the partition "length 1920
  sectors" and the fs on "sectors 128..2047" -- every clause
  off: the 1 MiB figure is the inner fs.img member, the
  packed image is 1,114,112 B = 2,176 sectors, the MBR
  type-0x83 partition is LBA 128 length 2048 sectors, and
  the fs spans sectors 128..2175 (the kernel's own wire
  `pz=2048` already agreed). CLOSED: the doc states the true
  geometry, and `corr_rev2_disk_geometry_true` re-derives it
  live -- it re-runs `tools/linux-guest/
  pack-w25-syncfs-initramfs.sh` on this box, extracts the
  produced `disk.img` member out of the emitted newc cpio,
  and decodes the MBR fields from the image bytes
  (0x55AA signature, type 0x83 at img[450], LBA u32 @454 =
  128, length u32 @458 = 2048, last sector 2175, total
  2,176 sectors) -- the script's own bytes, not the doc's
  prose, are the oracle.
- **F-W25FS-REV-3 (nn)** -- the grafted loader clause
  recorded the union ELF sha `e3124bdd..` under falsified
  'merged-tip'/'on this merged tree' labels; the sha is
  byte-exact the LANE-TIP `9d858e44c` build (167 PT_LOAD
  pages (140+16+11) = demand 184, rebuilt live by the
  review), while the true merged-tip `df29843dd` rebuild is
  169 PT_LOAD pages (142+16+11) = demand 186, sha
  `dc9e2373..` -- which the adjacent integrator clause
  already recorded honestly. CLOSED: the falsified
  contiguous `merged-tip ELF sha256 e3124bdd..` literal is
  broken in place (the sha retained verbatim, relabeled
  `lane-tip ELF sha256`), the mislabel is disclosed
  inline, and a `Re-aim (corr-w25-syncfs, F-W25FS-REV-3
  heal)` clause at the mega-line END records the closure --
  unlike F-W25FA-REV-1 no re-arm was owed, since the armed
  band already covered the true demand (4074 = 3888 + 186).
  `corr_rev3_clause_provenance_honest` asserts the broken
  literal, the relabel, the heal clause's same-line seat,
  and extracts the live `limit:` literal proving
  `3888 + 184 <= live` and `3888 + 186 <= live`.
- **F-W25FS-REV-4 (nn)** -- the sweep claimed "The
  siblings' persona census rows stay all-zero post-check"
  while the same run's wire carried w25gr's
  getrandom-queue counters (:117698 `rqf=2 rqb=128 rqq=2`),
  w25rtc's device-ambient counters (:117659 `idx=32
  drd=30 dwr=2 uip=6 bcd=19 sts=5`), w25mf's u64::MAX
  never-staged sentinels (:117663), and the w25fp/w25fm
  `img=1`/`stq=250`/`stq=66` staged-stream nonzeros
  (:117664/:117665). CLOSED: the claim is scoped to the
  mark-driven persona counters and the sweep names every
  exception with its offset, inside the defect pin's
  2600-char window;
  `corr_rev4_sweep_names_exceptions` re-anchors each
  falsifier live on the carrier and asserts the window
  names it with its derived offset.
- **F-W25FS-REV-5 (nn)** -- integrator-owned; healed at the
  review's merge `b7ff9f4ed` (the mremap pin's w25mr
  arm-site literals re-derived to the post-union sites;
  the w10 pin's TRACK-U census arm re-counted 984 -> 990).
  CLOSED at base, verified by
  `corr_rev5_integrator_healed_at_base` (live-derives the
  w25mr sites + asserts the w10 arm equals the base
  ledger's `|` row count). Disclosed: this lane's own +1
  END row re-arms the live census to 991 at head -- the
  same END-row cascade class, re-healed by the integrator
  at this lane's merge.

## Verification

- Own module: `r_corr_w25_syncfs::tests::*` -- 8 pins, all
  green at head (per-finding healed-state re-derivations +
  defect pins/finding ids verbatim + addendum CLOSED == 5 +
  scope guard + bookkeeping).
- Paired suite base-vs-head
  (`kernel/logs/corr-w25-syncfs/`): the four lane-side
  `defect_*_w25fs_rev*` pins FAILED at base -> ok at head;
  the only head-only reds are the sanctioned
  integrator-owned classes (frozen sibling scopes reading
  this lane's committed bytes, the END-row census cascades
  this lane's own +1 row re-arms, and the stale literal
  arms), named verbatim in
  `kernel/logs/solo-integration/corr-w25-syncfs.cmd.txt`.
- `bash tools/check-abi-freeze.sh`: PASS (record surfaces
  + a comment-chain clause edit carry no ABI bytes; the
  loader line count is unchanged, +0).
- `rustfmt --edition 2021` on the pin file; US-ASCII clean
  on every authored/appended surface.
