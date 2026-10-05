# REVIEW: w25-chroot-pivot (hostile independent review)

Lane `rev-w25-chroot-pivot`, branched off
`origin/wave1/integration` at review-cut
`d55eb9a6bea0754ba803eeac7f3a125ed81b28e7`. The subject
merge is `9e1be955a183581e7a6842991a51ee0fde870a1a`
(`feat/w25-chroot-pivot` onto wave1/integration); the cut
carries one later merge (w25-fanotify, `d55eb9a6b`) that
sits on top of the reviewed bytes.

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-chroot-init.c` -- the
  nine-stage -nostdlib persona (680 lines).
- `tools/linux-guest/src/w25-chroot-uart.h` -- the
  lane-local door (this lane's nrs + O_CREAT/O_TRUNC/
  O_DIRECTORY/W25_MNT_DETACH/struct w25_dirent64, over the
  frozen shared door).
- `tools/linux-guest/pack-w25-chroot-initramfs.sh` -- the
  standalone newc cpio packer.
- `kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs` -- the
  nine impl pins.
- `docs/tracku/W25_CHROOT_PIVOT.md`, the TRACK-U
  `| w25-chroot-pivot |` row, the lane sidecar
  `kernel/logs/solo-integration/w25-chroot-pivot.cmd.txt`,
  and the census arms in `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log`
  (sha256
  `c1126ff47d7eb9c8150889f917e106838e7ae36cb76375b2d164739cba02ecf5`,
  89,942 lines, `iter1_terminal_marker=observed`,
  `w4 guest halt after exits=7574`, clean `w4 run done:
  exits=15764` + `exiting; teardown via SYS_PROCESS_EXIT`
  tail, zero `w25ch fail`, zero panic/BUG/Oops).
- The `init/src/loader.rs` stage_span mega-line and the
  `lib.rs` admits.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 2 notes
##          + one integrator-window union-loss (m)

Every substantive claim re-derives verbatim from the
committed carrier and source: the first chroot(2)/
pivot_root(2) path end-to-end in the guest is REAL --
chroot("/jail") rc=0 + the "/" swap proof (getcwd "/",
jail-only token opens, real-root `init` -ENOENT), the
documented fd-pin escape (fchdir through the parked pre-fd
re-roots cwd; raw getcwd answers the kernel's own
"(unreachable)/" dialect verbatim, which glibc would fold
into ENOENT), chdir("..") clamped at the jail root, the
per-process bound (pre-chroot witness still sees the real
root; a child forked inside inherits the jail), and the
three verbatim pivot answers. Emit-after-check is clean at
all nine arm sites (the `fail` token sits between prefix
and stage, so no `w25ch fail` mark can alias a stage
needle; zero fail guards in the leg, and zero abort marks
in the carrier). The stage_span prov clause reproduces
byte-identically under this review's own FEATURED union
ELF rebuild at the lane's merge (146 PT_LOAD pages
120+15+11, demand 163, band 3888..4051 HELD). The merge
carries zero kernel/src/shared/libveridian bytes; init is
touched only at the loader.rs prov line.

Four lane findings: two mechanism misattributions in the
claims surfaces (the pivot actor and the umount verdicts
are narrated inverted vs the carrier -- the tests
themselves assert the truth, so the docs/comments
contradict their own assertions), plus two literal
falsifications (a dropped colon in a TRACK-U quote, a
wrong copy-destination path in the sidecar glossary).

Plus one integrator-window finding: the merge on top of
the reviewed lane (`d55eb9a6b`, w25-fanotify) dropped 26
`}` closers and left the tip's vmm_smoke uncompilable --
the union is lost, the newest prov clauses cannot be
re-derived at the cut, and every subsequent guest leg is
build-blocked until healed.

## Claim-by-claim re-derivation

### The mark chain is verbatim, ordered, and singleton

Every `w25ch <stage>` mark sits at its own carrier line,
at the exact line numbers the TRACK-U row claims, each
emitted exactly once, in the persona's wire order
ini<set<chr<cwd<esc<prc<pvt<umo<all<census:

```
:33239  w25ch ini mk=0 mnt=0 cpy=14632 ok=1
:34348  w25ch set pre=3 wit=374 ok=1
:35340  w25ch chr rc=0 cd=0 ok=1
:36596  w25ch cwd gcw=/ jonly=1 init=-2 ok=1
:38292  w25ch esc fd=0 gcw=(unreachable)/ saw=1 rel=4
        dd=-2 ok=1
