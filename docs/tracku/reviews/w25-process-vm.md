# REVIEW -- w25-process-vm (rev-w25-process-vm)

Hostile independent review of the merged `feat/w25-process-vm`
lane: merge `947f07bbf` ("Merge remote-tracking branch
'origin/feat/w25-process-vm' into wave1/integration"), parents
`a989845f0` (the integration side: the rev-w25-netlink-route
merge) and `2dc94dfdb` (the lane tip; lane branched off
`origin/wave1/integration` `480c337a7`). Reviewed tree:
`review/w25-process-vm` cut at `947f07bbf` itself -- the
wave1/integration tip. Every claim below was re-derived from
committed bytes and the carrier log -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/4nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-process-vm/
  carrier-release.host-smp1-m768.log` is 110,895 lines, sha256
  `26af2d52b775fcddd5c78abfa096bf1fb827a35af86a69385227005397116257`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail :110895
  = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`/`memory_mib=768`,
  the verbatim qemu command line (`-accel kvm -cpu host -m 768M
  -smp 1`). Zero real panic/Oops/BUG:/`vec=0xd` lines (the three
  `BUG` substring hits are `[TIMER DEBUG]` at :206/:208/:210;
  the `fault` hits are vmm_smoke instrumentation prose).
- **All eleven census marks byte-exact at their own line numbers,
  in wire order, singleton.** `w25pv ini pid=1 ppid=0 ok=1`
  :46507 -> `frk pid=46 a=0x00000000004141e0
  s=0x00000000004141a0 w=0x4746454443424140 ok=1` :49576 ->
  `red a=0x00000000004141e0 n=64 rc=64 mm=0
  v=0x4746454443424140 ok=1` :52276 -> `wrt
  a=0x00000000004141a0 n=64 rc=64 ok=1` :54217 -> `efa
  a=0x0000000000002000 rc=-14 ok=1` :56040 -> `ovz n=1048576
  rc=3616 ok=1` :57591 -> `obs rd=64 mm=0
  v=0xa7a6a5a4a3a2a1a0 ok=1` :59532 -> `xit st=00000600 xst=6
  ok=1` :61041 -> `esr rc=-3 ok=1` :62224 -> `cnt rd=64 wr=64
  ok=1` :63602 -> `all ini=1 ... cnt=1 ok=1` :66346 -> census
  `w25pv done: ini=1 frk=1 red=1 wrt=1 efa=1 ovz=1 obs=1 xit=1
  esr=1 cnt=1 all=1 rd=64 wr=64` :110888 -> teardown :110895.
  Every `w25pv <stage> ` needle is a singleton; zero
  `w25pv fail` marks exist anywhere on the wire (the fail
  doors are source-only, behind the catastrophic pre-frk
  exits).
- **Field-exact decodes.** `ini`: persona is pid 1, ppid 0.
  `frk`: the child (pid 46) posts {buf 0x4141e0, scratch
  0x4141a0, word0 0x4746454443424140} -- 24 bytes down the ctl
  pipe, the remote iov bases the legs use are child-reported
  (never fabricated). `red`: `process_vm_readv` 64 B at the
  child's buf base, `rc=64 mm=0`, `v=` the child's pattern
  word read back verbatim. `wrt`: `process_vm_writev` 64 B
  into the child's scratch base, rc=64. `efa`: bogus remote
  0x2000 (below the child's lowest map) -> `-EFAULT`
  verbatim (-14). `ovz`: the 1 MiB remote ask stops at the
  child's first unmapped page -- `rc=3616`, the honest
  partial (child buf 0x4141e0 + 3616 = 0x415000). `obs`: the
  go byte releases the child, which re-reads its OWN scratch
  and posts the observed 64 bytes down the ctl pipe -- the
  parent compares byte-exact (mm=0) and the CHILD's view is
  what lands on the wire (`v=0xa7a6a5a4a3a2a1a0` = the
  payload's LE u64, a different formula than the read
  pattern). `xit`: wait4 reaps the child, st=0x600 = exit 6
  verbatim. `esr`: readv on the reaped pid -> `-ESRCH`
  verbatim (-3). `cnt rd=64 wr=64`: the leg ledger (see
  F-3 for the gloss defect).
- **Single-writer enforcement.** `pv_child`'s body (init.c
  :171-194) carries zero `w25_mark`/`w25_ln_*` calls -- the
  child's reports ride the ctl pipe, the parent owns COM1.
  Emit-after-check verified at source for every stage: each
  `<stage>_ok` computation precedes its `w25pv <stage>` emit
  string, and `all`'s `ok` is the real ten-way conjunction
  (init.c :473-474).
- **uapi constants + door correct.** `W25PV_SYS_process_vm_
  readv 310` / `writev 311`, `EPERM 1`, `ESRCH 3`,
  `EFAULT 14`, `EINVAL 22`, `struct w25pv_iovec`
  {base,len}, and the `w25pv_sc6` six-arg door (args 4-6 on
  r10/r8/r9, rcx/r11 clobbered) are the x86_64 uapi exactly;
  the shared header's doors (read 0, write 1, close 3,
  ioctl 16, pipe 22, pause 34, getpid 39, fork 57, wait4 61,
  getppid 110, mount 165, ioperm 173, exit_group 231) all
  check out. The host strace of the rebuilt persona
  reproduces every rc verbatim -- clone, readv=64 with the
  pattern prefix, writev=64, bogus remote `-1 EFAULT`,
  oversized ask `= 3616` (identical partial on the host),
  wait4 `WIFEXITED 6`, dead-pid `-1 ESRCH`.
