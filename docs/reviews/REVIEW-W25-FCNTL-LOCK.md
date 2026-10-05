# REVIEW: w25-fcntl-lock (hostile independent review)

Lane under review: `w25-fcntl-lock`, merged into
`wave1/integration` at `9c304e991` (PR #435; merge parents
`f0fadda6c` main-side + `97a3ba52d` lane-side). Post-merge heal
`5ec8ba0fb` re-aimed the stage_span literals to the fcntl
FEATURED-union re-measure (`limit: 4035`, 130 PT_LOAD, demand
147); the later `4c43367c9` w25-inotify merge re-aimed the live
literals to `limit: 4036` / `131 PT_LOAD` / `demand 148` (this
rev lane's base). Claim surfaces: `docs/tracku/
W25_FCNTL_LOCK.md`, the TRACK-U `| w25-fcntl-lock |` row, the
impl pin `kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs`, the
impl sidecar `kernel/logs/solo-integration/w25-fcntl-lock.cmd.
txt`, the persona `tools/linux-guest/src/w25-flock-init.c` +
`w25-flock-uart.h` + `pack-w25-flock-initramfs.sh`, and the leg
census in `vmm_smoke/src/linux_leg.rs`. Runtime evidence: the
committed carrier
`kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.log`
(117,840 lines, sha256
`2574e7dde9ef82dbf5a17e698fe4469ecd50c4b9292d7aaec6fc8382b4a74178`
-- verified against the committed `.cmd.txt` record and
`sha256sum` re-computation). Needle extractions and the source
audit trail live in `kernel/logs/rev-w25-fcntl-lock/`.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 5 notes

Every mechanism claim re-derived against the carrier verbatim
and held: the POSIX fork isolation (-EAGAIN + owner report),
the F_SETLKW wake (S-state sample provably inside the wait
queue, behind the unlock, before the woken rc=0), the split and
merge probe semantics, the OFD cross-description conflict +
`l_pid=-1` + self-probe + idempotent re-set + release, the
go/ack emission serializer, the 19-arm census recount, the
syscall-door constants, and impl scope. The five findings are
all record-surface slips -- a doc/row/sidecar misstates a
detail the carrier itself contradicts, and none touches the
mechanism or the verdict.

A. Carrier identity, marks, and teardown -- SOUND
-------------------------------------------------

All nineteen stage marks + the `all` aggregate print verbatim,
exactly once each, in the doc'd wire order, each under the
`[guest] veridian-ldd guest:` persona prefix:

  init :46910 -> pw `tries=0` :47973 -> mnt `rc=0 dev=vda1
  fstype=ext4` :49655 -> opn `fd=3 wrt=32` :50864 -> lk1 `rc=0`
  :51883 -> frk `rc=49 child=49` :53240 -> cnf `rc=-11 ok=1`
  :54445 -> own `typ=1 ls=0 ll=8 pid=1` :56104 -> lkw (bare)
  :56952 -> chk `st=S tr=1` :58135 -> unl `rc=0` :59154 -> wkw
  `rc=0` :60315 -> spx `rc=0` :61476 -> spl `mt=2 ... hp=49`
  :63842 -> mgx `rc=0` :65003 -> mrg `typ=1 ls=0 ll=8 pid=49`
  :66684 -> ofd `s1=0 s2=-11 gt=1 gp=-1 gv=2 s3=0 ux=0` :68788
  -> rep `st=00000700 xst=7` :70351 -> all `...=1 ok=1` :73236
  -> census `w25lk done: ini=1 ... mgx=1` :117831 -> teardown
  :117840.

Zero ` fail` marks on any emittable stage (pw/mnt/opn/lk1/
pipe/frk). The `w25lcz prhintk-omute` garble (:43469, printk-
mute interleaved with the banner) and the two `w25lz` hush
marks (:44641, :45630) exist verbatim and match no census
needle -- the census's all-1 fields corroborate the exclusion.

B. Fork isolation + owner report -- SOUND
-----------------------------------------

Re-derived from `tools/linux-guest/src/w25-flock-init.c`:

- Parent: `open("/tmp/w25lkf", O_RDWR|O_CREAT|O_TRUNC, 0644)`
  -> `opn fd=3 wrt=32` (a real file inside the mounted fs --
  `w25_mount("/dev/vda1", "/tmp", "ext4", 0)` -> `mnt rc=0`).
- `F_SETLK F_WRLCK [0,8)` on fd 3 -> `lk1 rc=0`.
- `fork()` -> `frk rc=49 child=49`.
- Child: opens its OWN description `fd = w25_open("/tmp/w25lkf",
  O_RDWR, 0)` inside `child_run` -- the code comment calls it
  "The child's OWN open file description" (record locks are
  per-description, never inherited across fork). Its gated
  `F_SETLK` over [0,8) returns `-EAGAIN` raw (`cnf rc=-11 ok=1`
  -- `cnf_ok = rc == -W25_EAGAIN`, the kernel's verdict, not a
  restated errno). Its `F_GETLK` on [0,8) returns the parent's
  lock verbatim: `own typ=1 ls=0 ll=8 pid=1` -- F_WRLCK, the
  [0,8) extent, owned by pid 1.
- The 32-byte `struct w25_flock` layout (l_type@0, l_whence@2,
  pad, l_start@8, l_len@16, l_pid@24) matches the x86_64 kernel
  ABI; the door constants (fcntl nr 72; F_GETLK/SETLK/SETLKW
  5/6/7; F_OFD_* 36/37/38; F_WRLCK 1; F_UNLCK 2; EAGAIN 11) are
  all correct for x86_64.

Finding F-W25LK-REV-1 (n): two record surfaces misstate the fd
provenance -- the TRACK-U impl row and the sidecar `cnf =`
gloss both say "the inherited fd". The child opened its own
fresh description; the lane doc and impl pin say `own-fd`
correctly. The -EAGAIN result and the not-inherited claim are
unaffected either way.

Finding F-W25LK-REV-2 (n): the sidecar `opn =` gloss records
`O_CREAT|O_TRUNC|O_WRONLY`; the code passes
`O_RDWR|O_CREAT|O_TRUNC`. Same fd, same write -- the flag
record is wrong.

C. F_SETLKW wake -- SOUND
-------------------------

The blocking-wait chain is airtight by construction:

- Child: `lkw` bare mark -> writes the go3 ack -> the very next
  blocking call is `w25_fcntl(fd, F_SETLKW, &fl)` (fl setup
  between ack and call is pure register work -- the ack write
  can't block, the pipe has headroom and the parent drains it).
- Parent: writes `go` -> reads the ack -> polls
  `/proc/<child>/stat`'s state char until it leaves R
  (`++tries > 40` guard, 25ms nanosleep between reads). An
  R-state sample just retries; the first non-R sample is the
  verdict. Nothing between the ack and the syscall can park the
  child in S, so `chk st=S tr=1` is a real sample inside
  `F_SETLKW`'s wait queue.
- Order is causal: `chk` :58135 < `unl` :59154 (the unlock)
  < `wkw rc=0` :60315 (the child's woken acquire, riding a `go`
  byte queued after `unl` flushed -- it cannot race ahead on
  the wire).
- `rep st=00000700 xst=7` reaps child pid 49 -- exit 7 in the
  raw status byte, `wait4` returning the same pid `frk`
  reported.

Finding F-W25LK-REV-3 (n): the doc claims "Bound 40 polls" for
the stat-poll; `++tries > 40` permits 41 R-samples before the
loop gives up. `tr=1` is inside either bound; the doc figure
understates the escape bound by one.

D. Split + merge -- SOUND
-------------------------

- Child phase 5: `F_UNLCK [3,5)` (`fl.l_start=3, l_len=2`) on
  its [0,8) -> `spx rc=0`.
- Parent probes (all on the parent's own fd, `F_GETLK`): mid
  [3,5) -> `mt=2` (F_UNLCK, the hole); low edge [0,3) ->
  `lt=1 ls=0 ll=3 lp=49` (WRLCK, len 3, owned by the child);
  high-side window [5,13) resolves to the child's [5,8) lock ->
  `ht=1 hs=5 hl=3 hp=49`. That is a real kernel split: one held
  range became two, each edge reporting the child's pid.
- Child phase 6: `F_SETLK` re-locks [3,5) -> `mgx rc=0`.
- Parent re-probe of the whole [0,8) reads `mrg typ=1 ls=0
  ll=8 pid=49` -- one coalesced lock, the merge.

E. OFD (F_OFD_*) -- SOUND
-------------------------

- Parent opens fd2/fd3 -- two separate descriptions of
  `/tmp/w25lkf` in the SAME process.
- `F_OFD_SETLK F_WRLCK [16,24)` on fd2 -> `s1=0`; the identical
  attempt on fd3 -> `s2=-11` -- OFD locks conflict across
  descriptions inside one process (POSIX semantics would have
  allowed it).
- fd3's `F_OFD_GETLK` reports the blocking lock `gt=1` (WRLCK)
  with `gp=-1` -- `l_pid=-1` is the honest kernel verdict: a
  description owns the lock, no process id exists.
- fd2's self-probe reads `gv=2` (F_UNLCK -- a description never
  conflicts with itself); the idempotent re-set `s3=0`; the
  release `ux=0`.
- [16,24) disjoint from the POSIX [0,8) by construction -- the
  child's held lock never enters an OFD probe.

F. Census machinery -- SOUND
----------------------------

`vmm_smoke/src/linux_leg.rs`: 19 counters
(`w25lk_{ini,pw,mnt,opn,lk1,frk,chk,unl,spl,mrg,ofd,rep,all}` +
`w25lc_{cnf,own,lkw,wkw,spx,mgx}`) declared beside the w25fc
block (:12242-12260); the THR-line arm (:15077-15152) and the
tail-flush mirror (:19173-19243) each scan all 19; the six
abort-capable stages carry `<st> fail` exclusions in both
sites; `w25lc lkw` is a bare needle at both sites (the mark has
no fields). The single `w25lk done` print (:20508) lands after
fifo's `w25fp done: ini=` (:20457) in source order, and on the
carrier at :117831 after the fifo pair at :117823/:117830.
Recount: each raw stage mark occurs exactly once; every census
field is 1.

Finding F-W25LK-REV-5 (n): the impl sidecar's `w25lcz`
parenthetical claims "`w25lc ` arms take a trailing space" --
false for the `lkw` arm (bare needle; the same sidecar states
this correctly further down at its census section). The safety
conclusion still holds: `w25lcz` matches no needle because the
garbled byte is `z`, not space.

G. Impl scope + heals -- SOUND
------------------------------

First-parent production delta `f0fadda6c -> 9c304e991`:
exactly `init/src/loader.rs` (the stage_span re-aim, later
re-aimed again by `4c43367c9` to the live `limit: 4036` /
`131 PT_LOAD` / `demand 148`; the lane's own `130 PT_LOAD
pages (105+14+11) ... demand 147 ... band 3888..4035`
provenance block survives verbatim in the comment chain),
`tools/linux-guest/src/w25-flock-init.c`,
`tools/linux-guest/src/w25-flock-uart.h`,
`tools/linux-guest/pack-w25-flock-initramfs.sh`, and
`vmm_smoke/src/linux_leg.rs`. Zero `kernel/src`, `shared`, or
`libveridian` bytes. The loader arm reads `5_260`. This rev
lane authored zero production bytes.

H. Pack script -- SOUND mechanism, one packaging nit
----------------------------------------------------

The pack produces a `-nostdlib -static` gcc build + newc
initramfs + the byte-deterministic ext2 disk.img (MBR type-0x83
@LBA128, `mke2fs -b 1024 -N 16 -O none`,
`E2FSPROGS_FAKE_TIME=0`). The carrier proves the real path:
`mnt rc=0 dev=vda1 fstype=ext4` -- devtmpfs published the real
node.

Finding F-W25LK-REV-4 (n): the static `/dev` fallback packs
`dev/vda`/`dev/vda1` block nodes at major 254 only, under a
comment claiming slow-devtmpfs coverage ("vda majors 254/253
seen across kernels"). The committed kernel's virtio-blk major
is 253 -- the mount-fs lane's own carrier reads `dev=253:1` --
so the fallback nodes cannot resolve the device on the kernel
this pack actually ships. Harmless on the committed carrier
(the real path won) but the coverage claim is empty here.

Findings
--------

- **F-W25LK-REV-1 (n) -- `cnf` fd provenance misstated on two
  record surfaces.** TRACK-U `| w25-fcntl-lock |` and the impl
  sidecar `cnf =` gloss both say the child's `F_SETLK` ran on
  "the inherited fd". `child_run` opens a fresh description
  (`fd = w25_open("/tmp/w25lkf", O_RDWR, 0)`, init.c :246; the
  persona comment names it the child's OWN open file
  description); the lane doc (`own-fd`) and the impl pin
  docstring are correct. Verdict-irrelevant but wrong on the
  record. FIXED: both surfaces stop attributing the conflict
  attempt to the inherited fd. Pin
  `defect_n_w25lk_rev1_cnf_fd_provenance`.
- **F-W25LK-REV-2 (n) -- `opn` gloss records O_WRONLY.**
  Impl sidecar `opn =` line says `O_CREAT|O_TRUNC|O_WRONLY`;
  the code is `O_RDWR|O_CREAT|O_TRUNC` (init.c :417). FIXED:
  the gloss names O_RDWR. Pin
  `defect_n_w25lk_rev2_opn_gloss_flags`.
- **F-W25LK-REV-3 (n) -- `chk` bound off by one.** The lane doc
  says "Bound 40 polls"; `++tries > 40` permits 41 R-samples.
  FIXED: the doc bound matches the code's 41. Pin
  `defect_n_w25lk_rev3_chk_poll_bound`.
- **F-W25LK-REV-4 (n) -- static vda fallback can't cover this
  kernel.** `pack-w25-flock-initramfs.sh` packs only 254-major
  `dev/vda`/`dev/vda1` nodes; the committed kernel's virtio-blk
  major is 253 (`dev=253:1` on the mount-fs lane's own
  carrier). FIXED: a 253-major static vda1 node. Pin
  `defect_n_w25lk_rev4_pack_vda_major`.
- **F-W25LK-REV-5 (n) -- sidecar needle claim false for 1-of-6
  arms.** The `w25lcz` parenthetical says "`w25lc ` arms take a
  trailing space"; the `lkw` arm's needle is bare (a fact the
  same sidecar states correctly elsewhere). FIXED: the
  parenthetical accounts for the bare `lkw` needle. Pin
  `defect_n_w25lk_rev5_sidecar_space_claim`.

Checked-and-waived (hunted, not charged)
----------------------------------------

- `w25lk all` aggregate's `ok` ANDs the parent-side verdicts;
  the child-side verdicts are carried on the child's own marks
  (`cnf/own/wkw/spx/mgx` all `ok=1`). The "every per-stage
  verdict" gloss is loose but the printed fields are literally
  all 1.
- The census doc enumerates fail exclusions on
  `pw/mnt/opn/lk1/frk`; the code also carries an `init fail`
  exclusion -- a dead guard (the persona emits no `init fail`),
  consistent with the doc enumerating emittable fails.
- `w25lk pipe fail` would match no census needle -- correct by
  convention (pipe setup failure aborts the whole persona).
- The doc's stage_span block is frozen at lane-time literals
  (`4035`/147/130 PT_LOAD) and the live tree now carries the
  inotify union's `4036`/148/131; the lane's provenance block
  remains verbatim in the loader comment chain and the impl pin
  asserts the live literals -- standard post-merge
  supersession, not a defect.
- `F_RDLCK`, `F_OFD_SETLKW`, and `F_SETLKW` signal-interruption
  paths are unwired in the door -- never claimed by the lane.
- `pw tries=0` -- the vda1 poll needed zero retries on this
  carrier; the 200-try bound is disclosed in the code, not
  claimed in the doc.
- `tr=1` -- the first non-R sample already read S; consistent
  with the child entering the wait queue during the emit gap.
- The `w25lcz`/`w25lz` garbles are disclosed verbatim in the
  impl sidecar with the correct exclusion reasoning.
- All `.cmd.txt` records match their committed logs byte-for-
  byte on sha256 (`2574e7dd...a74178`).

Expected-red defect pins
------------------------

`kernel/tests/r01a-host/src/r_rev_w25_fcntl_lock.rs` lands:

- `defect_n_w25lk_rev1_cnf_fd_provenance`
- `defect_n_w25lk_rev2_opn_gloss_flags`
- `defect_n_w25lk_rev3_chk_poll_bound`
- `defect_n_w25lk_rev4_pack_vda_major`
- `defect_n_w25lk_rev5_sidecar_space_claim`

Each re-anchors the buggy shape first (so the pin cannot go
green by drift) and then asserts the FIXED state; all stay red
until a `corr/w25-fcntl-lock` lane heals the impl surfaces.

Gates: paired base-vs-head `--lib` suite (FAILED-name comm
diff: the only additions are the five defect_* pins) +
`bash tools/check-abi-freeze.sh` + `cargo check --lib` +
rustfmt + US-ASCII -- verbatim tails in
`kernel/logs/solo-integration/rev-w25-fcntl-lock.cmd.txt`.
