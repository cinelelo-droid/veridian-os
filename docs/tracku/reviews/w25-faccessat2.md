# REVIEW -- w25-faccessat2 (rev-w25-faccessat2)

Hostile independent review of the merged `feat/w25-faccessat2`
lane: merge `6d1955153` on `wave1/integration` (parents
`e9059b8fe` + `762b86572`; merge-base `fe41b3c0f`; lane tip
`762b86572`). Reviewed tree: `rev/w25-faccessat2` cut at the
merge tip itself. Every claim below was re-derived from
committed bytes and fresh builds/runs -- none of the lane's
recorded numbers were trusted; the host re-probe is this
review's own libc-syscall code, not the lane's nostdlib
probe.

**VERDICT: REVISE -- 0C/0M/2m/0nn.** The wire is honest
(43/43 singleton `w25ft` marks all `ok=1`; zero `w25ft fail`,
zero `ok=0`; the `cnt` ledger `fa=45 lg=3 ac=1 ch=6` matches
this review's independent strace door tally door-for-door --
73 `faccessat2(` = 45 parent + 28 child, 3 `faccessat(`,
2 `access(` of which 1 is the tracer's own ld.so.preload
probe, 6 `fork(`); `w25ft done:` :126774 strictly after
`w25sb done:` :126773). nr 439 = faccessat2 verified two
ways (host uapi `__NR_faccessat2 439`; the committed guest
payload's kallsyms carries `__x64_sys_faccessat2` live on
6.6.14-0-virt). Every emitted verdict reproduces on this
review's own host probe -- including EINVAL-before-walk
ordering (missing path + bad flag -> -22 while missing +
flags=0 -> -2) and the stuffed-r10 silent drop on nr 269
(the dishonest legacy contract: the door follows the
dangling link despite 0x100 in r10 -> -2 where the honest
NOFOLLOW answers 0). The persona earns its keep: it
exercises AT_EACCESS real-vs-effective uid/gid splits in
both directions + the group_info leg, NOFOLLOW link-inode
verdicts, and the EMPTY_PATH fd/CWD grammar -- vocabulary
the legacy 3-arg door cannot express. ELF fence numbers
reproduce BYTE-EXACT on both legs (BASELINE `7e520db4..`
192 PT_LOAD demand 211 / GRAFTED `b2c17f4f..` 193 PT_LOAD
demand 212, band 3840..4096 held +44). Pack determinism
byte-exact (init `d4d3fc38..`, cpio `515d5726..` twice).
Census graft pure-additive (+62/-0), delta-0 on unrelated
marks. Zero production bytes. What fails: two doc-grade
mislabels -- (a) the graft's own comment understates the
.bss counter cost by 2x ("47B" for a 94-byte
`[AtomicU16; 47]`); (b) the init.c doc table lists `msk`'s
expected column `0` while the wire legitimately emits
`rc=18` (the prior umask 022; the code accepts 0||022 -- the
wire is honest, the doc column is not).

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + scope.** `6d1955153` merges `e9059b8fe`
  (P1, integration tip) + `762b86572` (P2, lane tip) over
  `fe41b3c0f`. The lane delta (merge-base..lane-tip) touches
  only lane surfaces + the two grafts + bookkeeping: zero
  kernel/src + shared + libveridian + pm + bootloader +
  crates bytes. Evidence:
  `kernel/logs/rev-w25-faccessat2/scope-audit.txt`.
- **Syscall nr + flag taxonomy re-derived.** Host uapi:
  `__NR_faccessat2 439`, `__NR_faccessat 269`,
  `__NR_access 21`; `AT_FDCWD -100`, `AT_SYMLINK_NOFOLLOW
  0x100`, `AT_EACCESS 0x200`, `AT_NO_AUTOMOUNT 0x800`,
  `AT_EMPTY_PATH 0x1000` -- every literal in
  `w25-faccessat2-uart.h` matches. The sibling-lane
  NOFOLLOW-wrong-bit precedent is NOT present here (0x100
  correct). Guest payload kallsyms (gzip member at bzImage
  offset 16057, vmlinux 33,856,000B): `__x64_sys_faccessat2`
  + `__x64_sys_faccessat` + `__x64_sys_access` all present.
