# W25-CACHESTAT -- the cachestat(2) residency oracle (nr 451)

Lane `w25-cachestat` on `feat/w25-cachestat` (branched off
`origin/wave1/integration` tip `6479fc38a`): the FIRST
dedicated cachestat(2) surface as the measured object in the
guest. cachestat is live since kernel 6.5 and never called
anywhere in the corpus (integrator grep-verified: zero hits in
tools/linux-guest/src + vmm_smoke/src +
kernel/tests/r01a-host/src; the w25-mincore lane measured
user-VMA residency -- cachestat measures the kernel's own
page-cache view, disjoint).

## The surface

`cachestat(fd, struct cachestat_range *{off,len},
struct cachestat *{nr_cache, nr_dirty, nr_writeback,
nr_evicted, nr_recently_fouled}, flags)`:

- bitmap semantics over PAGE_SIZE units: off floors to the
  page, len ceils; len=0 reads to EOF; a u64 wrap of
  off+len-1 reads as the empty range (c=0).
- flags is a 0-only door: any nonzero flag -> -EINVAL.
- stat_buf must be a fully writable 40B user range: NULL,
  -1, PROT_NONE-crossing and PROT_READ placements all answer
  -EFAULT; a NULL/-1 range pointer also answers -EFAULT.
- fd grammar is generous: -EBADF only for non-fd and O_PATH;
  every openable inode-ish fd (dir, pipe, AF_UNIX socket,
  /dev/null, procfs file, memfd, secretmem) answers rc=0
  with zero counts -- no -ENOTDIR/-ESPIPE fd-class refusal.
  O_WRONLY fds work (no read-side check).
- residency semantics: write/pread/mmap faults populate;
  fadvise DONTNEED evicts ext4 folios but NOT tmpfs (tmpfs
  is unevictable without swap); truncate drops folios;
  close+reopen sees the same per-inode cache; the cache is
  global across tasks (the clone child reads the same
  counts). nr_dirty is a tmpfs kernel-variant: the guest's
  6.6 tmpfs marks every written folio dirty (d == c) while
  the host's 6.8 tmpfs reports 0 -- the persona binds the
  all-or-nothing shared truth (d == 0 || d == c). nr_dirty
  on ext4 goes 4->0 across fsync;
  nr_evicted/nr_recently_fouled move only under real
  reclaim pressure (host probe: cg-v2 memory.high battery --
  evicted drains under refault; fouled is the workingset
  window). The guest is tmpfs-bound by design (768MB, no
  swap, no pressure door) so d/w/e/f assert 0 on the wire
  and the ext4 semantics live in host-probe.log.

## The persona

`tools/linux-guest/src/w25-cachestat-init.c` -- single-process
-nostdlib static /init over the frozen `w25-proc-uart.h` +
the lane-local `w25-cachestat-uart.h` (nr-451 door + the
staging doors: lseek/pread/mmap/mprotect/munmap/socket/
fsync/ftruncate/fadvise64/memfd_create/memfd_secret/
clone+CLONE_VM/exit). Pack:
`tools/linux-guest/pack-w25-cachestat-initramfs.sh`
(standalone newc cpio: /init + dev nodes + proc/sys/cst
mount-point dirs; tmpfs needs no disk.img member).

37 counted stages: `ini` -> `mnt` (own tmpfs) -> `opn` ->
`dck` (live-door check; arms `w25cs_eno` on -ENOSYS -- never
taken on this guest) -> `flg` (flags 1 / 0x80000000 ->
-EINVAL) -> `nll`/`nls`/`bmp`/`pmx`/`pmr` (the -EFAULT
taxonomy: NULL range, NULL stat, -1 both, PROT_NONE-crossing
stat, PROT_READ stat) -> `wr4` (write 4p -> c=4, d=0 on
tmpfs) -> `ln1`/`ln2` (len=1B->1, len=4097->2) -> `of1`/`of2`
(off=2p->2, misaligned off floors) -> `oe1` (off>=EOF -> 0)
-> `lw1`/`lwr` (len=0->to-EOF c=4; off+len-1 u64 wrap -> 0)
-> `rd4` (read-touched) -> `dn4` (fadvise DONTNEED no-op on
tmpfs) -> `mmf`/`mmw` (mmap read-fault c=3 on a hole range,
mmap write c=4) -> `mfd` (memfd c=2) -> `sec` (secretmem --
rc=-38 where secretmem is disabled; the mark carries the raw
rc and the counts are asserted only when the door exists) ->
`pip`/`dir`/`nul`/`skt`/`prf` (rc=0 zero counts on pipe /
dir / /dev/null / AF_UNIX socket / procfs) -> `bad`/`opt`
(-EBADF) -> `own` (O_WRONLY fd c=4) -> `cln` (close+reopen
c=4) -> `trn` (truncate to 2p -> c=2) -> `frk`
(clone(CLONE_VM|SIGCHLD) child: same fd, same global cache
c=3; verdict home via VM-shared statics + exit status,
COM1 stays single-writer) -> `cnt` (cs/wr/rd/mm/ch ledger)
-> `all`/`all+` presence list.

