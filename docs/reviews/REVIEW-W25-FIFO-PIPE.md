# REVIEW: w25-fifo-pipe (hostile re-derivation)

Lane under review: `w25-fifo-pipe` (`feat/w25-fifo-pipe`),
merged into `wave1/integration` at `9c95ccac8` (PR #426; merge
parents `83c74d96a` main-side + `15ca3c5e3` lane-side). The
integrator heals folded into the merge commit itself:
`init/src/loader.rs` stage_span `limit: 4032 -> 4033` (FEATURED
union re-measure 128 PT_LOAD pages (104+13+11), demand 145), the
loader arm `5_259 -> 5_260`, and the `w25fp_mnt -> w25fp_mntr`
census-decl rename that de-cross-wired this lane's `mnt`
counter from w25-fileio-persist's decl of the same prefix.
Post-merge `528b8c25d` ("heal: w25-fifo-pipe union literals")
re-aimed pin-file literals only -- zero production bytes.
Review base is the integration tip `528b8c25d`; this lane is
`rev/w25-fifo-pipe`.

Review doc convention: every substantive claim in the impl
doc (`docs/tracku/W25_FIFO_PIPE.md`), the TRACK-U `|
w25-fifo-pipe |` row (:1464), the impl sidecar
(`kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt`), and the
impl pin (`kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs`) was
re-derived against the committed carrier
`kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log`
(115,994 lines, sha256
`f0fb97727b94dc86f24d519bff562c2137614c1bef9f1c9c8a02331327cde966`)
and the merged sources. Evidence extractions:
`kernel/logs/rev-w25-fifo-pipe/`.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

The lane's evidence is genuine: every stage mark is on the
carrier verbatim, in order, exactly once; the mechanism each
mark claims is the real one in the merged persona code (the
go/ack COM1 serializer, the `/proc/<pid>/stat` S-state sample,
the POSIX EOF-vs-EAGAIN carve-out, the pre-poll + bounded
poll pair); the leg's census recounts the raw marks exactly;
and the merge's production delta is exactly the declared five
files. No fabrication, no impossible evidence, no
asserted-false mechanism.

One material record defect: the persona's own header comment
(:44-46) enumerates the mark wire order as `nbb(-EAGAIN) <
w2r < pol(POLLIN)` -- inverting `w2r`/`pol` against the
committed carrier (`w25fp pol pre=0 n=1 ev=1` :64486 strictly
precedes `w25fc w2r n=9` :65484), against the lane's own pin
(`polp < w2r`), and against the lane doc's own serializer
paragraph (which narrates the re-gate correctly). The header
was authored for the persona's rev-1 emit order and never
re-gated when `w2r` moved behind the second `go` byte. Any
future needle-order work that reads the header instead of the
carrier inherits the inversion.

Three n-class imprecisions: the same header's namespace note
calls this lane's census `w25fp done: pw=` (:33-35; the print
is `w25fp done: ini=`, `pw` is the second field); the carrier
carries fileio-persist's entire gen-0 staged script on this
guest's COM1 RX (`w25fp fed gen=0 @exits=18167` :107744,
`stq=250` on fileio's own `w25fp done: img=` census --
sibling carriers all show `stq=0`) and no record surface
discloses those foreign bytes (inert by construction: the
persona opens /dev/ttyS0 only for the ECHO-off ioctl and
never reads the console); and the TRACK-U impl row's
pins-cell cites the pre-union lane measure `(4031/143/126
PT_LOAD)` + "all 21 marks" beside the narrative cell's
correct merged literals (4033/145/128) and 20 stage marks.

A. Carrier identity + teardown -- SOUND
---------------------------------------

`.cmd.txt` record: `iter1_terminal_marker=observed`,
`iter1_log_sha256=f0fb9772...cde966`, `marker_misses=0`,
`exit_status=0`. Recomputed sha256 over the committed log
matches the record verbatim. The log closes with both census
lines (`w25fp done: img=...` :115983 then `w25fp done: ini=...`
:115987) and `exiting; teardown via SYS_PROCESS_EXIT` :115994;
`w15 post-userspace bound: 8192 kernel exits` :115842 bounds
the park. Zero panic/BUG/Oops/vec=0xd anywhere.

B. Mark chain -- SOUND
----------------------

