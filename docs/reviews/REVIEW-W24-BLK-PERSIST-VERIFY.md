# REVIEW: w24-blk-persist-verify -- hostile independent re-derivation

Lane `rev-w24-blk-persist-verify` (branch
`rev/w24-blk-persist-verify`). Subject: `w24-blk-persist-verify`
merged on `wave1/integration` at `162de50d6` (non-merge landing,
single parent `f968a81f9`). Doc `docs/tracku/
W24_BLK_PERSIST_VERIFY.md`; canonical carrier `kernel/logs/
w24-blk-persist-verify/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-blk-persist-verify.
cmd.txt`; impl pin `kernel/tests/r01a-host/src/
r_w24_blk_persist_verify.rs`.

Basis: independent re-derivation from the committed carrier
bytes (198,710 lines, sha256
`d25e335f85a0bdd70aa1a909af11beacaf582d27cb15ad68148da991d8a04e9e`
-- byte-exact against the committed `.cmd.txt`
`iter1_log_sha256` and the sidecar record), the merged
`vmm_smoke/src/linux_leg.rs` + `tools/linux-guest/src/
w22-blk-init.c` + `tools/linux-guest/pack-blkpersist-initramfs.
sh` + `init/src/loader.rs` sources, the merge's parent tree,
and the impl's ancestor lane frozen carrier `kernel/logs/
w22-blk-persist/carrier-release.host-smp1-m768.log` (132,046
lines -- the PARTIAL baseline that died at `stage=console`)
-- never the lane doc's own narration. The impl pin's own
gates hold on the merged tip: all 8 `#[test]`s green under
the host suite.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 1 note

