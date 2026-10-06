# REVIEW -- w25-io-uring (rev-w25-io-uring)

Hostile independent review of the merged `feat/w25-io-uring` lane:
merge `209f68bbf` ("Merge feat/w25-io-uring into wave1/integration"),
parents `2a119ae9c` (the w25-getrandom merge) and `b541e67f5` (the lane
tip; lane branched off `origin/wave1/integration` `3c05ad877`). Reviewed
tree: `review/w25-io-uring` cut at the merged tip. Every claim below was
re-derived from committed bytes and the carrier log -- none of the
lane's recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/1n.**

## Re-derived TRUE (the lane's own claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-io-uring/
  carrier-release.host-smp1-m768.log` is 119,265 lines, sha256
  `ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3`
  (byte-identical to TRACK-U + `.cmd.txt` `iter1_log_sha256`), tail
  `:119265` = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`, `memory_mib=768`,
  `mode=linux-guest-carrier`. Zero `w25iu fail`, zero `w25iu bnd `,
  zero panic/BUG/Oops/unhandled/vec=0xd.
- **Census marks verbatim at recorded offsets, wire order intact:**
  `w25iu ini pid=1 ppid=0` :46383 -> `set fd=3 sq=8 cq=16 ft=262143
  sm=1 ok=1` :48302 (ft=0x3ffff carries SINGLE_MMAP) -> `inv e0=-22
  bf=-22 ok=1` :49692 (entries=0 AND unassigned flags bit 1<<28 both
  -EINVAL) -> `map sq=352 cq=320 es=512 sm=1 ok=1` :51470 (sizes
  derived: sq = array@320 + 8*4 = 352, cq = cqes@64 + 16*16 = 320,
  sqes = 8*64 = 512) -> `dbg p_soff=0,4,16,24,36,32,320,0,0
  p_coff=8,12,20,28,44,64,40,0,0 ring=...` :58377 (UNCOUNTED) ->
  `nop idx=0 msk=7 bar=1 en=1 res=0 ud=1 wrp=0 ok=1` :60557
  (masked-index + array-publish + __sync_synchronize + tail bump,
  enter(fd,1,1,GETEVENTS) consumed 1, CQE res=0 user_data
  byte-exact) -> `red fd=4 res=27 pr=27 ver=1 ok=1` :62260
  (IORING_OP_READ /iuprobe/data.txt res == independent pread(),
  byte-identical) -> `err bd=-9 iv=-22 dr=1 ok=1` :63801 (bogus fd
  -> -EBADF, opcode 0xff -> -EINVAL, both through the CQE res door)
  -> `ful sbt=8 ful=1 spc=0 en=8 drn=8 ok=1` :65646 (SQ filled to
  the kernel's own space check spc=0, one enter drained all 8) ->
  `emp eq=1 e0=0 blk=1 xst=9 ok=1` :67319 (empty enter(fd,0,0)
  returned 0; the forked child's enter(fd,0,1,GETEVENTS) stayed
  blocked past the parent's wait4-WNOHANG-after-80ms -> SIGKILL ->
  xst=9; the child never touches COM1) -> `wrp idx=4 wrp=1 en=1
  res=0 ud=1 ok=1` :69141 (raw tail 12 > entries 8 -> masked index
  4) -> `reg r1=0 r2=-22 ok=1` :70518 (IORING_REGISTER_BUFFERS rc 0,
  opcode 0x7777 -> -EINVAL) -> `end um=2 cl=0 ok=1` :71820 (munmap
  x2 under SINGLE_MMAP + close 0) -> `all set=1 inv=1 ... ok=1`
  :74727 -> census `w25iu done: ini=1 set=1 inv=1 map=1 nop=1 red=1
  err=1 ful=1 emp=1 wrp=1 reg=1 end=1 bnd=0 all=1` :119258 strictly
  after `w25ll done:` :119257 -> teardown :119265.
- **Every stage mark a singleton; the dbg mark uncounted** -- the
  census needles carry a trailing space so `w25iu dbg ` can never
  alias a counted stage (verified: `w25iu <stage> ` matches exactly
  once per stage, `w25iu dbg ` exactly once, `w25iu fail`/`w25iu
  bnd ` zero).
- **uapi re-checked against x86_64** (`w25-io-uring-uart.h`):
  `io_uring_setup`=425 / `io_uring_enter`=426 /
  `io_uring_register`=427 (+ mmap 9, munmap 11, pread64 17, kill
  62); `IORING_OFF_SQ_RING`=0x0, `IORING_OFF_CQ_RING`=0x8000000,
  `IORING_OFF_SQES`=0x10000000, `IORING_OFF_MMAP_MASK`=0xf8000000;
  `IORING_ENTER_GETEVENTS`=0x1; `IORING_FEAT_SINGLE_MMAP`=0x1;
  `IORING_OP_NOP`=0, `IORING_OP_READ`=22; `IORING_REGISTER_BUFFERS`=0;
  `struct w25_iu_params` 120 B (sq_off io_sqring_offsets @40, cq_off
  io_cqring_offsets @80), `struct w25_iu_sqe` 64 B (opcode @0, fd
  @4, off @8, addr @16, len @24, user_data @32), `struct w25_iu_cqe`
  16 B (user_data @0, res @8); errno table EBADF 9 / ENOMEM 12 /
  EINVAL 22 / ENOSYS 38 / EOPNOTSUPP 95.
- **Kernel-reported ring layout consumed verbatim:** the dbg line's
  `p_soff`/`p_coff` fields are the kernel's own reported offsets
  (sq.head@0 tail@4 mask@16 entries@24 dropped@32 flags@36
  array@320; cq.head@8 tail@12 mask@20 entries@28 flags@40
  overflow@44 cqes@64) and every persona pointer is `base +
  p.sq_off.*`/`p.cq_off.*` -- nothing hardcoded.
- **Run-1 defect narrative consistent:** the authored
  `W25_IU_OFF_SQES` literal carried one zero too many
  (`0x100000000` vs uapi `0x10000000`); masked by
  `IORING_OFF_MMAP_MASK`=0xf8000000 it became the SQ-ring offset 0,
  the SQE mmap aliased the shared ring, and the persona's 64-byte
  sqe copy scribbled the ring header (mask/entries read 0 ->
  `nop ... msk=0 ... res=0 ud=0 wrp=1` -> `fail nop`). The dbg dump
  proved both the reported offsets and the mapped bytes right; the
  mechanism (zeroed sqe completed res=0 ud=0) follows directly.
- **CONFIG_IO_URING=y honest:** `tools/linux-guest/linux.fragment`
  carries no CONFIG_IO_URING append (the fanotify/landlock fragment
  precedent does not apply -- the door is `default y` since 5.1);
  the kernel build logs compile `io_uring/*.o`; and the live
  proof is `io_uring_setup(8)` minting fd=3 with params instead of
  answering -ENOSYS (zero `w25iu bnd` on the wire).
- **stage_span re-derived on BOTH parents** (FEATURED union ELF,
  agent.ld-linked, `--features w22-virtio-console`, readelf
  per-segment ceil(filesz/4096) page-span + 16 stack + DDENV):
  lane tip `b541e67f5` rebuilds BYTE-EXACT to its recorded sha256
  `a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48`
  at 150 PT_LOAD (124+15+11) = demand 167 -> `limit: 4055`;
  merged tip `209f68bbf` re-measured this session at 151 PT_LOAD
  (125+15+11) = demand 168 = the armed band `3888..4056` exactly,
  sha256 `76ffc6bc329f85c61be8347ca2ddef0296a0b480fec04bf1eed853042
  d4b5f80`. The prov chain is chronological (landlock < openat2 <
  getrandom < io-uring last) and the io-uring clause honestly
  records both numbers: the verbatim lane-tip measure plus the
  union-supersession tail (`merged-tip 151 PT_LOAD pages
  (125+15+11) = demand 168, band 3888..4056 inside fence headroom
  4056..4096; limit 4055 -> 4056`). Single `limit:` spec.
- **Persona repack byte-identical:**
  `tools/linux-guest/pack-w25-io-uring-initramfs.sh` reproduces
  init sha256 `bd7c72c0563632b46febcd70b18b3112a4582c4311f35fa84
  ad2c342a5fc28be` (15,336 B) and cpio sha256
  `1392a3260c64fbe09c46dbba02f036021082e078c8daca876aa82d4e6a2404c7`
  verbatim vs the lane sidecar.
- **Merge scope clean:** `git diff 209f68bbf^1..209f68bbf` touches
  only the declared records -- persona .c/.h + pack script, lane
  doc, TRACK-U row, carrier log + .cmd.txt, sidecar, impl pins,
  gate logs, `init/src/loader.rs` prov line, `vmm_smoke/src/
  linux_leg.rs` census adds (14 `let mut w25iu_*` decls, arms at
  both the THR-line site and the tail-flush mirror, `w25iu done:`
  print strictly after `w25ll done:`), lib.rs x3, `.gitignore` +2.
  Zero kernel/src/shared/libveridian/pm bytes.
- **Novelty:** `git grep` at the integration parent `2a119ae9c`
  finds zero `w25iu`/`io_uring_setup`/`IORING_OFF_SQES` hits --
  the first io_uring mark in the tree.
- **Foreign feeds + garbles disclosed:** `w24 m fed gen=0 @exits=1`
  :9602 and `w25fp fed gen=0 @exits=18163` :107163 are the staged
  door-script feeds (inert -- the persona opens ttyS0 only for the
  ECHO-off ioctl); byte-identical zero-fielded sibling censuses
  (`w25fp done:` :119225, `w25fm done:` :119226, ...) and the
  early-wire garble `?veridian-ldd guest:e w25qcz prhintk-omute
  rc=1w` :42964 are the disclosed ambient classes.
- **Emit-after-check + single-writer:** every counted mark emits
  only after its own rc checks; aborts print `w25iu fail <stage>`
  with the fail token BEFORE the stage tag so a fail mark can
  never substring-match a counted needle; the emp child exits
  without touching COM1, so wire order IS causal order.
- **Impl pin honest:** `kernel/tests/r01a-host/src/r_w25_io_uring.rs`
  (9 tests) -- machinery/guest-wiring/carrier-proof/census/
  stage_span/docs/sidecar/bookkeeping/scope pins all re-verified
  present and field-exact on tip; `lib.rs` x3 admits sorted +
  END decl present.

## Findings

### F-W25IU-REV-1 (n, record-only) -- the dbg mark's wire extent is
overstated by 26 bytes

TRACK-U `| w25-io-uring |` :1328 claims "the uncounted `w25iu dbg`
mark dumps those offsets + the first 96 ring bytes verbatim on the
wire"; the lane sidecar and the persona comment
(`w25-io-uring-init.c` :404-407) repeat "the first 96 bytes of the
ring mapping". The emit loop does iterate `k < 96`
(`w25-io-uring-init.c` :429), but the shared
`w25-proc-uart.h` line budget (`W25_LN_MAX`=240, 238 usable chars)
truncates the line before the loop finishes: the committed wire
line :58377 is 248 bytes and its `ring=` list carries exactly 70
comma-separated byte values (indices 0..69).

Impact: none on the proof -- every load-bearing byte landed
(ring_mask=7 @16, ring_entries=8 @24, the +15/@28 fields, both
complete offset tables), and the dropped values 70..95 are all
zero. But the record claims wire coverage the wire does not have;
the persona comment's "(head/tail/mask/entries/dropped/flags land
inside it)" is true only for 96 intended bytes, not the 70 emitted
(dropped@32/flags@36 landed; everything past byte 69 is absent).
This is a record-wording falsification, not a mechanism or
evidence defect -- hence n-class, fixed by rewording the three
sites to the wire truth (or shrinking the emit loop to match).

