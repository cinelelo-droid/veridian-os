# REVIEW  --  w25-file-mmap (hostile independent review of merged impl)

**Subject:** `feat/w25-file-mmap`  --  "first file-backed MAP_SHARED mmap
persistence e2e across a boot-generation reset"  --  merged into
`wave1/integration` at `1e79969eb` (merge parents `278cb16ad`
main-side + `1ba843add` lane-side; lane head branched off
`62bea4dad`; integrator heals folded into the merge: stage_span
`limit: 4028 -> 4030` (FEATURED union 125 PT_LOAD, demand 142),
loader arm `5_218 -> 5_226`, `r_audit_merge32` pin-literal re-aim).
Review cut at tip `1e79969eb`. Impl doc
`docs/tracku/W25_FILE_MMAP.md`; canonical carrier
`kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log`
(1,193,842 lines, sha256
`a13f9250b7608e72aca9b6d8f83f0922aa79eedc6e9d825f09ad10e95e688880`
== its `.cmd.txt` `iter1_log_sha256`, `iter1_terminal_marker=observed`,
`marker_misses=0`, `exit_status=0`); the failed first attempt is
committed beside it (`carrier-release.host-smp1-m768.attempt1.log`).

## VERDICT: REVISE  --  0 critical / 0 major / 2 minor / 6 notes

Every substantive claim re-derives byte-exact against the committed
carrier and the merged sources, including the two independent
recomputations this lane ran itself (the fold value and the script
byte-sum). The MAP_SHARED write->msync->fsync->dirsync->cf9-reset->
ro-remount->byte-identical-read-back chain is real and lands on the
live backing; the MAP_PRIVATE COW leg genuinely never reaches the
backing; the SIGBUS-beyond-EOF leg is a real BUS_ADRERR. All eight
findings are record/pin-strength defects  --  none touches the
mechanism's truth.

## Re-derived claims (all VERIFIED)

