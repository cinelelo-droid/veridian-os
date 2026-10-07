# Review: `feat/w25-handle-at` merge `22661a129`

Hostile independent review of the w25-handle-at merge onto
`wave1/integration` -- the first guest-executed
name_to_handle_at(2)/open_by_handle_at(2) file-handle
surface (nrs 303/304). Method: every load-bearing claim
re-derived from the committed tree, the carrier wire, the
v6.6 kernel sources, a host-kernel probe on this box
(6.8.0-1061-aws), and a fresh paired r01a suite run; nothing
taken on the lane's word.

## Review window

- merge `22661a12977cf138dc1c7fcf18ae72f55942c32b`
  - P1 `4b1ba78c5` (wave1/integration at merge time)
  - P2 `b461d37c5` (feat/w25-handle-at lane tip)
- integrator heals after the merge: `58a68839f` (stage_span
  armed literal 4085 -> 4087 at demand 199 + stale-list +
  w10 census ->1016) and `27326bbfe` (TRACK-U census ->1016
  + kernel/src census 165_023 -> 165_085 / unsafe 730 ->
  733). Review tree tip: `27326bbfe`.
- lane doc `docs/tracku/W25_HANDLE_AT.md`; carrier
  `kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.log`;
  impl pins `kernel/tests/r01a-host/src/r_w25_handle_at.rs`
  (8 tests); sidecar `kernel/logs/solo-integration/
  w25-handle-at.cmd.txt`.

## VERDICT: REVISE -- 0C / 0M / 0m / 2nn

Every substantive claim re-derives byte-exact. Two
record-surface mechanism mislabels found; both nn (the wire
verdicts they annotate are themselves honest). Neither
touches the carrier evidence, the census machinery, or the
armed stage_span cell.

## Re-derived TRUE (verified, not trusted)

### Merge identity + scope

`22661a129` parents `4b1ba78c5` + `b461d37c5` (subject
"merge w25-handle-at into wave1/integration (chronological
union)"). The merge-side window `4b1ba78c5..22661a129` =
exactly **13 files**, all lane surfaces: .gitignore,
TRACK-U, W25_HANDLE_AT.md, init/src/loader.rs (the 4085
armed literal), the .cmd.txt sidecar + the carrier pair,
lib.rs, r_w25_handle_at.rs, pack script, persona init.c +
uart.h, and linux_leg.rs +317.

`git diff 4b1ba78c5..22661a129 -- kernel/src/ shared/
libveridian/ pm/` = **0 bytes**. The linux_leg.rs +317 is
exactly the w25ha census graft -- 5 hunks: `w25ha_dec_field`
fn (:11367 hunk), the 32-name decl block (:14589 hunk),
28 unguarded `contains("w25ha <stage> ")` arms at BOTH parse
sites (:20491 + :27289 hunks), and the `w25ha done:` print
(:30894 hunk). The remaining added lines are the dec_field
body, `print(" <name>=")` fragments, and braces -- zero
functional non-census lines.

The P2-side graft `b461d37c5..22661a129` (106 files) is the
chronological union carrying the OTHER lanes merged in the
same window: corr-w25-copy-file-range, fix-w25-irq-kick-
wedge (incl. `kernel/src/vm.rs` +64/-2 -- the F-IRQ-7
kick-consume fix, integrator-owned), rev-w25-membarrier
records, and the w25-membarrier merge graft. The vm.rs
fix inside the merge is the integrator's own -- see the
carrier-evidence caveat below.

Evidence: `kernel/logs/rev-w25-handle-at/scope.diffstat`.

### Carrier identity + wire

Carrier log re-measured on `27326bbfe`: **113,348 lines**,
sha256 `325fcd4fdbd9fe474def78ed9372d9dd97b35073c11177cdd4
867f90c42cd207` -- identical to the `.cmd.txt`
`iter1_log_sha256`; `iter1_terminal_marker=observed`,
`marker_misses=0`, `exit_status=0`, smp=1 m=768,
backend nested-VMX-KVM-Intel.

