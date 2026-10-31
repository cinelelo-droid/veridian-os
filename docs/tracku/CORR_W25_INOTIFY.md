# CORR-W25 INOTIFY -- corrective leg

Lane `corr-w25-inotify` (`corr/w25-inotify` branched off the
rev-w25-inotify head `51be454b1` fused to
`origin/wave1/integration` tip `570195f5d` -- that tip is
the review's own merge) closing the four findings of the
hostile review `rev-w25-inotify`
(`docs/reviews/REVIEW-W25-INOTIFY.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file's
`defect_*` assertions and zero edits to the review doc's
findings (append-only corrective addendum). Zero
`kernel/src`/`shared`/`libveridian`/`init`/`vmm_smoke`
bytes; the `tools` delta is exactly the pack script's
determinism fix.

No carrier re-emit is owed: the persona is byte-untouched
(the fix is pack-side plus record surfaces only), the
rebuilt init ELF is byte-identical to the reviewed run's
(`cdd66425915ad37d5b63d4e30faebb75f1316e7b1305e409c9eb356440
357b4e`), and the committed `kernel/logs/w25-inotify/
carrier-release.host-smp1-m768.log` stays the runtime
evidence for the unchanged wire.

## Finding -> fix map

**F-W25IN-REV-1 (m) -- the "byte-deterministic disk.img"
claim was disproven.** `E2FSPROGS_FAKE_TIME=0` is the falsy
form (mke2fs stamped wall-clock inode times) and mke2fs
randomized the superblock's 16-byte `s_hash_seed` field
(sb+0xEC, offset 1260 in this -b 1024 image) on every run
-- two same-box repacks differed in 30 bytes. CLOSED: the
mke2fs logical line now runs `E2FSPROGS_FAKE_TIME=1`
(pinned nonzero epoch) chained to `dd if=/dev/zero
of="$fs_img" bs=1 seek=1260 count=16 conv=notrunc` inside
the same backslash-joined invocation, and every claiming
surface (pack comment, lane doc, impl sidecar, TRACK-U
impl row) names the corrected mechanism under the
unchanged byte-deterministic claim. Re-derived live:
`corr_rev1_diskimg_now_deterministic` extracts the pack's
own mke2fs line with the defect pin's own extractor, runs
it twice, and compares bytes -- identical (fs.img sha256
`90d5a79e6f1b6914f5681956a72c2907698e5d964f7bd794a78ad1197a
bc20de`; the repacked initramfs is stable at
`a4ca2034c1d0c2838c0e48918d55df269c3defa397666905aceaf45d7e
630eb1`, now recorded on the impl sidecar). The recorded
`=0` literal stays in the pack comment as defect
provenance (the pin's re-anchor asserts it).

**F-W25IN-REV-2 (n) -- the impl sidecar's invocation named
`--timeout 3600`; the run record says `timeout_s=300`.**
CLOSED: `kernel/logs/solo-integration/w25-inotify.cmd.txt`
now names the recorded flag `--timeout 300`.
`corr_rev2_invocation_names_timeout_300` pins the run
record and the invocation agreeing.

**F-W25IN-REV-3 (n) -- the exclusion record under-counted
the guards and named init abort-capable.** Six `!<st>
fail` guards sit at both `w25in` census scan sites
(init/pw/mnt/mkd/ino/adw) over the five real fail marks;
there is no `w25in init fail` mark, so the init guard is
dead code. CLOSED: the lane doc, the impl sidecar, and
the TRACK-U impl row each state the real set -- six
exclusion sites guarding five real fail marks.
`corr_rev3_six_sites_five_marks` re-derives the six guards
at both arms, the five persona mark sites, and all three
record surfaces.

**F-W25IN-REV-4 (n) -- "drained and verified" plus the
`{wd, mask, cookie, len, name}` enumeration overstated the
drain.** `ev->wd` is never read, `len` only bounds the
name copy, the cookie is gated only on the mov pair, and
the mod/att names print ungated. CLOSED on the doc-scope
path -- the persona is byte-untouched (the committed
carrier stays the reviewed run's own evidence) and every
claiming surface scopes the derivation to the gated
fields: the mask gates every stage, names gate
cre/mov/del, the cookie gates the mov pair, wd/len ride
the wire unbound. `corr_rev4_records_scope_gated_fields`
re-derives the stride re-anchor plus the doc's two sites,
the sidecar's `all` gloss, and the impl row.

## Discipline kept

- Zero edits to `r_rev_w25_inotify.rs`'s `defect_*`
  assertions -- and no re-aims at all: no pinned literal
  outside the declared surfaces moved.
- Zero edits to `docs/reviews/REVIEW-W25-INOTIFY.md`'s
  findings -- closure lands as the append-only `##
  Corrective addendum (corr-w25-inotify)` at file end.
- Zero `kernel/src`/`shared`/`libveridian`/`init`/
  `vmm_smoke` bytes; the `tools` delta is exactly the pack
  script.
- US-ASCII on every authored/corrected file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=
  <wt> cargo test --manifest-path <wt>/kernel/tests/
  r01a-host/Cargo.toml --lib` -- paired base-vs-head
  FAILED-set comm; verbatim logs + sorted failed lists in
  `kernel/logs/corr-w25-inotify/{base,head}-suite.log` +
  `{base,head}-failed.txt`.
- `bash tools/check-abi-freeze.sh` -- verbatim tail in
  `kernel/logs/corr-w25-inotify/abi-freeze.log`.
- Persona: the pack script run twice end-to-end -- fs.img
  and the initramfs byte-identical across repacks
  (pack-determinism.log).
- `rustfmt --edition 2021` on `r_corr_w25_inotify.rs`;
  US-ASCII scan on authored files.