Pin:
`r_rev_w25_io_uring::tests::defect_n_w25iu_rev1_dbg_ring_bytes_truncated`
(expected-red asserting the corrected state).

## Verdict

REVISE -- 0C/0M/0m/1n. The mechanism evidence is complete and true:
every census mark byte-exact at its own line in wire order, every
errno and res field the kernel's real verdict, the bound honest,
the persona and both stage_span parent measures byte-exact, the
merge a clean union with zero production bytes. The single finding
is a one-line record overstatement (96 claimed vs 70 delivered)
with zero evidentiary impact.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs` -- 16
  tests (15 green incl. own bookkeeping, + 1 expected-red defect).
- TRACK-U `| w25-io-uring-rev |` END row; lib.rs x3 (sorted MODS
  insert `r_rev_w25_io_uring` between `r_rev_w25_inotify` and
  `r_rev_w25_ipv6`, pair-adjacent ROWS insert `| w25-io-uring-rev
  |` after `| w25-io-uring |`, END decl append); `.gitignore` +2
  `!kernel/logs/rev-w25-io-uring/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-io-uring.cmd.txt`;
  evidence `kernel/logs/rev-w25-io-uring/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt}`.
- Paired suite: base = detached `209f68bbf`, head = this lane's
  tip; head-only reds = the defect pin plus the ambient
  committed-delta scope/record classes; zero base-only.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored by this review. US-ASCII throughout.

## Corrective addendum (corr-w25-io-uring)

Corrective lane `corr/w25-io-uring` closing the single
finding, branched off `origin/wave1/integration` tip
`aba3c4fc6` (this review's own merge). The record finding
is fixed on this lane's surfaces; the emit loop's `k < 96`
bound and every committed wire byte are untouched. Zero
edits to the finding above.

| id | status | closure |
| --- | --- | --- |
| F-W25IU-REV-1 (n) | CLOSED | All three claim sites name the wire truth: the TRACK-U `| w25-io-uring |` row reads "the first 70 ring bytes", the lane sidecar's `dbg =` gloss reads "the first 70 bytes of the ring mapping" (with the emit-walks-96 / W25_LN_MAX-truncates-at-70 disclosure), and the persona comment at `w25-io-uring-init.c` names the first 70 bytes plus the truncation reason. The committed carrier line :58377 (70 comma values, indices 0..69) stands unchanged. |

Defect pins: `defect_n_w25iu_rev1_dbg_ring_bytes_truncated`
(flipped green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs`. The
corr module
`kernel/tests/r01a-host/src/r_corr_w25_io_uring.rs`
re-derives the healed state host-side.
