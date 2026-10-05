# REVIEW: w25-splice (hostile independent review)

Lane reviewed: `feat/w25-splice`, merged onto
`wave1/integration` at merge `a46027d44` (parents
`60160baa9` / `e685d9d0f`; PR #445). This review lane cut
from `origin/wave1/integration` tip `a46027d44` -- the
splice merge itself -- so every anchor below is verified
against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-splice/carrier-release.host-smp1-m768.log`
(sha256
`8ee20fa0e181eb73fb57e56917f9f5682ef19384fb3ec4ac0fa86242b0069ce2`,
111,400 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/w25-splice/carrier-release.host-smp1-m768.cmd.txt`
(timeout_s=3600, iter1_terminal_marker=observed,
marker_misses=0, exit_status=0).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the thirteen `w25sp` wire marks was
re-extracted at its own line number and traced to its
emitter literal in the committed `w25-splice-init.c`. The
persona's syscall numbers (splice/tee/vmsplice/pipe2 =
275/276/278/293), the SPLICE_F_* flag values
(MOVE/NONBLOCK/MORE/GIFT = 0x01/0x02/0x04/0x08), and the
six-argument door's arg6-on-r9 convention were re-checked
against the x86_64 syscall table and the kernel's own
syscall ABI rather than trusted. The emit-then-check
ordering of every abort-capable stage was read line by
line, not inferred from the census arms. The thirteen
census arms were audited at both uart scan sites with
their `<stage> fail` exclusions and dead-guard absence.
The persona was rebuilt byte-for-byte from the committed
sources and matched the sidecar's recorded init hash; the
disk.img/cpio non-determinism was re-run twice and the
disclosure read against the produced bytes. The merge
window `a46027d44^1..a46027d44` was enumerated file-by-
file for production bytes. The carrier was
negative-scanned for fail marks, vec=0xd/0xe records, and
panic/oops/BUG substrings; the two garbled hush marks were
byte-compared against their emit literals.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 5 notes

