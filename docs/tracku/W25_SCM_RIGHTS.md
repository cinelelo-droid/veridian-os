# Lane `w25-scm-rights` -- the first dedicated SCM_RIGHTS fd-passing e2e

## What this lane proves

The guest's Linux carrier had seen exactly one SCM_RIGHTS
hop -- the `w25-unix-socket` leg's single 1-fd cmsg inside a
stream exchange, where fd-passing was a side effect of the
socket proof, not the measured object. This lane measures the
rights machinery itself, end to end, inside a real Linux
guest under KVM (the `vmm_smoke` carrier):

- `socketpair(AF_UNIX, SOCK_DGRAM)` -- a connected datagram
  pair. Datagrams are chosen because ancillary data is
  message-scoped: every `sendmsg`/`recvmsg` pair is one
  observable verdict, never a stream-splitting artifact.
- `sendmsg` of one `SOL_SOCKET`/`SCM_RIGHTS` cmsg carrying one
  fd (a `/proc/sys/kernel/ostype` fd pre-read to offset 3,
  having consumed "Lin").
- `recvmsg` installs a *fresh descriptor* on the **same open
  file description**: `read(g)` continues the sender's offset
  and returns "ux" -- the shared-offset proof that the
  description, not a fresh `open()`, crossed the wire.
- The description outlives the sender's fd: `close(f)` then
  `read(g)` still serves the tail byte.
- One cmsg carries **two fds**: both install as distinct
  descriptions (a `/dev/null` write rc 1 vs a fresh ostype
  read "Lin" from offset 0).
- Send-side multi-cmsg: two 1-fd cmsgs in one `sendmsg` --
  the kernel coalesces them into ONE cmsg on the wire
  (`ncm=1`), both fds installed.
- `MSG_CMSG_CLOEXEC`: the installed fd carries `FD_CLOEXEC`,
  `fcntl(F_GETFD)`-verified, while the earlier plain install
  carries it not -- the flag is per-receive, not per-socket.
- The level gate: an `IPPROTO_TCP`-level rights cmsg is
  **silently dropped** -- the payload still delivers, zero
  control bytes are written, no fd installs.
- Truncation: `recvmsg` with no control buffer reports
  `MSG_CTRUNC` (0x8) verbatim in `msg_flags` while the
  payload still arrives.
- The bound: a `SOL_SOCKET` cmsg of unknown type refuses the
  whole `sendmsg` `-EINVAL` verbatim.
- Teardown: every owned descriptor closes rc 0; the leg
  ledger counts 7 sendmsg doors, 6 recvmsg doors, 6 fds
  installed; the aggregate asserts every per-stage verdict.

Every `w25sr` mark emits AFTER its own rc check, carrying the
rc verbatim; the `bnd` mark is the refusal door
(`bound_and_park`). Wire order IS the causal proof and the
pins assert it.

## Marks

`w25sr` prefix; `w25rz` is the hush prefix (printk muted +
tty echo off before the whole-line emits begin).

| mark | verdict carried |
| --- | --- |
| `ini` | pid=1 ppid=0 -- persona is /init |
| `sp` | socketpair rc + fds |
| `fdp` | ostype fd + first 3 bytes "Lin" |
| `snd` | 1-fd cmsg sendmsg rc |
| `rcv` | recvmsg rc + fresh fd g + cmsg parsed |
| `off` | read(g) "ux" -- shared offset |
| `clf` | close(f) + post-close read(g) |
| `tfd` | one cmsg, two fds, distinct descriptions |
| `nxh` | two cmsgs coalesce to one (ncm=1) |
| `cex` | MSG_CMSG_CLOEXEC -> FD_CLOEXEC (fl=1, nl=0) |
| `drp` | non-SOL_SOCKET level drop (cl=0, cmsg=0) |
| `trn` | no control buffer -> MSG_CTRUNC fl=8 |
| `bad` | unknown cmsg type -> -EINVAL |
| `cls` | 16 descriptors closed |
| `cnt` | sm=7 rm=6 rf=6 ledger |
| `all` | aggregate of every per-stage verdict (`w25sr all
  ini=1 ... cnt=1 ok=1`) |

## Files

- Persona: `tools/linux-guest/src/w25-scm-rights-init.c`
  (static `-nostdlib`, no busybox).
- Door header: `tools/linux-guest/src/w25-scm-rights-uart.h`
  over shared `tools/linux-guest/src/w25-proc-uart.h`
  (msghdr/cmsghdr ABI, CMSG geometry, syscall nrs).
- Pack: `tools/linux-guest/pack-w25-scm-rights-initramfs.sh`
  (mode 0755; gcc + verbatim `ent()` newc cpio emitter).
- Census: `vmm_smoke/src/linux_leg.rs` -- the seventeen
  `w25sr` marker scans appended chronologically at BOTH the
  THR-line arm and the tail-flush mirror, the sm/rm/rf
  ledger dec_field parses, and the `w25sr done:` census
  print after `w25uf done:`.
- Evidence:
  `kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log`
  + `.cmd.txt`.
- Sidecar: `kernel/logs/solo-integration/w25-scm-rights.cmd.txt`.
- Pins: `kernel/tests/r01a-host/src/r_w25_scm_rights.rs`.

## Scope

vmm_smoke-only: ZERO kernel/src, shared/, libveridian/, pm
bytes. The sanctioned init/ byte is the `init/src/loader.rs`
stage_span armed-cell re-aim. Lane-tip measure: FEATURED
union ELF 160 PT_LOAD (134+15+11) = demand 177, band
3888..4065, `limit: 4065`, sha256
ad5e3a2aa7f1edf8c21b4ed1395d2f8371b18826f0268cf0ae8b0ba6196fecfb.
Fused onto the integration tip over the w25-itimer union the
same ELF re-measured 162 PT_LOAD (135+16+11) = demand 179,
band 3888..4067, `limit: 4067`, sha256
4a9e7c6a8a32bca43032bf9656f93614a902934de0457ff051332e9e29e7f7be --
both clauses ride the loader's own chain.

## Gates

Host strace of the persona under `unshare -Urpf
--mount-proc` before the carrier run (uapi nr sanity);
paired base-vs-head `cargo test -p r01a-host --lib` comm
diff; `bash tools/check-abi-freeze.sh`; `cargo +nightly-2026-09-02
check -p vmm_smoke --target x86_64-unknown-none`; rustfmt on
authored files only; US-ASCII on authored files. Carrier:
`VMM_SMOKE_FEATURES=w22-virtio-console
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
host --smp 1 --memory 768 --release --timeout 3600 --run-root
/tmp/w25sr/carrier --log kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log`.
PR base `wave1/integration`.
