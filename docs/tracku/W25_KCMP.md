# W25-KCMP -- first kcmp(2) surface end-to-end in the
# guest: nr 312 kcmp(pid1, pid2, type, idx1, idx2)
# measured as the object for the first time -- every
# live verdict host-probed on 6.8.0-1061-aws under
# `sudo -n unshare -Urn` BEFORE the guest run; the
# guest's Alpine 6.6.14-0-virt bzImage carries
# __x64_sys_kcmp + __x64_sys_epoll_create1 +
# __x64_sys_epoll_ctl in kallsyms, so the wire is the
# LIVE family: 32 stages over the full eight-type
# verdict matrix, the fork child's answers and the
# clone sibling's flipped answers all measured, and
# the 37/2/2/2 call ledger exactly as derived.

This lane lands the first **kcmp(2) surface as the
measured object** in the guest: kcmp (syscall nr 312)
was never called anywhere in the corpus --
grep-verified zero hits for `kcmp`/`KCMP_` across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src. The w25-epoll lane
measures epoll wait/ctl as doors; it never calls nr
312's process-resource comparator.

kcmp(pid1, pid2, type, idx1, idx2) compares one
kernel resource between two live processes: type
FILE=0 (fd table entry idx1 vs idx2), VM=1 (address
spaces), FILES=2 (the fd tables themselves), FS=3
(fs_context: root/cwd/umask), SIGHAND=4 (signal
handler tables), IO=5 (io_context), SYSVSEM=6
(sysvsem undo lists), EPOLL_TFD=7 (is fd idx1 of
pid1 registered in pid2's epoll instance -- idx2 is
then a USERSPACE POINTER to
`struct kcmp_epoll_slot {__u32 efd; __u32 tfd;
__u32 toff}` selecting pid2's epoll fd, target fd,
and slot offset). A 0 return means equal/same; a
positive return means "ordered" (the kernel compares
obfuscated internal pointers, so which of 1/2 lands
is boot-order dependent -- the persona asserts the
rc>0 CLASS, never a signed literal, for those);
a negative return is the errno.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox), the whole-line COM1 emits built by the
shared `w25-proc-uart.h` helpers via the
`w25-pt-uart.h` mid-layer plus this lane's
`w25-kcmp-uart.h` door header (nr 312 kcmp + the
epoll doors nr 291 epoll_create1 / nr 233 epoll_ctl
the EPOLL_TFD family needs; the KCMP_* type words
0..7; the errno magnitudes ENOENT 2 / ESRCH 3 /
EBADF 9 / EFAULT 14 / EINVAL 22 / ENOSYS 38;
EPOLL_CTL_ADD 1 / EPOLLIN 0x001 / CLONE_IO
0x80000000; the wire `w25kp_epoll_slot` and packed
`w25kp_epoll_event` layouts; the `w25kp_kcmp` /
`w25kp_epoll_create1` / `w25kp_epoll_ctl` door
wrappers over w25_sc5/w25_sc1/w25_sc4; the signed
i64 printer).