The substantive claim is TRUE and pinned: the first
splice/vmsplice/tee zero-copy end-to-end ran inside the
real buildroot guest -- `pipe2(O_NONBLOCK|O_CLOEXEC)`
minting r=6/w=7, the 8192-byte pattern transiting
fd->pipe->fd kernel-side only with read-back byte-exact
(`sp1`/`sp2 rc=8192`, `cmp eq=1`), `vmsplice` gifting a
two-iovec range (5196 = 3000+2196) that lands byte-exact,
and `tee` duplicating 4096 bytes non-consumingly (a==b on
both pipe reads). The census machinery honestly recounts
all thirteen raw marks at both uart scan sites. One
mechanism-isolation gap on a headline claim and five
record imprecisions are filed as `defect_*` pins asserting
the FIXED state (expected-red until a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All thirteen persona marks re-extracted from the committed
carrier, each exactly once, each at its own line, in wire
order:

```
:46898  w25sp init pid=1 ppid=0
:47961  w25sp pw tries=0
:49643  w25sp mnt rc=0 dev=vda1 fstype=ext4
:51281  w25sp mkf sfd=3 dfd=4 vfd=5 n=8192
:52508  w25sp pip rc=0 r=6 w=7
:53951  w25sp sp1 n=8192 rc=8192 ok=1
:55425  w25sp sp2 n=8192 rc=8192 ok=1
:56782  w25sp cmp n=8192 eq=1 ok=1
:58344  w25sp ein rc=-11 fl=00000002 ok=1
:60523  w25sp eou fill=65536 rc=-11 fl=00000002 drn=65536 ok=1
:62108  w25sp vms rc=5196 n=5196 eq=1 ok=1
:63909  w25sp tee rc=4096 a=4096 b=4096 eq=1 ok=1
:66794  w25sp all pw=1 mnt=1 mkf=1 pip=1 sp1=1 sp2=1 cmp=1
        ein=1 eou=1 vms=1 tee=1 ok=1
:111392 [vmm_smoke] w25sp done: ini=1 pw=1 mnt=1 mkf=1 pip=1
        sp1=1 sp2=1 cmp=1 ein=1 eou=1 vms=1 tee=1 all=1
:111400 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
        (last line of the 111,400-line carrier)
```

Every mark greps back to its literal emitter in
`w25-splice-init.c` (init/pw/mnt/mkf/pip emits in
`w25_main`; the chain emits sp1/sp2/cmp/ein/eou/vms/tee/all
at :264-/:283-/:296-/:326-/:356-/:389-/:421-/:454-). No
mark is a constructed host string. `init pid=1 ppid=0` is
a real pid-1 persona (not a busybox shell).

### Claim 2: the splice chain is a real syscall path, not stubs

- `w25-splice-uart.h` binds `W25_SYS_splice 275`,
  `W25_SYS_tee 276`, `W25_SYS_vmsplice 278`,
  `W25_SYS_pipe2 293` -- the exact x86_64 syscall table
  entries (verified against the table, not trusted).
  `SPLICE_F_MOVE/NONBLOCK/MORE/GIFT = 0x01/0x02/0x04/0x08`
  match the linux uapi; `W25_EAGAIN 11`,
  `O_CLOEXEC 0x00080000` correct.
- The six-arg door `w25_sc6` rides arg6 on r9 via
  `register ... __asm__("r9")` -- the kernel's own syscall
  entry convention -- and clobbers rcx/r11 exactly like
  the real `syscall` insn. The 16-byte `w25_iovec`
  (base+len) matches the kernel ABI.
- The semantics cannot be stubbed: `sp1`/`sp2` move 8192
  bytes through the pipe kernel-side (no read() buffer ever
  holds them -- cmp's byte-exact verify reads the dst FILE,
  not the pipe); `tee rc=4096 a=4096 b=4096` is the
  non-consumption proof (pipe A drained after tee still
  yields the pattern); `eou drn=65536 == fill=65536` proves
  the write()-packed fill really transited. A stub door
  cannot mint any of these.

### Claim 3: the census recounts evidence -- with one honesty caveat on the abort path

The leg's thirteen counters (`w25sp_ini`/`_pw`/`_mnt`/
`_mkf`/`_pip`/`_sp1`/`_sp2`/`_cmp`/`_ein`/`_eou`/`_vms`/
`_tee`/`_all`) ride both uart scan sites (the THR-line arm
~:15399-15444 and the tail-flush mirror ~:19639-19684) and
print once at :21041 in the recorded wire field order.
Carrier census :111392 reports all thirteen = 1 --
matching exactly one mark each. The `done` print is
host-side, not a uart line, so it cannot self-count.

The census ARM exclusion shape is real: exactly the four
abort-capable stages (pw/mnt/mkf/pip -- matching the four
real fail marks in the persona) carry
`!contains("<stage> fail")` on both arms, and the nine
non-abort stages are unguarded at both sites (no dead
guards). BUT the exclusion guards only the fail LINE:
every guarded stage emits its counted mark unconditionally
BEFORE the fail check (`w25sp pw tries=` :180 precedes the
`pw fail` branch :184; `mnt rc=` :194 < `mnt fail` :199;
`mkf sfd=` :225 < `mkf fail` :235; `pip rc=` :243 <
`pip fail` :251). On a mount/pipe failure the wire would
carry BOTH `w25sp mnt rc=-22` AND `w25sp mnt fail` and the
census would still report mnt=1 -- the abort counts. The
doc's census paragraph claims "an abort mark can never
count as its stage" -- literally true only for the fail
line; a failed stage's stage mark still counts. Filed as
F-W25SP-REV-2 (n; the doc wording is weaker than the sysv
lane's falsified "an aborted leg" claim -- the abort MARK
itself is indeed excluded, only the stage mark survives).

### Claim 4: the persona rebuilds; the image is honestly non-deterministic