All twenty stage marks + the `all` aggregate print verbatim,
exactly once each, in the doc'd wire order:

    init :46917 -> pw tries=0 :47980 -> mnt rc=0 dev=vda1
    fstype=ext4 :49662 -> mkn rc=0 :50689 -> stt m1=m2=000011a4
    ok=1 :52393 -> frk rc=49 child=49 :53740 -> orw :54598 ->
    chk st=S tr=1 :55794 -> opw fd=7 :56814 -> wrr n=9 :57812
    -> ord fd=7 :58831 -> rdd n=9 ok=1 :59939 -> nbr fd=8
    :60959 -> o2w fd=7 :61979 -> nbb rc=-11 ok=1 :63184 -> pol
    pre=0 n=1 ev=1 :64486 -> w2r n=9 :65484 -> b2a n=9 ok=1
    :66592 -> rep rc=49 st=00000700 xst=7 :68154 -> all ...ok=1
    :71396

Every line carries the `[guest] veridian-ldd guest:` persona
prefix. Zero `w25fp <stage> fail` marks on any of the seven
abort-capable stages. The `w25fz` hush pair (`echo-off rc=0`
:44648, `mounts=0` :45637) precede `init` -- the garbled
`ver1idian` spelling on the first is the disclosed printk
interleave, already named in the impl sidecar.

C. Fifo semantics -- SOUND
--------------------------

Each mechanism is the real one in the merged
`tools/linux-guest/src/w25-fifo-init.c`:

- `mnt rc=0 dev=vda1 fstype=ext4` -- `w25_mount("/dev/vda1",
  "/tmp", "ext4", 0)` :306, over a byte-deterministic ext2-rev0
  image (`pack-w25-fifo-initramfs.sh`: `mke2fs -t ext2 -b 1024
  -N 16 -O none` + `E2FSPROGS_FAKE_TIME=0`); the comment
  discloses the ext2-format/ext4-driver carve-out (no ext2
  driver in the buildroot kernel).
- `stt m1=000011a4 m2=000011a4` -- `mknod` +
  `stat`; `st_mode & S_IFMT == S_IFIFO` both nodes;
  0x11a4 == 0o10644 == S_IFIFO|0644 verbatim.
- `chk st=S tr=1` -- `fp_proc_state` reads the field after
  the last `)` of `/proc/49/stat` until it stops being 'R';
  tr=1 means the second sample already read S -- the child
  was inside the blocking `O_RDONLY` open before the parent's
  `O_WRONLY` landed. The kernel-side rendezvous proof.
- `nbb rc=-11` -- the child's `o2w` `O_WRONLY` open is
  sequenced (go/ack) before the parent's nonblocking read, so
  the empty fifo yields -EAGAIN, not EOF=0. POSIX-exact.
- `pol pre=0 n=1 ev=1` -- `poll(timeout=0)` on the
  writer-held empty fifo reads 0; after the go byte releases
  the child's `W25FP-B2A` write, `poll(10000)` returns 1 /
  POLLIN.
- `rep st=00000700 xst=7` -- `wait4` returns the child pid
  with `0x700` status == exit(7) << 8.
