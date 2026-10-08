# REVIEW -- w25-cachestat (rev-w25-cachestat)

Hostile independent review of the merged `feat/w25-cachestat`
lane: merge `2bec7de0e` ("Merge remote-tracking branch
'origin/feat/w25-cachestat' into wave1/integration", parents
`460aa7232` + `b03a45dc3`, merge-base `6d879ecec`; lane doc
`docs/tracku/W25_CACHESTAT.md`). Reviewed tree:
`rev/w25-cachestat` cut at the wave1/integration tip
`b88e66b1c` (the merge tip plus corr-w25-restart-syscall's
integrator heal). Every claim below was re-derived from
committed bytes and fresh builds/probes -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/3m/1nn.** The wire itself is honest
(37/37 singleton marks all `ok=1`, `cnt` ledger
`cs=37 wr=10 rd=4 mm=3 ch=1` matches this review's independent
strace door tally door-for-door, `w25cs done:` :120441 sits
strictly after `w25rs done:` :120440, `w25cs fail` absent, the
`all+` continuation cannot alias the `all` census slot), both
ELF measures reproduce byte-exact (BASELINE sha `9391fc60..`
at merge^1 and GRAFTED sha `1ed43aca..` at the merged tip,
191 elf_pages = 162+18+11 each, LOAD2 +160B / LOAD3 +48B
inside-page deltas verbatim), the census graft recounts clean
(`[AtomicU8;42]` + the exactly-147B 37-name blob + one
`w25cs_arm` prefix-scan bare-called at exactly 2 sites +
`w25qc_dec_field` ledger reuse), kallsyms in the committed
bzImage carries the live cachestat family exactly as narrated
(exact-symbol counts `__x64_sys_cachestat` x1,
`sys_cachestat` x1, `sys_enter/exit_cachestat` x1 each,
`filemap_cachestat` x1; vmlinux 33,856,000B), firstness holds
(zero `cachestat` hits at merge-base over
tools/vmm_smoke/r01a-host src), the pre-heal E0062 fence
breach at `6479fc38a` is real (duplicate `limit: 4096` pair)
and healed on every post-`b1b2f4102` commit (count=1),
`domain_stack_pages()` really is 18 (demand 191+19=210 inside
the 3840..4096 band, +46 headroom), and every required host
verdict reproduces on this box (flags!=0 -EINVAL, NULL/-1/
PROT_NONE/PROT_READ EFAULT set, fd=-1/O_PATH EBADF,
dir/pipe/devnull/socket rc=0 zeros, procfs `/proc/self/stat`
rc=0 c=0, off-past-EOF empty, len-0 to-EOF, 1G-page clamp,
tmpfs DONTNEED no-op vs ext4 real eviction d=4->fsync->0,
tmpfs host d=0 vs guest d=4 -- the `d==0 || d==c`
all-or-nothing binding is honest). What fails is the RECORD:
(a) `memfd_secret` is recorded as -ENOSYS on this host -- it
actually works here; (b) the sidecar/probe carry `frk d=3`, a
dirty field the wire's frk mark does not print; (c) the
sidecar claims each mark "appears 2x" -- all are singletons;
(d) the "denial record" filename is mislabeled twice.

## Re-derived TRUE (substantive claims that held)

- **Merge identity + machinery.** `2bec7de0e` = `460aa7232` +
  `b03a45dc3`, base `6d879ecec`. The impl pin file
  `kernel/tests/r01a-host/src/r_w25_cachestat.rs` runs 8/8
  GREEN at the merged tip under the r01a-host harness
  (isolated CARGO_TARGET_DIR, verbatim tail in
  `kernel/logs/rev-w25-cachestat/impl-pins.txt`).
- **Carrier wire, recomputed.** `carrier-release.host-smp1-
  m768.log`, 120,450 lines: every one of the 37 `w25cs` stage
  marks appears exactly once with `ok=1`; `w25cs all` is a
  singleton at :72735 (`w25cs all+` at :74937); `cnt` at
  :70114 reads `cs=37 wr=10 rd=4 mm=3 ch=1`; `w25cs done:`
  :120441 strictly after `w25rs done:` :120440; FEATURED gate
  `[vmm_smoke] w22 virtio-console present` at :4500; terminal
  `exiting; teardown via SYS_PROCESS_EXIT`; zero `w25cs fail`,
  zero `w25cs` ok=0 (the 16 `ok=0` hits are foreign census
  fields). cmd.txt records `iteration=1 of 1`.
- **Featured ELF re-measure, rebuilt both ways.** Verbatim
  recipe (agent.ld RUSTFLAGS, `cargo +nightly-2026-09-02
  build -p vmm_smoke --target x86_64-unknown-none --release
  --features w22-virtio-console`, isolated target dirs):
  BASELINE merge^1 `460aa7232` -> sha256 `9391fc60..` ==
  recorded BASELINE byte-exact; GRAFTED merged tree ->
  sha256 `1ed43aca..` == recorded GRAFTED byte-exact. Both
  191 elf_pages (162+18+11); LOAD2 memsz 0x11020->0x110c0
  (+160B) and LOAD3 0xafb0->0xafe0 (+48B) match the lane's
  per-segment ledger; page delta 0. Armed span re-parsed
  live: `base 3840, limit 4096` single occurrence, demand
  210 <= 256 slots.