`pack-w25-splice-initramfs.sh` (gcc `-static -nostdlib
-ffreestanding -fno-stack-protector -fno-pie -no-pie -Os
-Wall -Wextra` + a hand-rolled python newc/070701 cpio
writer + `E2FSPROGS_FAKE_TIME=0 mke2fs -t ext2 -b 1024
-N 16 -O none` for the embedded disk.img) rebuilt from
committed source produces a byte-identical init (sha256
`0470964b8e19d20d8e686e5304c67232fcdca640fc5583a3dde55c3e2ba99607`,
verified this lane) matching the sidecar. Two repacks of
the image/cpio differ run-to-run (s_hash_seed class) --
and the sidecar records exactly that: "reproducibly-
generated, NOT byte-deterministic: the s_hash_seed class
charged in rev-w25-inotify" with per-run shas (fs.img
`449e3789...`, cpio `d4003871...`). The disk.img decodes
as claimed (MBR type-0x83 @byte450, LBA 128 x 256 sectors,
`VERIDIAN-W25SP-IMG` tag at sector 1, ext2 magic 0xEF53).
Honest.

### Claim 5: zero production bytes in the merge

`git diff a46027d44^1..a46027d44` enumerates exactly the
sanctioned lane surfaces: `tools/linux-guest/src/
w25-splice-init.c` + `w25-splice-uart.h` (new persona),
`tools/linux-guest/pack-w25-splice-initramfs.sh` (new
packer), `vmm_smoke/src/linux_leg.rs` (13 counters, two
scan arms, one print -- declared test domain),
`kernel/tests/r01a-host/src/r_w25_splice.rs` + lib.rs
admits (MODS sorted, ROWS sorted, END decl), doc +
TRACK-U row + sidecar + carrier log + `.gitignore`
negations. The only init/ change is the stage_span band
literal `limit: 4038 -> 4039` with the honest provenance
comment chain (lane measure 133/150 recorded verbatim,
union measure 134/151 appended by the integrator). The
fourteen sibling pin-file edits are the stage_span heal
class. Zero kernel/src/shared/libveridian bytes; zero
production bytes outside the declared band literal.

### Claim 6: the FEATURED stage_span demand re-derives

`init/src/loader.rs` :2804 carries `limit: 4039` with the
full re-aim comment chain: the integrator's union measure
(134 PT_LOAD pages = 109+14+11, demand 151, live band
3888..4039) plus the lane's own recorded-verbatim block
(133 pages = 108+14+11, demand 150, band 3888..4038).
Re-measured on this tree (agent.ld rustflags +
`--features w22-virtio-console`): LOAD filesz
0x6d000/0xd3b0/0xa958 = 109+14+11 = 134 PT_LOAD pages,
demand 151 -- matches the loader exactly. The comment
chain names its own supersession. Honest.

### Claim 7: census totals vs TRACK-U row

The impl row `| w25-splice |` quotes the verbatim marks
(`mkf sfd=3 dfd=4 vfd=5 n=8192`, `ein rc=-11`,
`vms rc=5196`, `tee rc=4096 a=4096 b=4096`, `w25sp done:`)
and claims 8 tests; `r_w25_splice.rs` carries exactly
eight `#[test]`s. Match.

### Claim 8: sidecar invocation + record consistency

The sidecar records the runner (`run-w3-linux-guest-r2.sh
--linux-guest-carrier --cpu host --smp 1 --memory 768
--release --timeout 3600`), the base `570195f5d`, verdict
FIXED, the carrier sha, and the carrier's own line cites
(:46898/:53951/:63909/:111392 present verbatim). The
`--timeout 3600` matches the cmd.txt `timeout_s=3600`.
Record is internally consistent.

## Findings

### F-W25SP-REV-1 (m) -- ein/eou's -EAGAIN cannot be attributed to SPLICE_F_NONBLOCK

The headline claim -- "the `SPLICE_F_NONBLOCK` pair
answers `-EAGAIN` in both directions" (doc :7; sidecar
VERDICT :16) -- is mechanism-unisolated: `pfd` is minted
`w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)` (:241), so
BOTH pipe ends are already nonblocking file descriptions.
`ein` calls `w25_splice(pfd[0], ..., W25_SPLICE_F_NONBLOCK)`
on the drained pipe (:323-324); `eou` calls
`w25_splice(sfd, &zero_off, pfd[1], ..., NONBLOCK)` on the
write()-packed pipe (:346-347). With O_NONBLOCK on the
descriptors, `flags=0` would answer `-EAGAIN` identically
-- the flag word is never exercised as the cause. The
`fl=00000002` field records the word PASSED, not its
effect. FIXED: mint a blocking probe pair for the -EAGAIN
checks (a fourth pipe2 without O_NONBLOCK), or re-scope
the claim on the records to the nonblocking-descriptor
level ("the nonblocking pair answers -EAGAIN"; the flag
is then honestly redundant).
Pin: `defect_m_w25sp_rev1_nonblock_flag_not_isolated`.

