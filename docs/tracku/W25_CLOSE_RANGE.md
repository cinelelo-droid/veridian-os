# W25-CLOSE-RANGE -- first close_range(2) surface
# end-to-end in the guest: nr 436 close_range(fd, max_fd,
# flags) with the CLOSE_RANGE_UNSHARE (1<<1) and
# CLOSE_RANGE_CLOEXEC (1<<2) flag words measured as the
# object for the first time -- every verdict host-probed
# on 6.8.0-1061-aws under `sudo -n unshare -Urn` BEFORE
# the guest run; the guest's Alpine 6.6.14-0-virt bzImage
# carries __x64_sys_close_range in kallsyms (no config
# gate since 5.9) so the wire is the LIVE family: 22
# stages, the EINVAL refusal taxonomy, the CLOEXEC
# exec-drop bitmap proof, the CLONE_FILES shared-table
# UNSHARE leg, the destructive stdio-trio and
# 3..~0U destroys, and the 17/13/26/2 call ledger
# matching the strace-verified host counts door-for-door.

This lane lands the first **close_range(2) surface as the
measured object** in the guest: syscall nr 436
(`close_range(fd, max_fd, flags)`) was never called
anywhere in the corpus -- grep-verified zero hits for
`close_range`/`CLOSE_RANGE`/nr 436 across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src beyond build-log noise. The
w25-fd lane's dup2/close legs are disjoint: they never
reach the ranged-close door this syscall implements.

