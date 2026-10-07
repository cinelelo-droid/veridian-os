# REVIEW w25-statx (hostile review lane)

Scope: the merged `w25-statx` lane (statx(2) nr-332 extended
file-metadata query path e2e in the guest: the STATX_ALL
identity decodes on "/" tmpfs + /proc + /sys + /dev, the
fixture + regular-file decode, the AT_SYMLINK_NOFOLLOW-vs-
follow contrast, the dirfd-scoped + AT_EMPTY_PATH + O_PATH
doors, the btime-honesty bound (advertised-iff-filled +
narrowing-to-floor + cannot-conjure), the tmpfs size=4m and
ramfs cutover mount legs with the mnt_id cohort, the
/dev/console S_IFCHR and pipe S_IFIFO decodes, the six-
refusal errno taxonomy, teardown + the sx/dr/mt ledger;
census `w25tx`). Merge point: `fcf9c1e15` on
`wave1/integration` (parents `b99438e08` integration /
`46c8e0597` lane tip -- the heal commit IS the union merge;
the lane authored the single content commit `46c8e0597` on
its branched-off tip `8b6385d8c`). Review tree: this lane
branched `origin/wave1/integration` tip `58a78787d`. Review-
only: no `vmm_smoke`, `kernel/src`, `init/src`, `tools`, or
impl-pin edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/0m/5nn**