### F-W25SP-REV-2 (n) -- guarded stages emit the counted mark before the fail check

All four abort-capable stages emit their census-armed
stage mark unconditionally BEFORE the fail branch:
`w25sp pw tries=` (:180) precedes `if (!pw_ok)` -> `pw
fail` (:184); `mnt rc=` (:194) precedes `mnt fail` (:199);
`mkf sfd=` (:225) precedes `mkf fail` (:235); `pip rc=`
(:243) precedes `pip fail` (:251). The census arm's
`!contains("<stage> fail")` excludes the fail LINE only,
so an aborted stage still posts `=1` in the census. The
doc's claim is the weaker "an abort mark can never count
as its stage" -- literally true (the fail mark never
counts) but it reads as the sysv lane's falsified
stage-level claim; charged at (n) for the same
emit-before-check shape, severity below sysv's (m)
because the wording happens to be accurate at the
mark level. FIXED: emit the stage marks only on success
(an abort path carries only the fail mark) or re-scope
the doc to say explicitly that a failed stage's stage
mark still counts.
Pin: `defect_n_w25sp_rev2_abort_still_counts_stage`.

### F-W25SP-REV-3 (n) -- the sidecar's persona line counts drift

Sidecar :74/:78 record `w25-splice-init.c (470 lines)` and
`w25-splice-uart.h (102 lines)`; the committed files
measure 499 and 114 lines (wc -l on this tree). FIXED:
record the real counts.
Pin: `defect_n_w25sp_rev3_sidecar_line_counts_drift`.

### F-W25SP-REV-4 (n) -- the `w25iz` prefix is NOT lane-unique

Sidecar :129-130 claims "the `w25sp`/`w25iz` prefixes are
unused elsewhere (collision-checked at authoring, repo-wide
grep)". `w25iz` is the w25-inotify persona's own hush
prefix -- six emit sites in `w25-inotify-init.c` (:27,
:51, :65, :78, :82, :87). Only `w25sp` is lane-unique; the
"collision-checked" parenthetical is falsified by the tree
itself. FIXED: scope the claim to `w25sp` (or drop the
w25iz half).
Pin: `defect_n_w25sp_rev4_w25iz_shared_prefix`.

### F-W25SP-REV-5 (n) -- w25fp is not an "all-zero fields" census under the fileio reading

Sidecar :128-129 enumerates "the served sibling censuses
... (w25fp/w25in/w25ss all-zero fields)". Two DISTINCT
`w25fp done:` censuses ride this carrier: :111381 (fileio
shape: `img=1 gen=0 stq=250 mnt=0 wr=0 rd=0 ok=0 mk=0
bksec=none bkref=0`) -- nonzero -- and :111388 (fifo
shape, all fields 0). The feed the sidecar itself cites
(:107731 `w25fp fed gen=0 @exits=18168`) pairs by `gen=0`
with :111381, not :111388. Under the census that actually
answers the cited feed, w25fp is nonzero. FIXED: name
which census shape the claim means, or drop w25fp from
the all-zero enumeration.
Pin: `defect_n_w25sp_rev5_w25fp_census_not_all_zero`.

### F-W25SP-REV-6 (n) -- two of the three hush marks are byte-mangled, undisclosed

The carrier carries the `w25iz` hush marks with wire
damage: :43457 `[guest] ?veridian-ldd guest:e w25icz
prhintk-omute  rc=1w` (leading `?`, `e w25icz` mangled,
trailing `w` on the rc -- rc=1, the mute succeeded) and
:44629 `[guest] ver1idian-ldd guest: w25iz echo-off rc=0`
(leading byte shredded). Only :45618 `w25iz mounts=0` is
clean. Neither the doc nor the sidecar annotates the
garble -- the mute's success proof rests on mangled bytes,
and the sidecar even leans on the hush marks in its
persona description. The sysv lane's F-3/F-6 record class.
FIXED: a record surface carries the carrier's real bytes
(or names the garble beside the clean form).
Pin: `defect_n_w25sp_rev6_garbled_hush_marks_undisclosed`.

