# w25-chroot-pivot -- first chroot/pivot_root path e2e in the guest

Impl lane dispatched on `feat/w25-chroot-pivot` off
`wave1/integration` (tip `21dfae959`). Goal: exercise the
guest kernel's process-root switch end to end for the first
time -- the mount and namespace machinery was already proven
(w25-mount-fs rode the ext2 mount, w25-unshare diffed ns
inode identities, w25-fileio-persist wrote through), but the
chroot(2)/pivot_root(2) pair (x86_64 nrs 161/155) had never
been exercised, and neither had the read-back surface it
needs: getcwd nr 79, chdir nr 80, fchdir nr 81, mkdir nr 83,
umount nr 166 (the flags-taking door -- no
__x64_sys_umount2 symbol exists on x86_64), getdents64
nr 217. All verified against the committed bzImage's
decompressed kallsyms: `__x64_sys_chroot`,
`__x64_sys_pivot_root`, `__x64_sys_getcwd`,
`__x64_sys_chdir`, `__x64_sys_fchdir`, `__x64_sys_mkdir`,
`__x64_sys_umount`, `__x64_sys_getdents64` all present.
All work is tools + vmm_smoke-side (the leg is declared
test domain); zero kernel/src + shared + libveridian
bytes; init touched only at `init/src/loader.rs`
stage_span provenance.

