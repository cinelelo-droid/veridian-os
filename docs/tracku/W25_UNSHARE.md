# w25-unshare -- first Linux namespace path e2e in the guest

Successor lane dispatched on `feat/w25-unshare` off
`wave1/integration` (tip `8740e6201`). Goal: exercise the
guest kernel's namespace door end to end for the first
time -- prior process paths covered fork/exec/waitpid,
ptrace, acct, rlimit, signal, posix timers, sysv sem/mq/shm,
fifo/unix sockets, but the namespace surface (unshare
x86_64 nr 272, setns nr 308, the /proc/self/ns magic links
over readlink nr 89, the CLONE_NEW* flag bits, sethostname
nr 170 + uname nr 63 for the hostname read-back) had never
been exercised. All verified against the committed
bzImage's kallsyms: `__x64_sys_unshare`,
`__x64_sys_setns`, `__x64_sys_sethostname`,
`__x64_sys_newuname`, `__x64_sys_readlink`,
`unshare_userns`, `create_user_ns`, `copy_pid_ns`,
`copy_net_ns`, `utsns_install`, `mntns_install`,
`max_user_namespaces` all present. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src + shared + libveridian bytes; init touched only
at `init/src/loader.rs` stage_span provenance.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-unshare-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-unshare-init.c` + the lane-local door
`src/w25-unshare-uart.h` (unshare nr 272, setns nr 308,
sethostname nr 170, uname nr 63, readlink nr 89, setuid
nr 105, the CLONE_NEW* bits, `struct w25_utsname`, and a
hostname read-back helper -- x86_64 has NO gethostname
syscall; nr 171 is setdomainname) over the shared
`src/w25-proc-uart.h` raw-syscall door.

Stage legs, in wire order (each emits its counted mark only
after its rc check passed; an abort emits
`w25un fail <stage>` -- the `fail` token between prefix and
stage name makes needle aliasing structurally impossible,
zero fail-exclusion guards):

- `ini` -- /init banner (pid=1 ppid=0).
- `nsp` -- the pre-unshare pin: readlink on all four
  /proc/self/ns links records the boot namespace inode
  identities verbatim (mnt:[4026531841] pid:[4026531836]
  net:[4026531840] uts:[4026531838]) AND opens O_RDONLY
  fds on mnt+uts that pin the ORIGINAL objects for the
  later rejoin.
- `uns` -- unshare(CLONE_NEWNS|CLONE_NEWUTS) rc=0.
- `dif` -- the dif proof: re-reading all four links, mnt
  resolves to a NEW inode (1841 -> 1995, dm=1) and uts to
  a NEW inode (1838 -> 1996, du=1) while pid and net name
  the ORIGINAL objects byte-identical (dp=0 dn=0) --
  exactly the two classes the flags asked for.
- `hnm` -- sethostname("w25un-ns") inside the new UTS ns:
  uname() read-back new=w25un-ns, old=(none) captured
  pre-unshare.
- `sns` -- setns rejoin through BOTH nsp-pinned fds
  (nstype NEWNS/NEWUTS): rc1=0 rc2=0, the re-read links
  name the ORIGINAL inodes again (dm=0 du=0) and the
  original hostname (none) is back -- the "parent
  unaffected" bound proven honestly in a pid-1 context:
  the original UTS object never saw the rename.
- `npd` -- a setuid-65534 child (CAP_SYS_ADMIN gone in
  init_user_ns) attempts unshare(CLONE_NEWPID) -> -EPERM
  verbatim over a pipe.
- `nnt` -- same child, unshare(CLONE_NEWNET) -> -EPERM:
  NEWNET's CAP_SYS_ADMIN gate answers identically.
- `nus` -- same child, unshare(CLONE_NEWUSER) -> 0
  verbatim: the designed-open door works unprivileged,
  the kernel's real answer recorded.
- `ncb` -- same child AFTER its userns,
  unshare(CLONE_NEWUSER|CLONE_NEWPID|CLONE_NEWNET) atomic
  -> -EPERM: an unmapped-uid context cannot create new
  pid/net namespaces. Order matters: the atomic combo
  BEFORE a standalone userns returns 0 on this kernel
  (the `unshare -Urn` container path), so the child runs
  npd -> nnt -> nus -> ncb to keep both halves honest;
  the mark's ok contract is "definite answer + the
  recorded rc", never a fabricated errno.
- `inv` -- the parent's unshare(CLONE_NEWPID|
  CLONE_PARENT): CLONE_PARENT is not an unshare flag ->
  -EINVAL, the version-invariant invalid-combo bound (the
  ~known-mask gate fires before any capability check).
- `all` -- the `w25un all` aggregate: every field derived
  from the recorded stage verdicts, never a literal; ok=1.

Single-writer COM1: the parent emits every counted mark;
the child is silent except its 32-byte pipe record. The
persona parks on pause() so the teardown census fires
while it is alive.

## The census (vmm_smoke, test domain)

Twelve counters `w25un_{ini,nsp,uns,dif,hnm,sns,npd,nnt,
nus,ncb,inv,all}` decl'd after the w25rl block in
`vmm_smoke/src/linux_leg.rs`; counted in the THR-fed uart
line arm AND the tail-flush mirror; teardown prints
`w25un done: ini= nsp= uns= dif= hnm= sns= npd= nnt= nus=
ncb= inv= all=` after the w25rl block. Field-exact: every
field == 1 on this carrier, `all=1`.

## Verdict

FIXED. Carrier
`kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log`
sha256 `eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8a
de68c00fc48cd2c` (93,730 lines; the runner's sidecar
`carrier-release.host-smp1-m768.cmd.txt` reports
`iter1_terminal_marker=observed`, `iter1_log_sha256` ==
the log's own sha256, `marker_misses=0`,
`exit_status=0`). All twelve marks verbatim in wire
order; zero `w25un fail`; zero kernel faults. The
namespace creation is proven by inode identity change on
the /proc/self/ns links (not by trust in the flag return
value); the rejoin is proven by inode identity return;
the bounds are the guest kernel's own answers.

## Pins

`kernel/tests/r01a-host/src/r_w25_unshare.rs` (9 tests):
machinery (12 counters x2 scan sites, zero fail guards,
done print), persona wiring (stage order, emit-after-check
helper, child pipe protocol, syscall nr table), the
committed carrier's verbatim marks + field values +
wire-order chain, census field-exactness, the stage_span
prov entry, lane doc + sidecar + TRACK-U + .gitignore
bookkeeping, merge-scope (zero kernel/src + shared +
libveridian bytes over merge-base).

## stage_span

FEATURED union ELF re-measured on this tree (agent.ld,
`w22-virtio-console`): 142 PT_LOAD pages (117+14+11) + 16
stack + DDENV = demand 159. The twelve arms + the done
print fit inside the first LOAD's existing 117th page --
band 3888..4047 HELD inside fence headroom 4047..4096;
provenance appended to the limit line's inert chain.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
cargo test --manifest-path <wt>/kernel/tests/r01a-host/
Cargo.toml --lib` paired base/head; `bash
tools/check-abi-freeze.sh`; `cargo build -p vmm_smoke
--target x86_64-unknown-none --release --features
w22-virtio-console`; gcc -nostdlib persona build;
deterministic pack rebuild; rustfmt own file; US-ASCII
everywhere authored. Sidecar
`kernel/logs/solo-integration/w25-unshare.cmd.txt`.