## Checked and waived

- Census ARM-level `!contains("<stage> fail")` exclusions
  are present and correct on exactly the four real fail
  marks at both scan sites -- the defect is the persona
  emit order (F-2), not the arm shape. Nine unguarded
  stages verified unguarded at both sites (no dead
  guards).
- The `-EAGAIN` semantics themselves are genuine: `ein`
  drains the pipe before probing (post-sp2 state), `eou`
  write()-packs to 65536 and the `drn=65536` post-drain
  count proves the fill really transited; `rc=-11` is the
  verbatim -EAGAIN. The isolation gap is which mechanism
  earns credit -- charged as F-1, not a falsified result.
- `w25sp init ` is pid-1-single; the persona never forks,
  never rendezvous-pipes, parks on `w25_pause` -- the wire
  order IS the causal order.
- Carrier `.cmd.txt` `timestamp_start == timestamp_end` --
  sibling norm; the runner writes both fields at wrap-up.
  Waived.
- Negative space clean: zero `w25sp <stage> fail` marks,
  zero vec=0xd records, all 89 `vec=0xe` needle hits are
  host-side w4-exception/w10-inject/w15-excd/w16-del/
  w17-demote/w17-tail-dup bookkeeping records (vec=0xec
  substring noise included), zero panic/Oops/BUG, teardown
  is the last line.
- The `fl=00000002` field is honestly labeled -- it is the
  flag word passed, and the marks say so. Charged
  separately inside F-1 (the word is never isolated).
- Loader band literal `4038 -> 4039` is the sanctioned
  stage_span re-aim class; the comment chain honestly
  records lane-measure 133/150 superseded by union
  134/151 (both verbatim).
- TRACK-U row's "8 tests" == the pin's eight `#[test]`s;
  the row's quoted marks are verbatim.
- The doc's Gates section names "stage_span to limit
  4038" -- that IS the lane's own recorded measure at its
  own tip (the union supersession is recorded in the
  loader comment + the impl pin re-aimed to live 4039).
  Waived as honestly recorded.
- Foreign feeds disclosed (F-W25FP-REV-3 precedent
  honored): `w24 m fed` :9792, `w25fp fed` :107731,
  `w25fm done` :111382; the persona's /dev/ttyS0 contact
  is open + TCGETS/TCSETS ioctls only, never a read --
  inertness verified at source level.
- mke2fs non-determinism is disclosed verbatim in the
  sidecar (`NOT byte-deterministic`, s_hash_seed class) --
  the rev-w25-inotify charge applied honestly, not hidden.
- gcc persona build emits exactly six -Wunused-function
  warnings, all from the byte-identical shared
  `w25-proc-uart.h` (w25_pipe/dup2/fork/execve/wait4/
  exit_group) -- pre-existing class, not this lane's.
- The hush marks carry no census arms by design and
  `w25iz` is not counted; their garble is a record-side
  non-disclosure (F-6), not a census defect.