:39767  w25ch prc wi=1 wj=0 wl=1 ki=0 kj=1 kb=1 ok=1
:41397  w25ch pvt self=-16 wit=-22 intra=0 oroot=1 wex=6
        ok=1
:42631  w25ch umo f0=0 det=-22 gone=-2 ok=1
:44459  w25ch all ini=1 set=1 chr=1 cwd=1 esc=1 prc=1
        pvt=1 umo=1 ok=1
:44471  [vmm_smoke] w4 guest halt after exits=7574
:89840  [vmm_smoke] w15 post-userspace bound: 8192 kernel
        exits, last user rip=0x40104a
:89857  [vmm_smoke] w4 run done: exits=15764
        guest_bytes=1690 unsupported_msrs=0
:89932  [vmm_smoke] w25ch done: ini=1 set=1 chr=1 cwd=1
        esc=1 prc=1 pvt=1 umo=1 all=1
:89942  [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Each `contains("w25ch <stage> ")` needle matches the log
exactly once; `w25ch done:` once; `w25ch fail` zero;
panic/Oops/BUG: all zero. `cpy=14632` equals this review's
own gcc rebuild of the persona byte count verbatim.

### (a) nr table: all eight bindings verbatim

The lane-local `w25-chroot-uart.h` binds
`W25_SYS_getcwd 79` / `W25_SYS_chdir 80` /
`W25_SYS_fchdir 81` / `W25_SYS_mkdir 83` /
`W25_SYS_pivot_root 155` / `W25_SYS_chroot 161` /
`W25_SYS_umount 166` / `W25_SYS_getdents64 217` -- checked
against the x86_64 uapi table, every number exact. The
kallsyms check on the committed bzImage's decompressed
vmlinux holds: `__x64_sys_chroot`, `__x64_sys_pivot_root`,
`__x64_sys_getcwd`, `__x64_sys_chdir`, `__x64_sys_fchdir`,
`__x64_sys_mkdir`, `__x64_sys_umount`, `__x64_sys_getdents64`
all present, and `__x64_sys_umount2` absent -- on x86_64
nr 166 IS the flags-taking door (the name is historical).
The shared door `w25-proc-uart.h` carries none of this
lane's nrs and stays byte-frozen.

### (b) The pivot verdicts decode correctly

`w25ch pvt self=-16 wit=-22 intra=0 oroot=1 wex=6`:

- `self=-16`: the jailed parent's `pivot_root("/",
  "/oldroot")` refuses -EBUSY verbatim -- new_root is the
  caller's own root mount. Real bound, recorded not
  retried.
- `wit=-22`: the still-old-rooted witness's
  `pivot_root("/jail", "/jail/oldroot")` refuses -EINVAL
  verbatim -- the initramfs rootfs has no parent mount, so
  nothing can pivot OUT of it. This is exactly the
  documented switch_root-on-initramfs bound, an honest
  refusal and NOT a capability miss (the witness already
  holds CAP_SYS_ADMIN in the shared mount namespace).
- `intra=0`: the pivot that DID work is the parent's
  `pivot_root("/newroot", "/newroot/oldroot")` on a second
  tmpfs inside the jail -- the jail tmpfs HAS a parent
  mount (the initramfs rootfs), so the swap is legal.
- `oroot=1` + `wex=6`: the peeled jail root is observable
  at /oldroot and the witness exits on its completed-
  protocol mark.

The persona's own `pvt_ok` REQUIRES the -EINVAL
(`pvt_ok = self == -16 && ... && wr[0] == -22 && intra == 0`)
-- the wire's ok=1 is itself the refusal evidence.

### (c) The umount verdicts decode correctly

`w25ch umo f0=0 det=-22 gone=-2`:

- `f0=0`: `umount("/oldroot", 0)` frees the peeled jail
  tmpfs outright. Correct kernel semantics: the intra-jail
  pivot ran `chroot_fs_refs`, which moved every process
  root/cwd off the old root, and the peeled tree carries
  no mounted children (`/jail/proc` is a bare mountpoint
  dir, never mounted; the pre-chroot fd points at the REAL
  root, not the jail). Zero refs -> flags-0 succeeds.
- `det=-22`: `umount("/oldroot", MNT_DETACH)` on the
  already-unmounted path answers -EINVAL -- there is no
  mountpoint left to detach.
- `gone=-2`: post-umount opens of `/oldroot/jailonly.txt`
  refuse -ENOENT; the peel is gone.

### (d) Emit-after-check: all nine arms gated

Verified in the persona source, not just the log order:
every stage computes `<stage>_ok` BEFORE its
`ch_stage_head(&ln, <stage>_ok, "<stage>")` -- ini
(mk1/mnt/mk2/mk3/mk4/mk5/cpy + sees checks), set
(pre_fd/pipes/witness fork), chr (rc==0 && cd==0), cwd
(getcwd "/" + jonly==1 + init==-2), esc (fchdir 0 +
(unreachable)/-2 dialect + saw==1 + dd==-2), prc (witness
report + in-jail child report), pvt (the three verbatim
answers + oroot + ofd + wex==6), umo (gone==-2 && gsaw==0
&& (f0==0 || det==0)). The helper emits `fail ` between
the `w25ch ` prefix and the stage name when !ok, so a
`w25ch fail pvt` line can never match a `w25ch pvt `
needle -- the census needs zero fail guards and the leg
carries zero. The `all` aggregate derives every field
from a `<stage>_ok` -- no literal ok=1. The w25rl-F2
violation shape is absent.

### (e) stage_span prov: reproduces at the lane's merge

The loader's `stage_span` comment chain carries the
w25-chroot-pivot clause: "the nine w25ch census arms +
`w25ch done` print fit inside the union ELF's existing
first-LOAD 120th page -- FEATURED union ELF re-measured on
this tree (agent.ld-linked, readelf per-segment page-span
+ 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) =
demand 163, band 3888..4051 HELD inside fence headroom
4051..4096". Re-measured by this review on
`9e1be955a` (the lane's own merge, which is the tree the
clause measured -- see F-W25CP-REV-5 for why the cut
cannot build): `cargo build -p vmm_smoke --target
x86_64-unknown-none --release --features
w22-virtio-console` with the recorded agent.ld RUSTFLAGS
yields three LOAD segments spanning 120+15+11 = 146 pages;
146 + 16 stack + 1 DDENV = 163 == the clause's demand; the
live `limit: 4051` matches the band's top. The claim is
byte-identical honest.

### (f) TRACK-U row literals

Every `:NNNNN` anchor in the row re-verified against the
carrier's own lines (:33239/:34348/:35340/:36596/:38292/
:39767/:41397/:42631/:44459/:44471/:89840/:89857/:89932/
:89942 -- all exact). The row's narrative is honest --
it correctly names the witness's -EINVAL and the parent's
legal intra-jail pivot, and `umo f0=0 det=-22`. One
literal defect: the `w4 run done` quote drops the
carrier's colon (F-W25CP-REV-3).

### (g) Merge scope + bookkeeping

`git diff 9e1be955a^1..9e1be955a` lists exactly 13 files --
the declared set (.gitignore, TRACK-U, lane doc, loader.rs
prov line, both log/cmd, lib.rs, impl pin, pack, init.c,
uart.h, linux_leg.rs). Zero kernel/src/shared/libveridian
bytes; init touched only at loader.rs. The lib.rs admits
(MODS sorted, ROWS pair-adjacent, END decl) and the
gitignore negation pair are singletons at tip.

## Findings

### F-W25CP-REV-1 (m) -- pivot-actor misattribution

Four surfaces narrate that "the still-old-rooted witness
performs the legal pivot":

- `kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs` header
  (~:43): "the still-old-rooted witness performs the
  legal pivot on the SHARED mount namespace (the
  switch_root shape)"
- same file, test comment :271: "the witness's legal pivot
  second"
- `tools/linux-guest/src/w25-chroot-init.c` :77: "'p'
  performs the legal pivot"
- `vmm_smoke/src/linux_leg.rs` :24014: "the
  still-old-rooted witness's legal pivot"

The carrier records `wit=-22`: the witness's
`pivot_root("/jail", "/jail/oldroot")` was REFUSED
-EINVAL (initramfs rootfs has no parent mount). The pivot
that succeeded is the parent's intra-jail
`pivot_root("/newroot", "/newroot/oldroot")` rc=0 -- the
pin file itself states exactly this at :296 and its own
`pvt_ok` requires `wr[0] == -22`. The narrations
contradict the file's own assertions, and worse: they
describe the witness performing the privileged swap,
which would be the escape vector -- the truth is that the
bound HELD. FIXED state pinned by
`defect_m_w25cp_rev1_pivot_actor`.

### F-W25CP-REV-2 (m) -- umo verdict misnarration

Five surfaces narrate the umount verdicts inverted:

- pin header (~:46): "flags-0 refuses -EBUSY verbatim (the
  peeled rootfs still carries devtmpfs/proc children),
  MNT_DETACH frees the whole subtree"
- `init.c` header :57-60: "flags-0 answers verbatim (EBUSY
  where the peeled tree still carries children);
  MNT_DETACH frees the subtree"
- `init.c` stage comment :611: "flags-0 verbatim refusal,
  then MNT_DETACH"
- `w25-chroot-uart.h` :44-47: "EBUSY while the peeled tree
  still carries children); MNT_DETACH frees the whole
  subtree"
- `linux_leg.rs` :24014-15: "umo the flag-0 refusal plus
  the MNT_DETACH free"

The carrier records `umo f0=0 det=-22`: flags-0 freed the
peeled jail tmpfs outright (chroot_fs_refs left zero refs;
/jail/proc was a bare mountpoint, nothing mounted -- the
"devtmpfs/proc children" never existed in the jail), and
MNT_DETACH on the already-unmounted path answered -EINVAL.
The lane doc and sidecar narrate this correctly; the
comment surfaces kept the host-probe expectation. FIXED
state pinned by `defect_m_w25cp_rev2_umo_narration`.

### F-W25CP-REV-3 (n) -- TRACK-U colon drop

The `| w25-chroot-pivot |` row quotes `w4 run done
exits=15764` -- carrier verbatim at :89857 is
`w4 run done: exits=15764`. Every other `w4 run done`
quote in the tracker carries the colon (16 sibling
quotes). FIXED state pinned by
`defect_n_w25cp_rev3_tracku_run_done_colon`.

### F-W25CP-REV-4 (n) -- sidecar copy-destination path

The lane sidecar glossary says "the persona's own bytes
copied to /jail/init". The persona copies to
`/jail/bin/init` (`ch_cp("/init","/jail/bin/init",0755)`;
`/jail/bin` is one of the skeleton mkdirs). FIXED state
pinned by `defect_n_w25cp_rev4_sidecar_jail_path`.

### F-W25CP-REV-5 (m, integrator-window union-loss) --
##    merge tip does not compile

`cargo build -p vmm_smoke --target x86_64-unknown-none
--release --features w22-virtio-console` at the review cut
`d55eb9a6b` fails: `linux_leg.rs` has 26 unclosed `if`
blocks -- the w25-fanotify merge resolution dropped the
`}` closer on every `w25fn` census arm in BOTH scan sites
(the THR-fed arm ~:17031 and the tail-flush mirror
~:22052, 13 arms each; raw brace delta 27 vs the healthy
1). `origin/feat/w25-fanotify` HEAD is brace-balanced --
the lane authored it correctly; the merge ate the
closers. Consequence: the tip cannot produce the FEATURED
union ELF, so the two newest stage_span prov clauses are
unverifiable at the cut and every subsequent guest leg is
build-blocked. Integrator-owned: reported with evidence,
not fixed here; FIXED state (each `w25fn_* += 1;` followed
by a `}` at its arm indent) pinned by
`defect_m_w25cp_rev5_w25fn_arm_braces`.

## Independence notes

This review did not reuse the impl lane's needles: the
mark line numbers, the pvt/umo field decodes, the uart nr
table (checked against the x86_64 uapi table + the
payload vmlinux's own kallsyms), the emit-after-check
audit (re-ordered as assignment-before-emit on the raw
source), the merge-scope file list, and the FEATURED
union ELF re-measure were all re-derived from the
committed tree. The kernel-side semantics (pivot_root
-EBUSY/-EINVAL bounds, chroot_fs_refs emptying the peeled
tree, MNT_DETACH -EINVAL on a non-mountpoint) were
re-checked against the mount.c paths, not the doc.

Evidence: `kernel/logs/rev-w25-chroot-pivot/` --
evidence-slices.log (carrier slices, ELF measure,
kallsyms list, gcc rebuild, merge scope), source-audit.log
(per-surface re-derivation), suite-failed-diff.txt
(paired-suite comm diff: own defect_* newly-red only).

## Corrective addendum (corr-w25-chroot-pivot)

Lane `corr-w25-chroot-pivot`, branched off
`origin/wave1/integration` tip `dc67fda86` (both merged
reviews already in its ancestry). Closure:

| id | status | closure |
|---|---|---|
| F-W25CP-REV-1 | CLOSED | All four surfaces now narrate the carrier truth: the impl pin header + the wire-order test comment (`kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs`), the persona's `'p'` protocol comment (`tools/linux-guest/src/w25-chroot-init.c`), and the leg census comment (`vmm_smoke/src/linux_leg.rs`) record the witness's own `pivot_root("/jail", "/jail/oldroot")` refused -EINVAL (initramfs rootfs has no parent mount -- the switch_root bound) and the parent's intra-jail `pivot_root("/newroot", "/newroot/oldroot")` rc=0 as the pivot that lands. |
| F-W25CP-REV-2 | CLOSED | All five surfaces now narrate the recorded `umo f0=0 det=-22`: the impl pin header, the `init.c` header + stage comment, the `uart.h` nr-166 row, and the leg census comment record flags-0 freeing the peeled jail tmpfs outright rc=0 (post-pivot `chroot_fs_refs` left zero refs) and MNT_DETACH answering -EINVAL on the already-unmounted path. |
| F-W25CP-REV-3 | CLOSED | The `| w25-chroot-pivot |` TRACK-U row now quotes `w4 run done: exits=15764` verbatim (carrier :89857), matching the 16 sibling quotes. |
| F-W25CP-REV-4 | CLOSED | The lane sidecar's ini glossary now names the real copy target `/jail/bin/init` (`ch_cp("/init","/jail/bin/init",0755)`; `/jail/bin` is one of the skeleton mkdirs). |
| F-W25CP-REV-5 | CLOSED | Verified healed at tip, not edited: `vmm_smoke/src/linux_leg.rs` carries every `w25fn_* += 1;` arm with its `}` closer at both scan sites (raw brace delta back to the healthy 1); the heal landed integrator-side via the w25-timerfd chronological-append union before this lane branched. |

Defect pins:
`defect_m_w25cp_rev1_pivot_actor`,
`defect_m_w25cp_rev2_umo_narration`,
`defect_n_w25cp_rev3_tracku_run_done_colon`,
`defect_n_w25cp_rev4_sidecar_jail_path`,
`defect_m_w25cp_rev5_w25fn_arm_braces` --
all assertions untouched (byte-identical to the merged
review); rev1/rev2/rev3/rev4 flip green by this lane's
narration fixes, rev5 reads green at both ends via the
integrator heal already on the base tip.