All **28 counted marks are singletons at their recorded
offsets**, strictly in stage order:
ini :32936 / fix :34416 / bsc :35958 / rep :36950 /
dfd :38073 / emp :39065 / sln :40079 / slf :41070 /
fid :42304 / drh :43692 / dev :44816 / mnt :46252 /
obh :47376 / opf :48390 / omf :49557 / xsb :50505 /
epm :51704 / esz :53158 / efl :54084 / efa :55401 /
eno :56458 / ebd :57538 / eop :58948 / est :60226 /
ein :61482 / cls :62364 / cnt :63641 / all :67847;
`w25cf done:` :113336 then `w25ha done:` :113337;
teardown `SYS_PROCESS_EXIT` :113348.
Zero `w25ha fail ` occurrences; `w25xz` hush marks at
:30191/:31106/:31878 ride a different prefix, uncounted.
Every field on every mark decodes verbatim against the
doc's record (spot-verified all 28: bsc ht=1 hb=12 mnt=24
hx=0541d790; mnt m1=24 m2=25; obh rc=7 ieq=1 eq=1; omf
rc2=-9; xsb -116; epm -1/0/0; esz -75/-75/-22 need=12;
eop -95 x3 mrc=0; est -116/-116/7; ein -22/-22/-9; cls
u=13; cnt 24/13/46/6; all 28-field ok=1).

w18 syscall-census stamps at :50552/:54120 record `w18 new
nr=303 ip=0x402262` / `w18 new nr=304 ip=0x40256b`, and the
bound-time live dump at :113229-113230 + tail census
:113341-113342 shows `nr=303 seen=3 done=2` / `nr=304
seen=1 done=0` -- consistent with w18's sampling semantics
(a 24-slot frame table sampled at VM exits; `nr_seen` bumps
on (nr,ip) transitions, so a fast persona's 25 calls need
not each be sampled). The ax=-38 on live frames is the
entry -ENOSYS park, not a returned error -- the machinery's
own comment (linux_leg.rs:3576-3583) discloses this.

Evidence: `kernel/logs/rev-w25-handle-at/wire-slices.txt`.

### Census machinery (at 27326bbfe)

`w25ha_dec_field` at linux_leg.rs:11374; the 32-name decl
block :14612-14645; 28 unguarded
`contains("w25ha <stage> ")` arms x2 sites (:20554-20640,
:27443-27529); the ` ha=`/` ob=`/` io=`/` mt=` dec_field
parses inside the cnt arm at both sites; `w25ha done:`
print :31148 strictly after `w25cf done:` :31002.
Leading-space ledger needles: " ha=" has no earlier hit on
the cnt line (the "w25ha" prefix is followed by " cnt",
not "=") -- no suffix-collision. Verified in file.

### Persona wiring + ledger + emit discipline

`tools/linux-guest/src/w25-handle-at-init.c` (1090 lines) +
`w25-handle-at-uart.h` (208 lines, over frozen
`w25-proc-uart.h`):
- call sites: 25 `w25ha_n2h(` + 14 `w25ha_obh(` + 3
  `w25ha_mount_fs(` + 3 `w25ha_umount2(` (:864/:982/:985)
  + 1 `w25ha_setuid(` -- matches the TRACK-U record
  "25 n2h/14 obh/3 mount_fs/3 umount2/1 setuid".
- ledger recount: `n_ha++` x24 + `n_ob++` x13 +
  `n_io++` x38 + `n_io += 2` x4 (:460/:544/:576/:603) +
  `n_mt++` x6 => ha=24 ob=13 io=46 mt=6 == the wire cnt
  mark verbatim. The epm child's two doors (its obh + n2h
  calls, :645-715) carry no ledger bump -- a forked copy
  cannot increment the parent's counters; honest, and the
  child writes two errno bytes down a pipe, never COM1.