- **Host-probe-first ordering verified.** `host-probe.log`
  (232 lines, real-root `sudo -n unshare --fork --pid
  --mount-proc` envelope on 6.8.0-1061-aws) pre-records
  every wire verdict; the -Urn userns deviation is honestly
  disclosed as measured-failed (sparse uid_map EINVALs
  setresuid to unmapped uids -- the EACCESS taxonomy IS
  real-vs-effective uid/gid splits). This review's own
  reprobe (`kernel/logs/rev-w25-faccessat2/host-reprobe.c`,
  libc `syscall()` + one asm stuffed-r10 leg -- a different
  shape from the lane's nostdlib code) reproduces all of it:
  mode rows (0644 R/W/F=0 X=-13; 0600 root F/R/W=0 X=-13),
  dirfd grammar (dfd+f=0, O_PATH-fd+rel=-ENOTDIR,
  badfd=-EBADF, abs-path ignores dirfd=0), flag battery
  (0x200/0x100 legal, 0x800=-EINVAL, 0x4/0x4000/0xffffffff
  =-EINVAL, all-legal 0x1300 lands), mode battery (8/0xffff
  =-EINVAL, 7=-EACCES), link taxonomy (dangling NOFOLLOW=0
  vs follow=-ENOENT; W/X/F on the link inode all 0; chain +
  procfs magic 0), empty-path door ("" no-EMPTY=-ENOENT;
  O_PATH-fd+""+EMPTY=0 on 0644 AND 0600; X_OK=-13;
  non-empty path + EMPTY still -ENOTDIR), AT_EACCESS split
  both directions (ruid0/euid65534: 0,-13,-13,0,0;
  ruid65534/euid0: -13,0,-13), nobody legs (-13,0,0,0 on
  the link pair; traversal -13), edges (NULL=-EFAULT),
  noexec X=-EACCES / R=0, remount-ro W=-EROFS / R=0,
  legacy 269 stuffed-r10=-2 (flag dropped), access21=-2.
  Evidence: `host-reprobe.log`.
- **Emit-after-check clean.** `w25ft_head` opens the mark
  only after the stage's rc exists; `w25ft_tail` writes
  ` ok=<0|1>` and parks on a miss (a failed check cannot be
  skipped silently -- it lands `ok=0` or parks). `w25ft fail
  <s>` keeps `fail` between prefix and stage, and the census
  arm requires `<stage><space>` -- a fail line can never
  alias a stage mark (verified against the arm's
  `rest.get(name.len()) == Some(&b' ')` guard, which also
  disambiguates `all`/`all+`). Single COM1 writer: the six
  children (epc/eac/eb2/nbd/lnk/dtr) report over wait4 exit
  status + a results pipe, never the UART; the parent's own
  `w25ft_n_*` counters ride post-fork copies so the ledger
  counts parent calls only (narrated). hush `w25xz` lines
  are uncounted (census matches only `w25ft `).
- **Carrier wire, recomputed.** Committed
  `carrier-release.host-smp1-m768.log` (126,786 lines;
  sha256 `ff181114..` == cmd.txt record): all 43 `w25ft`
  marks exactly once, `ok=1`; `w25ft cnt fa=45 lg=3 ac=1
  ch=6` :76109; `[vmm_smoke] w25ft done:` :126774 strictly
  after `w25sb done:` :126773, per-stage =1 + ledger
  verbatim; terminal SYS_PROCESS_EXIT. w18 door watcher:
  `w18 nr=439 seen=6 done=4 err=0` :126780 + live frames
  carrying `di=0xffffffffffffff9c` (AT_FDCWD) -- the VMM
  caught real nr-439 door calls in flight. Evidence:
  `kernel/logs/rev-w25-faccessat2/carrier-recount.txt`.
- **Strace ledger, independent tally.** `dry-run.strace`
  recounts to: `faccessat2(` x73 (45 parent pid 11319 + 28
  child across pids 11320-11325: epc3 eac9 eb2 6 nbd5 lnk4
  dtr1), `faccessat(` x3 (lg door), `access(` x2 (1 persona
  + 1 tracer ld.so.preload), `fork(` x6 == `fa=45 lg=3 ac=1
  ch=6`. Honest door-for-door. Evidence:
  `strace-recount.txt`.
- **Census graft.** Pure-additive +62/-0 on
  `vmm_smoke/src/linux_leg.rs`: `W25FT_CTRS [AtomicU16;47]`
  .bss + `W25FT_STAGES_B [u8;171]` .data blob + one shared
  `w25ft_arm` prefix-scan fn called at both existing uart
  drains (:21910 line-scan, :29315 pending-drain, chained
  after sibling arms) + loop-driven `w25ft done:` :33613
  strictly after the w25sb block. delta-0 on unrelated
  marks; the `cnt ` arm decodes ` fa=/ lg=/ ac=/ ch=` into
  CTRS[43..46] via `w25qc_dec_field` reuse.
- **ELF fence, both legs re-measured.** Verbatim RUSTFLAGS
  recipe, `--features w22-virtio-console`, isolated
  CARGO_TARGET_DIRs: GRAFTED sha256
  `b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04`
  = 193 PT_LOAD (163+18+12), demand 212 == recorded;
  BASELINE (linux_leg.rs reverted to merge-base bytes)
  sha256 `7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e`
  = 192 PT_LOAD (162+18+12), demand 211 == recorded.
  +1 LOAD1 page (0xa2000->0xa3000), LOAD2 +24B, LOAD3 +272B;
  `limit: 4096` armed literal untouched; band holds +44.
  Evidence: `kernel/logs/rev-w25-faccessat2/elf-remeasure.txt`.
- **Pack determinism + persona compile.** Pack script rerun
  twice: init sha256 `d4d3fc38..` (20,128B) + cpio sha256
  `515d5726..` byte-exact vs sidecar; gcc rc=0.
- **US-ASCII + admits.** Zero non-ASCII bytes on every
  authored surface; `.gitignore` carries the two evidence
  negations + the sidecar negation; lib.rs x3 (sorted MODS
  @12585, sorted ROWS `| w25-faccessat2 |` @13677, END decl
  @28619); TRACK-U row @1533 with the full disclosures.
- **Impl pins on the merged tip.** `r_w25_faccessat2` 8/8
  green on this tree (re-run scoped in this review's
  paired-suite pass).

## Findings

### F-W25FT-REV-1 (m) -- linux_leg.rs comment mislabels the .bss counter cost by 2x

`vmm_smoke/src/linux_leg.rs` :15405 inside the w25ft graft
comment:

```
    // siblings use; the 47B of u16 counters ride .bss.
    static W25FT_CTRS: [AtomicU16; 47] = ...
```

"47B of u16 counters" parses as 47 bytes of u16 counters;
`[AtomicU16; 47]` is **94 bytes**. The accompanying
`elf-measure.txt` and the loader.rs clause correctly record
"+272B: 171B .data stage blob + 94B [AtomicU16;47] .bss
counters" -- only the graft comment itself mislabels. No
sibling graft uses this phrasing (grep `B of u16` hits only
this line). Impact is documentation-only: the fence math
that matters was recorded with the true 94B. But the
comment sits inside the region whose every byte is
fence-justified, and a future audit reading "47B" would
mis-tally the .bss budget by exactly 2x.

**Heal:** correct the comment (`94B`, or "the 47 u16
counters" without the B). Defect pin
`defect_F_w25ft_rev1_leg_comment_47b` asserts the mislabel
is absent; expected-red while it stands.

### F-W25FT-REV-2 (m) -- init.c doc table lists `msk` expected `0` while the wire emits rc=18

`tools/linux-guest/src/w25-faccessat2-init.c` :60 doc table:

```
 *   msk  umask(000) -- scratch modes land verbatim      0
```

`umask(0)` returns the PREVIOUS umask; the kernel's
initramfs /init default is 0022, so the wire legitimately
emits `w25ft msk rc=18` (decimal; == 022 octal) on both
dry-run.out :6 and carrier :34860. The code accepts `rc ==
0 || rc == 022` -- the two plausible kernel defaults -- so
the mark is honest and green. But every sibling row in the
same table lists the expected emitted rc(s) (`-2/-38`,
`0/0`, `-13`, ...), and `msk`'s column shows `0` -- a value
the wire does not emit. A reader diffing doc against wire
flags a false mismatch.

**Heal:** narrate the measured value in the row (e.g.
`0/022` in the table's own convention, or `rc=18 (=022)`).
Defect pin `defect_F_w25ft_rev2_msk_doc_understates`
asserts the row carries the true value; expected-red while
it stands.

## Residuals (verified, not defects)

- The `cnt` ledger counts door-call sites, not raw syscalls
  (fa=45 parent wrapper calls vs 73 raw `faccessat2(` in
  strace -- the 28 child calls ride post-fork copies) --
  honest, narrated in-source and in the sidecar.
- `epc`/`dtr` child verdicts report wait4 exit status
  (`wst=0`, `wst=13`): the children's internal verdict
  checks (triple R/W/X on the boxed CWD inode; the 0700-dir
  traversal EACCES) run inside the child and fold into the
  exit code -- the wire mark is the honest aggregate.
- w18 live-frame `ax=0xffffffffffffffda` (-38) is the
  sampler's -ENOSYS entry stamp, disclosed in-source
  ("the -ENOSYS entry stamp is excluded ... unobservable
  on a live frame") -- not a returned verdict.
- `w25ft_eno` ENOSYS arming on gpd binds every later
  verdict's expected value to the live-vs-ENOSYS family --
  the correct honest-binding shape.
- The userns `-Urn` deviation + the `/w` tmpfs-scratch +
  strace-placement disclosures in the sidecar are all real
  and required (re-verified: the AT_EACCESS legs cannot run
  under a sparse-uid_map userns).
- The lane's PAIRED numbers (base 12475p/1079f, head
  12442p/1120f, headonly 41 ambient scope-census class, 0
  healed) are consistent with the ambient red pressure;
  this review's own paired run re-measures them under the
  rev delta.

## Review lane bookkeeping

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs`
  (re-derivations + 2 expected-red defect pins; 9 tests).
- Evidence: `kernel/logs/rev-w25-faccessat2/`
  (elf-remeasure.txt, carrier-recount.txt, strace-recount.txt,
  scope-audit.txt, host-reprobe.{c,log}, paired suite tails).
- Sidecar: `kernel/logs/solo-integration/rev-w25-faccessat2.cmd.txt`.
- TRACK-U row `| w25-faccessat2-rev |` (pair-adjacent);
  lib.rs x3 admits (sorted MODS, pair-adjacent ROWS after
  `| w25-faccessat2 |`, END decl); `.gitignore` +2
  negations for the rev evidence dir.
- Zero kernel/src + shared + libveridian + pm + vmm_smoke +
  init/src + tools bytes (REVIEW ONLY).

## Corrective addendum (corr-w25-faccessat2)

Corrective lane `corr/w25-faccessat2` closing the two
findings, branched off `origin/wave1/integration` tip
`2725f7394` (this review's own merge). Both doc-grade
mislabels are healed verbatim on their surfaces; the
committed wire bytes and the fence math stand untouched.
Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25FT-REV-1 (m) | CLOSED | `vmm_smoke/src/linux_leg.rs` graft comment now reads "the 94B of u16 counters ride .bss" -- the same 94B the lane's elf-measure.txt, this review's elf-remeasure.txt, and the loader clause recorded all along. The `[AtomicU16; 47]` static and the 171B stage blob are byte-untouched; the delta is exactly the one comment line. |
| F-W25FT-REV-2 (m) | CLOSED | `tools/linux-guest/src/w25-faccessat2-init.c` `msk` doc row now reads `0/022 (= rc=18)` in the table's own `X/Y` convention -- the code's accepted set (`rc == 0 || rc == 022`, the two plausible kernel defaults) plus the value the wire legitimately emits on dry-run.out :6 and carrier :34860 (`w25ft msk rc=18 ok=1`, the PREVIOUS umask the initramfs default leaves). |

Defect pins: `defect_F_w25ft_rev1_leg_comment_47b` and
`defect_F_w25ft_rev2_msk_doc_understates` (both flipped
green by this lane's heals) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs`. The
corr module
`kernel/tests/r01a-host/src/r_corr_w25_faccessat2.rs`
re-derives the healed states host-side.