- **Census machinery intact at the merged tip.** Eleven
  `let mut w25pv_<s> = 0u64;` decls + the `w25pv_rd`/`w25pv_wr`
  ledger decls (:13400-13414, after the w25nl block), eleven
  `contains("w25pv <s> ") {` trailing-space UNGUARDED arms at
  BOTH wire sites (the THR-line site :17708-17749 and the
  tail-flush site :23136-23174), `w25pv_dec_field` parses
  feeding `w25pv_rd +=`/`w25pv_wr +=` at both sites inside the
  `w25pv cnt ` arm, and the `w25pv done:` print block
  (:25465+) strictly after `w25nl done:` -- chronological.
- **stage_span prov chain verified at the merged tip.** The
  armed spec is `base: 3888` / `limit: 4059` (singleton
  `base:`, the following line carries `limit:` exactly once).
  The lane's clause is verbatim in the mega-line: 154 PT_LOAD
  pages (128+15+11) = demand 171, band 3888..4059, limit
  4057 -> 4059, agent.ld ELF sha256
  `8b58029ad7f0f81540c05f13e09f91943b3b85275a5023300706f5720c9b4ce6`.
  This review rebuilt the union ELF at the merged tip with the
  verbatim `agent.ld` RUSTFLAGS + `--features
  w22-virtio-console`: byte-identical sha, 3 LOADs mapping to
  128+15+11 = 154 PT_LOAD pages, +16 stack +1 DDENV = 171
  demand, band inside fence headroom.
- **Persona + initramfs rebuild byte-exact (twice).** The pack
  script (`tools/linux-guest/pack-w25-process-vm-initramfs.sh`,
  0755) produces init ELF 10,840 B sha256
  `a90f0ccd1bc8496b81d704842e1a129317a795dc7096bb9974ba1a86030d4b33`
  and initramfs.cpio 11,776 B sha256
  `3d08f1e7980e7d7c2367eccb5c2ce161c19bda837f37377831854a201fed5cbb`
  -- both byte-identical across two rebuilds on this tree,
  matching the sidecar verbatim. `gcc -Wall -Wextra` emits
  only the shared `w25-proc-uart.h` pre-existing
  unused-helper warnings (3 sites, all in the upstream
  header, none in the authored files).
- **Merge scope clean.** `git diff --name-only
  947f07bbf^1 947f07bbf` = exactly the declared 16 files;
  zero kernel/src/shared/libveridian/pm bytes; the only
  non-new-file deltas are `.gitignore` (+2), `TRACK-U` (+1
  END row), `init/src/loader.rs` (the stage_span comment
  clause + limit), `kernel/tests/r01a-host/src/lib.rs` (x3
  admits), `vmm_smoke/src/linux_leg.rs` (+170 census
  machinery).
