# W25-BPF -- first bpf(2) object door end-to-end in the
# guest: the ARRAY map lifecycle (create / update / exact
# lookup readback; pre-instantiated zero slots; -ENOENT
# out of range; -EINVAL on delete; the GET_NEXT_KEY walk
# with its out-of-range wrap-to-0), the HASH map
# lifecycle + bounds (-ENOENT absent lookup,
# -E2BIG over max_entries, -EEXIST on BPF_NOEXIST),
# the bpffs pin path (OBJ_PIN then OBJ_GET hands back a
# second fd to the SAME object), the PROG_LOAD verifier
# doors (two clean socket-filter programs load; bad
# opcode and out-of-range jump refuse -EINVAL),
# PROG_TEST_RUN proving the programs execute (retval 42
# vs 0; -EINVAL aimed at a map fd), the call-shape +
# map-arg refusal taxonomy (-EINVAL/-EFAULT/-E2BIG/
# -EBADF), the teardown, and the bp/cl call ledger

This lane lands the first **bpf(2) surface as the
measured object** in the guest: bpf (syscall nr 321,
`int bpf(int cmd, union bpf_attr *attr, unsigned int
size)`) was never called anywhere in the corpus -- no
persona issued the eBPF object door, so the whole
bpf-object contract sat unmeasured: which map kinds
instantiate which slots, how the elem doors split
present/absent/bounds refusals, whether the bpffs pin
path makes a map fd path-addressable, whether the
verifier takes a clean program and refuses a bad one,
and whether PROG_TEST_RUN actually executes it. (The
only other BPF door in the corpus is w25-seccomp's
cBPF install via seccomp nr 317 -- a different door;
this lane measures the eBPF object family itself.)

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox; the cpio also bakes the `/bpffs` mount
point dir -- the persona ships no mkdir door), the
whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-bpf-uart.h` door header (bpf nr 321; the
unlinkat nr 263 door the teardown uses on the pin
path; the bpf_cmd/map_type/prog_type constants; the
errno magnitudes EPERM 1 / ENOENT 2 / E2BIG 7 /
EBADF 9 / EFAULT 14 / EEXIST 17 / EINVAL 22; the
one-door `w25bp_bpf` wrapper plus per-cmd attr
helpers; the eBPF insn builders; the signed i64
printer; the hex16 pair for 64-bit values) layered
over `w25-pt-uart.h`. Every verdict was host-probed
on 6.8.0-1061-aws under `sudo unshare --fork --pid
--mount-proc` BEFORE the guest run
(kernel/logs/w25-bpf/host-probe.log: array create ->
fd; update/lookup roundtrip byte-exact; unwritten
array slot -> rc 0 zeros; out-of-range lookup ->
-ENOENT; array getnext NULL->0, k0->1, last index ->
-ENOENT, out-of-range key -> rc 0 slot 0 wrap; array
delete -> -EINVAL; hash update/lookup/delete clean;
absent lookup -> -ENOENT; over-max update -> -E2BIG;
NOEXIST on live key -> -EEXIST; delete-absent ->
-ENOENT; bpffs mount+pin+get -> a second fd reading
the same object; missing pin -> -ENOENT; double pin
-> -EEXIST; clean progs -> fds; bad opcode and bad
jump -> -EINVAL; TEST_RUN retval 42 vs 0; TEST_RUN
on a map fd -> -EINVAL; unknown cmd -> -EINVAL;
NULL attr -> -EFAULT; attr over PAGE_SIZE ->
-E2BIG; bad map args and bogus flags -> -EINVAL;
bad fd -> -EBADF; unprivileged create -> -EPERM
under the host's unprivileged_bpf_disabled=2).

Privilege scope, honestly bounded: the guest /init
runs as pid 1 uid 0 -- full caps, so the privileged
door set is reachable and the -EPERM unprivileged
refusal stays host-side evidence only (the persona
never forks, so a setuid leg is out of shape).

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0
  (the persona IS /init).
- **The ARRAY map.** `arr` creates a k4/v8/max16
  array, updates k0 with 0x1122334455667788, and
  reads the exact value back through LOOKUP.
- **Array slot semantics.** `ams` proves arrays
  pre-instantiate: unwritten k5 looks up rc=0 with a
  zeroed value; k16 is out of range -> -2; DELETE on
  an array -> -22 (array slots cannot be deleted).
- **The getnext walk.** `agn` walks NULL->slot 0,
  k0->slot 1, the last index -> -ENOENT, and the
  out-of-range k16 WRAPS to slot 0 (the array quirk:
  getnext treats an out-of-range key as restart).
- **The HASH map.** `hsh` roundtrips
  0xaabbccddeeff0011, getnext NULL hands back the
  live key, DELETE removes it, and the second lookup
  refuses -ENOENT.
- **Hash bounds.** `hfl` fills both slots of the
  max2 map, then over-max update -> -E2BIG (-7),
  BPF_NOEXIST on live k0 -> -EEXIST (-17), and
  delete of absent k2 -> -ENOENT (-2).
- **The bpffs pin.** `pin` mounts bpf at /bpffs,
  OBJ_PINs the array map, and OBJ_GET returns a
  SECOND fd to the same object -- the lookup through
  it reads the stored value. `pnf` refuses a missing
  path -ENOENT and a double pin -EEXIST.
- **The verifier.** `pld` loads `r0=42;exit` and
  `r0=0;exit`; `prf` refuses opcode 0xff and a jump
  past the program end, both -EINVAL.
- **The execution proof.** `run` issues
  PROG_TEST_RUN on a fake ctx: the 42-program's
  retval comes back 42, the 0-program's 0 -- the
  programs genuinely ran -- and a TEST_RUN aimed at
  a map fd refuses -EINVAL.
- **The refusal taxonomy.** `rfc` proves the
  call-shape bounds (cmd 999 -> -EINVAL, NULL uattr
  -> -EFAULT, attr size over PAGE_SIZE -> -E2BIG);
  `rfm` the map-arg ones (map_type 999 / key_size 0
  / max_entries 0 / bogus update flags all -EINVAL;
  LOOKUP on fd -1 -> -EBADF).
- **The teardown + ledger.** `cls` u=6 (five fd
  closes + the pin unlinkat). `cnt` bp=41 cl=5 --
  forty-one bpf() doors, five closes. `all`
  re-derives every stage flag.

The carrier's `w25bp done:` census counts the
sixteen stage markers plus the cnt mark's two ledger
fields -- all stage fields 1 on the wire, ledger
verbatim:

    [guest] veridian-ldd guest: w25bp ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25bp arr fd=3 u=0 l=0 v=1122334455667788 ok=1
    [guest] veridian-ldd guest: w25bp ams l5=0 v5=0000000000000000 l16=-2 d=-22 ok=1
    [guest] veridian-ldd guest: w25bp agn n0=0/0 n1=0/1 n15=-2 n16=0/0 ok=1
    [guest] veridian-ldd guest: w25bp hsh fd=4 u=0 l=0 v=aabbccddeeff0011 n=0/0 d=0 l2=-2 ok=1
    [guest] veridian-ldd guest: w25bp hfl u0=0 u1=0 u2=-7 unx=-17 d2=-2 ok=1
    [guest] veridian-ldd guest: w25bp pin m=0 p=0 g=5 l=0 v=1122334455667788 ok=1
    [guest] veridian-ldd guest: w25bp pnf g=-2 p=-17 ok=1
    [guest] veridian-ldd guest: w25bp pld a=6 d=7 ok=1
    [guest] veridian-ldd guest: w25bp prf b=-22 j=-22 ok=1
    [guest] veridian-ldd guest: w25bp run a=0/42 d=0/0 m=-22 ok=1
    [guest] veridian-ldd guest: w25bp rfc c=-22 n=-14 s=-7 ok=1
    [guest] veridian-ldd guest: w25bp rfm t=-22 k=-22 m=-22 f=-22 d=-9 ok=1
    [guest] veridian-ldd guest: w25bp cls u=6 ok=1
    [guest] veridian-ldd guest: w25bp cnt bp=41 cl=5 ok=1
    [guest] veridian-ldd guest: w25bp all ini=1 arr=1 ams=1 agn=1
            hsh=1 hfl=1 pin=1 pnf=1 pld=1 prf=1 run=1 rfc=1
            rfm=1 cls=1 cnt=1 ok=1
    [vmm_smoke] w25bp done: ini=1 arr=1 ams=1 agn=1 hsh=1 hfl=1
            pin=1 pnf=1 pld=1 prf=1 run=1 rfc=1 rfm=1 cls=1 cnt=1
            all=1 bp=41 cl=5
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

The census arms sit in `vmm_smoke/src/linux_leg.rs`
(declared test domain): eighteen fn-scoped `static
W25BP_*` AtomicU64 counters (sixteen stage + the two
ledger fields -- corr-w25-bpf ported the
frame-resident `let mut w25bp_*` locals to statics
under the F-1 heal; same count semantics, zero frame
cost), the same unguarded `contains("w25bp <stage>
")` arm in the THR-line path and the tail-flush
mirror, the `w25bp_dec_field` ledger parser (the
`bp=`/`cl=` needles ride a leading space so they
cannot suffix-collide with the stage fields), and
the `w25bp done:` census print strictly after the
w25-mincore lane's `w25mc done:`. The loader band
re-measure this lane's arms were due rides the
mega-line chain: FEATURED union ELF re-measured on
this lane tree (agent.ld-linked, readelf
per-segment ceil page-span + 16 stack + DDENV) --
185 PT_LOAD pages (157+17+11) = demand 202, the
first LOAD growing 155 -> 157 -- band re-armed
3888..4088 -> 3888..4090 inside fence headroom
4090..4096.

Carrier evidence note (recorded honestly): the
canonical featured invocation
(`VMM_SMOKE_FEATURES=w22-virtio-console`) wedged
deterministically on this box -- six attempts all
froze at exits=4712/4713 (~5.15s guest-time, before
initramfs unpack completes) with QEMU at 100% host
CPU and zero exits. The wedge's primary entrant on
this lane's own committed r1 log is a thread-7
ring-3 stack-floor userfault
(`kernel/logs/w25-bpf/carrier-release.host-smp1-m768.r1.log`
:28939-41): `[#PF-EMERG] cr2=0x00007ffffffdffe0
rip=0x406a97 rsp=0x00007ffffffdffe0 err=0x6` then
`[USERFAULT] ring-3 fault, no fault_handler --
parking thread 7` -- rip 0x406a97 symbolizes to
`SplitQueue::pop_avail`'s second probestack probe
and cr2 == rsp sits 0x20 under the 16-page stack's
floor, the exact class and site w25pe's statics fix
had just repaired on the same thread. The `w25
stall` + `IPC_TIMEOUT_LAPSED deadline=1
now=<frozen>` flood that follows is the downstream
signature: the parked run strand starves the
per-CPU sched clock, so every post-fault lapse
prints the same frozen `now`. The lane's ~144B of
frame-resident `let mut w25bp_*` census locals rode
run()'s frame on that faulting chain -- healed by
corr-w25-bpf: the counters are fn-scoped static
AtomicU64s at zero frame cost. A featured
control carrying the sibling mincore cpio froze
identically at 4713 -> payload-independent. The
committed log
(`kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log`,
96,251 lines, `w4 run done: exits=16827` :96137,
`w25bp done:` :96242, teardown :96251,
marker_misses=0, exit_status=0) is the FEATURELESS
default-feature build -- the w22 virtio-console
device + shell feed are an orthogonal lane's
machinery this COM1-only persona never touches,
and the census machinery is not feature-gated; the
wire above is verbatim from that run. The
correlation is observed, not proven (six featured
freezes vs one clean featureless pass on this
box); the recorded entrant is the stack-floor
userfault, with the documented
`docs/tracku/W25_EXIT_FREEZE.md` dead-deadline
flood as its downstream signature.

Scope: persona + pack + leg census arms + evidence +
pins + docs + bookkeeping + the loader band
re-measure. ZERO kernel/src/shared/libveridian/pm
committed bytes except the loader.rs comment clause.
Contract note: the lane brief file was absent on
this box -- the contract was reconstructed from the
dispatch plus the merged sibling conventions
(docs/tracku/W25_MINCORE.md, W25_RSEQ.md + the
TRACK-U rows) exactly as the dispatch's fallback
permits; every shape decision above names its
sibling source.
