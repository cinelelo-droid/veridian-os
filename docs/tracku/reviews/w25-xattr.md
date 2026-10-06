# REVIEW -- w25-xattr (rev-w25-xattr)

Hostile independent review of the merged `feat/w25-xattr` lane:
merge `0c969804f` ("Merge pull request #542 from
cinelelo-droid/feat/w25-xattr"), parents `63ef2a1cf` (the
integration side: the corr-w25-mount-api merge) and `7078b4827`
(the post-fusion lane tip; lane branched off `25a45ab45`, fused
at `e32cdb587`+`5c568416a` onto `6e4860ef8` -- the
rev-w25-cap-prctl merge tip; the pre-fuse lane commits are not
in this clone). Reviewed tree: `review/w25-xattr` cut at
`0c969804f` -- the wave1/integration tip, which is the reviewed
merge itself. Every claim below was re-derived from committed
bytes and the carrier log -- none of the lane's recorded numbers
were trusted.

**VERDICT: REVISE -- 0C/0M/0m/4nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-xattr/
  carrier-release.host-smp1-m768.log` is 100,150 lines, sha256
  `4d3ecf983eec431841f82d16f055193cfab73e9fca7638e3937bbab053784d94`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail
  :100150 = `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT`, `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`, `smp=1`/`memory_mib=768`,
  mode `linux-guest-carrier`, the verbatim qemu command line
  (`-accel kvm -cpu host -m 768M -smp 1`). Zero real
  panic/Oops/`BUG:`/`vec=0xd` lines (the three `BUG` substring
  hits are `[TIMER DEBUG]` at :206/:208/:210).
- **All nineteen census marks byte-exact at their own line
  numbers, in wire order, singleton.** `w25xa ini pid=1 ppid=0
  ok=1` :33064 -> `mnt rc=0 ok=1` :33946 -> `sd fd=3 wr=5 cl=0
  ln=0 ok=1` :35135 -> `set rc=0 ok=1` :36017 -> `get sz=5 rc=5
  eq=1 txt=hello ok=1` :37339 -> `up2 src=0 vrc=6 eq=1 ok=1`
  :38485 -> `lst rc=11 hit=1 ok=1` :39521 -> `eno rc=-2 ok=1`
  :40424 -> `ndt rc=-61 ok=1` :41350 -> `crp cr=-17 rp=-61 ok=1`
  :42430 -> `lsu rc=-1 ok=1` :43333 -> `lnk src=0 fol=-61 v=3
  eq=1 hit=1 ok=1` :44743 -> `fds fd=3 src=0 grc=2 eq=1 hit=1
  ok=1` :46131 -> `rmv rc=0 vrc=-61 ok=1` :47189 -> `lrm rc=0
  vrc=-61 ok=1` :48247 -> `frm rc=0 vrc=-61 cl=0 ok=1` :49415 ->
  `cls rc=0 ok=1` :50296 -> `cnt sx=8 gx=10 lx=3 rx=3 ok=1`
  :51530 -> `all ini=1 ... cnt=1 ok=1` :54657 -> census `w25xa
  done: ini=1 ... bnd=0 ... all=1 sx=8 gx=10 lx=3 rx=3` :100142
  -> teardown :100150. Every `w25xa <stage>` needle is a
  singleton; no `w25xa fail` mark class exists and no `w25xa bnd
  ` mark emitted (bnd=0 -- the refusal door never fired).
- **Field-exact decodes.** ini: pid 1 parentless. mnt: tmpfs at
  /t rc 0. sd: open /t/f O_CREAT|O_TRUNC -> fd 3, write 5
  ("seed\n"), close 0, symlink /t/l -> f rc 0 (`ln=0`). set:
  setxattr(user.w25xa, "hello") rc 0. get: NULL size probe -> 5,
  real read "hello" byte-exact (sz=5 rc=5 eq=1). up2: same-name
  re-set "w25xa2" re-read byte-identical (src=0 vrc=6 eq=1).
  lst: listxattr returns 11 bytes, "user.w25xa" found in the
  NUL-separated list (hit=1). eno: setxattr on absent file ->
  -ENOENT verbatim. ndt: getxattr bogus name -> -ENODATA. crp:
  XATTR_CREATE on live -> -EEXIST (cr=-17) + XATTR_REPLACE on
  absent name -> -ENODATA (rp=-61) -- the honest bounds pair.
  lsu: lsetxattr user.* on the symlink -> -EPERM. lnk: the
  link-not-target trio -- lsetxattr trusted.* on the link writes
  the link's own table (src=0), the following getxattr on the
  same path resolves to the target and earns -ENODATA (fol=-61),
  lgetxattr reads "lnk" back (v=3 eq=1) and llistxattr lists it
  (hit=1). fds: fsetxattr/fgetxattr via the open fd -- "fd"
  byte-exact (grc=2 eq=1) + flistxattr hit=1. rmv/lrm/frm:
  removexattr/lremovexattr/fremovexattr each rc 0 each followed
  by the -ENODATA verify (vrc=-61 x3). cls: close rc 0. cnt:
  the persona's own call ledger -- 8 set-class doors, 10
  get-class, 3 list-class, 3 remove-class. all: every stage
  counted.
- **Census machinery.** `vmm_smoke/src/linux_leg.rs`: 24 counter
  decls (:13558-13577 the 19 stage+bnd counters, :13581-13584
  the sx/gx/lx/rx ledger counters); twenty unguarded
  `contains("w25xa <stage> ")` arm needles at EACH of the two
  drain sites -- the THR-line drain (:18121-18183) and the
  tail-flush mirror (:23811+), 40 arms total;
  `w25xa_dec_field` (:11043) is fed by the `w25xa cnt ` mark at
  both sites (sx/gx at :18177-18178 + :23867-23868, lx/rx
  adjacent); the `[vmm_smoke] w25xa done:` print (:26347) sits
  after `w25cp done:` (:26299) after `w25ma done:` (:26249) in
  source order -- the chronological lane order.
- **uapi constants correct.** `w25-xattr-uart.h`: syscall nrs
  setxattr 188 / lsetxattr 189 / fsetxattr 190 / getxattr 191 /
  lgetxattr 192 / fgetxattr 193 / listxattr 194 / llistxattr
  195 / flistxattr 196 / removexattr 197 / lremovexattr 198 /
  fremovexattr 199 + symlink 88 + umount2 166 -- all match
  `/usr/include/x86_64-linux-gnu/asm/unistd_64.h` on this box.
  `XATTR_CREATE 1` / `XATTR_REPLACE 2` match
  `/usr/include/linux/xattr.h`; EPERM 1 / ENOENT 2 / EEXIST 17 /
  ENOSYS 38 / ENODATA 61 / EOPNOTSUPP 95 match the asm-generic
  errno headers.
- **Persona + pack honest.** `w25-xattr-init.c` (724 lines):
  every counted mark emits after its stage's own rc check
  carrying the rc verbatim; `w25xa_refused` (-ENOSYS) /
  `w25xa_refused_hard` (+EPERM) -> `bound_and_park`; `_start`
  naked asm entry; the literal values "hello"/"w25xa2"/"lnk"/
  "fd"/"seed\n" all present. Call-site counts match the wire
  ledger exactly: 8 set-class call sites, 10 get-class, 3
  list-class, 3 remove-class vs `cnt sx=8 gx=10 lx=3 rx=3`.
  The pack script re-ran byte-exact this review: init ELF
  15,312 bytes sha256
  `cc5303196247db4c11217bdb2b09dae138ccdb7b965ab50fcc8f3306912cadbe`,
  initramfs.cpio 16,384 bytes sha256
  `d88b76fd596c4049aa89ffd74643ec2698fe9e95155d69b28fc8c898badf0ad7`
  (entries dev/proc/t/init/dev-console/dev-null/dev-ttyS0/
  TRAILER, zeroed mtime/uid/gid -- the reproducible newc
  writer); script mode 100755.
- **Merge scope = the declared 21 files**, zero
  kernel/src/shared/libveridian/pm bytes: `.gitignore`,
  TRACK-U, the lane doc, `init/src/loader.rs` (the sanctioned
  stage_span mega-line surface), the sidecar, the carrier + 6
  suite evidence files under `kernel/logs/w25-xattr/`,
  `kernel/tests/r01a-host/src/lib.rs` + `r_w25_xattr.rs`, pack +
  init.c + uart.h under `tools/linux-guest/`,
  `vmm_smoke/src/linux_leg.rs` (270-line pure append -- zero
  deletions). The merge's own `.gitignore` tail is clean (zero
  conflict-marker lines).
- **stage_span prov chain byte-exact at the merged tip.** Armed
  `limit: 4063` at `init/src/loader.rs:2804` with the
  fused-union clause: 158 PT_LOAD pages (132+15+11) + 16 stack
  + DDENV = demand 175, band 3888..4063, ELF sha256
  `97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc`
  -- REBUILT THIS REVIEW byte-exact from the merged tip
  (`agent.ld` RUSTFLAGS + `--features w22-virtio-console`,
  filesz 0x84000/0xee08/0xa9c8 = 132/15/11 pages by
  readelf per-segment ceil(filesz/4096) + 16 + 1). The
  recorded lane-tip sha `79ee9bc9...de93858f` is verbatim in
  the lane doc; the pre-fuse lane commits are not in this
  clone so that one is recorded-verbatim-unverified (the
  demand arithmetic 132+15+11=158+17=175 -> 4063 IS verified,
  and the fused-tip sha is byte-exact).
- **Host syscall-sequence repro byte-exact.** The persona's
  exact xattr door sequence run under `sudo unshare -mpf` on
  this box's kernel reproduces every wire rc: mnt=0 lnk=0
  set=0 probe=5 get="hello" up2=0 re2="w25xa2" lst=11 hit=1
  eno=-ENOENT ndt=-ENODATA CREATE=-EEXIST REPLACE=-ENODATA
  lsu=-EPERM lsT=0 gTt=-ENODATA lgT="lnk" lls hit=1 fsx=0
  fgx="fd" fls=11 rmv=0+rmv2=-ENODATA lrm=0+lrm2=-ENODATA
  frm=0+frm2=-ENODATA umt=0 -- including the
  REPLACE-on-absent-file -ENOENT path-resolution ordering the
  sidecar claims the strace smoke caught. (Unprivileged userns
  run returns -EPERM on trusted.*: no init-userns
  CAP_SYS_ADMIN -- consistent with xattr_permission, not a
  defect.)
- **Early-wire hush + foreign feeds disclosed honestly.**
  `w25nz printk-mute rc=1` :30319, `w25nz echo-off n/a` :31235,
  `w25nz mounts=4` :32006 -- all before ini, none counted. The
  inert foreign staged feed `w24 hvc0in staged n=34` sits at
  :4484. Sibling `done:` census lines print honest all-zeros
  (56 of 59 `w25* done:` lines; the nonzero exceptions are
  w25rtc's own boot probes, w25mf's u64::MAX refusal
  sentinels, and this lane's w25xa).
- **Novelty verified.** Zero `w25xa ` marks and zero
  setxattr/getxattr/listxattr/removexattr door names anywhere
  in `tools/linux-guest/`, `vmm_smoke/`, `init/`, `kernel/src/`
  at the merge parent `63ef2a1cf`.
- **Paired-diff head-only class = the lane's own kind.** The
  committed `comm-head-only.txt` (34 names) and
  `comm-postfuse-head-only.txt` (45 names) are all
  foreign-corr scope guards + superseded stage_span pins (the
  class a lane trips by adding census arms); both
  `comm-healed.txt` files are empty. My own paired diff at
  this review's tip is recorded in
  `kernel/logs/rev-w25-xattr/`.

## FINDINGS

### F-W25XA-REV-1 (nn): the sidecar's second GOAL-EVIDENCE block
cites mark line numbers that do not exist

`kernel/logs/solo-integration/w25-xattr.cmd.txt` :39-56
carries a second slice of the marks under positions
:33068-:33136 -- every stage at a fixed 4-line stride starting
4 lines after the real `ini` mark at :33064. In the committed
carrier log those line numbers contain `[HYP]`/`[vmm_smoke]`
lines, NOT `w25xa` marks: the real marks sit at :33946-:54657
(verified byte-exact in the block directly above, :20-38). The
bogus block entered at the lane's second commit `5c568416a`
("sidecar gate tails + paired suite evidence"); the first
commit `e32cdb587`'s sidecar carries only the true positions.
Fabricated or stale-pasted evidence on the record surface --
the block presents itself as carrier-log slices but its line
numbers resolve to foreign lines.

FIXED state: the sidecar's evidence slice carries the true
line numbers (or the duplicated block is dropped). Pin:
`defect_n_w25xa_rev1_sidecar_mark_block`.

### F-W25XA-REV-2 (nn): the `Re-aim (w25-xattr union)` clause is
committed TWICE in the loader mega-line

`init/src/loader.rs:2804` carries the w25-xattr clause at two
positions: once between the w25-cap-prctl clause and the
integrator-ext-virtq clause (clause index 55 of 58), and once
again after the ext-virtq clause (index 57, the chronological
position the lane doc itself claims -- "the mega-line carries
the clause chronologically after the integrator-ext-virtq
clause"). The two copies differ only by one byte (`...aabcc*/`
vs `...aabcc */` trailing space). The duplication is
lane-authored at its own fuse: `e32cdb587` (the fused lane
commit replaying the lane onto `6e4860ef8`, which already
carried the ext-virtq clause) grafted the clause in both the
stale pre-ext-virtq position and the correct post-ext-virtq
position; merge parent `63ef2a1cf` has zero copies and the
merge `0c969804f` only carried the lane's doubled text
through. Same committed-drift-on-the-junction-surface class as
rev-w25-cap-prctl F-4 (committed diff3 markers), but authored
by the lane's fuse, not a landing merge.

FIXED state: exactly one `Re-aim (w25-xattr union)` clause,
sitting after the ext-virtq clause. Pin:
`defect_n_w25xa_rev2_loader_clause_dup`.

### F-W25XA-REV-3 (nn): the "twenty stage marks" overcount,
recorded on three surfaces

The census machinery arms TWENTY counter scans -- 19 stage
marks (ini..all) plus the `bnd` refusal-door counter, which
never emitted a mark (bnd=0; zero `w25xa bnd ` lines on the
wire). Three record surfaces overcount it as "twenty stage
marks + a separate bound door":

- lane doc `W25_XATTR.md` :91-92: "counts all twenty stage
  marks plus the refusal-door counter" -- reads 20+1 = 21 for
  a census line carrying 20 counted fields.
- sidecar `w25-xattr.cmd.txt` :121: "All twenty stage
  counters are 1" -- but `bnd=0` stands in the same census
  line it quotes; the counters that are 1 number nineteen.
- TRACK-U impl row marks enumeration lists
  `ini/mnt/.../frm/bnd/cls/cnt/all` -- `bnd` embedded inside
  the marks list as if a `w25xa bnd` mark existed on the
  wire; the sibling convention writes it honestly (e.g. the
  w25-cap-prctl row: "marks ini/get/.../all + bnd refusal
  door").

The impl pin file's own wording is honest both times it
speaks ("the twenty stage markers" = the 20 counters, :35;
"the twenty per-stage marker scans" = the 20 arm scans,
:102) -- the count "twenty" is only wrong where a surface
adds the bound door on top or asserts all-ones.

FIXED state: the three surfaces record nineteen stage marks
plus the bnd counter (or drop the count), and the row lists
bnd as the refusal door, not a mark. Pin:
`defect_n_w25xa_rev3_twenty_overcount`.

### F-W25XA-REV-4 (nn): "fifty zeroed" sibling censuses --
actual count is 56

`kernel/logs/solo-integration/w25-xattr.cmd.txt` :195-196:
"The sibling lanes' censuses print all-zero on this run
(fifty zeroed `[vmm_smoke] w25** done:` lines; e.g. ...)".
The committed carrier carries 59 `w25* done:` lines, of
which 56 print all-zero; the three exceptions are `w25rtc`
(idx/probe counters the rtc leg always runs at boot), `w25mf`
(18446744073709551615 = u64::MAX refusal sentinels -- the
never-ran honest shape), and this lane's own `w25xa`. The
miscount is whatever granularity is read: 50 is neither 56
all-zero lines, nor 58 non-w25xa lines, nor 59 total. Off-by-
record on the same convention class as F-3 (the sibling
reviews charge literal counts at face value).

FIXED state: the count reads 56 (or the claim drops the
number). Pin: `defect_n_w25xa_rev4_zeroed_count`.

## Checked-and-waived

- The lane doc's recorded lane-tip ELF sha `79ee9bc9..` is
  verbatim-unverified here -- the pre-fuse lane commits were
  orphaned by the fuse rebase and are not in this clone. The
  arithmetic it rides (132+15+11 = 158 PT_LOAD + 16 + 1 =
  demand 175) and the fused-tip sha `97f0477c..` both verify
  byte-exact, so the record is consistent with measurement.
- The persona binary cannot run inside a plain user+mount
  namespace (it needs the initramfs console nodes and init-ns
  CAP_SYS_ADMIN for trusted.*); the sidecar's "host-verified"
  claims were re-derived via the equivalent syscall sequence
  under `sudo unshare -mpf`, which reproduces every rc
  byte-exact. Honest methodology, verified.
- `bnd=0` on the wire while a `bnd` scan arm exists is the
  honest refusal-door-never-fired shape; the census print
  carries it explicitly. Not a defect (the F-3 surfaces are
  the places that misdescribe it).
- The `w25mf done:` u64::MAX sentinel fields and `w25rtc`'s
  always-on probe counters explain themselves on the wire;
  they are why F-4's true count is 56 and not 58/59.
- `.gitignore` at the merged tip is clean -- the
  corr-w25-process-vm marker class charged as
  F-W25CAP-REV-4 healed; nothing to re-charge.

## Verdict

**REVISE -- 0C/0M/0m/4nn.** Zero evidence defects: every
counted mark, every field decode, the census machinery, the
persona bytes, the pack re-run, the merged-tip stage_span ELF
rebuild, the host syscall sequence, the merge scope, and the
ledger literals all re-derive byte-exact. Four record-surface
falsities pinned expected-red for the corrective lane.

## Own-lane record

- pins: `kernel/tests/r01a-host/src/r_rev_w25_xattr.rs` --
  10 green re-derivation tests + 4 `defect_*` tests asserting
  FIXED states (expected-red until corr) + 3 own-record tests
  = 17 tests; lib.rs x3 (sorted MODS insert after
  `r_rev_w25_vcpu_inject`, pair-adjacent ROWS insert
  `| w25-xattr-rev |` after `| w25-xattr |`, END decl
  `pub mod r_rev_w25_xattr;` appended with the hatch comment).
- TRACK-U +1 END row `| w25-xattr-rev |`.
- `.gitignore` +2 `!kernel/logs/rev-w25-xattr/**/*.{log,txt}`.
- sidecar `kernel/logs/solo-integration/rev-w25-xattr.cmd.txt`
  with gate tails; evidence under `kernel/logs/rev-w25-xattr/`
  (needle slices, source audit, paired suite comm + failed
  lists).
- gates: paired base-vs-head `--lib` suites (base = detached
  `63ef2a1cf` worktree, head = this review tip), abi-freeze,
  rustfmt on the authored pin file only, US-ASCII on all
  authored files.
- ZERO kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored; ZERO impl-pin/doc edits.

## Corrective addendum (corr-w25-xattr)

Corrective lane `corr/w25-xattr` closing the four
findings, branched off `origin/wave1/integration` tip
`62ef731dd` (this review's own merge). All four record
falsities are fixed verbatim on their surfaces; every
committed wire byte and the runtime evidence stand. Zero
edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25XA-REV-1 (nn) | CLOSED | The duplicated second GOAL-EVIDENCE block citing every mark at :33068-:33136 on a 4-line stride is dropped from `kernel/logs/solo-integration/w25-xattr.cmd.txt`; the surviving slice (:20-38) is the true one and every `:NNNNN` `w25xa` citation left in the sidecar resolves to a `w25xa` line at that carrier line number (verified against `kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log`). |
| F-W25XA-REV-2 (nn) | CLOSED | `init/src/loader.rs`'s stage_span mega-line now carries exactly one `Re-aim (w25-xattr union)` clause, seated after the `integrator, ext-virtq` clause and before the `w25-userfaultfd` clause -- the chronological seat the review describes. At this lane's base the union merges had already dropped the duplicate's text, leaving the stale pre-ext-virtq copy plus two orphaned `*/` closers (`aabcc*/ */` and `f1eb13 */  */`); the relocation restores the clause verbatim (the `aabcc */` tail variant) and cleans both orphans. |
| F-W25XA-REV-3 (nn) | CLOSED | All three surfaces record nineteen stage marks plus the `bnd` refusal-door counter: the lane doc (`W25_XATTR.md`) now reads "all nineteen stage marks", the sidecar reads "All nineteen stage counters are 1" (its own quoted census line carries bnd=0), and the TRACK-U impl row lists `.../frm/cls/cnt/all + bnd refusal door` -- `bnd` no longer glued inside the marks enumeration (the sibling "+ bnd refusal door" convention). |
| F-W25XA-REV-4 (nn) | CLOSED | The sidecar now records the true count -- 56 all-zero `[vmm_smoke] w25* done:` lines of the 59 on the committed carrier (the nonzero three: `w25rtc`'s boot probes, `w25mf`'s u64::MAX refusal sentinels, and `w25xa` itself). |

Defect pins: `defect_n_w25xa_rev1_sidecar_mark_block`,
`defect_n_w25xa_rev2_loader_clause_dup`,
`defect_n_w25xa_rev3_twenty_overcount`,
`defect_n_w25xa_rev4_zeroed_count` (all four flipped
green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_xattr.rs`. The
corr module
`kernel/tests/r01a-host/src/r_corr_w25_xattr.rs`
re-derives the healed states host-side.
