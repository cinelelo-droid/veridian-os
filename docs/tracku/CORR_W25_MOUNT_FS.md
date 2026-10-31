# CORR-W25 MOUNT-FS -- corrective leg

Lane `corr-w25-mount-fs` (corr/w25-mount-fs off
origin/wave1/integration @d7777a35a, the tip carrying the
review's merge) closing the four findings of the hostile
review `rev-w25-mount-fs`
(`docs/reviews/REVIEW-W25-MOUNT-FS.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file's
`defect_*` assertions and zero edits to the review doc's
findings (append-only corrective addendum). Zero
`kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`
bytes; the `tools` delta is exactly the measured mnt mark
in `tools/linux-guest/src/w25-mount-init.c` plus the
bitmap corrections in
`tools/linux-guest/pack-w25-mount-initramfs.sh`; the
record corrections land on the impl sidecar
`kernel/logs/solo-integration/w25-mount-fs.cmd.txt`.

Unlike the udp lane, no carrier re-emission is owed -- and
none is possible: the green pins re-anchor the frozen
carrier's sha256
(`57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee`)
and 109,894-line count verbatim, so the committed carrier
stays the runtime evidence of the run that happened. The
F-REV-3/F-REV-4 fixes change the emitters, not the
committed artifact: on a correct run the persona's
corrected mark prints byte-identical text to the frozen
carrier's `w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1`, and
the pack writer's corrected image is what any future
emission would produce.

## No pin-shape caveat (read first)

Every re-anchor in the four `defect_*` pins is satisfiable,
so this lane owes no caveat class: REV-1 re-anchors on
`SECOND PASS` + `paired comm diff vs base f0a51649e` +
`head (lane, committed)` -- all present in the corrected
block; REV-2's FIXED assert is a negation
(`!side.contains(":109897")`) while its re-anchors
(`109_894` lines + `exiting; teardown via
SYS_PROCESS_EXIT` last) are positive facts the correction
preserves; REV-3's re-anchors are the mnt/mtab mark sites
and the frozen carrier's mark text, all preserved by the
measured emit; REV-4's FIXED assert is a disjunction
(`disclosed || emitted`) the emitted path satisfies
cleanly. All four pins flip green by real change;
`corr_rev{1,2,3,4}_*` re-derive each closure off the
committed surfaces.

## Finding -> fix map

**F-W25MF-REV-1 (m) -- the SECOND PASS paired-diff claim
never reconciled with its own totals.** The impl
sidecar's SECOND PASS claimed `0 healed; 85 newly-red`
beside recorded totals whose implied fail-set delta was
24 (head `9,858 pass / 685 fail` vs base
`9,875 pass / 661 fail` -- a claim of that shape needs
`newly - healed == head_f - base_f == 24`), so the
committed evidence could not self-derive. CLOSED in
`kernel/logs/solo-integration/w25-mount-fs.cmd.txt`: the
run was re-derived at the surviving commits `9fa35faaf`
(the pre-squash `45db51738` content -- identical
10,562-test inventory, the lane's squash-merge
`a2d6a852d` does not reproduce the recorded post-rev
window) vs `f0a51649e`: the block now records head
`9,876 pass / 667 fail`, base `9,874 pass / 662 fail`,
`0 healed; 5 newly-red` -- and `5 - 0 == 667 - 662`, so
the record self-derives arithmetically off its own
numbers. The five head-only names are named in the block
(the two expected-red classes: rev pins diffing
`HEAD`/`merge-base` surfaces, plus post-impl-window
lane-growth drift) and the sorted failed-name lists of
both re-derived runs are committed at
`kernel/logs/corr-w25-mount-fs/rev1-repro-{base,head}-failed.txt`.
Every recorded figure (`9,858/685`, `9,875/661`,
`0 healed; 85 newly-red`, the required-24 derivation)
survives verbatim inside labeled-correction notes so the
provenance of the correction is itself auditable. The
base-pass block is corrected in place to `9,874/662` +
`finished in 98.41s` with the recorded `9,875/661` kept
in a labeled note; the dirty-pass block keeps its
recorded text with a note naming the same
non-self-deriving shape. Re-derived in
`corr_rev1_sidecar_pairdiff_reconciles` (the arithmetic
re-parsed off the corrected block, the diffed commits
named, the head-only set recomputed off the committed
lists, the labeled provenance verified).

**F-W25MF-REV-2 (n) -- the GOAL EVIDENCE cited the
teardown mark at the wrong line.** The sidecar cited
`exiting; teardown via SYS_PROCESS_EXIT` at `:109897`;
the carrier's own last line is `:109894` (the file has
exactly 109,894 lines). CLOSED: the cite now names
`:109894`. Re-derived in
`corr_rev2_teardown_cite_true` (the stale cite absent,
the corrected cite re-read off the sidecar's own line,
the carrier's last line and 109,894-line count re-parsed
off the committed log -- not trusted from prose).

**F-W25MF-REV-3 (n) -- the `w25mf mnt` mark printed
call-argument literals among measured fields.** The
mark's `dev=vda1 fstype=ext4 ro=1` tuple was authored at
compile time: a mount that silently dropped MS_RDONLY or
registered a different fstype would print the same
string (the parallel `mtab` leg already proved
independence -- `hit=1` came off /proc/mounts while the
tuple froze). CLOSED in
`tools/linux-guest/src/w25-mount-init.c`: the persona
slurps `/proc/mounts` BEFORE the mark prints, locates
the kernel's own mount-table row for the
`/dev/vda1 /mnt ext4 ro` want-string, and emits
`dev=`/`fstype=`/`ro=` parsed off that matched row -- a
silent MS_RDONLY drop now prints `ro=0`, and the emit
only occurs when a real row exists to name. The emit
order keeps `w25mf mnt` before `w25mf mtab`; on a
correct run the printed text is byte-identical to the
frozen carrier's mark. Re-derived in
`corr_rev3_mnt_mark_measured` (the literal absent, the
slurp-precedes-mark ordering re-read, the row-token emit
sites verified, the frozen carrier's mark re-read
verbatim).

**F-W25MF-REV-4 (n) -- the hand-built image was not
fsck-clean, undisclosed.** The pack writer marked the
block bitmap's allocated set as bits 0..21 (blocks
0..21) while the `first_data_block=1` layout binds bit i
to block i+1 -- marking one block past the authored
frontier and misattributing the boot reserve -- and left
both bitmaps' out-of-range tail padding unset; mount
tolerates the shape but `e2fsck -fn` reports it, and no
surface disclosed the nit. CLOSED in
`tools/linux-guest/pack-w25-mount-initramfs.sh`: the
writer marks bits 0..20 (blocks 1..21; block 0 is the
boot reserve outside the bitmap but inside the used
total -- `USED_BLOCKS = 22` with the comment naming the
mapping) and sets both bitmaps' tail padding (blocks
past 960, inodes past 64), with `padding`/`reserve`/
`e2fsck` disclosure in the comments. `e2fsck -fn` on the
writer's image exits clean: `14/64 files, 22/960
blocks`. Re-derived in
`corr_rev4_image_fsck_clean` (the corrected loops
re-read, the used-set arithmetic recomputed off the
authored layout, the committed writer's own python body
re-run on a scratch dir and the produced image
e2fsck'd).

## Carrier + re-aim map

- `kernel/logs/w25-mount-fs/
  carrier-release.host-smp1-m768.log` -- NOT re-emitted:
  frozen verbatim by sha256
  `57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee`
  + 109,894 lines, re-anchored by the green pins. The
  REV-3/REV-4 fixes correct the emitters so any future
  emission is honest; the committed carrier stays the
  record of the run that happened (whose mnt mark the
  corrected emit reproduces byte-for-byte on a correct
  run).
- `kernel/logs/solo-integration/
  w25-mount-fs.cmd.txt` -- the SECOND PASS totals/claim/
  name lists corrected in place with labeled-correction
  provenance (REV-1); the GOAL EVIDENCE teardown cite
  corrected to `:109894` (REV-2); the dirty-pass block
  annotated.
- `tools/linux-guest/src/w25-mount-init.c` -- the mnt
  mark's tuple is measured off the kernel's own
  /proc/mounts row (REV-3): `mf_ln_span` helper, slurp
  moved before the emit, row token parse, `/dev/`
  prefix strip, ro derived from the flags token.
- `tools/linux-guest/pack-w25-mount-initramfs.sh` --
  the bitmap writer's frontier + tail padding corrected
  (REV-4), `USED_BLOCKS` comment names the bit mapping.
- `kernel/tests/r01a-host/src/
  r_corr_w25_mount_fs.rs` -- new corr pin: the four
  per-finding re-derivations + `corr_defect_pins_verbatim`
  + `corr_scope_zero_production_bytes` +
  `corr_bookkeeping`; 7 tests.
- `kernel/tests/r01a-host/src/lib.rs` -- sorted MODS
  insert after `r_corr_w25_fork_exec`, sorted ROWS
  insert after `| corr-w25-fork-exec |`, and the END
  decl `pub mod r_corr_w25_mount_fs;` with the lane
  comment block.
- `TRACK-U-NATIVE-USERLAND.md` -- the `|
  corr-w25-mount-fs |` row at END.
- `docs/reviews/REVIEW-W25-MOUNT-FS.md` -- findings
  untouched; the append-only `## Corrective addendum
  (corr-w25-mount-fs)` closes all four rows CLOSED with
  the defect-pin paragraph.
- `.gitignore` -- `!kernel/logs/corr-w25-mount-fs/**`
  negations for the gate logs + repro lists.

## Discipline kept

- Zero `kernel/src`/`shared`/`libveridian`/`init`/
  `vmm_smoke` bytes; `tools` delta is exactly
  `w25-mount-init.c` + `pack-w25-mount-initramfs.sh`.
- Zero edits to `defect_*` assertions or the review
  doc's findings; the addendum is append-only and
  marked; the frozen review pin file and the impl pin
  file are zero-diff vs base.
- The corrected mnt mark prints byte-identical text to
  the frozen carrier's on a correct run -- the change
  is that the fields are measured, not authored.
- Re-aims are provenance-tagged (`Re-aim
  (corr-w25-mount-fs): ...`), never weaken.
- Recorded sidecar figures survive only inside labeled
  correction provenance.
- Sibling pins that trip on this lane's own appends or
  on stale census/arm literals elsewhere
  (`r_rev_w25_mount_fs::tests::review_bookkeeping`'s
  frozen `=> 5_183` arm vs the live `=> 5_206` cell --
  an integrator-owned drift red at this lane's base
  too) are classified EXPECTED-RED in the sidecar,
  never chased.
- US-ASCII throughout.

## Gates

- Paired pin suite base (`d7777a35a` detached worktree)
  vs head: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib`, sorted
  FAILED-name comm diff -- the defect flips and any new
  reds are classified.
- `bash tools/check-abi-freeze.sh` -- real exit code
  recorded.
- `gcc -fsyntax-only -nostdlib -ffreestanding
  -fno-stack-protector -fno-pie -no-pie -Os -Wall
  -Wextra` on `tools/linux-guest/src/w25-mount-init.c`
  -- clean.
- Pack writer re-run + `e2fsck -fn` on the produced
  image -- clean, `14/64 files, 22/960 blocks`.
- `rustfmt --edition 2021` on the touched .rs files.
- Verbatim tails + EXPECTED-RED in
  `kernel/logs/solo-integration/corr-w25-mount-fs.cmd.txt`;
  gate logs under `kernel/logs/corr-w25-mount-fs/`.
