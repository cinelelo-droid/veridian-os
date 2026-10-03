# REVIEW: w22-blk-persist (hostile independent review)

Lane: `rev-w22-blk-persist` (branch `rev/w22-blk-persist`)
Subject: `feat/w22-blk-persist`, merged at
`wave1/integration` tip `ac2f5f631` (impl head `7e4075704`
over merge-base `90844a1de`; reviewed on the merged tree --
the tip carries the impl's bytes and the verdict binds them).
Docs under review: `docs/tracku/W22_BLK_PERSIST.md`, the
`| w22-blk-persist |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w22-blk-persist.cmd.txt`, pin
file `kernel/tests/r01a-host/src/r_w22_blk_persist.rs`, the
`vmm_smoke/src/linux_leg.rs` hunks, the `init/src/loader.rs`
stage_span re-aim, the `tools/linux-guest/` additions, the
`.gitignore` negation and lib.rs admits, and PR #302's body.
Canonical artifact under review (re-derived verbatim):
`kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log`
-- 132,046 lines, sha256
`21bae954e3a299157c448f7898b43bf5934b7d62b39e348892e69fcac4d83b04`
(matches the sidecar's pinned digest).
Scope: read-only on production and lane files; every claim
re-derived independently from source and committed
artifacts. Evidence slices verbatim in
`kernel/logs/rev-w22-blk-persist/evidence-slices.log`.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 4 notes

Every load-bearing mechanical claim re-derives. The
virtio_blk host-image backing is real: `w22_newc_find`
scans the staged initrd member's newc archive through the
flat window, copies the 1 MiB `disk.img` into W11_DISK_VA
private frames before first entry (`w22 img staged
bytes=1048576 sectors=2048 off=0xff1e4` :12539), and the
cfg capacity/serial become the image's real 2048 sectors /
`veridian-w22-blkimg` (`w11 disk committed sectors=2048`
:12540). Boot-1 guest work is real (`W22PRST` pwrite +
`W22GEN` attempt-ledger pwrite + REQ_FLUSH fsync +
`match=1` + `cf9 ioperm` + the armed 0xCF9 reset door).
The vm_reset commit provably spares the private disk frames
(restages only the five authored GPAs + `zero_runs`), the
boot-2 kernel climbs to `stage=console`, and the teardown
diffs the live backing against the e820-pinned pristine
member copy: `w22 img delta_sectors=9 dumped=9` with nine
verbatim `w22 img wb sec=` dumps that the host tool applies
cleanly onto the deterministic image -- `persist=1`
host-side. The PARTIAL verdict is honestly declared and the
doc names the persistence "backing-side" everywhere it
matters; the named bound (boot-2 dies at `w4 ept repeat
bound gpa=0x1000000c` :132000 under a `No irq handler for
0.48` storm; `w22 b2 in=0`) is real. Charged: two minor
ledger/narrative falsehoods (the TRACK-U row's fabricated
`w22 b2 in=3 rsec=17` census + `persist=1`-as-achieved
framing, and the "zero in boot 1" premise for the irq-storm
attribution that the committed log itself falsifies) plus
four notes. Nothing charged touches the proven bound.

## Verified claims (independent re-derivation)

### C-1 Image backing is real -- the newc member loads into private frames -- SOUND

`tools/linux-guest/pack-blkpersist-initramfs.sh` generates
the image deterministically in-script: 1 MiB zeros +
`0x55AA` at 510..511 + `VERIDIAN-W22-BLKIMG` at 512,
packed as the `disk.img` newc member beside `init`.
Regenerating the image on this box reproduces the pinned
sha256 `8876963b7849486ebeef1f98e0715048f21454de01633971e4d7a0bd0ce2d2b7`.
`w22_newc_find` (linux_leg.rs:3428) is a defensive 070701
parser (namesz field 11, filesz field 6, name at off+110,
data `& !3`-aligned, `TRAILER!!!` -> None). The staging
site (:6274-6289) runs the scan through the flat-window
slice of the staged initrd member and copies
`min(img_len, W11_DISK_FRAMES*0x200000) & !511` bytes into
the fresh W11_DISK_VA private frames -- BEFORE first entry,
so the guest's first blk access sees image bytes, not the
scratch tag. `w22_img_ref_va = initrd_va + img_off` keeps
the member copy as the pristine reference for the teardown
diff (the initrd span is e820-reserved by
`w17r_reserve_payload`, initrd_gpa..initrd_end_gpa, so the
guest never recycles it -- verified in the e820 `put(3,
...)` arm). cfg/serial: `w11_sectors = w22_img_len/512`
when staged (2048) else `W11_DISK_SECTORS`; serial
`veridian-w22-blkimg` vs `veridian-w11-scratch`; the
static-slot `W11_BLK_CFG` is rewritten once before bind.

### C-2 Fallback ordering correct -- absent member is byte-identical scratch -- SOUND

The scan lives INSIDE `if w11_disk_ok { ... }` before the
`else` arm that writes the `0x55AA` + `VERIDIAN-W11-PTVBLK`
scratch provenance -- the impl pin's ordering assertion
(`disk_ok < scan < tag`) holds at source. Absent the
member (or a zero-length flat window) the scratch path is
byte-identical to w21's, and `w22 img absent (scratch
backing)` prints. One degenerate edge noted (hunt notes):
a 0-byte `disk.img` member takes the `Some` arm, prints
`staged bytes=0`, then presents scratch capacity/serial
with frames that never got the scratch tag -- trivia, no
lane built that shape.

### C-3 Guest init is real guest work -- SOUND

`tools/linux-guest/src/w22-blk-init.c` is a static `/init`:
mounts (`mounts=0` :50421), sysfs driver bind (`pci2
driver=virtio-pci` :52004), `/sys/block` roster to
`blk=vda` (:61694), `vda dev=253:0 size=2048 ro=0` (:64675
-- the image's real capacity, not the scratch 16384),
`/disk.img` pristine ref read (`img size=1048576
first=0000000000000000` :66972), `open od=1` (:68207),
`cap bytes=1048576 blksz=512` (:69931), the attempt-ledger
pread `att sec=24 ... att=0` (:72265), baseline `pre
sec=16 ... first=0000000000000000` (:74613), the writes
`wr sec=16 rc=4096` (:76485) + `wratt sec=24 rc=512`
(:78216), `fsync rc=0` (:79718), the re-read `rd sec=16
... first=5732325052535447` (:82044 -- decodes "W22PRST" +
position byte 0x47), `match=1` (:83173), `/sys` stat
(:88687), `boot=1 crash=req` (:90107), and the armed
`cf9 ioperm rc=0` (:91474). The door is `ioperm` +
`outb(0x06, 0xCF9)` in the source -- NOT `reboot()`; the
in-boot `reboot(RB_AUTOBOOT)` call is commented out (the
source's stale header comment says otherwise; see F-1's
companion misattribution in the TRACK-U row).

### C-4 Cross-reset persistence is backing-side proven -- SOUND

The commit arm (linux_leg.rs:7231+) restages only the five
authored GPAs (ZPAGE/CMDLINE/GDT/ACPI/LAPIC_STUB via
`authored_fill` cases 0-4) and re-POSTs `con::zero_runs`
covering everything outside the authored band + kernel
member + staged initrd -- the W11_DISK_VA private frames
are in neither set, so their committed bytes persist like
card RAM. Log-verbatim: `w17r reset commit n=1 @exits=14728
gen=1` :91495, `w22 b1` census frozen inside the commit arm
:91496, `w19sb ram wiped=61480p` :91499, `w19sb member
restored=3539p` :91500, boot-2's own `Command line:` :95937
(carrying the lane's `reboot=t` append), `w19sb done ...
stage=console` :132039 -- the second boot climbs past
member-text/decomp-high/kernel-hi to console, the bound
stopping at `w4 ept repeat bound gpa=0x1000000c` :132000.
`w22 b1 out=2 wsec=9 flush=1 in=4 rsec=25 dsc=27 chains=7`
is arithmetically exact: svc chains at :43137 (partition
scan), :69959 (att), :72278 (pre), :74626+:76498 (the two
REQ_OUTs), :78260 (REQ_FLUSH), :79731 (read-back) -- 4+4+
4+4+3 descs... in=4 out=2 flush=1 matches the census.

### C-5 Write-back channel applies all 9 sectors -- persist=1 host-side -- SOUND

`tools/linux-guest/blk-image-writeback.py` parses
`w22 img wb sec=0xNN <1024-hex>` lines off the log and
writes each 512-byte sector into the authored image at
`sec*512`. Re-run on this box against the committed log +
regenerated pristine image: `9 sectors patched` for
0x10..0x18, applied sha256
`5b20a0c55696b981421bfc9bec28a9ec718759d89551e1cf3b56dc52663bf3ea`,
window first8 `5732325052535447` = "W22PRST"+0x47 ->
`persist=1` host-side, ledger first8 `57323247454e0100`
= "W22GEN" + u32 gen=1. The `wb` dump count in the
committed log is exactly 9 (:132014-132022) under the
`wb_lines < 16` cap; `delta_sectors=9 dumped=9` :132023
and `w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9
b1_flush=1 b2_in=0 b2_rsec=0` :132024 are verbatim.
Honest naming holds: the census dump IS the write-back
channel (the VMM has no host-fs channel), and the doc/sidecar
say so.

### C-6 PARTIAL verdict + bound naming are honest in the doc/sidecar/PR -- SOUND

The doc declares PARTIAL, names the persistence
"backing-side" throughout, lists boot-2's `persist=1` read
under "What is NOT reached in the committed run" (:76-78),
and pins `w22 b2 in=0 rsec=0 dsc=0 chains=0` verbatim.
The sidecar's VERDICT block is identically bound-honest.
PR #302's body names the guest-side read as the bound and
`b2 in=0`. Zero `w22 blkinit boot=2`, `persist=`,
`imgdelta`, `w22 blkinit done` markers exist in the
committed log -- the bound is never papered over in the
runtime evidence. (The single overstated surface is the
TRACK-U row + lib.rs decl comment -- F-1.)

### C-7 W19SB_SNAP_FRAMES 5->8 is the real fix; sibling re-aims present but unmarked -- SOUND w/ note

`const W19SB_SNAP_FRAMES: u64 = 8;` at linux_leg.rs:144 (the
brief's "init/src/loader.rs" attribution is wrong -- the
constant lives in linux_leg.rs). The member snapshot now
covers 3540 pages (`w19sb member snap=3540p` :12534);
`member restored=3539p` :91500 (page 0 is the
cptr-unresolvable hole) and `w19sb done ... stage=console`
(:132039) vs the pre-fix `stage=member-text` bound. The two
sibling pins' literal re-aims (`= 5;` -> `= 8;` needle
strings in `r_w19_second_boot.rs`:116 and
`r_audit_merge21.rs`:309) exist but carry NO
`/* Re-aim (w22-blk-persist) */` marker comments (F-4);
the sidecar does disclose them under SIBLING-PIN RE-AIMS.

### C-8 Scope, loader re-aim, and union residual -- SOUND

Merge-range diff `90844a1de..7e4075704` touches
`vmm_smoke/src/linux_leg.rs`, `init/src/loader.rs`
(stage_span only), `tools/linux-guest/{src/w22-blk-init.c,
pack-blkpersist-initramfs.sh, blk-image-writeback.py}`,
`kernel/tests/r01a-host/src/{r_w22_blk_persist.rs,
r_w19_second_boot.rs, r_audit_merge21.rs, lib.rs}`,
`docs/tracku/W22_BLK_PERSIST.md`, `TRACK-U-NATIVE-USERLAND.md`,
`.gitignore`, and the log + sidecar -- ZERO `kernel/src/` or
`shared/` bytes. Loader re-aim: lane head set the stage_span
limit to 4003 with measured "demand 115 = 98 PT_LOAD + 16
stack + DDENV"; the merged tip carries the union 4008 with
the comment "demand 120 summed over merge-base". Re-measured
on the merged tip: PT_LOAD 99 pages (81+11+7) + 16 stack +
1 DDENV = 116 <= 120 -- the union number is honest-
conservative (page-granule absorption makes the naive sum
overestimate); not a defect. Gates re-run on the merged
tip: `cargo test --lib r_w22_blk_persist::` = 5/5 green
(9551 filtered); `bash tools/check-abi-freeze.sh` PASS;
`cargo check -p vmm_smoke --target x86_64-unknown-none`
clean; authored files US-ASCII.

## Findings

- **F-W22BP-REV-1 (m)** -- the `| w22-blk-persist |` TRACK-U
  row (:1106) + the lib.rs END decl comment present the
  unproven half as proven. The row asserts `w22 b2 in=3
  rsec=17` "(the second boot's REQ_INs incl. the persisted
  window read)" under the header "Census honestly:" -- the
  committed log's real census at :132013 is `w22 b2 in=0
  rsec=0 dsc=0 chains=0`, and the `boot=2`/`persist=`/
  `imgdelta`/`done` markers never print. The fabricated
  figure is exactly the would-be success count (att 1 +
  pre 8 + imgdelta 8 sectors = 17 over 3 REQ_INs): a
  projected census stated as observed in the durable ledger.
  The same row says `reboot(RB_AUTOBOOT)` "drives the guest
  kernel's own restart" -- the guest source never calls
  reboot(); the door is ioperm+outb(0xCF9) (the in-boot
  reboot call is commented out). The lib.rs END decl comment
  echoes "(persist=1)" as the second boot's re-read.
  The doc, sidecar and PR body are honest -- this is a
  durable-ledger falsehood, not a verdict-level one. Pin:
  `defect_m_w22bp_rev1_tracku_b2_census` asserts the row no
  longer carries the fabricated census tokens or the
  reboot()-as-committed claim, and the decl comment is
  bound-honest.

- **F-W22BP-REV-2 (m)** -- the "never/zero/absent in boot 1"
  premise for the irq-storm attribution is falsified by the
  committed log itself. Doc :96-99 "`No irq handler for
  0.48` -- never seen in boot 1"; sidecar CENSUS "No irq
  handler for 0.48 (x10, zero in boot 1)"; PR body "absent
  in boot 1". The committed log carries 8 boot-1 `0.48`
  hits at :26294..29304 (guest t=9.543757, before the
  :91495 commit) plus `0.64` at :24428 and `0.32` at :24829
  -- an identical unarmed-vector storm on a fresh,
  never-persisted transport. The "persisted virtio
  transports re-raise into an unarmed guest" mechanism is
  still plausible but loses its discriminating evidence --
  the storm is boot-generic, not persistence-specific.
  Pin: `defect_m_w22bp_rev2_noirq_boot1_storm` asserts the
  zero/absent/never claims are gone or corrected to the
  committed counts.

- **F-W22BP-REV-3 (n)** -- the scope enumerations omit two
  authored diffs: the `reboot=t` CMDLINE append
  (linux_leg.rs; both committed `Command line:` lines carry
  it -- :17057 boot-1, :95937 boot-2) and the
  `DOMAIN_STACK_BUDGET 8*4096 -> 16*4096` literal fix
  (the code comment says it fired under this lane's census
  growth). Neither the doc's scope footnote nor the
  sidecar's SCOPE/diff-shape block names them. Pin:
  `defect_n_w22bp_rev3_scope_undocumented_diffs` asserts
  the sidecar names both.

- **F-W22BP-REV-4 (n)** -- the sibling-pin re-aims are
  unmarked: `r_w19_second_boot.rs`:116 and
  `r_audit_merge21.rs`:309 carry bare `= 5;` -> `= 8;`
  needle swaps with no `/* Re-aim (w22-blk-persist): ... */`
  marker (lane convention; the sidecar's SIBLING-PIN RE-AIMS
  block discloses them but the files don't self-document).
  Pin: `defect_n_w22bp_rev4_sibling_reams_unmarked` asserts
  the markers present in both files.

- **F-W22BP-REV-5 (n)** -- the doc's census bullet calls
  `w22 b2 in=0` "(the bound -- no boot-2 blk activity)";
  the committed log carries `w11 svc err` at :91509 and the
  teardown census's `serr=1` (:132011) -- boot 2 DID issue
  a blk queue submission that errored at dispatch (before
  chain completion, consistent with a persisted-transport
  notify into an unarmed queue). The completed-chain census
  is accurate; the parenthetical overstates to zero
  activity. Pin: `defect_n_w22bp_rev5_b2_svcerr_elided`
  asserts the doc acknowledges the errored submission.

- **F-W22BP-REV-6 (n)** -- sidecar CENSUS records the
  invocation as `--run-root /tmp/w22-run`; the committed
  carrier `.cmd.txt` command names `/tmp/w22r10`. Record-
  side trivia mismatch. Pin:
  `defect_n_w22bp_rev6_sidecar_runroot_mismatch` asserts the
  sidecar names `/tmp/w22r10`.

## Hunt notes (claims probed, no defect)

- stage_span union residual: lane-head 4003 (measured
  demand 115) vs merged-tip 4008 ("demand 120 summed").
  Re-measured on the merged tip: real demand 116 <= 120 --
  honest-conservative, page-granule absorption artifact.
- `first8=5732325052535447`: byte 7 is `0x40+(i&0x3f)` =
  0x47 at i=7 -- the position tail; the 7-byte "W22PRST"
  prefix is what `persist=` tests. Consistent.
- `w14 done` census (:132011) is internally consistent:
  chains=7 / in=4 / out=2 / rsec=25 / wsec=9 / flush=1 /
  dsc=27 are exactly boot-1's totals (boot-2 added no
  completed chains), plus `serr=1` (the :91509 error) and
  `rxq=232` boot-2 staged-producer counts.
- `w17r done: reqs=1 kbd=0 cf9=1 triple=0 commit=1
  defer=1 refused=0 gen=1` -- verbatim substring of the
  committed line (which trails `+ script=0/90`).
- `.cmd.txt` `timestamp_start == timestamp_end` is a
  script artifact (`run-w3-linux-guest-r2.sh` writes both
  post-run at :450/:478), not a fabrication.
- 0-byte `disk.img` member edge (C-2) noted: `staged
  bytes=0` would print while scratch provenance is skipped.
  Degenerate; no lane builds that shape.
- Guest `/sys/block/vda/stat` (:88687) reads ios=4/25
  sectors, writes ios=3 (2 data + flush-class), flush=1 --
  consistent with the model census.
- `w22 img wb` dumps cap at 16 lines; 9 < 16, no
  truncation possible on this run.

## Method

Independent re-derivation only: committed-log grep for
every cited needle and count (all line numbers in
`evidence-slices.log`); source-level inspection of
`w22_newc_find`, the staging/commit/teardown arms, and
`W11Disk`; the guest init source and the packer; the
write-back tool EXECUTED on this box against the committed
log and a regenerated image; ELF demand re-measured on the
merged tip via the documented RUSTFLAGS recipe + readelf
PT_LOAD sum; impl pins re-run (5/5 green); abi-freeze,
vmm_smoke check, US-ASCII sweep. Suite invocation per lane
convention: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
<repo>/kernel/tests/r01a-host/Cargo.toml --lib`.

## Corrective addendum (corr-w22-blk-persist)

All six findings are addressed on `corr/w22-blk-persist`
(branched off the wave1/integration tip carrying this
review's merge, 85793c662). Finding text above is
unchanged; each row names where the correction landed.
corr (w22-blk-persist): this leg is narration/ledger
corrections only -- every fix re-derives from the
committed canonical log or the merged source and corrects
the committed surfaces (TRACK-U impl row, lib.rs END
decls, impl doc, impl sidecar, impl-pin comments, the two
sibling re-aim sites, and the guest-init C header
comment). Zero `kernel/src`/`shared`/`vmm_smoke`/`init`
bytes; the tools/ header-comment touch is comment text
only. No corrective carrier re-run is owed: the committed
canonical log stays the runtime evidence (byte-identical
under the frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W22BP-REV-1 | CLOSED | `TRACK-U-NATIVE-USERLAND.md` impl row + lib.rs `r_w22_blk_persist` END decl + `tools/linux-guest/src/w22-blk-init.c` header now name the never-reached bound: committed truth `w22 b2 in=0 rsec=0 dsc=0 chains=0` (:132013, lone b2 line; zero boot-2 blkinit/persist markers), the door is `ioperm`+`outb(0x06, 0xCF9)` with `reboot(RB_AUTOBOOT)` commented out, and `persist=1` is proven host-side via the wb-dump channel. Re-derived live in `corr_rev1`. |
| F-W22BP-REV-2 | CLOSED | `docs/tracku/W22_BLK_PERSIST.md`, `kernel/logs/solo-integration/w22-blk-persist.cmd.txt` (VERDICT+CENSUS), and both `r_w22_blk_persist.rs` comments now carry the committed counts -- x8 boot-1 `0.48` hits at :26294..29304 + `0.64` :24428 + `0.32` :24829 pre-commit, x10 post-commit; the storm is named boot-generic, the persisted-transports re-raise attribution stays plausible but loses its discriminator. Re-derived in `corr_rev2`. |
| F-W22BP-REV-3 | CLOSED | the sidecar SCOPE block now names both authored diffs: the `reboot=t` CMDLINE append (BOOT_TRIPLE; both committed `Command line:` lines carry it, :17057/:95937) and `DOMAIN_STACK_BUDGET 8*4096 -> 16*4096` (the w9_halt_census depth assert tracked the stale 8-page provision). Re-derived in `corr_rev3`. |
| F-W22BP-REV-4 | CLOSED | `Re-aim (w22-blk-persist)` markers land next to the `W19SB_SNAP_FRAMES = 8` needles in `r_w19_second_boot.rs` and `r_audit_merge21.rs` (the constant's value legitimately moved for this build's 3540-page member). Re-derived in `corr_rev4`. |
| F-W22BP-REV-5 | CLOSED | the doc's census bullet names the errored boot-2 submission -- `w11 svc err` :91509 post-commit + teardown `serr=1` -- as "zero COMPLETED boot-2 blk chains" with the plausible persisted-transport-notify mechanism named. Re-derived in `corr_rev5`. |
| F-W22BP-REV-6 | CLOSED | the sidecar CARRIER record's run-root line names `/tmp/w22r10` (the committed carrier `.cmd.txt` `command=` invocation). Re-derived in `corr_rev6`. |

Defect pins: `defect_m_w22bp_rev1_tracku_b2_census`,
`defect_m_w22bp_rev2_noirq_boot1_storm`,
`defect_n_w22bp_rev3_scope_undocumented_diffs`,
`defect_n_w22bp_rev4_sibling_reams_unmarked`,
`defect_n_w22bp_rev5_b2_svcerr_elided`, and
`defect_n_w22bp_rev6_sidecar_runroot_mismatch` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs`.