Capability doors: chroot(2) requires CAP_SYS_CHROOT in the
caller-userns view, pivot_root(2) CAP_SYS_ADMIN over both
the old and new root mounts -- pid-1 in the guest carries
the full init-userns set, so both doors are open by
design; the lane's interesting bounds are the mount-shape
ones (-EBUSY self-pivot, -EINVAL rootfs-no-parent), not
capability misses.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-chroot-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-chroot-init.c` + the lane-local door
`src/w25-chroot-uart.h` (getcwd nr 79, chdir nr 80, fchdir
nr 81, mkdir nr 83, pivot_root nr 155, chroot nr 161,
umount nr 166, getdents64 nr 217, O_CREAT/O_TRUNC/
O_DIRECTORY, MNT_DETACH, `struct w25_dirent64`) over the
shared `src/w25-proc-uart.h` raw-syscall door -- the shared
header is byte-frozen, so the lane's doors live lane-local
(the w25-unshare pattern, documented in both headers).

Stage legs, in wire order (each emits its counted mark only
after its rc check passed; an abort emits
`w25ch fail <stage>` -- the `fail` token between prefix and
stage name makes needle aliasing structurally impossible,
zero fail-exclusion guards):

- `ini` -- the jail skeleton: mkdir /jail, a tmpfs mounted
  on it (so /jail is a real mount root -- pivot_root needs
  the new_root to be a mount), /jail/{bin,lib,proc,
  oldroot} inside it, the persona binary copied to
  /jail/bin/init (static -nostdlib -- a chroot of just the
  binary + a /proc mount point suffices), and the jail-only
  token file /jail/jailonly.txt.
- `set` -- park the pre-chroot door: open("/",
  O_RDONLY|O_DIRECTORY) keeps an fd rooted on the real
  rootfs; fork the WITNESS child, whose fs->root stays the
  old root for the rest of the run (that is what makes its
  later pivot legal).
- `chr` -- chroot("/jail") rc + chdir("/") rc -- both 0.
- `cwd` -- the namespace-switch proof: getcwd reads "/";
  getdents64("/") sees jailonly.txt and NOT the real
  root's "init"; open("/init") refuses -ENOENT;
  open("/jailonly.txt") answers. The jail's "/" IS the
  tmpfs root, not the initramfs.
- `esc` -- the documented escape bound: fchdir back to the
  parked fd re-roots the cwd; getcwd then answers in the
  kernel's own escape dialect -- "(unreachable)/" verbatim
  on this kernel where a mount ancestry still hangs (the
  other dialect, -ENOENT where the walk tops out, is what
  glibc's getcwd wrapper folds the marker into; the raw
  syscall hands the marker back). A RELATIVE open from the
  escaped cwd reaches real-root names. Then chdir("/")
  re-jails the cwd and chdir("..") is CLAMPED at the jail
  root -- "/init" still -ENOENT; the jail is the point.
- `prc` -- process-boundary honesty, both directions: the
  pre-chroot witness reports its root view over a pipe --
  init=1, jailonly.txt=0, the empty jail mountpoint=1
  (chroot bound THIS process only); a child forked inside
  the jail reports the jail view -- init=0,
  jailonly.txt=1, bin=1 (fs_struct shared, jail
  inherited).
- `pvt` -- the pivot verdict set, three verbatim kernel
  answers plus one real pivot: self=-16 -- the jailed
  parent's self-pivot "/" -> "/oldroot" refuses -EBUSY
  verbatim (new_root sits on the caller's own root
  mount); wit=-22 -- the still-old-rooted witness's
  pivot_root("/jail", "/jail/oldroot") refuses -EINVAL
  verbatim: the initramfs rootfs has no parent mount, so
  nothing pivots out of it -- the documented
  switch_root-on-initramfs bound, an honest refusal not
  a capability miss (a refusal is a real bound, recorded
  not retried); intra=0 -- the legal pivot: a second
  tmpfs at /newroot inside the jail, then
  pivot_root("/newroot", "/newroot/oldroot") rc=0
  because the caller's root (the jail tmpfs) HAS a
  parent; oroot=1 -- post-pivot /oldroot lists the old
  jail tree and /oldroot/jailonly.txt opens; wex=6 --
  the witness reaped carrying its recorded errno.
- `umo` -- umount("/oldroot"): the flag-0 call frees the
  peeled jail tmpfs cleanly in the guest (f0=0; the host
  ext4 probe's answer was -EBUSY -- both recorded
  verdicts); a follow-up MNT_DETACH on the already-freed
  mount answers -EINVAL verbatim; post-umount
  open("/oldroot/jailonly.txt") refuses -ENOENT.
- `all` -- the `w25ch all` aggregate: every field derived
  from the recorded stage verdicts, never a literal; ok=1.

Single-writer COM1: the parent emits every counted mark;
both children are silent -- the witness answers one-byte
commands on a dedicated cmd pipe ('g' reports its root
view, 'p' performs its own pivot attempt and replies its
verbatim rc, exit 6 = completed protocol), the jail
child writes one 24-byte report. Two
half-duplex pipes, never one bidirectional -- a reader
holding both ends of a request pipe can eat its own
go-byte. The persona parks on pause() so the teardown
census fires while it is alive.

## The census (vmm_smoke, test domain)

Nine counters `w25ch_{ini,set,chr,cwd,esc,prc,pvt,umo,all}`
decl'd after the w25sd/w25sy block in
`vmm_smoke/src/linux_leg.rs`; counted in the THR-fed uart
line arm AND the tail-flush mirror; teardown prints
`w25ch done: ini= set= chr= cwd= esc= prc= pvt= umo= all=`
after the w25sd block. Field-exact: every field == 1 on
this carrier.

## Verdict

FIXED. Carrier
`kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log`
sha256 `c1126ff47d7eb9c8150889f917e106838e7ae36cb76375b2d164739cba02ecf5` (89,942 lines; the runner's sidecar
`carrier-release.host-smp1-m768.cmd.txt` reports
`iter1_terminal_marker=observed`, `iter1_log_sha256` ==
the log's own sha256, `marker_misses=0`,
`exit_status=0`). All nine marks verbatim in wire order;
zero `w25ch fail`; zero kernel faults. The namespace
switch is proven by directory-listing polarity and open
refusal, not by trust in the chroot return value; the
escape is proven by the kernel's own getcwd answer; the
pivot is proven by post-pivot observation of the old
root; the bounds are the guest kernel's own answers
recorded verbatim.

## Pins

`kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs` (9
tests): machinery (9 counters x2 scan sites, zero fail
guards, done print), persona wiring (stage order,
emit-after-check helper, witness cmd/rep pipe protocol,
syscall nr table incl. the nr-166 umount door),
the committed carrier's verbatim marks + field values +
wire-order chain, census field-exactness, the stage_span
prov entry, lane doc + sidecar + TRACK-U + .gitignore
bookkeeping, merge-scope (zero kernel/src + shared +
libveridian bytes over merge-base).

## stage_span

FEATURED union ELF re-measured on this tree (agent.ld,
`w22-virtio-console`): demand 163 pages vs the live
band -- see `init/src/loader.rs` prov line for the
appended Re-aim entry naming the measured numbers.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
cargo test --manifest-path <wt>/kernel/tests/r01a-host/
Cargo.toml --lib` paired base/head; `bash
tools/check-abi-freeze.sh`; `cargo build -p vmm_smoke
--target x86_64-unknown-none --release --features
w22-virtio-console`; gcc -nostdlib persona build;
deterministic pack rebuild; rustfmt own file; US-ASCII
everywhere authored. Sidecar
`kernel/logs/solo-integration/w25-chroot-pivot.cmd.txt`.