- **Bookkeeping admits all seated.** MODS sorted seat
  `"r_w25_process_vm"` between `"r_w25_process_lifecycle"` and
  `"r_w25_pthread"`; ROWS `"| w25-process-vm |"` sorted;
  END decl with the Re-aim hatch comment; .gitignore +2
  negations; every authored file scans US-ASCII.
- **Novelty true.** Zero `w25pv`/`process_vm` persona or mark
  surface at the integration parent `a989845f0` (the parent
  tree's only `process_vm` mentions are committed linux-build
  LOG records -- compiler output, not marks).
- **Paired-suite claim class-verified.** The committed
  `comm-head-only.txt` carries 10 names, all in the
  sanctioned successor-scope classes (1 corr union-prov
  scope guard, 8 foreign-lane `review_bookkeeping` sweeps
  the lane's uncommitted-at-suite-time bytes tripped, 1
  superseded stage_span literal), zero own-module reds, zero
  healed (`comm-healed.txt` is empty). Spot-checked
  `r_rev_w18_starve_bound::tests::review_bookkeeping` runs
  green at the merged tip -- the lane-head red was the impl
  lane's own uncommitted bytes, a sequencing artifact.
- **Staged feeds disclosed honestly in substance.** The w24
  `hvc0in` feed staged n=34 at :9576 is delivered-and-
  unconsumed (the persona opens /dev/ttyS0 only for the
  TCSETS echo-off and never reads it); the early-wire
  `w25nz` hush class (:42947 printk-mute garbled worst
  `w25ncz`, :44119 echo-off, :45108 mounts=4) is
  disclosed in the sidecar at :22 by line number.

## Findings (all nn -- record-surface falsity; no evidence defect)

- **F-W25PV-REV-1 (nn) -- the impl TRACK-U row's sidecar
  claim names content the sidecar does not carry.** The
  `| w25-process-vm |` END row's gates cell advertises
  "verbatim tails + EXPECTED-RED in
  `kernel/logs/solo-integration/w25-process-vm.cmd.txt`".
  The committed sidecar has zero `EXPECTED-RED` bytes and
  zero `test result:` tails; its SECOND PASS section
  describes only the method and closes "Recorded in the PR
  body". The two immediately-preceding impl rows
  (`w25-getrandom`, `w25-netlink-route`) deliberately
  softened the same slot to "verbatim tails + gate records"
  -- this row reverted to the stronger form without
  carrying it. FIXED: the row's sidecar clause matches the
  committed content (soften the wording, or carry the
  advertised sections).
- **F-W25PV-REV-2 (nn) -- the all-zero censuses claim is
  falsified by the same log it cites.** The sidecar's
  FOREIGN STAGED FEEDS claims "The sibling lanes' censuses
  print all-zero on this run". Carrier :110885 prints
  `w25gr done: ini=0 ... all=0 rqf=2 rqb=128 rqq=2` -- the
  getrandom census' queue ledgers are nonzero (the virtio-rng
  request queue really moved twice). The cited w25nl census
  at :110887 IS all-zero; the universal claim fails on
  w25gr. FIXED: scope the claim to the stage counters or
  disclose w25gr's nonzero queue ledgers.