Every load-bearing claim re-derives SOUND from committed bytes
and merged sources: the two-generation persist proof is
byte-exact and ordered (boot-1 wrote + fsync'd `W22PRST`/
`W22GEN`, the cf9 door committed `gen=1`, boot-2 reached
`w15 userspace` @exit=19303, re-bound vda, read back the
ledger `W22GEN`+1 and the pattern head `W22PRST`, printed
`boot=2 persist=1` + `imgdelta=1` + `blkinit done`); the
host writeback census is field-exact (`w22 b1 out=2 wsec=9
flush=1 in=4 rsec=25 dsc=27 chains=7` frozen at commit;
`w22 b2 in=3 rsec=17 dsc=12 chains=3`; `delta_sectors=9
dumped=9` with sectors 0x10..0x17 carrying the `W22PRST`
pattern slices and 0x18 carrying `W22GEN`+1 verbatim); the
per-generation census is honest -- the values
rev-w22-blk-persist charged as fabricated projections are now
measured truth, independently corroborated by the guest's own
`/sys/block/vda/stat` reads (boot-2: 3 reads / 17 sectors,
matching `b2 in=3 rsec=17` field-for-field on a channel the
host census never touches); the storm classes that killed
w22's boot-2 are genuinely absent (`No irq handler for 0.48`
= 0 hits, `w4 ept repeat bound` = 0 hits; the two residual
`No irq handler` lines are the w23 named keeps, both boot-1);
the terminal bound `w15 post-userspace bound: 8192` and
`w19sb done: resets=1 stage=userspace` are honest; merge
ancestry, sorted MODS/ROWS, sha/line-count records, zero
production bytes, and US-ASCII all check out. The one defect
is a scope slip in the doc's `imgdelta=1` bullet: `(the 9
written sectors)` over-attributes -- imgdelta's memcmp is
window-scoped to the 8-sector probe window (PROBE_SEC 16,
PROBE_LEN 4096); the ninth written sector is the 0x18 ledger,
proven by the `att` read-back and the host `w22 img wb` dump,
not by imgdelta (F-W24BPV-REV-1, n).

## Per-claim re-derivation

### (1) BOOT-2 READ-BACK -- VERIFIED

Generation 2 reaches userspace: :115426 `[vmm_smoke] w15
userspace: rip=0x402960 @exit=19303`. Contrast the w22
baseline: the frozen carrier ends at `w19sb done` with
`stage=console` (:132039 of 132,046) -- boot-2 there never
escaped the console because the `0.48` irq storm + `w4 ept
repeat bound` killed it; this carrier carries neither.

The guest's own re-derivation, ordered on the console stream:

```
:119946 [guest] w22 blkinit begin            (gen-2 init runs)
:122711 [guest] w22 blkinit pci2 driver=virtio-pci
:132397 [guest] w22 blkinit blk=vda
:135379 [guest] w22 blkinit vda dev=253:0 size=2048 ro=0
:137672 [guest] w22 blkinit img size=1048576 rc=4096
:138907 [guest] w22 blkinit open od=1        (O_DIRECT)
:140631 [guest] w22 blkinit cap bytes=1048576 blksz=512
:142961 [guest] w22 blkinit att sec=24 rc=512 first=57323247454e0100 att=1
:145310 [guest] w22 blkinit pre sec=16 n=4096 rc=4096 first=5732325052535447
:146570 [guest] w22 blkinit boot=2 persist=1
:147616 [guest] w22 blkinit imgdelta=1
:152259 [guest] w22 blkinit stat  3 0 17 132 0 0 0 0 0 1 132 ...
:153173 [guest] w22 blkinit done
```

`first=57323247454e0100` decodes byte-exact: `57323247454e` =
ASCII `W22GEN`, then `01 00` = u32-LE gen counter 1 -- the
ledger boot-1 wrote, read back off the virtio-blk device on
gen-2. `first=5732325052535447` = `W22PRST` + `0x47` -- the
pattern head byte `0x40 + (7 & 0x3f) = 0x47`, matching the
source's `wbuf` fill at `w22-blk-init.c` :328-329. `persist=1`
is the init's own verdict: `rc == PROBE_LEN && memcmp(rbuf,
wbuf, PROBE_LEN) == 0` (:452-453). `imgdelta=1` is the
live-vda-window vs `/disk.img`-member compare (:467-470) --
window-scoped, see F-W24BPV-REV-1. `blkinit done` at :153173,
then the init parks; `w19sb done: resets=1 stage=userspace
exits=34429` (:198701) confirms the reset generation ended in
userspace, not console.

### (2) WRITE PATH -- VERIFIED

Boot-1, ordered:

```
:69260  [guest] w22 blkinit att sec=24 rc=512 first=0000000000000000 att=0
:71609  [guest] w22 blkinit pre sec=16 n=4096 rc=4096 first=0000000000000000
:73482  [guest] w22 blkinit wr sec=16 n=4096 rc=4096 errno=0
:75214  [guest] w22 blkinit wratt sec=24 rc=512 errno=0
:76717  [guest] w22 blkinit fsync rc=0 errno=0
:79044  [guest] w22 blkinit rd sec=16 n=4096 rc=4096 first=5732325052535447
:80173  [guest] w22 blkinit match=1
:85688  [guest] w22 blkinit stat  4 0 25 159 3 0 9 89 0 1 278 ...
:87108  [guest] w22 blkinit boot=1 crash=req
:88475  [guest] w22 blkinit cf9 ioperm rc=0
```

Wire level (`w11 svc` per-request prints): reads at sector
0x0 (4096B, kernel partition scan), 0x18 (512B, att), 0x10
(4096B, pre), writes at 0x10 (4096B) + 0x18 (512B), type=4
FLUSH, read-back at 0x10. in=4 / out=2 / flush=1 / sectors
8+1+8 read + 8+1 written = the frozen census `w22 b1 out=2
wsec=9 flush=1 in=4 rsec=25 dsc=27 chains=7` (:88498, frozen
at the commit point by `w22_b1_* = w14_cen.*` at
`linux_leg.rs` :9183-9205).

The reset door: :88497 `[vmm_smoke] w17r reset req cf9 v=6
@exits=14086`, :88498 `[vmm_smoke] w17r reset commit n=1
@exits=14087 gen=1` -- and the run-total `w17r done: reqs=1
kbd=0 cf9=1 triple=0 commit=1 defer=1 refused=0 gen=1
pending=0 script=90/90` (:198700): one request, one commit,
zero refused.

Writeback: `w22 img delta_sectors=9 dumped=9` (:198682) with
nine `w22 img wb sec=` verbatim sector dumps :198673-198681.
Re-derived byte-exact off the dumps: sectors 0x10..0x17 carry
`wbuf` slices (the `W22PRST` tag + `0x40+(i&0x3f)` position
tail -- sector 0x10's first 8 bytes `5732325052535447` match
the boot-2 `pre` read-back verbatim); sector 0x18 carries
`57323247454e0100` + zeros = `W22GEN` + u32-LE 1 + pad --
the `abuf` layout at `w22-blk-init.c` :373. The pristine
reference is `w22_img_ref_va` = the staged member copy the
initramfs carried; the wb compare is live-vs-ref per 512B
sector, `<= 16` dump lines (:13801-13845) -- 9 deltas, 9
dumped.

### (3) CENSUS HONESTY -- VERIFIED

`w22 b2 in=3 rsec=17 dsc=12 chains=3` (:198672) is the host
w14_cen delta: gen-2 totals minus the `w22_b1_*` snapshot
frozen at commit. Decomposition re-derived independently:
gen-2's three REQ_INs are the kernel partition re-scan of
sector 0 (:113984, 8 sectors), the `att` ledger read
(:140654, 1), and the `pre` window read (:142974, 8) --
8+1+8 = 17. The guest's own `/sys/block/vda/stat` dump
(:152259) independently counts 3 reads / 17 sectors on boot-2
and 4 reads / 25 sectors on boot-1 (:85688) -- field-exact
against `b1 in=4 rsec=25` / `b2 in=3 rsec=17` on a channel
that does not share the host's virtqueue counters. The
rev-w22-blk-persist F-W22BP-REV-1 charge (the same numbers
asserted as fabricated projections on the frozen dead-boot-2
run) is discharged: the values are now measured, not
projected. Note the honest difference in decomposition --
F-W22BP-REV-1's projected formula (att + pre + imgdelta)
miscounted imgdelta, which reads `/disk.img` (an initramfs
file, never a vda REQ_IN); the truth is partition-scan + att
+ pre. The doc's own phrasing stays honest: "incl. the
ledger + window reads" without enumerating the third chain.

`w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9 b1_flush=1
b2_in=3 b2_rsec=17` (:198683) -- every field matches the
b1/b2 census lines. `w14 done` post-commit (:198670) reads
`in=7 out=2 flush=1 rsec=42 wsec=9 ok=10 ioerr=0 irq=10
serr=1` -- the doc's table field-exact (in=7 = b1's 4 + b2's
3; rsec=42 = 25+17).

Terminal bound honest: `w15 post-userspace bound: 8192
kernel exits, last user rip=0x402ae2` (:198571) -- the
designed end-state bound (pid1 parked; park-churn exit count
gating teardown). `w18 err bound:` print at :198707 is the
standing teardown print, not a wedge. Residual irq classes:
`No irq handler` total = 2 (:24626 `0.64`, :25027 `0.32` --
the w23 named keeps, both boot-1), `No irq handler for 0.48`
= 0 (w22's frozen log: 8 pre-commit + the fatal storm),
`w4 ept repeat bound` = 0 (w22's: :132000), `w16intx done ...
vec30=0 noirq=2` -- the fabrication counter is clean and the
two residuals are the named keeps exactly as documented.

### (4) BOOKKEEPING -- VERIFIED

- Carrier identity: `iter1_log_sha256` in the committed
  `.cmd.txt` = live `sha256sum` of the log; the sidecar's
  `198,710 lines` + sha match `wc -l` + `sha256sum`.
- Every doc needle re-greps verbatim on the carrier at the
  cited line numbers (all `:NNNN` cites checked land on the
  quoted text).
- Sorted MODS: `"r_w24_blk_persist_verify"` at lib.rs :12285
  sits between `r_w24_ap_bringup_bound` and
  `r_w24_http_complete` -- sorted; sorted ROWS:
  `"| w24-blk-persist-verify |"` at :13162 sits between
  `| w24-ap-bringup-bound-rev |` and `| w24-guest-tick |` --
  sorted; END decl `pub mod r_w24_blk_persist_verify;` is the
  file's last line with the lane comment block.
- Zero production bytes: `git show --stat 162de50d6` touches
  only .gitignore, TRACK-U, the doc, the sidecar/cmd.txt,
  the carrier log, lib.rs, and the impl pin file -- 8 files,
  all additions; zero `kernel/src`, `shared`, `init`,
  `libveridian`, `tools`, `vmm_smoke/src` bytes.
- US-ASCII: doc + pin file carry zero non-ASCII bytes.
- The stage_span arithmetic checks: `loader.rs` union demand
  126 (base 3888 limit 4014) vs measured ELF demand 125 --
  the doc's "no stage_span re-aim" claim holds.
- impl pin file: 296 lines, 8 `#[test]`s -- machinery
  intact at tip, guest persist-branch wiring, boot-1/boot-2
  log signatures, census per generation, docs + sidecar +
  bookkeeping. All green at tip.