DISCLOSURE: the lane brief file
(`/home/ubuntu/brief_w25_close_range.txt`) was absent on
the dispatch box and the parent session refused fetches
(403); the contract was reconstructed from the
w25-mempolicy sibling lane, whose shape is identical --
persona + uart header + pack script + leg census +
loader clause + pins + lib.rs x4 + gitignore + doc +
sidecar + evidence. This reconstruction is recorded here,
in the pin file, and in the sidecar.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs (no
busybox), the whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-close-range-uart.h` door header (nr 436 over
w25_sc3; the flag literals CLOSE_RANGE_UNSHARE 1<<1 /
CLOSE_RANGE_CLOEXEC 1<<2; the errno magnitudes EBADF 9 /
EINVAL 22 / ENOSYS 38; fcntl nr 72 with F_GETFD 1 /
FD_CLOEXEC 1 for the alive proofs; CLONE_FILES 0x400 for
the shared-table sibling; O_RDWR 2 for the pool opens;
the signed i64 printer). The measured chain, in wire
order:

- `ini` identity (pid=1, ppid=0);
- `dcr` the door smoke + ENOSYS detector:
  close_range(100,100,0) on an empty range -- the rc
  arms `w25cr_eno` (rc=-38) for every later stage's
  expected verdict;
- `gfd` the pool fill: 8x open("/dev/null", O_RDWR)
  landing on fds 3..10;
- `sub` close_range(5,7,0) -- the middle three dead,
  the edges 3,4 and 8,9,10 alive;
- `sgl` close_range(4,4,0) -- the single-element kill;
- `nid` close_range(4,4,0) again -- not-in-range repeat
  on a dead element is a no-op rc=0;
- `nrg` close_range(100,200,0) -- the empty high range;
- `inv` close_range(9,3,0) -- fd > max_fd must answer
  -EINVAL (22);
- `fnb`/`fb8`/`fbh` -- the flag-word refusals:
  close_range(8,8, 0x1), (8,8, 0x8), (8,8, 0x80000000)
  all -EINVAL (only bits 1<<1 and 1<<2 are legal);
- `fok` close_range(9,9, UNSHARE|CLOEXEC) -- the legal
  flag combination unshares the table and marks fd 9
  FD_CLOEXEC (measured rc=0, g9=1: fd 9 stays open
  until the exec'd instance drops it);
- `cem` close_range(8,8, CLOEXEC) -- fd 8 stays open but
  is marked cloexec (the caller-side F_GETFD stays
  alive, the exec'd instance loses it);
- `exc` the exec'd-instance verifier: a forked child
  execve's `/init` with a pipe-fd argument and the
  exec'd image scans fds 0..31 (F_GETFD) and reports
  the alive bitmap u32 down the pipe -- the bitmap drops
  the CLOEXEC-marked members and keeps the unmarked
  pool + pipe set (m= want= equality, ch=1);
- `ush` close_range(3,3,UNSHARE) -- the plain unshare
  single-element kill;
- `usf` the shared-table proof: clone(CLONE_FILES) gives
  a sibling THE SAME descriptor table; the parent's
  close_range(f1,f2,UNSHARE) unshares the CALLER's copy
  first, so the parent's f1/f2 die (pd=-9-9) while the
  sibling's shared view still reports both open (cv=1,
  one verdict byte down a pipe, ch=2);
- `dup` dup2(10,20) then close_range(10,10,0) kills the
  source while the copy stays alive, then
  close_range(20,20,0) kills the copy -- the dup2
  source/destination independence;
- `c0` close_range(0,2,0) -- the stdio trio destroy;
  marks continue landing because COM1 is PIO, not a fd
  (the w25pe/emit-after-check wire survives descriptor
  death by construction);
- `r0` the lowest-free recycle: three fresh /dev/null
  opens land exactly on 0,1,2 (n=012);
- `top` close_range(3,~0U,0) -- the canonical
  close-everything-from-N destroy: every fd >= 3 dies,
  the recycled 0,1,2 survive;
- `cnt` the per-door call ledger (cr/op/fx/ch tallies:
  close_range calls, open calls, fcntl calls, child
  reports);
- `all` the aggregate presence-list (every stage name
  in wire order + ok=).

Every counted `w25cr <stage>` mark emits only after its
own rc check (rc carried verbatim, `ok=` flags the
verdict); aborts `w25cr fail <stage>` keep `fail`
between prefix and stage so it can never alias a stage
name; `w25xz` hush preamble lines are uncounted; single
COM1 writer (the exc child emits nothing -- it reports
its fd bitmap over a pipe; the usf sibling emits one
byte over its own pipe).

## The verdict fork

The host probe on the real 6.8.0-1061-aws kernel
measured the live family for every door before the
guest ran (kernel/logs/w25-close-range/host-probe.log):
empty/sub/single/not-in-range/high-range returns rc=0,
fd > max_fd and any flag bit outside {1<<1, 1<<2}
answer -EINVAL, UNSHARE|CLOEXEC is legal (rc=0), the
CLOEXEC mark drops the fd at execve boundary, UNSHARE
gives the caller a private table so its closes stay
local while a CLONE_FILES sibling keeps the shared view,
and the destructive 0..2 / 3..~0U kills land exactly.

The guest kernel answers the same family: the Alpine
6.6.14-0-virt bzImage carries __x64_sys_close_range in
kallsyms and close_range has needed no config gate since
5.9 -- so the wire records the live family. The persona
still arms `w25cr_eno` at `dcr` (rc=-38) and every later
stage branches `w25cr_xget(live)`, so the same binary
measures either family honestly (the w25-mempolicy
discipline). The carrier wire records the guest's
answer: all 22 stages ok=1 with the live verdicts the
probe predicted (inv/fnb/fb8/fbh rc=-22; fok/cem/ush/
usf/dup/c0/r0/top rc=0), `exc` bitmap m=0000043f ==
want=, `usf` pd=-9-9 cv=1, `cnt` cr=17 op=13 fx=26
ch=2 -- the close_range surface measured exactly as the
probe predicted.

## The census machinery (compact form)

The leg-side census is the compact variant under the
radix-12 fence (the w25-mempolicy shape): a packed
stage-name blob (`W25CR_STAGES`, 22 names in wire
order) + one `static W25CR_CTRS: [AtomicU64; 26]`
fn-scope counter array (22 stage counters + the cnt
ledger's four fields cr/op/fx/ch at slots 22..25 --
never `let mut` locals on the pop_avail faulting chain)
+ a shared prefix-scan arm in BOTH the THR-line site
and the tail-flush mirror (`line.find("w25cr ")` then
`rest.starts_with(name) && next == ' '`) + the generic
`w25qc_dec_field` reused for the cnt ledger + a
loop-driven `w25cr done` print emitting the same
` name=count` field shape every prior lane's print
produced, strictly after w25mp's own done print. The
uncounted/alias discipline is preserved by construction:
`w25cr fail <s>` carries `fail ` between the prefix and
the stage name so no stage arm can match it; `w25xz`
lines carry no `w25cr ` prefix.

Why compact: the armed tail band is 3888..4096 --
exactly the radix-12 store fence, zero headroom after
the integrator's 18-stack/4096-limit re-aim. The lane's
union ELF measures 188 PT_LOAD pages (160+17+11) +
18 stack + DDENV = demand 207 -- inside the 208-slot
window; the band HELD fence-exact. The loader.rs
mega-line graft records the measure verbatim
(`Re-aim (w25-close-range, FEATURED re-measure)`).

## Evidence

- `kernel/logs/w25-close-range/host-probe.log` -- the
  pre-run verdict record on 6.8.0-1061-aws (every door,
  both UNSHARE directions, the stdio-trio destroy via a
  forked-child report channel, and the union-ELF
  re-measure numbers).
- `kernel/logs/w25-close-range/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry run
  exercising the live family end to end (22/22 ok=1)
  under `sudo -n unshare -Urn`, strace-verified ledger
  cr=17 op=13 fx=26 ch=2. The dry build carries two
  documented patches: emit rides fd 300 (a dup of
  stdout made once -- outside every range the persona
  closes: an fd-100 variant was killed by the persona's
  own `dcr` close_range(100,100,0)), and the `top`
  destroy range is bounded 3..99 on host (guest runs
  the canonical 3..~0U) so the emit fd survives to
  carry the tail marks.
- `kernel/logs/w25-close-range/carrier-release.host-smp1-m768.log`
  -- the guest wire: 22 marks (`w25cr ini` through
  `w25cr all`), census echo `w25cr done:` strictly
  after `w25mp done:`; the `.cmd.txt` records the
  terminal marker, marker_misses=0, exit_status=0
  (timeout 900s -- the post-halt carrier program is
  ~9 min wall clock; iter1_log_sha256
  `1ad013e2b99cd8213ccbe2af18e459224524183d92f583ef6298f83b111ff0ca`).
- Host pins
  `kernel/tests/r01a-host/src/r_w25_close_range.rs` --
  machinery (blob + array + shared arm x2 + generic
  dec_field + done-print order), persona wiring (nr +
  22 stages + ENOSYS fork + emit discipline + ledger +
  pack), probe verdicts, carrier mark/census recount,
  stage_span held-band proof, bookkeeping, US-ASCII.
- Sidecar
  `kernel/logs/solo-integration/w25-close-range.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row
  `| w25-close-range |`.

Scope: persona + uart header + pack script + leg census
arms + loader clause + pins + lib.rs x4 + gitignore +
doc + sidecar + evidence. ZERO kernel/src/shared/
libveridian/pm committed bytes; the only init/src byte
line touched is the loader.rs stage_span mega-line
graft.