- `w2r` ordering -- the child's mark is emitted only after a
  second `go` byte the parent sends AFTER printing `pol`,
  because poll wakes the parent the instant the B2A write
  lands (an immediate `w2r` emit shredded both mark heads in
  the persona's rev-1; the doc narrates this correctly --
  F-W25FP-REV-1 is the header that doesn't).

D. The `w25fp done:` census-prefix collision -- SOUND, with an
   undisclosed rider
-------------------------------------------------------------

The collision is real on this carrier: two `w25fp done:` lines
-- fileio-persist's `w25fp done: img=1 gen=0 stq=250 mnt=0
wr=0 rd=0 ok=0 mk=0 bksec=none bkref=0` :115983 (the union
leg's always-on fileio census) and this lane's `w25fp done:
ini=1 pw=1 ... w2r=1` :115987. Resolution is honest on every
axis checked:

- needle level: the impl pin asserts `w25fp done: ini=`
  (substring-unique; `img=` vs `ini=` disjoint);
- source level: the fifo census print (linux_leg.rs :20110)
  sits strictly after fileio's (:19807) with a comment block
  disclosing the dash/space namespace split;
- arm level: none of the twenty `w25fp <stage>`/`w25fc <stage>`
  needles can match inside `w25fp done: img=...` (verified:
  the done line's `w25fp` token is followed by ` done:`, and
  its field names are `img/gen/stq/mnt/wr/rd/ok/mk/bksec/bkref`
  `key=` forms, not `w25fp <stage> ` space-forms);
- the `w25fp_mnt -> w25fp_mntr` rename is substring-safe
  because every fileio pin needle uses the boundary forms
  (`w25fp_mnt += ` / `let mut w25fp_mnt = `), never a bare
  `w25fp_mnt` prefix.

The undisclosed rider: `stq=250` is not cosmetic. The leg's
`w25fp fed gen=0 @exits=18167` marker fired at :107744 --
`W25FP_GEN_SCRIPTS[0]` (selected by `w17r_commit==0`) is
fileio-persist's gen-0 command slice: `echo w25fp-g0-start`,
`mkdir -p /mnt/data`, the `mount -t ext2 || mount -t ext4 ||
mount` fallback chain, `echo W25FP-FILE-MARKER-2e9d4c8f0157ab
> /mnt/data/f`, `sync`, and a `w25fp-mnt-rc` hvc0 verdict --
exactly 250 bytes paced one-per-exit onto this guest's COM1 RX
(gate: `rdai_armed && rx_claimed && wire_pending==0 &&
LSR_DR==0`, linux_leg.rs :13540-13552). Had a shell been
listening it would have mounted /dev/vda1 at /mnt/data and
written into the same filesystem the persona was using for its
fifo nodes. It is inert because the persona opens /dev/ttyS0
only for the ECHO-off ioctl and never reads the console; the
bytes sat unread to teardown. Sibling carriers
(w25-epoll/w25-pthread/w25-fd-notify) show `stq=0` -- this is
the union carrier where the feed actually fired, and no record
surface says so. -> F-W25FP-REV-3.

E. Census machinery -- SOUND
----------------------------

Twenty counters (`w25fp_{ini,pw,mntr,mkn,stt,frk,chk,opw,wrr,
nbr,nbb,pol,b2a,rep,all}` + `w25fc_{orw,ord,rdd,o2w,w2r}`),
THR-line arm (:14926-15008) plus the tail-flush mirror
(:18880-18958), `<stage> fail` exclusions on the seven
abort-capable stages in both sites, one census print. On the
carrier every field reads 1 -- matching the exactly-once raw
marks (the mirror scans the unterminated tail only, so no
double count). The fileio census's own `mnt=0` field is
unaffected by this lane's marks (dash-namespace disjoint).

F. Loader + scope -- SOUND
--------------------------

The merge's heal chain ends `limit: 4033` with the FEATURED
union re-measure `128 PT_LOAD pages (104+13+11) + 16 stack +
DDENV = demand 145`, band `3888..4033` inside fence headroom
`4033..4096` -- arithmetic checks (3888 + 145 == 4033).
`git diff --name-only 9c95ccac8^1 9c95ccac8` over kernel/src,
shared, init, vmm_smoke, tools is exactly: loader.rs +
pack script + w25-fifo-init.c + w25-fifo-uart.h + linux_leg.rs.
Zero kernel/src/shared/libveridian bytes; the post-merge heal
`528b8c25d` touched zero production bytes (pin literals only).

G. Impl pins at the review cut -- SOUND
---------------------------------------

All eight tests in `r_w25_fifo_pipe.rs` are green at
`528b8c25d` (re-run this lane): machinery, guest_init_wired,
carrier proof, census_honest, stage_span, docs, sidecar,
bookkeeping.

Findings
--------

- **F-W25FP-REV-1 (m) -- the persona header's wire-order
  comment inverts `w2r`/`pol`.** init.c :44-46 reads
  `orw < chk(st=S) < opw < wrr < ord < rdd < nbr < o2w <
  nbb(-EAGAIN) < w2r < pol(POLLIN) < b2a < rep < all`; the
  committed carrier and the lane's own pin record `pol`
  strictly before `w2r`. The header documents the rev-1 emit
  order; the re-gate (second `go` byte behind `pol`) fixed the
  wire but not the comment. A reader using the header to order
  needle asserts inherits the inversion.

- **F-W25FP-REV-2 (n) -- the header's census-name note cites
  `w25fp done: pw=`.** init.c :33-35; the leg's print is
  `w25fp done: ini=` (`pw` is the second field, not the
  first). The collision note itself is accurate; the cited
  name is wrong.

- **F-W25FP-REV-3 (n) -- fileio's staged feed is undisclosed
  on every record surface.** `w25fp fed gen=0 @exits=18167`
  + `stq=250` are committed bytes on this carrier (section D);
  the lane doc, the impl sidecar, and the TRACK-U row narrate
  the run's landmarks without naming them. Inert this run,
  unexplained to any reader diffing census fields.

- **F-W25FP-REV-4 (n) -- the TRACK-U impl row
  self-contradicts.** Narrative cell: `limit: 4033`, 128
  PT_LOAD, demand 145 (correct, merged). Pins-cell:
  `stage_span re-aim (4031/143/126 PT_LOAD)` (the pre-union
  lane measure) + "all 21 marks" (the carrier carries 20
  stage marks; the pin needles 22 lines counting census +
  teardown). Same row, two measures.

Checked-and-waived
------------------

- `chk st=S tr=1` could in principle catch a first sample that
  is already S for an unrelated sleep; the serializer gates
  make the only pre-`opw` blocking point the fifo open, and
  `tr=1` bounds it at two samples -- waived.
- The doc's "the pins assert both orders" gloss (census print
  order) is source-order only in the pin; the carrier happens
  to print the same order anyway -- waived.
- The `w25fp_mntr` rename relies on fileio pin needles using
  boundary forms; verified across the impl pin file -- waived.
- `w25fz` hush marks carry the garbled `ver1idian` spelling on
  `echo-off` (printk interleave); disclosed in the impl
  sidecar, hush marks are uncounted diagnostics -- waived.
- `pw=` precedes `opw=` in the `all` line and `field()`
  substring-matches could in principle pair `pw=` inside
  `opw=`; the committed census is all-1s and the impl
  sidecar discloses the substring note -- waived.

Expected-red defect pins
------------------------

`kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs` carries
nine green re-derivation pins (A-G above + impl scope + this
lane's own bookkeeping) and four `defect_*` pins that assert
the FIXED states and stay red until a corr lane heals the
impl surfaces:

- `defect_m_w25fp_rev1_header_wire_order_inverted`
- `defect_n_w25fp_rev2_header_census_name`
- `defect_n_w25fp_rev3_fileio_feed_undisclosed`
- `defect_n_w25fp_rev4_tracker_row_stale_literals`

Gates
-----

Pinned suite: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
base-vs-HEAD FAILED diff in
`kernel/logs/rev-w25-fifo-pipe/suite-failed-diff.txt` (base =
detached worktree at `528b8c25d`). `bash
tools/check-abi-freeze.sh`, `cargo check --lib`, rustfmt on
own files, US-ASCII on every authored file. Verbatim tails +
EXPECTED-RED record:
`kernel/logs/solo-integration/rev-w25-fifo-pipe.cmd.txt`.

## Corrective addendum (corr-w25-fifo-pipe)

Lane `corr/w25-fifo-pipe` closes all four findings below.
Zero edits to the findings text above or to the defect_\*
pin assertions in
`kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs` -- the
closures land on the impl record surfaces (persona header,
lane doc, impl sidecar, TRACK-U impl row) the findings
named.

| id | status | closure |
| --- | --- | --- |
| F-W25FP-REV-1 | CLOSED | `w25-fifo-init.c`'s header wire-order list now reads `nbb(-EAGAIN) < pol(POLLIN) < w2r` -- matching the committed carrier (`pol` :64486 strictly before `w2r` :65484) and the lane's own pin; the re-gate's second `go` byte is what the order reflects. |
| F-W25FP-REV-2 | CLOSED | the same header's namespace note now names `w25fp done: ini=` -- the leg's verbatim census print (`pw` remains the second field). |
| F-W25FP-REV-3 | CLOSED | the lane doc (`docs/tracku/W25_FIFO_PIPE.md`), the impl sidecar (`kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt`), and the TRACK-U impl row each now disclose fileio's gen-0 staged feed on this carrier (`w25fp fed gen=0 @exits=18167` :107744, `stq=250` on the `img=` census) and its inertness (persona opens /dev/ttyS0 only for the ECHO-off ioctl, never reads the console). |
| F-W25FP-REV-4 | CLOSED | the TRACK-U impl row's pins-cell now cites the merged literals `4033/145/128 PT_LOAD` and the correct mark count (20 stage marks) -- consistent with the narrative cell. |

Defect pins: the four `defect_*_w25fp_rev{1..4}`
expected-red pins asserting the FIXED states flip green on
this lane's edits (the surfaces they needle are exactly the
ones corrected above); no re-anchor in any of them required
a stale literal on a corrected surface.
