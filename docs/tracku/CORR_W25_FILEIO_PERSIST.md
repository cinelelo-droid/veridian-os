# CORR-W25 FILEIO-PERSIST -- corrective leg

Lane `corr-w25-fileio-persist` (corr/w25-fileio-persist off
`origin/wave1/integration` @2382535c6, the tip carrying the
review's merge) closing all seven findings of the hostile
review `rev-w25-fileio-persist`
(`docs/reviews/REVIEW-W25-FILEIO-PERSIST.md`, verdict REVISE
-- 1c/0M/0m/6n). Zero edits to the review pin file's
`defect_*` assertions and zero edits to the review doc's
findings (append-only `## Corrective addendum
(corr-w25-fileio-persist)`). Zero `kernel/src`/`shared`/
`libveridian`/`init`/`vmm_smoke` bytes; the only `tools`
delta is the pack script's header-comment correction; the
`kernel/logs/w25-fileio-persist/` delta is one deletion (the
byte-identical duplicate). Every fix is record-side, so no
emitted bytes changed and no carrier re-emit was required --
the canonical carrier keeps sha256
`b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12`,
1,144,990 lines.

## F-1: the integrator heal, and what this lane added

`defect_C_w25fp_rev1_stage_span_band` was already green at
the corr base: inside the review merge `2382535c6`, the
integrator re-aimed `init/src/loader.rs:2751` to
`limit: 4028` -- band 3888..4028, width 140 covering the
FEATURED union demand -- with the provenance comment naming
the featured re-measure verbatim (123 PT_LOAD = 99+13+11 +
16 stack + DDENV = 140). What remained for this lane is the
record side the review flagged: the impl sidecar's
"95+13+11" union split and the TRACK-U row's
featureless-only band claim are rewritten to name both
measures (featureless 119 PT_LOAD = 96+13+10 = demand 136;
featured 123 PT_LOAD = 99+13+11 = demand 140) and the heal
(4025 -> 4028). No defect pin here is red-by-shape: every
FIXED assert is satisfiable and all seven flip green by
real change.

## Finding -> fix map

**F-W25FP-REV-1 (C) -- the stage_span band measured the
featureless artifact.** The merge's union re-aim counted 119
PT_LOAD (96+13+10, demand 136) on the FEATURELESS ELF, but
the recorded invocation `VMM_SMOKE_FEATURES=w22-virtio-console`
ships the featured member (123 PT_LOAD, demand 140), and the
carrier's own hvc0 traffic proves it. CLOSED: kernel truth
healed by the integrator (`limit: 4028`, provenance
verbatim); record side corrected in
`kernel/logs/solo-integration/w25-fileio-persist.cmd.txt`
and the TRACK-U impl row. Re-derived in
`corr_rev1_stage_span_featured_band` (band re-parsed at
limit-base >= 140, the featured-measure provenance named,
both record surfaces honest).

**F-W25FP-REV-2 (n) -- stale `+ umount` on two authored
surfaces.** The shipped gen-0 script runs `echo > f` +
`sync` and nothing more (the leg comment itself: "no umount
rides the path"); the impl pin header claimed `` `sync` +
`umount` `` and the lib.rs END comment claimed "umount
through VFS". CLOSED: the header drops the umount step (and
names the real mount chain, see F-6) and the END comment
reads "+ sync through VFS -> ext2 -> bio -> virtio_blk".
Re-derived in `corr_rev2_umount_dropped` (the shipped
script block re-anchored umount-free, both surfaces clean).

**F-W25FP-REV-3 (n) -- field-collapsed "verbatim"
landmarks.** The doc quoted `commit=3 gen=3` and `commit
n=1 gen=1`, strings the carrier never carries -- the real
lines interpose `defer=2 refused=0` / `@exits=58907`.
CLOSED: the doc quotes verbatim -- `w17r done: reqs=3
kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3
pending=0 script=90/90` (:1144968) and `w17r reset commit
n=1 @exits=58907 gen=1` (:333665-333666); the impl sidecar
quotes the same verbatim line both places it cited the
collapsed form. Re-derived in `corr_rev3_verbatim_landmarks`.

**F-W25FP-REV-4 (n) -- payload arithmetic 4,088 vs the
committed 4,084.** Doc, TRACK-U and the pack script claimed
3,545 kernel + 543 archive = 4,088; the loader's own print
says `payload window staged: 4084 pages` (:12432) with the
kernel member at 3,540 pages verbatim (:12709 `pages=3540`,
:12722 `snap=3540p`). CLOSED: every authored surface names
3,540 + 544 = 4,084 (pack script comment, lane doc,
TRACK-U row, impl sidecar). Re-derived in
`corr_rev4_payload_arith` (the loader print re-read from
the carrier, the stale figure absent everywhere).

**F-W25FP-REV-5 (n) -- the TRACK-U impl row's five
misquotes.** `/mnt.data` x2 (real `/mnt/data`), `3888..4023`
attributed to the 135-denial (its verbatim bound is
3888..4022; 4023 was the 136-denial's), `limit: 4023 ->
4024` (lane diff 4022 -> 4024, merge diff 4027 -> 4024),
`95+13+11` for the union (real: 96+13+10 featureless /
99+13+11 featured), and "all `w22-virtio-console`-gated"
(only the hvc0 door machinery + sink fold are cfg-gated --
the w25fp needle const, `w25fp_find` scans, tally fields
and census print compile unconditionally). CLOSED: the row
carries the verbatim values and the honest gate split;
note the 136-denial is described as `demand 136` without
quoting its bound -- the pin forbids `3888..4023` on the
row unconditionally, so the verbatim 136 figure cannot ride
it. Re-derived in `corr_rev5_tracku_row_verbatim` (the
cfg-gate block re-anchored verbatim, every misquote absent,
every verbatim figure present).

**F-W25FP-REV-6 (n) -- `mount -t ext2` presented as the
bound mount.** The shipped chain is `mount -t ext2
/dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data ||
mount /dev/vda1 /mnt/data`, `mnt-rc=0` does not name the
arm that bound, and the sibling-resolved .config records
`# CONFIG_EXT2_FS is not set` -- `-t ext2` could bind at
most via the ext4 driver's EXT4_USE_FOR_EXT2 fallback.
CLOSED: the chain and the non-attribution are named in the
lane doc, the impl pin header, the TRACK-U row, and the
impl sidecar. Re-derived in `corr_rev6_mount_chain_named`
(the verbatim chain re-read from `linux_leg.rs`).

**F-W25FP-REV-7 (n) -- the byte-identical duplicate
evidence log.** `carrier-release.host-smp1-m768.
bksec172-probe-dropped-variants.log` was `cmp`-clean
byte-identical to `carrier-debug-packed-v2.log` (sha256
`91c122e3aa3b57f0cbd5a74c6e6a3910e34d56c28e18269d1b80b9fe1f36e374`,
75,815,193 B) yet listed as a separate evidence record.
CLOSED: the duplicate is deleted; the one surviving byte
stream is `carrier-debug-packed-v2.log`, and every surface
that still cites the removed name (lane doc, TRACK-U row,
impl sidecar) calls it a byte-identical alias of that path.
Re-derived in `corr_rev7_dup_log_deduped`.

## Defect pin status

| pin | at base | at head |
| --- | --- | --- |
| `defect_C_w25fp_rev1_stage_span_band` | GREEN (integrator heal) | GREEN |
| `defect_n_w25fp_rev2_umount_claim` | red | GREEN |
| `defect_n_w25fp_rev3_verbatim_quotes` | red | GREEN |
| `defect_n_w25fp_rev4_payload_arith` | red | GREEN |
| `defect_n_w25fp_rev5_tracku_row` | red | GREEN |
| `defect_n_w25fp_rev6_mount_arm` | red | GREEN |
| `defect_n_w25fp_rev7_dup_log` | red | GREEN |

## Gates

`cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<worktree> cargo test --manifest-path
<worktree>/kernel/tests/r01a-host/Cargo.toml --lib` --
paired base/head: 683 -> 688 failed, and the FAILED diff is
exactly -6 (the defect_n flips) / +11 (sibling
production-scope flat-check pins tripping on the mandated
`tools/` pack-script comment fix and the corr doc itself;
classified EXPECTED-RED). Full logs + sorted FAILED lists
under `kernel/logs/corr-w25-fileio-persist/`;
`bash tools/check-abi-freeze.sh` real exit PASS; rustfmt on
the pin file; US-ASCII on every authored surface. Full
EXPECTED-RED classification lives in
`kernel/logs/solo-integration/corr-w25-fileio-persist.cmd.txt`.
No `vmm_smoke` check needed -- the leg file is untouched.