**(a) Carrier identity.** 1,193,842 lines; sha256 of the committed
file recomputed == `.cmd.txt` `iter1_log_sha256`; terminal marker
`exiting; teardown` is the file's last line (:1193842);
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`. The `.cmd.txt` records the real run:
`mode=linux-guest-carrier`, `backend=nested-VMX-KVM-Intel`,
`carrier_cpu=host`, `smp=1`, `memory_mib=768`, `timeout_s=3600`,
qemu command `qemu-system-x86_64 -accel kvm -cpu host -m 768M
-smp 1 -serial stdio -no-reboot -no-shutdown ...`; the impl
sidecar's RUNNER records the wrapper invocation
(`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release --timeout 3600 --run-root
/home/ubuntu/.devin-files/w25fm-canon2`, `VMM_SMOKE_FEATURES=
w22-virtio-console`) and the packed persona cpio sha256 it staged
over `target/linux-guest/initramfs.cpio`.

**(b) Wire chain, verbatim and in order.** Persona marks print
`[VMM][hvc0] veridian-ldd guest: w25fm {w|v} <mark>` (abbreviated
below by the mark tail); the script verdicts print
`[VMM][hvc0] w25fm-...`. Uart raw copies exist but are
interleave-shredded -- the sink door carries the clean bytes,
exactly as the doc discloses:

    :148842  w25fm fed gen=0 @exits=25269
    :344521  w opn fd=4
    :345552  w trc rc=0
    :347135  w map va=00007f89b405f000 ok=1
    :348789  w wr n=8192 eq=1 fold=2867469361
    :349849  w syn rc=0
    :350889  w fsy rc=0
    :351961  w dsy rc=0
    :353559  w pmap va=00007f89b405d000 ok=1
    :355150  w prv wr=1 syn=0 unm=0 pchk=1
    :359877  w bz z=1
    :362070  w bus sig=7 sno=7 code=2 adlo=00007f89b405e000 esc=0
    :363102  w unm rc=0
    :364704  w-done n=8192 bus=7 prv=1 ok=1
    :364717  w25fm-mnt-rc=0 w25fm-brc=0 w25fm-w-fed
    :365188  w17r reset req cf9 v=14 @exits=64761
    :365196  [VM] SYS_VM_RESET gen=1
    :485527  w25fm fed gen=1 @exits=87283
    :655901  w25fm v opn fd=4
    :658955  w25fm v sz=8192
    :660531  w25fm v map va=00007fe73c9e3000 ok=1
    :663294  w25fm v rd n=8192 eq=1 match=1 privabs=1
             tag=W25FM-SHARED-a51 fold=2867469361
    :665608  w25fm v-done match=1 ok=1
    :665621  w25fm-mnt-rc=0 w25fm-vrc=0 w25fm-v-fed
    :666116  SYS_VM_RESET gen=2
    :928407  w25fm fed gen=3 @exits=168321
    :1193816 w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3
             defer=2 refused=0 gen=3 pending=0 script=90/90
    :1193827 w25fm done: img=1 gen=3 stq=519 mnt=2 map=1 wrt=1
             syn=1 fsy=1 dsy=1 prv=1 bus=1 vrd=1 ok=1 mk=1 wf=1
             vf=1 bksec=174 bkref=0 bkp=0
    :1193842 exiting; teardown

Every cited landmark sits at its own line, byte-exact. Order on the
carrier: wr < dsy < bus < reset < match < census.

**(c) The pattern fold is independently re-derived.** Persona
pattern: `fmap.bin` 8192 B; bytes 0..16 the tag
`W25FM-SHARED-a51`; bytes >=16 `0x40+(i&0x3f)`. The persona's fold
(`(fold*33) ^ b`, seeded 5381) recomputed over the byte stream the
`w` leg reads back through the mapping (16 tag bytes + restricted
pattern) and over the `v` leg's full expected pattern both yield
**2867469361**  --  matching the wire at :348789 and :663294 exactly.
Byte-identity across the reset is real, not asserted.

**(d) Backing evidence verbatim.** `w22 img wb sec=0xae` :1193783
carries `573235464d2d5348415245442d613531` = `W25FM-SHARED-a51` +
the patterned fill  --  the write-back sector for the tag page;
`bksec=174` (0xae) in the census names it. `sec=0x92` :1193781
carries `666d61702e62696e` = `fmap.bin` (the dirent block  --  the
directory fsync's payload). `bkref=0` (the packed pristine member
never carried the tag  --  the bytes reached the backing only through
the guest's ext2 page-cache write-back) and `bkp=0` (zero
`W25FM-PRIVAT-b62` on the live backing  --  MAP_PRIVATE never
persisted) re-derive from the scan code at leg.rs ~:19470+ and the
census's own fields.

**(e) Census semantics honest.** The 13 tallies increment at three
sites (uart complete-line, uart tail-flush, hvc0 sink  --  each mark
counted once per door) and the single `w25fm done:` print at the
teardown block dumps the fold: `img=1` (initramfs staged a
disk.img member), `gen=3`, `stq=519` (== the two non-empty gen
scripts' byte-sum, independently recomputed gen-0 259 + gen-1 260), `mnt=2` (both verdict
lines rc=0), `map/wrt/syn/fsy/dsy/prv/bus/vrd/ok/mk/wf/vf` each
=1, `bksec=174`, `bkref=0`, `bkp=0`. Census matches the carrier's
marks exactly.

**(f) The wedge record is real.** attempt1's log carries the bare
`sync` in its gen-0 script, `sync` pid=82 parked in D-state on the
virtio-blk flush (`w21 blk ring ai=34 used=34 uev=27`), the w15
park bound tearing the run at gen=0 (`w17r done: reqs=0
script=90/90`, `w21cf9 done: d60=0`). The re-aim moved durability
inside the helper  --  file fsync + directory fsync with each rc
named on the wire (`w dsy rc=0`)  --  strictly stronger than the
blind applet. Committed evidence, not narration.

**(g) Mount mechanism honest.** `mnt-rc` never attributes which
mount arm bound (the fallback chain masks it); the impl pin +
docstring disclose the ambiguity and assert the verdict presence,
not the arm. `.config` carries no CONFIG_EXT2_FS; the ext4 driver
binds ext2 via EXT4_USE_FOR_EXT2  --  consistent with the doc's claim
by construction (x86_64 defconfig + fragment carry no EXT2
enable).

**(h) Machinery + scope.** `W25FM_GEN_SCRIPTS: [&[u8]; 4]` indexed
by `w17r_commit`, byte-verbatim on the wire; gen-0 7 commands, gen-1
7 commands, gen-2/3 empty slices (their streams bit-identical to
the predecessor's); feed at both sites (serviced-exit loop + park
poll) one byte per gate, behind the w25fp bytes, ahead of the w21
door feed; `w25fm fed gen=` latch prints per generation incl. the
vacuous gen-2. stage_span grow is recorded: FEATURED union 125
PT_LOAD pages (101+13+11) + 16 stack + DDENV = demand 142 ->
`init/src/loader.rs limit: 4028 -> 4030` inside fence
4030..4096 + provenance block; the merge's live values (126 PT_LOAD,
demand 143, limit 4031, arm 5_246) are the integrator's subsequent
heals  --  the doc records the lane-commit literals, a sanctioned
class. Merge delta scope verified: zero kernel/src/shared/
libveridian bytes beyond the sanctioned stage_span line.

## Findings (8)  --  all record/pin-strength class

**F-W25FM-REV-1 (m)  --  the MAP_PRIVATE leg's file is misattributed
on two record surfaces.** Impl sidecar :52-54 and the TRACK-U
impl row both narrate "MAP_PRIVATE leg on `fbus.bin` overwritten
`W25FM-PRIVAT-b62`". The helper maps MAP_PRIVATE on **the same
fd**  --  `fmap.bin` (`w25_mmap(p, 8192, PROT_READ|PROT_WRITE,
W25_MAP_PRIVATE, (int)fd, 0)`  --  `fd`, not `pfd`). The
misattribution is load-bearing: had the private leg actually
mapped `fbus.bin`, a private map could *never* persist into
`fmap.bin` and the `bkp=0` non-persistence proof would be vacuous
about the file under test. The doc states it correctly ("a
MAP_PRIVATE mapping of the same fd"). FIXED: both surfaces
attribute the leg to `fmap.bin`/the same fd.

**F-W25FM-REV-2 (n)  --  the row glosses `pchk` backwards.** TRACK-U
row: "`pchk=1`: the private view holds it". The helper's pchk
re-reads the **shared** mapping (`p[0..16]` vs `FM_TAG`) after the
private stores  --  it proves the shared view still reads the shared
tag (the doc says this correctly). FIXED: the gloss names the
shared view.

**F-W25FM-REV-3 (n)  --  "the 8 KiB file" misstates the probed
file's size.** Sidecar :89 and the row call
`adlo=00007f89b405e000` "the first byte past the 8 KiB file".
`fbus.bin` is sized **4 KiB** (`FM_BUSSZ 4096`), mapped `MAP_SHARED`
for 8192; adlo is the first byte past the 4 KiB file's EOF. (The
doc states it correctly.) FIXED: name the 4 KiB EOF.

**F-W25FM-REV-4 (n)  --  the tag-byte arithmetic claim is false on
two surfaces.** Helper comment (:71) + doc (:66): "every tag byte
sits below 0x40, so the tag can never appear inside the fill".
10 of the 16 tag bytes sit *inside* the fill alphabet
0x40..0x7f ('W','F','M','S','H','A','R','E','D','a'). The
conclusion still holds  --  the tag carries bytes below 0x40
('2' @0x32, '-' @0x2d) that the fill can never produce at their
positions  --  but the stated reason is arithmetically wrong.
FIXED: name the real reason.

**F-W25FM-REV-5 (n)  --  "twelve" tallies vs thirteen.** Doc :101
"Twelve wire tallies" and :141 "twelve tally arms"  --  the lane's
own census declares **13** counters (mnt map wrt syn fsy dsy prv
bus vrd ok mk wf vf), the impl pin and commit message say "13-tally
census"/"13 needle tallies", and the doc's own list enumerates 13.
(The merge message's "12-leg census" is unpinnable commit text.)
FIXED: thirteen.

**F-W25FM-REV-6 (m)  --  the gen-0 wire shape is stale on two
surfaces.** Doc :99-100 "The gen-0 critical path is eight commands
(echo-start, mkdir, mount-chain, rc capture, helper exec, brc
capture, **sync**, hvc0 verdict)" and the leg.rs fm comment :12308
"`sync` is the durability point" + :12310 "Eight commands". The
committed gen-0 script carries **seven** commands and **no `sync`**
 --  the bare applet wedged attempt-1 and durability moved inside the
helper (the adjacent re-aim comment says exactly this; the fm
comment's `sync` sentence is inherited verbatim from the w25fp
block above, where it is true). The fm enumeration also omits the
helper-internal dir-sync that is the lane's actual durability
point. FIXED: name seven commands + the helper-internal sync.

**F-W25FM-REV-7 (n)  --  the sidecar overclaims the pinned ordering.**
Sidecar :107-108: "ordering wr < dsy < bus < reset < match <
census asserted in the pin suite". The impl pin asserts only
wr<reset, reset<match, match<census  --  dsy and bus positions are
not ordered by any pin. FIXED: the sidecar names the asserted
chain, or the pin asserts the full chain.

**F-W25FM-REV-8 (n)  --  the impl pin's mount-verdict check cannot
fail when it should.** r_w25_file_mmap.rs :334-335:
`!log.contains("[VMM][hvc0] w25fm-mnt-rc=") ||
log.contains("[VMM][hvc0] w25fm-mnt-rc=0")`  --  the formula passes
whenever *at least one* `=0` verdict exists (or none does); a
carrier carrying a failed `mnt-rc=1` verdict beside a successful
one still satisfies it. The claimed invariant "a mount verdict, if
carried, is rc=0" is not what is checked. FIXED: a per-line check
over the carried verdicts.

## Checked-and-waived (hunted, not charged)

- uart copies byte-shredded (e.g. `w25fm w m`/`d=286746`
  fragments at :348787-8)  --  the doc's own contract names hvc0 the
  verbatim door and the tallies still recount; disclosed design,
  not a gap.
- `w prv`'s `syn=0`/`unm=0` are return codes (msync+munmap
  succeeded)  --  consistent with the doc's "msync'd, munmap'd".
- `match=1`'s "only ever emitted when all n bytes identical" is
  equivalent in practice: `eq=1` already requires sz==8192 +
  all-equal, and privabs is implied by eq.
- `privabs=1`'s "zero private-tag bytes" phrasing  --  the check is
  the full-16-byte sequence; loose but defensible.
- stage_span literals (doc/row record the lane commit's
  125/142/4030/5_226; live merged reads 126/143/4031/5_246  -- 
  subsequent integrator heals; the sanctioned record-of-commit
  class, same as every sibling).
- `w bmap` reuses the freed private map range -> `adlo` lands at
  base+0x1000; self-consistent.
- `w25fm fed gen=2`/`gen=3` print for the empty slices (vacuous
  gate, harmless; gen=3 prints at :928407).
- The uart `mnt` needle binds `w25fm-mnt-rc=0` while the hvc0
  needle binds bare `w25fm-mnt-rc=`  --  asymmetric but vacuous here:
  verdict lines ride hvc0 only, both are =0.
- The census prints once at teardown (the doc's "tallies at all
  three doors" names the three *increment* sites  --  accurate).
- The `img wb` dump lists the written sectors only (16 write-back
  lines); file data spans sec 0xae..0xb4 + dirent 0x92 + the
  sibling W25FP tag at 0xac.
- "one page past EOF" phrasing on the row  --  the probed page is
  the wholly-beyond-EOF page of the 8 KiB mapping; loose but
  defensible (the size misstatement is charged separately).
- `w ins`/`w bmap`/`w bz`/`v opn`/`v unm` are auxiliary marks not
  enumerated in the census fields  --  the census fields cover the
  whole ledger they claim to cover.
- The mount chain's per-arm attribution is unknowable by
  construction (fallback chain masks the binding arm); the pin's
  presence-only assertion is the honest check.

## Scope (this lane authored)

`docs/reviews/REVIEW-W25-FILE-MMAP.md`,
`kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs`,
`kernel/logs/rev-w25-file-mmap/` (evidence-slices.log +
source-audit.log + suite-failed-diff.txt),
`kernel/logs/solo-integration/rev-w25-file-mmap.cmd.txt`,
TRACK-U END row `| w25-file-mmap-rev |`, lib.rs x3 admits (sorted
MODS + pair-adjacent ROWS + END decl), `.gitignore` +2 negations
`!kernel/logs/rev-w25-file-mmap/**/*.{log,txt}`.
ZERO kernel/src/shared/init/vmm_smoke/tools bytes authored; ZERO
impl-pin/doc edits; the eight `defect_*` pins are expected-red by
design (each asserts the FIXED state) until a corr lane heals the
impl surfaces.