- **Host semantics, own probe.** `/tmp/rev-cs-probe.c` (this
  review's own raw-syscall-451 probe, no lane code) on
  6.8.0-1061-aws reproduces every required verdict: flags=1
  and flags=0x80000000 -> -EINVAL; NULL/-1 range and stat,
  PROT_NONE-crossing and PROT_READ stat -> -EFAULT; fd=-1 and
  O_PATH -> -EBADF; dir/pipe//dev/null/AF_UNIX -> rc=0 zero
  counts; off floors, len ceils, len=0 reads to EOF,
  off>=EOF empty, off+len u64 wrap empty, >1G-page len clamp
  legal; tmpfs write4 -> c=4 d=0, DONTNEED no-op, pread/mmap
  legs populate; memfd_create -> c=2; O_WRONLY works;
  close+reopen persists; ftruncate drops; clone child reads
  the same global cache (c=3); ext4 write4 -> c=4 d=4, fsync
  -> d=0, DONTNEED -> c=0 real eviction, refault -> c=4.
  The guest-vs-host tmpfs-dirty delta is REAL (guest wire
  wr4/rd4/dn4/mmw `d=4` vs host `d=0`) and the persona's
  `d == 0 || d == nr_cache` binding is the honest shared
  truth. (env note: `/proc/version` on the ambient mount
  answers -EPERM on this box while `/proc/self/stat` -- the
  file the lane actually probed -- answers rc=0 c=0 both
  bare and under the envelope; a fresh --mount-proc procfs
  clears it -- host quirk, not a lane defect.)
- **Census graft, recounted.** `W25CS_CTRS [AtomicU8; 42]`
  (:15281) + `W25CS_STAGES_B [u8; 147]` (:15282, re-measured
  exactly 147B = 37 x 3char + 36 spaces, name set == wire
  marks), one `w25cs_arm` fn bare-called at exactly the 2
  uart sites, ledger decoded via shared `w25qc_dec_field`
  with space-prefixed needles (`" cs="` .. `" ch="`) that
  cannot alias `lwr=1`, `w25cs done:` print at :33407
  strictly after `w25rs done:` :33392, no `let mut` on the
  arm path.
- **Scope + bookkeeping.** `git diff 460aa7232..2bec7de0e`
  touches zero kernel/src/shared/libveridian/pm bytes
  (loader mega-line + persona files + linux_leg census +
  records only). TRACK-U row + sorted MODS/ROWS + END decl
  order (corr-mre then cachestat) + .gitignore +2 + sidecar
  + doc all present. Firstness: zero `cachestat` hits at
  merge-base across tools/vmm_smoke/r01a-host.
- **kallsyms.** Committed `kernel/payloads/linux/bzImage`,
  gzip @16057 -> vmlinux 33,856,000B: exact-symbol counts
  match the record (`__x64_sys_cachestat`, `sys_cachestat`,
  `sys_enter_cachestat`, `sys_exit_cachestat`,
  `filemap_cachestat` each x1).
- **Fence disclosure honest.** `6479fc38a` (pre-heal tip)
  carries `limit: 4096` twice at loader.rs:2837-2838 (E0062);
  healed on `b1b2f4102`/`6d879ecec`/both parents/the merge
  (count=1). `carrier-denied-at-tip.log:217` carries the
  verbatim `[loader] staging demand 210 exceeds declared span
  3888..4096; denied`.

## Findings

### F-W25CS-REV-1 (m) -- secretmem host record falsified

`host-probe.log:89-91` records "memfd_secret on this host
returned -1/ENOSYS: the syscall is disabled
(secretmem_enable=0), so the secretmem leg carries rc=-38
when unavailable"; the sidecar's DISCLOSURE 5 repeats it.
Re-probed on this box (6.8.0-1061-aws, same kernel):
`memfd_secret(0)` returns a VALID fd (5) -- bare host AND
under the lane's own `sudo -n unshare -Urn --fork --pid
--mount-proc` envelope -- and cachestat on that fd answers
rc=0 zero counts. `/proc/cmdline` carries no secretmem knob
(the default on this kernel is enabled). The recorded host
measurement is false on this host; the door belongs to the
PRESENT family here. (The guest wire `sec rc=0 c=0` is
unaffected -- the guest's 6.6 door genuinely exists; only
the host-side record is wrong.) FIXED: the record states
the measured truth (door exists on this box, cachestat
rc=0 zeros on the secretmem fd).

### F-W25CS-REV-2 (m) -- fabricated wire field `frk d=3`

Sidecar CARRIER PROOF (:84) and `host-probe.log:241` both
narrate "(wr4 d=4, frk d=3)". The committed wire's frk mark
is `w25cs frk cp=374 rc=0 c=3 wst=0 ok=1` (:68748) -- it
carries `c=3` and NO `d=` field; the persona's frk stage
never prints a dirty count. `d=3` is invented (projected
from wr4's `d=4` shape onto frk's `c=3`). The genuine
tmpfs-dirty legs on the wire are wr4/rd4/dn4/mmw `d=4`.
FIXED: no record surface cites a `d=` value for the `frk`
mark unless the wire's frk line itself carries the field.

### F-W25CS-REV-3 (m) -- "each appears 2x" multiplicity falsified

Sidecar CARRIER PROOF (:78-80): "all 37 counted marks
ini..all present (guest iterates twice -> each appears 2x;
per-boot census =1s)". Re-counted: every mark appears
EXACTLY ONCE -- the carrier cmd.txt records `iteration=1
of 1` / `iter1_terminal_marker=observed`, the done census
carries all `=1`s, and there is a single guest boot in the
120,450-line wire. The "2x"/"iterates twice" multiplicity
claim is false; the "=1s" half is true. FIXED: the record
describes the singleton wire honestly.

### F-W25CS-REV-4 (nn) -- denial-record filename mislabel

Sidecar GOAL EVIDENCE (:66-67) names `carrier-release.
host-smp1-m768.log` "the denial record (evidence of the tip
breach)"; `host-probe.log:204` cites the same filename for
the verbatim loader denial. The release log is the
120,450-line LANDED wire (37/37 ok=1, zero `denied` hits);
the loader's verbatim denial lives in
`carrier-denied-at-tip.log` (:217), which is committed but
omitted from GOAL EVIDENCE. FIXED: the denial citation
names `carrier-denied-at-tip.log` on both surfaces and the
denied log is listed in GOAL EVIDENCE.

## Expected-red defect pins

`kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs` carries
one expected-red `defect_*` pin per F-1..4, each asserting
the FIXED state; they flip green when the corr leg amends
the record surfaces (append-only: the impl lane's own pins
and doc are not edited). All re-derivation pins are green.

## Evidence

`kernel/logs/rev-w25-cachestat/` -- merge-id.txt,
carrier-recount.txt, elf-remeasure.txt, host-reprobe.c /
host-reprobe.out / host-reprobe-envelope.{txt,out},
kallsyms.txt, census-recount.txt, dry-run-recount.txt,
scope.txt, bookkeeping.txt, impl-pins.txt, findings.txt.

## Corrective addendum (corr-w25-cachestat)

Corrective lane `corr/w25-cachestat` closing the four
findings, branched off `origin/wave1/integration` tip
`63e8ef7ba` (this review's own merge). All four record
falsities are fixed verbatim on their surfaces; every
committed wire byte and the runtime evidence stand. Zero
edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25CS-REV-1 (m) | CLOSED | `host-probe.log`'s fd-taxonomy parenthetical and the impl sidecar's DISCLOSURE 5 now record the measured truth: `memfd_secret(0)` returns a valid fd on this box (6.8.0-1061-aws), bare and under the lane's own unshare envelope, and cachestat on it answers rc=0 with zero counts -- the door belongs to the PRESENT family here; `/proc/cmdline` carries no secretmem knob. Re-derived on `kernel/logs/corr-w25-cachestat/corr-reprobe.txt` (this lane's raw nr-447 + nr-451 probe). The guest wire `sec rc=0 c=0` is unaffected. |
| F-W25CS-REV-2 (m) | CLOSED | Both surfaces now record the verbatim wire fields: the committed frk mark `w25cs frk cp=374 rc=0 c=3 wst=0 ok=1` (:68748) carries `c=3 wst=0` and no dirty field -- no record surface attributes a dirty value to frk anymore; the genuine tmpfs-dirty legs stay narrated as wr4/rd4/dn4/mmw `d=4` (impl sidecar CARRIER PROOF + `host-probe.log` GUEST-VS-HOST DELTA). |
| F-W25CS-REV-3 (m) | CLOSED | The impl sidecar's CARRIER PROOF now describes the singleton wire honestly: every one of the 37 counted marks appears exactly once on the one-boot 120,450-line wire (cmd.txt `iteration=1 of 1`, `iter1_terminal_marker=observed`, the `w25cs done:` census carries all `=1`s). The "2x"/"iterates twice" multiplicity claim is gone. |
| F-W25CS-REV-4 (nn) | CLOSED | Both surfaces now name `kernel/logs/w25-cachestat/carrier-denied-at-tip.log` (:217) for the verbatim loader denial: the impl sidecar's GOAL EVIDENCE lists the denied log and labels `carrier-release.host-smp1-m768.log` the landed wire, and `host-probe.log`'s carrier-run-evidence citation names the denied log. |

Defect pins: `defect_F_w25cs_rev1_secretmem_host_record`,
`defect_F_w25cs_rev2_frk_dirty_fabricated`,
`defect_F_w25cs_rev3_mark_multiplicity_2x`,
`defect_F_w25cs_rev4_denial_record_mislabel` (all four
flipped green by this lane's heals) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs`. The
corr module
`kernel/tests/r01a-host/src/r_corr_w25_cachestat.rs`
re-derives the healed states host-side.