DISCLOSURE -- wire prefix: the dispatch's wire tag
`w25kc` collides with the MERGED w25-keyctl lane's
live census (same prefix). The wire, door constants,
and census statics ride `w25kp`/`W25KP_*` instead;
file names keep the dispatch's `w25-kcmp-*` shape
(precedent: w25-eventfd's F-W25EF -> w25ept).
Recorded in the pin header, this doc, the sidecar,
and the TRACK-U row.

DISCLOSURE -- brief absence: the lane brief file
(/home/ubuntu/brief_w25_kcmp.txt) was absent on this
box; the contract was reconstructed from the
w25-mempolicy/w25-sched-attr/w25-close-range sibling
lanes (identical shape). Recorded in pin/doc/sidecar.

## Two live pids, two kinds of sibling

kcmp needs TWO live processes. The persona forks a
child (`frk`) that rendezvous over pipes -- it never
touches COM1 (single-writer wire): it reports one
byte 'R' once ready, serves one /dev/null open on
' O' demand (writing the resulting fd number over
the pipe so the parent can compare the child's OWN
fd entry), and exits on 'X'. The clone sibling
(`cln`) is different: it shares the parent's fd
table, fs context, signal handlers, IO context, and
sysvsem list -- `w25kp_clone_vm` is a NAKED leaf
stub (the raw clone syscall's `ret` pops the child
entry RIP pre-seeded at the aligned top of
`w25kp_cstk`; an inlined clone would drop the
sibling into the caller's frame and deadlock). The
sibling writes 'K' to `w25kp_kfd[1]` then spins on
`w25kp_cgo` until the parent's EPOLL_TFD cooperation
probe (`epc`) releases it.

The measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- `dck` first kcmp door: kcmp(1, 1, FILE, 0, 0) --
  the DETECTOR that arms `w25kp_eno` (live vs -38);
- `slf` the same-pid self battery: the first seven
  types (FILE..SYSVSEM) against itself, all rc=0
  (`t=0000000`); EPOLL_TFD is exercised by the
  `eph..epz` door family -- the NULL-slot -EFAULT
  case is `epz`, not `slf`;
- `frk` fork + pipe rendezvous (cp=<child pid>);
- the fork-divergence family `fvm`/`fif`/`ffs`/`fsh`/
  `fio`/`fsv`: plain fork makes VM, FILES, FS, and
  SIGHAND diverge (ordering verdicts, asserted as
  the rc>0 class), while IO and SYSVSEM stay rc=0
  (both are NULL==NULL for the child);
- `cln` the CLONE_VM|FILES|FS|SIGHAND|IO|SYSVSEM
  sibling spawn (sp=<sibling pid>);
- the flipped family `cvm`/`cif`/`cfs`/`csh`/`cio`/
  `csv`: against the shared-everything sibling all
  six types return rc=0;
- `fdl` the FILE doors: an inherited fd (child sees
  the same table entry) is rc=0 while the child's
  independently-opened /dev/null fd is an ordering
  verdict (i=/o=/d= fields);
- the refusal family: `ded` dead pid -ESRCH, `bty`
  bad type words -EINVAL x2 (t8=/t42=), `bix` bad fd
  indices -EBADF x2 (i1=/i2=);
- the EPOLL_TFD family: `eph` a registered target fd
  hits rc=0, `epm` an unregistered one misses
  (ordering), `ept` out-of-range toff -ENOENT,
  `epn` unregistered target fd -ENOENT, `epc` the
  cross-pid cooperation proof (a pure
  kcmp(sp,self,EPOLL_TFD,tp[0],&sl) compare -- no
  epoll call runs here: tp[0] was registered at
  `eph` on the shared table, so the CLONE_FILES
  sibling's idx1 view resolves it, rc=0, st=0), `epb` bad idx1
  -EBADF, `epe` bad efd -EBADF, `epx` non-epoll efd
  -EINVAL, `epz` NULL slot pointer -EFAULT;
- `cnt` the per-door call ledger (kc/ep/op/ch) and
  `all` the aggregate presence-list.

Every counted `w25kp <stage>` mark emits only after
its own rc check (rc carried verbatim, `ok=` flags
the verdict); aborts `w25kp fail <stage>` keep
`fail` between prefix and stage so it can never
alias a stage name; `w25xz` hush preamble lines are
uncounted; single COM1 writer (the children write
bytes to pipes + exit).

## The verdict fork (eno honesty)

The host probe on the real 6.8.0-1061-aws kernel
measured every door's live verdict before the guest
ran (kernel/logs/w25-kcmp/host-probe.log). The
guest's bzImage carries __x64_sys_kcmp in kallsyms,
so the wire records the LIVE family -- but the
persona still arms `w25kp_eno` at `dck` and every
later stage's expectation forks on it (live rc /
eno -38), so a -ENOSYS guest would still report a
coherent refusal-taxonomy wire honestly rather than
asserting live verdicts it never measured.

Ordering verdicts note: where the kernel compares
two valid-but-distinct objects (post-fork VM/FILES/
FS/SIGHAND; independent open vs inherited fd;
epoll miss), the return is the ordering of
kernel-obfuscated pointers -- 1 vs 2 is unstable
per boot. The probe recorded the class; the persona
asserts rc>0 for those stages and rc==0 for true
equality.

## The census machinery (compact form)

The leg-side census is the compact variant the
radix-12 fence demands: a packed stage-name blob
(`W25KP_STAGES`, 32 three-char names in wire order)
+ one `static W25KP_CTRS: [AtomicU16; 36]` fn-scope
counter array (36 x u16 = 72B -- the counter width
is exactly what lets the 127B blob + 72B counters
+ pad fit LOAD3's 216B post-diet headroom; U64
counters alone would cost 288B and not fit; the
w25-mempolicy convention --
never `let mut` locals on the pop_avail faulting
chain) + ONE shared prefix-scan arm `w25kp_arm`
called bare at BOTH the THR-line site and the
tail-flush mirror (`line.find("w25kp ")` then
`rest.starts_with(name) && next == ' '`, plus the
cnt-ledger fields parsed in the same helper) + the
generic `w25qc_dec_field` reused for the cnt
ledger's four fields (kc/ep/op/ch -> counters
32..35) + a loop-driven `w25kp done` print emitting
the same ` name=count` field shape every prior
lane's print produced, strictly after `w25pk done:`.
The uncounted/alias discipline is preserved by
construction: `w25kp fail <s>` carries `fail `
between the prefix and the stage name so no stage
arm can match it; `w25xz` lines carry no `w25kp `
prefix.

Why compact (and why it is still parked): the armed
tail band is 3888..4096 -- exactly the radix-12
store fence. At lane dispatch the tip measured
190 PT_LOAD pages (161+17+12) = demand 209 -- the
band was ALREADY oversubscribed by one page before
this lane's graft (drift since the last recorded
measure, integrator-owned; rev-w25-pkeys proved it
independently). This lane's minimal compact graft
adds exactly +1 (the packed blob + arm strings are
~160B of new rodata against a 72-byte segment
boundary headroom). Per the integrator note, the
union diet is corr-w25-pkeys' lane; the loader.rs
clause records this lane's FEATURED re-measure
against the healed tip's demand once it lands.