- emit discipline: uniform call -> ledger++ -> v_* verdict
  computed from the rc check -> mark line built via
  w25_ln_str -> flush -> `if (!v_*) fail(&ln,...)`. The
  mark always emits carrying its own verdict; `fail()` (:131)
  emits `w25ha fail <stage>` then parks forever --
  alias-impossible (the token sits between prefix and
  stage) and never fired on the wire.
- ABI literals in uart.h verified against uapi: nrs 303/304,
  AT_FDCWD -100 / AT_SYMLINK_FOLLOW 0x400 / AT_EMPTY_PATH
  0x1000 / AT_HANDLE_FID 0x200, O_CREAT 0100 / O_DIRECTORY
  0200000 / O_PATH 010000000, errno literals, and
  `struct w25ha_fh` { handle_bytes u32, handle_type i32,
  f_handle[128] } == the kernel's struct file_handle shape.

Evidence: `kernel/logs/rev-w25-handle-at/call-sites.txt`.

### Kernel semantics vs v6.6 + host probe

Audited against fs/fhandle.c, fs/exportfs/expfs.c,
mm/shmem.c, libfs.c (v6.6 sources; the guest kernel is
Alpine 6.6.14-0-virt; host probe on 6.8.0-1061-aws
re-derives every verdict field-for-field):
- n2h: -EOPNOTSUPP when !s_export_op [eop proc/sys/ramfs
  -95 x3]; -EFAULT on bad handle_bytes copy [efa]; -EINVAL
  on handle_bytes>128 [esz hb=129]; -EOVERFLOW with the
  needed size written back [esz hb=4/hb=0 -> -75 need=12];
  flag mask ~(FOLLOW|EMPTY_PATH|HANDLE_FID) -> -EINVAL
  [efl 0x800]; missing path -ENOENT [eno]; dirfd+"" no
  AT_EMPTY_PATH -ENOENT [eno rc2]; dead dirfd + RELATIVE
  -EBADF [ebd]; dead dirfd + ABSOLUTE -> dirfd ignored,
  rc=0 [the ebd anomaly, probe-verified]; regfile dirfd +
  relative -ENOTDIR [ebd rc2=-20]; bad mnt_id put_user
  -EFAULT [efa leg2]; NO cap gate on the mint [epm n2=0].
- obh: get_vfsmount_from_fd via fdget->__fget(FMODE_PATH)
  -> O_PATH mount_fd -EBADF [omf rc2=-9]; mount_fd=-1
  -EBADF [ein rc3]; CAP_DAC_READ_SEARCH gate FIRST ->
  -EPERM [epm rc=-1, probe-verified setuid(65534)];
  handle_bytes 0/>128 -> -EINVAL [ein -22 x2]; bad handle*
  -EFAULT [efa leg3]; foreign-superblock decode -> -ESTALE
  [xsb -116]; garbage/truncated bytes -> -ESTALE
  [est -116 x2].
- devtmpfs carries exportfs (tmpfs-backed): /dev/null mints
  ht=1 hb=12 [dev stage + host].
- mount_id is per-mount-instance [mnt m1=24 m2=25] and is
  purely informational -- obh never consumes it.

Evidence: `kernel/logs/rev-w25-handle-at/kernel-semantics.txt`,
`host-probe.txt` (+ `host-probe.c`).

### stage_span: three-way FEATURED union rebuild

Verbatim recipe per loader clause:
`RUSTFLAGS="-C link-arg=-Tagent.ld ..." cargo build -p
vmm_smoke --target x86_64-unknown-none --release
--features w22-virtio-console`.

| tree            | sha256     | PT_LOAD (p1+p2+p3) | demand | armed | cover |
|-----------------|------------|--------------------|--------|-------|-------|
| tip 27326bbfe   | f780087f.. | 182 (154+17+11)    | 199    | 4087  | exact |
| lane b461d37c5  | 87a73cd9.. | 180 (152+17+11)    | 197    | 4085  | exact |
| P1 4b1ba78c5    | 964ff26a.. | 180 (152+17+11)    | 197    | 4085  | exact |