## Findings

### F-W24BPV-REV-1 (n) -- `imgdelta=1` bullet over-attributes the delta to "(the 9 written sectors)"

`docs/tracku/W24_BLK_PERSIST_VERIFY.md` :114-116 reads
"`imgdelta=1` -- the guest compared the vda window against
the pristine `/disk.img` member copy and detected the delta
(the 9 written sectors)." imgdelta's compare is
window-scoped: `w22-blk-init.c` :464-470 reads
`PROBE_LEN` (4096 = 8 sectors) from `/disk.img` at
`PROBE_SEC` (16) and memcmps against the vda window `rbuf`
-- it can only observe sectors 0x10..0x17. The ninth written
sector is the 0x18 `W22GEN` ledger; its divergence is proven
by the `att` read-back (`first=57323247454e0100`, gen=1) and
the host-side `w22 img wb sec=0x18` dump -- not by imgdelta.
The parenthetical inflates the compare's coverage by one
sector: imgdelta detected the delta on 8 of the 9 written
sectors. Same exposure class as F-W24HC-REV-1 -- a doc
record imprecision the carrier itself contradicts; severity n
because the underlying evidence (att read-back + wb dump)
independently proves the ninth sector, so the claim's
conclusion stands and only the attribution is wrong. FIXED:
the imgdelta bullet scopes the detection to the probe window
(e.g. "detected the delta on the probe window's sectors; the
ledger sector's divergence rides the `att` read-back"), or
otherwise stops attributing all nine written sectors to the
window compare. Defect pin:
`defect_n_w24bpv_rev1_imgdelta_nine_sector_scope`.

## Checked and waived

- Guest `/sys/block/vda/stat` boot-1 shows 3 write
  completions vs host `b1 out=2` REQ_OUTs: bio-vs-virtqueue
  granularity -- the block layer merges/batches differently
  than the virtqueue counts requests; sector totals agree
  (`wsec=9` both sides). The doc never cites the stat fields
  at this granularity. Waived.
- `w18 err bound:` print at :198707 unquoted by the doc's
  terminal-boundary excerpt (:198571-198710): the doc does
  not deny it (unlike the F-W24HC-REV-1 class where the doc
  asserted "no bound tripped"); the excerpt is a bounded
  selection and the bound print is the standing teardown
  shape. Waived.
- Boot-2 `blkinit stat` shows `wsec=0`/writes=0 while the
  ledger write happened on boot-1: correct -- gen-2 wrote
  nothing; stat counters are per-boot. Waived.
- `w11 svc err` :88513 (`serr=1` on the gen-2 `w14 done`):
  the known first-touch class on the fresh generation's
  queue, same as w22's run; named by the doc. Waived.
- `everirdian-ldd` garble at :118861 (`blkinit echo-off`):
  UART relay corruption mid-line, content intact after; the
  needle counts use the untyped lines. Waived.
- ESP-resident bzImage payload (the `~/.devin-files/w24bpv1`
  run root is gone; the payload identity can't be re-extracted
  from this tree): the carrier's own `Linux version 7.1.13
  (buildroot@buildroot) Buildroot 2026.08` banner appears on
  both generations, so payload identity across the reset is
  carrier-internal anyway. Waived.
- The `rsec=17` third chain being the kernel's partition
  re-scan rather than an init-initiated read: the census is
  honest queue-level accounting; the doc's "incl." scoping
  does not assert otherwise. Waived (decomposition recorded
  under (3)).

## Corrective addendum

(none yet -- the lone finding awaits its corr lane; defect
pin `defect_n_w24bpv_rev1_imgdelta_nine_sector_scope` asserts
the corrected state and stays expected-red until then,
untouched by the corrective.)

## Corrective addendum (corr-w24-blk-persist-verify)

The lone finding is addressed on `corr/w24-blk-persist-verify`
(branched off the `wave1/integration` tip carrying this
review's merge, `0f0b657bc`). Finding text above is unchanged;
the row names where the correction landed. The closure is a
record correction on the lane doc's `imgdelta=1` bullet --
`docs/tracku/W24_BLK_PERSIST_VERIFY.md` now scopes the
detected delta to the compare's 8-sector probe window and
names the ledger sector's separate proof. Zero `kernel/src`/
`shared`/`init`/`tools`/`vmm_smoke` bytes; the frozen review
pin file carries zero bytes in the lane delta. No corrective
carrier re-run is owed: the bytes the finding cites are
already on the committed carrier (the `att` read-back
`first=57323247454e0100` at :142961, `imgdelta=1` at :147616,
`w22 img wb sec=0x18 57323247454e0100` at :198681,
`delta_sectors=9 dumped=9` at :198682 -- the review re-derived
them there), so the committed carrier stays the runtime
evidence under the frozen pins, and the fix's obligation is
re-derived host-side by `r_corr_w24_blk_persist_verify.rs`
(the compare's scope re-parsed off `w22-blk-init.c`, the
carrier's log lines re-asserted in order, and the corrected
bullet re-read for the scoped attribution).

| id | status | closure |
| --- | --- | --- |
| F-W24BPV-REV-1 | CLOSED | The `imgdelta=1` bullet in `docs/tracku/W24_BLK_PERSIST_VERIFY.md` now scopes the detection to the probe window -- "the guest compared the live vda probe window (`PROBE_SEC` 16, `PROBE_LEN` 4096 = the 8 sectors 0x10..0x17) against the pristine `/disk.img` member copy at the same window and detected the delta on those eight written sectors" -- and names the ninth written sector's separate proof (the `att` read-back and the host-side `w22 img wb sec=0x18` dump); the `(the 9 written sectors)` attribution is gone doc-wide. Re-derived in `corr_rev1_imgdelta_scopes_probe_window` (the compare's `PROBE_SEC`/`PROBE_LEN`/`pread`/`memcmp` scope re-parsed off `w22-blk-init.c`, the carrier's `imgdelta=1`/`att`/`wb sec=0x18`/`delta_sectors` lines re-asserted, and the corrected bullet asserted scoped with `the 9 written sectors` absent doc-wide). |

Defect pins: `defect_n_w24bpv_rev1_imgdelta_nine_sector_scope`
asserts the corrected state and flips green on this branch
with zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs`.