Emit discipline: every counted mark lands only after its own
verdict check, carrying the rc/counts verbatim; `w25cs fail
<s>` parks the persona mid-line with `fail` between prefix
and stage (alias-impossible); the `w25xz` hush preamble is
uncounted; `ok=0` on the wire means a verdict flipped.

## The census graft (compact form, radix-12 FENCE-EXACT)

The healed tip (6479fc38a) is ALREADY fence-exact at demand
208 -- zero headroom -- and LOAD3's tail slack is ~80B, so
this census is tightened one notch past the w25rs shape:

- `static W25CS_CTRS: [AtomicU8; 42]` (37 stage counters +
  cs/wr/rd/mm/ch ledger fields; every mark is a singleton
  and the largest ledger field is cs=37 -- u8 suffices) --
  42B, inside LOAD3's slack.
- `static W25CS_STAGES_B: [u8; 147]` packed name blob riding
  `.rodata` (LOAD2's tail-page slack is ~4K -- the
  pinned-.data convention would have burst LOAD3).
- ONE shared `w25cs_arm` prefix-scan (find + byte-blob scan
  + w25qc_dec_field ledger decode), bare-called at BOTH uart
  sites (THR-line + tail-flush) after `w25rs_arm`.
- Loop-driven `w25cs done:` print strictly after
  `w25rs done:`.

FEATURED union ELF re-measure (agent.ld recipe, loader's
own elf_load_pages counting, verbatim):
BASELINE 191 PT_LOAD (162+18+11) sha256
9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5
-> GRAFTED 191 PT_LOAD sha256
1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f
-- PT_LOAD DELTA 0.

**FENCE DISCLOSURE (resolved integrator-side)**:
domain_stack_pages() returns 18 for vmm_smoke.elf -- the
real demand is elf_pages + 18 stack + 1 DDENV = +19, not
the +16-stack convention the loader comment chain still
quotes. The pre-heal union tip (6479fc38a) therefore ran
demand 210 > the old 3888..4096 band: the
mrelease+restart-syscall union crossed the armed fence at
merge time undetected (+1 LOAD1, +1 LOAD2 vs the rs-era
189-page measure). This lane STOP-and-reported the loader's
verbatim denial
(`[loader] staging demand 210 exceeds declared span
3888..4096; denied`, preserved as
kernel/logs/w25-cachestat/carrier-denied-at-tip.log) --
corroborated integrator-side by rev-w25-restart-syscall's
F-W25RS-REV-1. The b1b2f4102 radix-12 repartition re-based
the span to 3840..4096 (256 slots); demand 210 sits inside
with 46 headroom, the armed literal stays 4096, and the
grafted ELF measures the identical 191 pages on the
rebased tree. The wire then landed verbatim.

## Merge-artifact heal (loader.rs)

The tip carried a duplicated `stage_span.limit: 4096` pair --
two near-identical clause-chain comments on two physical
lines (the w25-process-mrelease merge kept its own line AND
the w25-restart-syscall merge's line, so `init` failed to
compile on the tip: E0062 duplicate field). Healed by
unioning the two chains onto ONE line: all clauses preserved
verbatim, `w25-process-mrelease` re-seated chronologically
before `w25-memfd-secret`, this lane's clause appended last.
+0 net comment lines' worth of code bytes (comments emit
nothing); the armed literal stays 4096.

## Evidence

- `kernel/logs/w25-cachestat/host-probe.log` -- every verdict
  measured on 6.8.0-1061-aws under `sudo -n unshare -Urn
  --fork --pid --mount-proc` BEFORE the guest run (incl. the
  ext4 + memory.high battery proving evicted/fouled).
- `kernel/logs/w25-cachestat/dry-run.out` / `.strace` -- the
  persona under the same envelope with the documented dry
  patch (w25_mark -> dup2(1,300)+write(300)); 37/37 marks
  ok=1; the nr-451 ledger matches strace door-for-door
  (strace 5.16 logs it as `syscall_0x1c3`).
- `kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.log`
  -- the live guest wire + the `w25cs done:` census echo.
- `kernel/logs/w25-cachestat/carrier-denied-at-tip.log` --
  the loader's verbatim staging denial on the pre-heal tip
  (evidence of the union-tip breach, not this graft).
- `kernel/logs/solo-integration/w25-cachestat.cmd.txt` -- the
  lane sidecar (invocations, disclosures, gate tails).

## Pins

`kernel/tests/r01a-host/src/r_w25_cachestat.rs` -- 8 tests:
machinery / guest-init-wired / host-probe / carrier-log /
census-honest / stage-span / bookkeeping / ascii-admit.
lib.rs x3 (sorted MODS + sorted ROWS `| w25-cachestat |` +
END decl); TRACK-U +1 END row; `.gitignore` +2 negations.

ZERO kernel/src/shared/libveridian/pm bytes; vmm_smoke is
declared test domain. US-ASCII throughout.