## Evidence

- `kernel/logs/w25-kcmp/host-probe.log` -- the
  pre-run verdict record on 6.8.0-1061-aws (every
  type vs self/fork-child/clone-sibling, the
  EPOLL_TFD door matrix, the refusal classes).
- `kernel/logs/w25-kcmp/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry run
  exercising the live family end to end (32/32
  ok=1) under `sudo -n strace -f -e trace=...
  timeout 15 unshare --fork --pid --mount-proc
  ./init`, strace-verified 37 kcmp calls +
  epoll_create1/epoll_ctl once each, ledger
  kc=37 ep=2 op=2 ch=2.
- `kernel/logs/w25-kcmp/carrier-release.host-smp1-m768.log`
  -- the guest wire: all 32 marks ok=1, census echo
  `w25kp done:` strictly after `w25pk done:`; the
  `.cmd.txt` records the verbatim invocation +
  terminal marker + exit status.
- Host pins `kernel/tests/r01a-host/src/r_w25_kcmp.rs`
  -- machinery (blob + array + shared arm fn at x2
  sites + generic dec_field + done-print order),
  persona wiring (nrs + 32 stages + eno fork + emit
  discipline + ledger + pack), probe verdicts,
  carrier mark/census recount, stage_span clause,
  bookkeeping, US-ASCII.
- Sidecar `kernel/logs/solo-integration/w25-kcmp.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row `| w25-kcmp |`.

Scope: persona + uart header + pack script + leg
census arms + loader clause + pins + lib.rs x4 +
gitignore + doc + sidecar + evidence. ZERO
kernel/src/shared/libveridian/pm committed bytes;
the only init/src byte line touched is the
loader.rs stage_span mega-line graft.