- **F-W25PV-REV-3 (nn) -- the `cnt` ledger is glossed as a
  boundary total it is not.** The lane doc (:51-52) and the
  sidecar (:89-91) gloss `cnt` as "the bytes moved across
  the remote-iovec boundary: rd=64, wr=64". The ledger
  counts only the red and wrt legs -- the accumulators are
  single-site inside those legs (init.c :311/:336) and the
  ovz leg's 3616 boundary-crossing bytes are deliberately
  uncounted. The persona's own comments scope the ledger
  correctly ("the red leg's full read + the wrt leg's full
  write"); the records present it as a total. FIXED: both
  records scope the ledger to the counted legs.
- **F-W25PV-REV-4 (nn) -- the TRACK-U row's pin gloss names
  a coverage the pin file does not carry.** The row lists
  host pins that "re-derive machinery + carrier log +
  census + scope". `r_w25_process_vm.rs` carries 8 `#[test]`s
  -- machinery, guest_init, carrier proof, census, stage_span,
  docs, sidecar, bookkeeping -- and none asserts the merge's
  production scope (the class io_uring/openat2 carry as
  `scope_zero_frozen_bytes`; this review adds the missing
  check on its own side via `merge_scope_clean`). FIXED:
  the gloss names only coverage the file carries, or the
  pin exists.

## Method + paired suite

Reviewed tree = `947f07bbf` (the merge tip itself). Every
claim re-derived from committed bytes; the union ELF rebuilt
with verbatim `agent.ld` RUSTFLAGS; the persona rebuilt twice
byte-exact; the host strace run reproduces every recorded rc.
The paired r01a-host --lib suite ran base (detached
`947f07bbf`) vs head (this lane tip): base 11096 passed /
851 failed / 19 ignored; head 11098 / 866 / 19. Head-only =
15 names: this review's four `defect_n_w25pv_rev*` pins plus
eleven sanctioned successor-scope reds -- ten `corr_scope_*`
whole-delta guards whose allowed-path sets admit only their
own corr lanes' surfaces (so this lane's pin file, review
doc, and evidence paths are undeclared to them) and
`r_rev_w16_unsafe_docs::tests::bookkeeping` of the same
class; each is re-aimed by its owning lane's integration
and none can be green under ANY foreign delta. The ambient
committed-delta expected-red family -- the prior rev lanes'
foreign `defect_*` pins, superseded stage_span/band
literals, foreign scope guards, and
`r_audit_merge40::tests::defect_states_verbatim`'s post-window
defect-site drift (live 839 vs its expected 832 at base,
843 at this lane's head) -- is red in BOTH legs and cancels
out); zero base-only. The verbatim comm is recorded in
`kernel/logs/rev-w25-process-vm/suite-comm.txt` and
`suite-failed-diff.txt`. Evidence under
`kernel/logs/rev-w25-process-vm/`; gates + verbatim tails in
`kernel/logs/solo-integration/rev-w25-process-vm.cmd.txt`.

## Corrective addendum (corr-w25-process-vm)

Corrective lane `corr/w25-process-vm` closing the four
findings, branched off `origin/wave1/integration` tip
`289eb8c21` (this review's own merge plus the integrator
heal). All four record falsities are fixed on this lane's
surfaces; every committed wire byte and the runtime
evidence stand. Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25PV-REV-1 (nn) | CLOSED | The TRACK-U `w25-process-vm` impl row's sidecar clause now records `gate records in kernel/logs/solo-integration/w25-process-vm.cmd.txt` -- the same slot wording the two prior impl rows carry; the "verbatim tails + EXPECTED-RED" advertisement the committed sidecar never held is gone from the row. |
| F-W25PV-REV-2 (nn) | CLOSED | The lane sidecar's FOREIGN STAGED FEEDS claim is scoped to the stage counters (the sibling censuses' stage counters print all-zero on this run -- the counter convention's honest zeros) and discloses w25gr's nonzero virtio-rng queue ledgers verbatim (`rqf=2 rqb=128 rqq=2` at carrier :110885) -- the universal claim is gone. |
| F-W25PV-REV-3 (nn) | CLOSED | The `cnt` ledger is glossed as the counted legs' bytes in both records (lane doc + sidecar): only the red leg's full read and the wrt leg's full write feed the rd=64/wr=64 accumulators (init.c :311/:336); the ovz leg's 3,616 boundary bytes are recorded as deliberately uncounted. |
| F-W25PV-REV-4 (nn) | CLOSED | The TRACK-U row's pin gloss now names coverage the committed 8-test pin file carries (`machinery + carrier log + census + stage_span + records`); the "census + scope" claim for a scope re-derivation the file lacks is gone. |

Defect pins: `defect_n_w25pv_rev1_row_sidecar_claim`,
`defect_n_w25pv_rev2_allzero_census`,
`defect_n_w25pv_rev3_cnt_ledger_scope`,
`defect_n_w25pv_rev4_tracku_scope_gloss` (all flipped
green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_process_vm.rs`
re-derives the healed states host-side.
