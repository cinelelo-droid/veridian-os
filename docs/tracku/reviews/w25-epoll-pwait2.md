# Review: `feat/w25-epoll-pwait2` (hostile, independent)

Lane: `rev-w25-epoll-pwait2`. Reviewer: this session, cut AT
the merge tip -- nothing trusted from the lane's records.

- Merge: `580f72c15` ("merge feat/w25-epoll-pwait2 into
  wave1/integration", PR #692)
- Parents: `be81cae5d` (integration) + `3b3aa04b3` (lane tip)
- Merge-base: `0739b3ed7` (the F-BOOT-1 healed tip)
- Lane doc reviewed: `docs/tracku/W25_EPOLL_PWAIT2.md`
- Carrier reviewed:
  `kernel/logs/w25-epoll-pwait2/carrier-release.host-smp1-m768.log`
- This lane's evidence: `kernel/logs/rev-w25-epoll-pwait2/`
- This lane's pins:
  `kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs`

## VERDICT

**REVISE -- 0C/0M/1m/1n.**

Every substantive claim re-derives byte-exact. The two
findings are doc-grade: one `ok=1` overclaim against the
ledger-only `cnt` mark, and one strace-ledger phrasing that
presents a persona-scoped wait4 count without disclosing the
unshare-envelope lines. Both get expected-red `defect_*`
pins asserting the FIXED state; heals belong to a corr lane
or the integrator.

## Re-derived TRUE (all independently measured)

- **Merge identity + window.** `git rev-list --parents`
  `580f72c15` -> `be81cae5d 3b3aa04b3`; merge-base
  `0739b3ed7`. Merge-side file set (`be81cae5d..580f72c15`)
  == the lane window (`0739b3ed7..3b3aa04b3`): 21 files,
  byte-identical list, purely additive +1193/-0
  (`scope-audit.txt`). Zero kernel/src / shared / libveridian
  / pm / bootloader bytes.
- **Carrier log.** 103,805 lines; sha256
  `8e7455ed8382105adb4bfd990f4e458d2907c655fa37cbf70216166ab9a122cc`
  == the cmd.txt's recorded `iter1_log_sha256` byte-exact
  (`carrier-recount.txt`).
- **Marks.** All 21 `w25pw` stage marks singletons at their
  own line numbers (:32908 ini .. :58563 all); zero
  `w25pw fail`; zero `ok=0`; `w25pw done:` :103796 strictly
  after `w25sb done:` :103794; teardown SYS_PROCESS_EXIT at
  :103805 (the terminal line).
- **Field decodes.** Every wire field re-read verbatim:
  par n1=2 n2=2 pr=1 ef=1; twf rc=1 ev=00000001 exp=1;
  ns1 el_ns=38469928; eiv -22 x3; ssz six -22 wrong sizes;
  mxz -22 x2; efa -14 x3; msk rc=0 el=355 hit=1 sig=10
  sno=10 code=0; ein rc=-4 hit=2; cls u=5. The nostdlib
  persona prints raw -errno (-22 EINVAL, -14 EFAULT,
  -4 EINTR).
- **Ledger.** `w25pw cnt pw=22 ew=1 ct=3 tm=1 fr=2 kl=2
  dl=2` (:55281) == the `w25pw done:` echo (:103796)
  byte-identical, and == the persona's own door sites
  re-counted in `tools/linux-guest/src/w25-epoll-pwait2-init.c`:
  17 `n_pw++` source sites execute 22 calls (par1 nil1 twf1
  ns1 1 tmo1 eiv3 ssz7 -- a 6-iteration battery loop + one
  proceed call -- mxz2 efa3 msk1 ein1). == the committed
  dry-run.strace re-tally: epoll_pwait2( x22 raw (x24 text
  incl. resumed/unfinished), epoll_wait( x1, epoll_ctl( x3,
  timerfd_settime( x1, fork( x2, kill( x2 --
  the strace carries 256 lines with the last
  truncated mid-`pause(`
  (`strace-recount.txt`).
- **Census machinery.** `vmm_smoke/src/linux_leg.rs` graft is
  purely additive +59/-0 on the merge side: fn-scoped
  `static W25PW_CTRS: [AtomicU16; 28]`,
  `#[unsafe(link_section=".data")] static W25PW_STAGES:
  [u8; 83]` packed blob, ONE `fn w25pw_arm` prefix-scan
  bare-called at BOTH uart sites (`uart.line(n)` +
  `uart.line(uart.pending())`), `w25qc_dec_field` reuse for
  all seven ledger fields (no `w25pw_dec_field` twin), and
  the loop-driven `print("w25pw done:")` strictly after
  `print("w25sb done:")` in source order.
- **Persona discipline.** Emit-after-check verified
  site-by-site: every `if (!v_*) fail` gate sits strictly
  after its mark's compute+emit (19 gates). `fail()` prints
  `w25pw fail <stage>` then parks -- it never aliases
  another stage's wire bytes.
- **Host re-probe (this review's OWN code).**
  `host-reprobe.c` is libc-syscall() code, a different shape
  from the lane's nostdlib persona, run on this box's
  6.8.0-1061-aws under `unshare -Ur --fork --pid
  --mount-proc` with strace OUTSIDE the envelope:
  45 raw `epoll_pwait2(` call-site lines == 45 coded call
  sites (closed ledger). Every lane verdict reproduced --
  par n1=2 n2=2; nil NULL-timespec infinite immediate;
  twf EPOLLIN exp=1; eiv EINVAL x3; ssz sizes
  0/4/7/9/16/128 EINVAL, size 8 proceeds, NULL sigmask +
  size 999 skips the gate (rc=0) and an exhaustive 0..17
  sweep confirms ONLY sizeof(sigset_t)=8 passes; mxz EINVAL
  x2; efa EFAULT x3; efa_nordy unmapped-events + bare
  timeout -> rc=0, no fault (the kernel copies only when an
  event is ready); msk full ~300ms window + pending
  SIGUSR1 on restore (sig=10 code=SI_USER); ein EINTR.
  NEW legs the lane never ran: dead/-1/99999 epfd -> EBADF;
  dead fd + bad timespec -> EINVAL wins (timespec grammar
  precedes fd lookup); a live non-epoll fd -> EINVAL not
  EBADF (`host-reprobe.log` + `host-reprobe.strace`).
- **Pack determinism.** The initramfs packer re-run twice:
  init `e741becf..`, cpio `06038cdc..`, byte-identical ==
  the sidecar's recorded digests (`pack-redetermin.txt`).
- **stage_span union ELF -- THREE ways.** Own builds
  (`elf-remeasure.txt`, verbatim RUSTFLAGS recipe,
  `--features w22-virtio-console`, isolated target dirs):
  merge base `0739b3ed7` -> sha256 `b2c17f4f..` (==
  recorded BASELINE, also == w25-faccessat2's GRAFTED sha:
  cross-lane determinism re-confirmed); lane tip
  `3b3aa04b3` -> sha256 `fe5f440e..` (== recorded GRAFTED
  byte-exact; LOAD1 +40B / LOAD2 +136B in-page, PT_LOAD
  delta 0); merged tip `580f72c15` -> sha256 `1da3267b..`
  (post-lane siblings grafted on; still 193 PT_LOAD
  163+18+12, demand 212). Armed literals `base: 3840,
  limit: 4096` untouched at the merged tip; demand 212 ->
  +44 headroom inside the 256-slot band. The loader.rs
  clause's every recorded number re-derived.
- **FEATURED convention.** The recorded ELF measure used
  `--features w22-virtio-console` (the FEATURED recipe the
  fence convention requires); the carrier cmd.txt's
  features= line carries the generic carrier set like every
  sibling -- convention honored.
- **Novelty.** FIRST nr-441 surface verified: zero
  epoll_pwait2/441 references at merge base outside the
  lane's own files; `__NR_epoll_pwait2 = 441` in host uapi;
  `__x64_sys_epoll_pwait2` live in the committed
  6.6.14-0-virt guest vmlinux (gzip member @16057,
  independently extracted).
- **Post-heal provenance honest.** Three lane commits
  (afa77b89d -> a3e51ccc7 -> 3b3aa04b3), the rebase commit
  narrating the heal in its own message; PR #692 narrates
  F-BOOT-1; zero denial-record files in the window; the
  carrier log's :7 carries the relocated deposit
  `[BOOT] Kernel deposit: 2326 pages at 0x1600000` -- the
  heal's own signature on the wire (`provenance.txt`).
- **Ambient census disclosed.** The carrier wire carries 98
  `w25* done:` census lines across 91 personas -- NOT
  uniformly all-zero: w25rtc (:103711) prints real nonzero
  counters (drd=19 dwr=2 uip=4 bcd=11 sts=4), w25mf
  (:103715) prints -1 (0xFFFFFFFFFFFFFFFF) can't-know
  sentinels across its counter family, and 7 personas
  double-print their `done:` lines. The lane never claimed
  an all-zero foreign census; the w25pw census counts only
  its own marks, re-verified field-for-field
  (`census-ambient.txt`).

## Findings

### F-W25PW-REV-1 (m) -- `ok=1` overclaim against the ledger-only `cnt` mark

The sidecar's CARRIER PROOF paragraph says "all 21 counted
marks present exactly once, ok=1", and its dry-run line says
"all 21 counted marks ok=1". False as written for `w25pw
cnt`: the ledger mark at :55281 carries **no `ok=` field**
(it is a ledger line, not a verdict mark). 20 of the 21
marks carry ok=1; `cnt` is the exception. The persona source
confirms the shape -- the `w25pw cnt pw=` emission block
never writes an `ok=` key.

Heal: scope the ok=1 claim to the 20 ok-carrying marks, or
name `cnt` ledger-only in both sentences. Expected-red pin
`defect_F_w25pw_rev1_cnt_mark_ok1_overclaim` asserts the
overclaim sentences are gone.

### F-W25PW-REV-2 (n) -- the wait4 envelope lines undisclosed in the strace itemization

The sidecar's strace-ledger sentence lists "2 wait4" --
persona-scoped, consistent with its sibling tallies (fork,
kill). But the committed dry-run.strace carries 4 `wait4(`
text lines = 3 logical calls: the persona's two reaps
(:226 wait4(2), :240 wait4(3)) plus the unshare-envelope's
wait4(10191) rendered as an unfinished+resumed pair
(:120/:255), and one envelope `clone(` at :119. The
itemization reads as a strace total while silently excluding
the harness's own waits.

Heal: disclose the envelope decomposition in the ledger
sentence (e.g. "2 persona wait4 + envelope wait4(10191)").
Expected-red pin `defect_F_w25pw_rev2_wait4_envelope_undisclosed`
asserts the itemization names the envelope.

## Residuals (not defects)

- The lane never ran an EBADF door leg on a dead epfd; this
  review's re-probe covers it (EBADF on closed/negative/
  bogus; EINVAL on a live non-epoll fd and on the
  dead-fd+bad-timespec combination -- timespec grammar
  precedes fd lookup). Absence of the leg is coverage scope,
  not a falsified claim.
- Guest `msk` el=355ms vs host 301ms: guest-clock granularity
  the lane disclosed in its own sidecar; verdicts identical.
- The dry-run.strace `fork(` text hits x2 are strace's
  decode of the musl persona's raw clone-with-SIGCHLD
  forks; honest.

## Bookkeeping

Pin file `kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs`:
13 re-derivation pins green + 2 expected-red `defect_*` pins
+ rev bookkeeping. lib.rs x3 (sorted MODS insert +
pair-adjacent ROWS `| w25-epoll-pwait2-rev |` after
`| w25-epoll-pwait2 |` + END decl). TRACK-U +1 END row.
Sidecar `kernel/logs/solo-integration/rev-w25-epoll-pwait2.cmd.txt`
carries every gate's verbatim tail + EXPECTED-RED + paired
base(=merge tip 580f72c15)-vs-head suite comm classified.
`.gitignore` +2 negations. Zero production bytes and zero
lane-byte edits anywhere in this lane's diff.

## Corrective addendum (corr-w25-epoll-pwait2)

Corrective lane `corr/w25-epoll-pwait2` closing the two
findings, branched off `origin/wave1/integration` tip
`96630cbde` (this review's own merge). Both record-grade
wording defects are healed verbatim on their record
surfaces; the committed wire bytes and the ledger math
stand untouched. Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25PW-REV-1 (m) | CLOSED | the impl sidecar's CARRIER PROOF sentence now reads "all 21 counted marks present exactly once; 20 carry ok=1 -- the `w25pw cnt` ledger line carries no `ok=` field" and its dry-run twin "20 counted marks ok=1 (the 21st mark, `w25pw cnt`, is the ledger line and carries no `ok=` field)"; the lane doc's dry-run.out bullet and host-probe.log's PERSONA DRY-RUN paragraph carry the same scoped claim. |
| F-W25PW-REV-2 (n) | CLOSED | the impl sidecar's strace itemization now discloses the unshare-envelope's wait4(10191) -- "4 wait4( text lines = 3 logical calls: the persona's two reaps (:226 wait4(2), :240 wait4(3) == ledger dl=2) plus the unshare-envelope's wait4(10191) rendered as an unfinished+resumed pair (:120 unfinished -> :251 resumed ERESTARTSYS -> :255 re-issued unfinished)"; host-probe.log's itemization names the same envelope clone(:119) + wait4(10191) decomposition. |

Defect pins: `defect_F_w25pw_rev1_cnt_mark_ok1_overclaim`
and `defect_F_w25pw_rev2_wait4_envelope_undisclosed`
(both flipped green by this lane's heals) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs`
re-derives the healed states host-side.