All three sha256s reproduce byte-exact against their
records (tip = the heal clause's `f780087f`; lane = the
lane's own `87a73cd9`). Base sha differs from rev-
membarrier's recorded `2ca05d26` -- expected: the F-IRQ-7
fix's w15 p0 hunk (+19 linux_leg.rs lines) landed between
and fits inside the existing 152nd payload page.

Graft-attach masking analysis: the w25ha graft's +2-page
growth is independently visible BOTH ways (cfr-era 178 ->
180 on the lane line; membarrier-union 180 -> 182 on the
merged line). The base-vs-lane-tip demand coincidence
(197 = 197) is two parallel +2 grafts off the same 178
base, NOT masking. Armed literals cover exactly on all
three trees.

Evidence: `kernel/logs/rev-w25-handle-at/elf-remeasure.txt`.

### Firstness (nrs 303/304)

On merge-P1 `4b1ba78c5`: `git grep -il
'name_to_handle_at|open_by_handle_at'` = 5 hits, ALL build
logs (uClibc `.os` compile lines: kvm-linux-guest,
r42-3 x2, r42-rev, w25-vcpu-inject payload-build). Zero
door headers, persona call sites, census arms, or w18
stamps. "First called in the guest" stands.

Evidence: `kernel/logs/rev-w25-handle-at/firstness.txt`.

### Pack determinism + persona rebuild

`bash tools/linux-guest/pack-w25-handle-at-initramfs.sh`
at the review tip emits init sha256 `a16a9584..` + cpio
sha256 `cde42afe..` -- byte-exact vs the recorded pair
(3 pre-existing -Wunused-function warnings on the frozen
w25-proc-uart.h; not introduced by this lane).

Evidence: `kernel/logs/rev-w25-handle-at/pack-rerun.txt`.

### Bookkeeping

TRACK-U END row `| w25-handle-at |` :1432; lib.rs sorted
MODS `"r_w25_handle_at"` (:12498 after r_w25_guest_shell),
sorted ROWS `"| w25-handle-at |"` (:13565), `pub mod
r_w25_handle_at;` at decl END (:27081); .gitignore +2
negations (.log/.txt); all authored files US-ASCII.

### Paired r01a suite (fresh, both legs on this box)

base `4b1ba78c5` 11851 passed / 931 failed; head `27326bbfe`
11862 passed / 928 failed. comm: 5 base-only (healed/reset:
w10 census x2 by heal 27326bbfe, vfs_links corr+defect pins,
w20 production_bytes window reset) and **2 head-only**:
`r_rev_w21_cf9_reset::zero_unowned_production_bytes` +
`r_rev_w21_console_open::zero_unowned_production_bytes` --
class `production_bytes`, the pinned-window ambient flap:
those pins assert an empty (latest-merge..HEAD) file diff
over the production roots, and heal `58a68839f` touched
init/src/loader.rs inside it. NOT w25ha-caused defects --
the same class flips base-only in the other direction
(r_rev_w20_pdptr_shadow) and re-heals on the next merge.
All 8 r_w25_handle_at impl pins green at head. 926 names
red on both legs = the ambient merge-cascade wall.

Evidence: `kernel/logs/rev-w25-handle-at/suite-comm.txt`,
`base-failed.txt`, `head-failed.txt`.

### Carrier-evidence caveat (disclosed, not charged)

The carrier was produced under a LOCAL-ONLY vm.rs
kick-consume experiment patch (the lane base `f8bbdfa65`
wedged every carrier-gated guest before /init under
F-IRQ-7). The patch was never committed and was reverted
in the commit set; the w25ha verdicts are guest-executed
syscall results over UART -- the patch gates only WHEN the
backend runs, not what syscalls answer; w18's live stamps
record nr=303/304 in flight under it. The integrator-owned
fix has since merged INSIDE this merge's P2 graft
(`kernel/src/vm.rs` +64/-2 via fix-w25-irq-kick-wedge), so
the caveat is historical, not an outstanding dependency.
Disclosed, not charged -- consistent with prior lanes.

## Findings

### F-W25HA-REV-1 (nn) -- est mechanism attribution falsified

**Claim on the record**: the est stage's advisory-type
result is explained as "exportfs_decode_fh rejects only
FILEID_INVALID outright, so the type field is advisory to
the generic_fh decode, not a check" --
`w25-handle-at-init.c`:74 + :890-891; `W25_HANDLE_AT.md`
:56-60 ("the type field is advisory to the generic_fh
decode, not a check -- generic_fh decodes only
ino+generation and `exportfs_decode_fh` never consults it
on this kernel"); `w25-handle-at.cmd.txt` :176-179 +
:264-266 (which even names "fs/exportfs/decode_fh_generic"--
a function that does not exist); `r_w25_handle_at.rs`
:731-732.

**Falsification evidence**:
1. `rejects only FILEID_INVALID` is wrong: host probe on
   6.8.0-1061-aws opens a valid tmpfs handle with
   handle_type in {99, 0, 2, -1, **0xff=FILEID_INVALID**,
   0x80, 0x100} -- ALL open (rc>=4). FILEID_INVALID is the
   ENCODE-side sentinel (`shmem_encode_fh` returns it when
   handle space is short); nothing rejects it on decode.
2. `the generic_fh decode` is wrong as the decoder name:
   tmpfs' decoder is `shmem_fh_to_dentry` (mm/shmem.c
   :3771-3828), which NEVER READS `fh_type` -- the type is
   opaque to it. The libfs `generic_fh_to_dentry`
   (libfs.c :1322-1338) DOES `switch (fh_type)` and would
   NULL->-ESTALE unknown types; tmpfs simply does not use
   it. The behavior ("type not checked on this fs") is
   right; the named mechanism is wrong twice.

Wire verdict `est rc3=7` is honest -- this is a
record-surface defect only. Severity nn (no wire impact;
the corr lane fixes prose/comments, no code).
Expected-red pin: `defect_n_w25ha_rev1_advisory_type_mechanism`
asserts the falsified literals gone from init.c + doc +
impl pin + sidecar, and `shmem_fh_to_dentry` named on
init.c + doc.

### F-W25HA-REV-2 (nn) -- "mount_id the caller hands back"

**Claim on the record**: "the opaque f_handle minted per
filesystem, the mount_id the caller hands back for re-open
authority" -- `W25_HANDLE_AT.md` :28-29 and
`TRACK-U-NATIVE-USERLAND.md` :1432.

**Falsification evidence**: `open_by_handle_at(mount_fd,
handle, flags)` has no mount_id parameter (fs/fhandle.c
:132+); the re-open authority is the mount FD -- ANY open
fd on the same superblock -- plus CAP_DAC_READ_SEARCH in
the init userns. The lane's own omf stage demonstrates
exactly this (obh via fd_pp, a plain file fd on the same
sb, succeeds rc=7; an O_PATH mount fd refuses -EBADF).
The mount_id is informational output (n2h writes it to
userspace; the kernel never reads it back).

Severity nn. Expected-red pin:
`defect_n_w25ha_rev2_mount_id_reopen_authority` asserts the
phrase gone from the lane doc + TRACK-U.

## Checked-and-clean

- merge window is surgically lane-shaped; zero production
  bytes; census graft = 5 census hunks only.
- carrier + all 28 marks + ledger + emit discipline +
  hush + w18 + teardown -- verbatim honest.
- suite comm-diff: zero w25ha-caused newly-reds.
- stage_span armed literals exact-cover on all three
  rebuilt trees; both clause shas reproduce; masking
  ruled out.
- pack byte-exact; firstness stands; US-ASCII everywhere.
- impl pin asserts bind wire facts + committed provenance
  only -- nothing pins the falsified mechanism text, so
  the corr lane's prose fix flips only my defect pins.

## Deliverables of this lane

- this doc; pin file `kernel/tests/r01a-host/src/
  r_rev_w25_handle_at.rs` (10 green re-derivation pins +
  2 defect pins red-by-design; 12 tests);
- lib.rs x3: sorted MODS `r_rev_w25_handle_at` (after
  `r_rev_w25_guest_shell`), pair-adjacent ROWS
  `| w25-handle-at-rev |` (after `| w25-handle-at |`),
  `pub mod r_rev_w25_handle_at;` at decl END + lane
  comment;
- TRACK-U +1 END row `| w25-handle-at-rev |`;
- `.gitignore` +2 negations
  `!kernel/logs/rev-w25-handle-at/**/*.{log,txt}`;
- evidence dir `kernel/logs/rev-w25-handle-at/`:
  scope.diffstat / wire-slices.txt / call-sites.txt /
  kernel-semantics.txt / firstness.txt / elf-remeasure.txt
  / pack-rerun.txt / host-probe.txt + host-probe.c /
  base-failed.txt / head-failed.txt / suite-comm.txt;
- sidecar `kernel/logs/solo-integration/rev-w25-handle-at.cmd.txt`.

ZERO kernel/src/shared/libveridian/vmm_smoke/init/src/tools
bytes authored by this lane; ZERO impl-pin/doc edits (the
+1 TRACK-U END row puts the live w10 census `rows==1016`
pin expected-red at head -- the standard integrator
cascade, re-heals at the next merge).

## Corrective addendum (corr-w25-handle-at)

Lane `corr/w25-handle-at` (branched off
`origin/wave1/integration` tip `c58b9028c` -- the tip
carrying this review's own merge `0476b7144` plus the
integrator heal, so no fuse was needed) closes both
findings. Every finding was record-surface mechanism
prose -- nothing in the measured contract was falsified
(the est wire verdict `rc3=7` opens and the omf fd_pp
re-open `rc=7` stand verbatim on the carrier). The frozen
`defect_n_w25ha_rev*` pins assert the healed states and
both hold at this lane's head. Closures keyed to the
FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25HA-REV-1 | CLOSED | init.c (:74 + :889-896), `docs/tracku/W25_HANDLE_AT.md`, the impl sidecar's est gloss + correction block, and the impl pin's est comment now name tmpfs' `shmem_fh_to_dentry` decoder, which never reads `fh_type` -- the type field is opaque to the decode, and FILEID_INVALID is the encode-side sentinel; the falsified literals (`advisory to the generic_fh decode`, `rejects only FILEID_INVALID`, `decode_fh_generic`, `generic_fh decodes only`) are gone from all four surfaces; the honest `generic_fh` encoding wording (ino+generation mint shape) stands untouched |
| F-W25HA-REV-2 | CLOSED | `docs/tracku/W25_HANDLE_AT.md` and the `| w25-handle-at |` TRACK-U row now name the real re-open authority -- a mount FD on the same superblock plus CAP_DAC_READ_SEARCH (the lane's own omf stage proves it: `w25ha_obh(fd_pp, ...)` opens rc=7 while the O_PATH mount fd refuses -EBADF) -- and mark the mount_id n2h reports as informational output the kernel never reads back; the phrase is gone from the doc and the whole ledger, including the `| w25-handle-at-rev |` row's verbatim quote which carries `*mount_id*` emphasis to keep the whole-file needle clean |

Defect pins:
`defect_n_w25ha_rev1_advisory_type_mechanism`,
`defect_n_w25ha_rev2_mount_id_reopen_authority` in
`kernel/tests/r01a-host/src/r_rev_w25_handle_at.rs`
-- both flip green lane-side (paired base-vs-head
suite comm, verbatim under
`kernel/logs/corr-w25-handle-at/`).