Five nits, all record-surface prose drift -- nothing in the
measured contract is falsified. The lane doc re-introduces
the F-W25ST-REV-2 wording -- "on failure the stage mark is
skipped" -- where the persona emits the mark unconditionally
carrying ok=<v> BEFORE the `if (!v_*) fail(&ln, ...)` check
at all 25 stage sites (the healed statfs doc already carries
the honest wording). The doc, sidecar, and commit message
miscount the census: "twenty-six stage markers" / "the
twenty-six w25tx census arms" / "all 26 stage marks" / "all
26 stages" where the machinery and wire both count 27
(counted marks ini..all = 25 stage verdicts + cnt + all;
the TRACK-U row itself says "twenty-seven arms" and the
commit's own census line says "27 marks"). The impl pin's
mkd asserts swap their labels: `rc3` named "symlink rc"
binds the third mkdir (.sw), and `lr=` named "readlink rc"
binds the symlink(2) return (no readlink door exists in
this lane at all). The doc's ledger gloss says
"eighteen fd/dir ops: open/close/readlink/pipe legs" where
the 18 `n_dr++` sites are really mkdir x3 + symlink x1 +
open x5 + close x4 + unlink x2 + rmdir x3 (cls's dfd close
rides u_ok -- the init.c ledger comment is honest). The pack
script's header records "the narrow-request advisory
(TYPE-only -> full mask)" where the wire records a TYPE-only
ask narrowing to the 17ff floor (`w25tx nrm req=0001
msk=17ff`), not the full 1fff capability mask.

Every load-bearing claim re-derived clean: merge identity +
exact 47-file window (13 lane surfaces + 34 integrator heal
files), zero kernel/src/shared/libveridian/pm bytes in both
windows, all 27 mark offsets byte-exact plus the w25xz hush
trio + done + teardown at the recorded lines, every mark a
singleton, zero `w25tx fail` emissions, every field decode
verbatim vs the committed 116,876-line carrier log (sha256
b80f90c2.. == `.cmd.txt` `iter1_log_sha256`), the census
machinery (30 decls / 27 unguarded arms x2 sites /
w25tx_dec_field x3 fields x2 sites / done print strictly
after w25st's), the persona's own ledger recomputed from
source call sites (sx=27 dr=18 mt=4 == the cnt mark), all
uapi constants real, the pack re-run byte-exact on both
recorded shas (init 06c413d5.. / cpio bd4e4232..), the host
probe reproduced field-for-field on this box's
6.8.0-1061-aws (the same kernel the lane probed), the
novelty headline honest (zero statx call sites at the lane
base -- hits are host-side build-log configure checks only),
and the stage_span graft byte-exact (merged-tip union ELF
sha256 dd506a66.. reproduced, 174 PT_LOAD pages 147+16+11 =
demand 191, armed `limit: 4079` = 3888 + 191 exact cover;
the lane graft's `%%SHA%%` placeholder was union noise the
integrator heal already owned). The F-W25VL-REV-6
merge-cascade class does NOT recur -- the integrator healed
every stale `4077` armed literal (32 files + live-cell
sites), the w10 census, and the mremap/ppoll THR anchors at
merge.

## Verified (re-derived, not trusted)

### Merge identity + window

- `fcf9c1e15` is the w25-statx union point: parents
  `b99438e08` (integration spine) + `46c8e0597` (lane tip),
  subject "heal (integrator, w25-statx union tip): ...".
- `46c8e0597` is the lane's single content commit, parent
  `8b6385d8c` -- the TRACK-U row's "branched off tip
  `8b6385d8c`" is true.
- Lane window `8b6385d8c..46c8e0597` == the 13 lane files;
  merge-side window `b99438e08..fcf9c1e15` == 47 files (13
  lane + 34 heal). Both windows: zero kernel/src/shared/
  libveridian/pm bytes.
- The lane's grafted loader clause shipped a `sha256
  %%SHA%%` duplicate placeholder alongside the real
  d51fddaa clause -- union noise the integrator heal
  removed in the same commit (recorded in the heal subject:
  "%%SHA%% placeholder clause removed (union noise; real
  d51fddaa clause stands)"). At tip: zero `%%SHA%%` remains.

### Carrier identity + marks

- The committed carrier log is 116,876 lines, sha256
  `b80f90c223415b9b02da03ef7d41ff5ce2f1cc10dfff74c04057c421f0abf22b`
  == `.cmd.txt` `iter1_log_sha256`; `iter1_terminal_marker=
  observed`, `marker_misses=0`, `exit_status=0`; the last
  line (:116876) is `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT`.
- All 27 mark offsets reproduce at their recorded lines:
  ini :33072, roo :36684, prc :38116, syf :39438, dev
  :40759, mkd :42434, reg :44592, sln :46266, dfr :47368,
  emp :48756, opf :50144, bth :51334, nrm :52634, nbk
  :53912, mnt :55326, cut :56912, chr :58300, pip :59622,
  eno :60525, enp :61429, ebd :62333, ent :63258, ein
  :64360, eft :65305, cls :66164, cnt :67310, all :71384;
  `w25tx done:` :116867; the `w25xz` hush trio :30327
  printk-mute rc=1 / :31243 echo-off n/a / :32014 mounts=0
  is a separate uncounted prefix.
- Every counted mark is a singleton on the wire; zero
  `w25tx fail` emissions; `guest: w25tx ` occurs exactly 27
  times.

### Field decodes

Every mark's fields match the sidecar's recorded values
byte-for-byte, including: roo `msk=1fff mod=041777 bs=4096
ino=1 sz=140 blk=0 nl=6 ui=0 gi=0 at=1767225623
ct=1767225624 mt=1767225624 bt=1767225623 mid=1` (rootfs
tmpfs fills everything incl. btime); prc/syf `17ff` no
btime (syf omits the bt field -- persona's own print
choice, consistent); dev `1fff`; mkd `rc=0 rc2=0 rc3=0 fd=3
w=10 lr=0 pre=1fff`; reg `msk=1fff mod=100600 sz=10 blk=8
nl=1 ino=14 bt=1767225675`; sln `nfm=120777 nfi=15
fom=100600 foi=14 eq=1`; dfr `fd=3 rc=0 eq=1`; emp `mod=
040700 ino=11 eq=1`; opf `fd=4 rc=0 mod=100600 ino=14`; bth
`mb=1`; nrm `req=0001 msk=17ff adv=1`; nbk `req=0800
msk=17ff bt=0`; mnt `msk=1fff mid=24 neq=1`; cut `pre=1fff
post=17ff nb=1 mid=25`; chr `mod=020600 rma=5 rmi=1`; pip
`mod=010600 msk=17ff`; refusals `eno rc=-2`, `enp rc=-2`,
`ebd rc=-9`, `ent rc=-20`, `ein rc=-22 rc2=-22`, `eft
rc=-14`; cls `u=8`; cnt `sx=27 dr=18 mt=4`; all = the 25-
field ok=1 aggregate; done census = 27 mark fields all 1 +
`sx=27 dr=18 mt=4`.

### Census machinery

- `fn w25tx_dec_field` at linux_leg.rs :11302 (sibling
  `w25st_dec_field` precedent).
- 30 `let mut w25tx_* = 0u64;` decls (27 mark counters +
  sx/dr/mt ledger).
- 27 unguarded `contains("w25tx <stage> ")` arms at BOTH the
  THR-line site (:19830..:19911) and the tail-flush mirror
  (:26367..) = 54 arm sites; the cnt arm adds sx/dr/mt via
  dec_field at both sites (:19907-9, :26444-6).
- `w25tx done:` print :29725 strictly after `w25st done:`
  :29660 in source order.
- The fail token sits between prefix and stage (`w25tx fail
  <stage>`), so an abort line can never alias a counted
  needle -- verified at the persona's single `w25tx fail `
  emit site :133 and all 25 `fail(&ln, ...)` call sites.

### Emit-after-check

Per-stage emit follows the verdict computation (v_* before
each `w25tx <st>` print); the mark emits unconditionally
carrying ok=<v> BEFORE `if (!v_*) fail(&ln, ...)` -- on
failure the mark prints ok=0, THEN the fail line emits and
the persona parks (the doc's "skipped" wording is F-1).
The persona never forks (pid 1, single COM1 writer; zero
fork/clone/execve call sites).

### Persona door ledger

Recomputed from source call sites: 27 `w25tx_statx(` calls
== `sx=27`; 18 `n_dr++` sites (mkdir x3 + symlink x1 +
open x5 + close x4 + unlink x2 + rmdir x3) == `dr=18`; 4
`n_mt++` sites (mount_tmpfs + mount_ramfs + umount2 x2) ==
`mt=4`. The cls `u=8` ledger is honest: want = 2 unlink + 1
dfd close + 3 rmdir + 2 mounted umounts -- the dfd close
rides u_ok, not dr (init.c :878-893).

### uapi constants

All real x86_64 numbers, verified against the header and
the wire: statx 332, mkdir 83, rmdir 84, unlink 87,
symlink 88, mount 165, umount2 166; AT_FDCWD -100,
AT_SYMLINK_NOFOLLOW 0x100, AT_NO_AUTOMOUNT 0x800,
AT_EMPTY_PATH 0x1000, AT_STATX_FORCE_SYNC 0x2000,
AT_STATX_DONT_SYNC 0x4000; STATX_TYPE..BASIC_STATS 0x7ff,
STATX_BTIME 0x800, STATX_ALL 0xfff, STATX_MNT_ID 0x1000;
S_IFMT 0170000 + the nibble set (IFIFO 001, ICHR 002, IDIR
004, IREG 010, ILNK 012); O_DIRECTORY 00200000, O_PATH
010000000; errnos 2/9/14/20/22; the 256-byte statx layout
with timestamp order atime@64/btime@80/ctime@96/mtime@112
(the persona prints at/ct/mt/bt from the correct members).

### Pack byte-exact

`bash tools/linux-guest/pack-w25-statx-initramfs.sh` on this
tree reproduces BOTH recorded shas byte-exact: init ELF
`06c413d57372d1aace7f1c89f57e49a308999516850863d328ee771d1327155d`,
cpio `bd4e4232c2ab6875ac5a08b505e96865792f3f1317ce8f10c17e34e46d326945`;
the member listing dev/proc/sys/init/console/null/ttyS0/zero
matches the recorded census (evidence: `pack-rerun.txt`).

### Host-kernel probe

Re-run on this box's kernel -- `Linux 6.8.0-1061-aws`, the
identical host the lane probed: ext4 `/` and tmpfs
`/dev/shm` STATX_ALL -> msk=1fff (btime filled); /proc,
/sys, the ramfs credentials mount (O_PATH+EMPTY_PATH door),
and a pipe end -> 17ff (no BTIME); devtmpfs /dev -> 1fff;
STATX_TYPE on ext4 `/` narrows to 17ff (floor + req&cap,
the lane's honest re-aim NOT the capability echo); the six
refusals verbatim -- missing path -ENOENT(-2), dirfd+"" w/o
AT_EMPTY_PATH -ENOENT(-2), closed dirfd -EBADF(-9), regular-
file fd + relative path -ENOTDIR(-20) (note: `fd, ""` is the
-ENOENT leg; the persona's `ent` passes a real relative
"x"), unknown flag 0x80000 -EINVAL(-22), FORCE_SYNC|
DONT_SYNC -EINVAL(-22), bad buffer -EFAULT(-14); O_PATH fd +
AT_EMPTY_PATH rc 0; /dev/console S_IFCHR rdev 5:1; pipe end
S_IFIFO|0600 msk=17ff (evidence: `host-probe.txt`).

### Novelty headline

At the lane's own base `8b6385d8c`: `git grep -i statx`
hits only host-side build logs (busybox/fakeroot configure
"checking for statx... yes") -- zero call sites anywhere in
tools/vmm_smoke/kernel sources. "statx(332) was never
called anywhere in the corpus" is TRUE; the STATX_ALL field
decode, the narrowing-to-floor rule, the EMPTY_PATH dirfd
door, the NOFOLLOW-vs-follow contrast, the btime-honesty
bound, the mnt_id cohort, and the refusal taxonomy are all
true firsts. (The init.c prologue's hedge "statx appeared
in the tree only inside w25-file-mmap's stat(2) basic-field
reads" is loose -- w25-file-mmap contains no statx token --
but the substantive claim stands; folded into F-4's class.)

### stage_span graft

Armed cell at review tip `58a78787d`: `base: 3888` /
`limit: 4079` = 191 slots == the true merged-tip demand
(174 PT_LOAD pages 147+16+11 + 16 stack + DDENV). The
verbatim `agent.ld` RUSTFLAGS + `--features w22-virtio-
console` union ELF rebuild on this tree reproduces sha256
`dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd`
byte-exact == the heal clause's recorded merged-tip measure.
The lane clause's own sha `d51fddaa..` is recorded verbatim
as the lane-tree measure ("the statx clause records its
lane-tree sha verbatim and stands honest"). The
F-W25FA-REV-1 critical class does NOT recur: the armed band
exactly covers real demand at the merged tip (evidence:
`stage-span-measure.txt`).

### Merge cascade

The integrator heal `fcf9c1e15` re-armed every stale
`"limit: 4077"` binding across the pin corpus (32 files +
live-cell sites -- spot-checked: every surviving `4077`
literal lives in provenance comments or the vfs-links
stale-binding test; zero live executable `4077` needles),
re-anchored the mremap/ppoll THR tuples, counted the w10
census 1002 -> 1003, and dropped the `%%SHA%%` placeholder
clause. The irq-delivery union tip then re-measured merged-
tip (dd506a66, band holds) and counted the census to 1004.
No cascade miss.

### Suite decomposition

The lane sidecar's paired record (base `8b6385d8c` FAILED
869 / head FAILED 918, comm 49 head-only / 0 base-only,
impl module green at head) decomposes to the sanctioned
classes: (a) superseded armed-literal pins bound to `limit:
4077` -- the integrator healed them all at merge; (b) END-
row/census-line/production-byte cascades incl. the w10 row
census and defect_n merge-cascade literals. Consistent with
every prior lane's record; this review's own paired legs are
in `base-failed.txt`/`head-failed.txt`/`suite-comm.txt`.

## Findings

All nn -- record-surface prose drift; no measured claim is
falsified. Each carries an expected-red `defect_*` pin
until a corr lane heals the surface.

### F-W25TX-REV-1 (nn): the doc's emit-discipline paragraph
re-introduces "on failure the stage mark is skipped" --
falsified (F-W25ST-REV-2 class, exact recurrence)

`docs/tracku/W25_STATX.md` (:129) claims the mark is
skipped on failure; the persona emits the mark
unconditionally with ok=<v> (a refusal stage prints its
negative rc and ok=1 on verdict true -- on failure the mark
would print ok=0 and STILL emit) BEFORE `if (!v_*) fail
(&ln, ...)` at all 25 stage sites; `w25tx fail <stage>` is
an additional line, and the persona parks. The healed
statfs doc records the correct wording verbatim ("the
stage mark emits unconditionally carrying ok=<v> ... then a
`w25st fail <stage>` abort line emits"). FIXED: the doc
records the honest emission order.
Pin: `defect_n_w25tx_rev1_doc_fail_skip_falsified`.

### F-W25TX-REV-2 (nn): "twenty-six" miscounts the 27
census arms across doc x2 + sidecar + commit

`docs/tracku/W25_STATX.md` :136 "counts the twenty-six
stage markers plus the cnt mark's three ledger fields" and
:189 "the twenty-six w25tx census arms"; sidecar
`w25-statx.cmd.txt` :52 "all 26 stage marks + cnt/all"
(would be 28); commit `46c8e0597` body "green on all 26
stages" (while its own census line says "27 marks"). The
machinery and wire both count 27: 30 decls = 27 mark
counters + 3 ledger; 27 unguarded arms x2 sites; the wire
emits exactly 27 marks ini..all; the TRACK-U row itself
says "the twenty-seven arms". (Statfs convention counts all
20 arms as "the twenty stage markers" -- statx's parallel
is twenty-seven.) FIXED: surfaces name 27.
Pin: `defect_n_w25tx_rev2_stage_count_26`.

### F-W25TX-REV-3 (nn): the impl pin's mkd asserts swap the
labels -- `rc3` named "symlink rc", `lr` named "readlink
rc"

`kernel/tests/r01a-host/src/r_w25_statx.rs` :507 names rc3
"mkd symlink rc != 0" where rc3 binds the THIRD mkdir's
return (`long r3 = w25tx_mkdir("/w25tx.sw")`, init.c :355),
and :509 names lr "mkd readlink rc != 0" where lr binds
`w25tx_symlink()`'s return (init.c :367) -- the labels are
swapped, and the lane has no readlink door at all (readlink
is w25-vfs-links'/w25-unshare's door; this persona never
calls it). FIXED: each assert names the door it actually
checks.
Pin: `defect_n_w25tx_rev3_pin_lr_readlink_mislabel`.

### F-W25TX-REV-4 (nn): the doc's ledger gloss invents
"readlink/pipe" ops among the eighteen

`docs/tracku/W25_STATX.md` :123 "eighteen fd/dir ops:
open/close/readlink/pipe legs" -- the 18 `n_dr++` sites are
really mkdir x3 + symlink x1 + open x5 + close x4 + unlink
x2 + rmdir x3; no readlink and no pipe op is ledgered (the
pip leg is a statx door, and the dfd close rides u_ok --
the init.c ledger comment :925-940 enumerates honestly).
FIXED: the gloss names the real ops.
Pin: `defect_n_w25tx_rev4_doc_ledger_readlink_pipe`.

### F-W25TX-REV-5 (nn): the pack header records "TYPE-only
-> full mask" -- misstates the narrowing

`tools/linux-guest/pack-w25-statx-initramfs.sh` header :16-17:
"the narrow-request advisory (TYPE-only -> full mask)" --
the wire records `w25tx nrm req=0001 msk=17ff`: a TYPE-only
ask narrows to the BASIC_STATS|MNT_ID floor (17ff), not the
full 1fff capability mask the lane's own vocabulary uses
("full mask 1fff" on rootfs). FIXED: the comment names the
floor.
Pin: `defect_n_w25tx_rev5_pack_comment_full_mask`.

## Deliverables

- This doc + evidence `kernel/logs/rev-w25-statx/`:
  needle-slices.txt (marks/hush/done/teardown verbatim),
  source-audit.txt (persona + census machinery), host-
  probe.txt, pack-rerun.txt, stage-span-measure.txt,
  base-failed.txt + head-failed.txt + suite-comm.txt.
- `kernel/tests/r01a-host/src/r_rev_w25_statx.rs`: green
  re-derivation pins (18) + the five `defect_*` expected-red
  pins.
- TRACK-U +1 END row `| w25-statx-rev |`; lib.rs x3 admits
  (sorted MODS `r_rev_w25_statx`, pair-adjacent ROWS
  `| w25-statx-rev |` after `| w25-statx |`, END decl +
  lane comment); `.gitignore` +2 negations
  `!kernel/logs/rev-w25-statx/**/*.{log,txt}`; sidecar
  `kernel/logs/solo-integration/rev-w25-statx.cmd.txt`.
- This lane's own +1 END row puts the live w10 census pin
  (asserts `|` rows == 1004) into expected-red at head --
  the same END-row cascade class every lane records; the
  integrator re-heals at this review's merge.

## Corrective addendum (corr-w25-statx)

Lane `corr/w25-statx` (branched off
`origin/wave1/integration` tip `4434f9cef` -- the tip
carrying this review's own merge `bafeafc4a` plus the
integrator heals, so no fuse was needed) closes all five
findings; every finding was record-surface prose drift --
nothing in the measured contract was falsified. The frozen
`defect_n_w25tx_rev*` pins assert the healed states and all
five hold at this lane's head. Closures keyed to the FIXED
clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25TX-REV-1 | CLOSED | `docs/tracku/W25_STATX.md`'s mark-discipline paragraph now records the true emission order -- the stage mark emits unconditionally carrying ok=<v> (on failure it prints ok=0), then a `w25tx fail <stage>` abort line emits and the persona parks; the emit-then-fail structure is re-derived host-side at all 25 `fail(&ln, ...)` sites in `w25-statx-init.c` (each preceded by a fresh `w25_ln_flush(&ln)`; the two late-pass flushes are cnt + all) |
| F-W25TX-REV-2 | CLOSED | the twenty-six miscount is gone from every surface it touched -- `docs/tracku/W25_STATX.md` now names the twenty-seven stage markers and the twenty-seven w25tx census arms, `kernel/logs/solo-integration/w25-statx.cmd.txt` names all 25 stage marks + cnt/all (=27 counted marks), and the impl pin's own comments name twenty-seven; the merged commit body's stale count is history and stands as the review records |
| F-W25TX-REV-3 | CLOSED | the impl pin's mkd asserts now name the doors they actually check -- rc2 `mkd mkdir2 rc != 0` (the /w25tx.t mkdir), rc3 `mkd mkdir3 rc != 0` (the /w25tx.sw mkdir), lr `mkd symlink rc != 0` (`w25tx_symlink()`'s return); the swapped labels are gone and rc2's same-class "open rc" mislabel is healed under the same FIXED clause |
| F-W25TX-REV-4 | CLOSED | `docs/tracku/W25_STATX.md`'s dr gloss now names the real decomposition -- eighteen fd/dir ops: mkdir x3 + symlink x1 + open x5 + close x4 + unlink x2 + rmdir x3, cls's dfd close riding u_ok -- recomputed from the 18 `n_dr++` call sites; no readlink call exists and no pipe op rides the dr ledger |
| F-W25TX-REV-5 | CLOSED | `tools/linux-guest/pack-w25-statx-initramfs.sh`'s header comment now names the narrow-request floor -- a TYPE-only ask yields the BASIC_STATS|MNT_ID floor `0x17ff` (the wire's `w25tx nrm req=0001 msk=17ff`), not the 1fff full mask |

Defect pins:
`defect_n_w25tx_rev1_doc_fail_skip_falsified`,
`defect_n_w25tx_rev2_stage_count_26`,
`defect_n_w25tx_rev3_pin_lr_readlink_mislabel`,
`defect_n_w25tx_rev4_doc_ledger_readlink_pipe`,
`defect_n_w25tx_rev5_pack_comment_full_mask` in
`kernel/tests/r01a-host/src/r_rev_w25_statx.rs` -- all
five flip green lane-side (paired base-vs-head suite
comm, verbatim under `kernel/logs/corr-w25-statx/`).