- `-ENOSYS`-class honest bounds: the `pw/mnt/mkf/pip fail`
  emit paths are real code (verified in source), unused in
  this carrier.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_splice.rs`
carries the green re-derivation pins plus six `defect_*`
pins asserting the FIXED states above (expected-red until
a corr lane):

- `defect_m_w25sp_rev1_nonblock_flag_not_isolated` (F-1)
- `defect_n_w25sp_rev2_abort_still_counts_stage` (F-2)
- `defect_n_w25sp_rev3_sidecar_line_counts_drift` (F-3)
- `defect_n_w25sp_rev4_w25iz_shared_prefix` (F-4)
- `defect_n_w25sp_rev5_w25fp_census_not_all_zero` (F-5)
- `defect_n_w25sp_rev6_garbled_hush_marks_undisclosed` (F-6)

## Residuals

- All green pins re-derived on this tree; all defect pins
  assert a FIXED state and are expected-red at tip.
- The paired base/head r01a-host suites and the expected-
  red diff are recorded verbatim in
  `kernel/logs/solo-integration/rev-w25-splice.cmd.txt`
  and `kernel/logs/rev-w25-splice/suite-failed-diff.txt`.
- Repo-wide CI is systemically red (billing block); the
  local gates (paired suites, `tools/check-abi-freeze.sh`,
  `rustfmt`, `cargo check -p vmm_smoke --target
  x86_64-unknown-none`) are the verification record.

## Corrective addendum (corr-w25-splice)

All six findings are addressed on `corr/w25-splice`
(branched off the `wave1/integration` tip `4ce57e000` --
this review's own merge). Finding text above is unchanged;
the rows name where each correction landed. Every fix is
claim-text on the lane doc `docs/tracku/W25_SPLICE.md` or
the impl sidecar `kernel/logs/solo-integration/
w25-splice.cmd.txt` -- zero code bytes in the lane delta,
so no corrective carrier re-run is owed and the committed
carrier stays the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25SP-REV-1 | CLOSED | The -EAGAIN claim is re-scoped to the nonblocking-descriptor level on both records: the lane doc now reads that the ein/eou probes answer `-EAGAIN` in both directions on the `O_NONBLOCK` descriptor pair, with `fl=` named as the flag word passed (unisolated), and the impl sidecar's VERDICT says the same -- `flags=0` would answer identically on these descriptors, so the flag is honestly redundant. Re-derived in `corr_rev1_eagain_scoped_to_nonblocking_pair`. |
| F-W25SP-REV-2 | CLOSED | The doc's census claim is re-scoped to the fail-mark level: a `<stage> fail` line is excluded from its stage's count, and the paragraph now discloses that the four guarded stage marks (`pw`/`mnt`/`mkf`/`pip`) emit unconditionally BEFORE their own success checks -- on an abort path the wire carries both lines and the stage still counts; the exclusion dedups the fail line only. The persona code is unchanged. Re-derived in `corr_rev2_fail_line_scope_disclosed`. |
| F-W25SP-REV-3 | CLOSED | The impl sidecar's PERSONA block now records the committed files' real line counts: `w25-splice-init.c (499 lines)` and `w25-splice-uart.h (114 lines)` -- re-measured on this tree. Re-derived in `corr_rev3_sidecar_counts_real`. |
| F-W25SP-REV-4 | CLOSED | The impl sidecar's prefix claim is scoped to `w25sp` alone (lane-unique, collision-checked at authoring, repo-wide grep) and now names `w25iz` as shared with the w25-inotify persona's own hush marks (six emit sites in `w25-inotify-init.c`). Re-derived in `corr_rev4_w25sp_unique_w25iz_shared`. |
| F-W25SP-REV-5 | CLOSED | The impl sidecar now distinguishes the two `w25fp` census shapes: the all-zero set is the fifo-shape census (:111388) plus w25in/w25ss (:111390/:111391), while the cited gen=0 feed (:107731) pairs with the fileio-shape `w25fp done` census at :111381 reporting `img=1 stq=250` -- nonzero. Re-derived in `corr_rev5_w25fp_census_shapes_named`. |
| F-W25SP-REV-6 | CLOSED | The impl sidecar carries a WIRE DAMAGE disclosure quoting the carrier's own bytes: :43457 `[guest] ?veridian-ldd guest:e w25icz prhintk-omute  rc=1w` (rc=1, the mute succeeded) and :44629 `[guest] ver1idian-ldd guest: w25iz echo-off rc=0` (leading byte shredded), with :45618 `w25iz mounts=0` named clean; the lane doc also names the garble. Re-derived in `corr_rev6_hush_garble_disclosed`. |

Defect pins: `defect_m_w25sp_rev1_nonblock_flag_not_isolated`,
`defect_n_w25sp_rev2_abort_still_counts_stage`,
`defect_n_w25sp_rev3_sidecar_line_counts_drift`,
`defect_n_w25sp_rev4_w25iz_shared_prefix`,
`defect_n_w25sp_rev5_w25fp_census_not_all_zero`, and
`defect_n_w25sp_rev6_garbled_hush_marks_undisclosed` assert the
corrected states; all six flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_splice.rs`.
