# W25-SENDFILE -- first sendfile(2) zero-copy transfer
# path end-to-end in the guest: file->pipe AND
# file->socketpair legs (8192 bytes each through the
# kernel's own copy path, byte-exact drains), the offset
# in/out semantics (*offset advanced 100->2100 while the
# fd position stayed 0), the NULL-offset file-position
# advance (pos 0->8192), EOF-short partial-transfer
# accounting (req 8192 at pos 6144 -> rc 2048, pos 8192),
# the NONBLOCK-full -EAGAIN refusal on a ring at capacity
# (65536), and the refusal taxonomy (-ESPIPE non-seekable
# in_fd with &offset, -EINVAL x3 shapes incl. the same
# in_fd with NULL offset and a negative *offset and an
# O_APPEND out_fd, -EPIPE closed peer under SIG_IGN,
# -EBADF unopened in_fd, -EFAULT unmapped offset ptr)

This lane lands the first **sendfile(2) surface as the
measured object** in the guest: sendfile(40) had zero
authored call sites and zero measured coverage anywhere
in the tree before this lane -- though NOT zero runtime
calls: three earlier committed carrier logs record
busybox-internal nr=40 calls inside the pack-swapped
initramfses (`w24-hvc0-input` :87838 + live `hits=4`,
`w25-file-mmap` :655138, `w25-fileio-persist` :616888 --
all `ip=0x483a03`, the busybox applet's sendfile-to-stdout
bulk-copy signature, never a counted mark, never
measured). The zero-copy transfer path (the kernel's own
kernel-buffer copy between fds), both its in/out offset
semantics and its NULL-offset file-position advance, its
partial-transfer accounting, and its refusal taxonomy
were never measured.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs (no
busybox), the whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-sendfile-uart.h` door header (lseek 8 /
rt_sigaction 13 / sendfile 40 / socketpair 53 / pipe2
293; O_CREAT 0100 / O_TRUNC 01000 / O_APPEND 02000 /
O_CLOEXEC 0x00080000; SEEK_SET 0 / SEEK_CUR 1; AF_UNIX 1 /
SOCK_STREAM 1 / SOCK_NONBLOCK 0x00000800; SIGPIPE 13 /
SIG_IGN 1ul; the errno magnitudes EBADF 9 / EAGAIN 11 /
EFAULT 14 / EINVAL 22 / ESPIPE 29 / EPIPE 32) -- every
verdict host-probed on 6.8.0-1061-aws under sudo unshare
BEFORE the guest run: file->pipe NULL-offset transfers
8192 and advance the fd position to 8192; file->pipe
&offset 100 returns 2000, advances *offset to 2100 and
leaves the fd position at 0; file->socket transfers 8192;
a pipe as in_fd refuses -EINVAL under a NULL offset but
-ESPIPE under &offset (the ESPIPE check is
offset-gated); a socket as in_fd answers -EINVAL /
-ESPIPE on the same gate; a sendfile into a socket whose
peer closed answers -EPIPE ONLY after SIGPIPE is ignored
via rt_sigaction(13) (act[4] array, sigsetsize 8); a
NONBLOCK pipe at ring capacity 65536 answers -EAGAIN;
*offset=-5 answers -EINVAL; an O_APPEND out_fd answers
-EINVAL; an unopened in_fd answers -EBADF; an unmapped
offset pointer answers -EFAULT; EOF-short at pos 6144
requests 8192 -> rc 2048 (pos -> 8192 NULL-offset, or
*offset -> 8192 with the fd position untouched under
&offset); an NB socket asked for 300000 returns 262144
partial.

The lane proves the whole contract honestly:

- **The mount + fixture legs.** `ini` records pid=1
  ppid=0 (the persona IS /init). `pw` polls /dev/vda1 up
  to 200 tries. `mnt` mounts the ext2 payload on /tmp.
  `mkf` writes the 8192-byte pattern file
  (`pat[i] = (i*131 + (i>>8)) & 0xff`) under /tmp, then
  opens sfd=3 O_RDONLY (the sendfile source) and dfd=4
  O_WRONLY (the byte-checking side). `pip` opens the
  pipe2 NONBLOCK|CLOEXEC pair r=5/w=6 and the
  AF_UNIX SOCK_STREAM|SOCK_NONBLOCK socketpair s0=7/s1=8.
- **The file->pipe zero-copy leg.** `sfp` sendfile(pfd[1],
  sfd, NULL, 8192) -> rc=8192. `drn` drains pfd[0] and
  byte-compares all 8192 bytes against the pattern --
  the transfer went through the kernel, not userspace.
  `adv` lseek(sfd, SEEK_CUR) reads pos=8192 -- the
  NULL-offset door advanced the fd's file position.
- **The offset in/out semantics.** `off` sendfile(pfd[1],
  sfd, &offv, 2000) with offv=100 -> rc=2000, offv=2100
  (the call wrote back start+count), pos=0 (the fd's own
  position untouched), and the drain's 2000 bytes equal
  the pattern from offset 100.
- **The file->socket leg.** `sfs` sendfile(sv[0], sfd,
  NULL, 8192) -> rc=8192 (second file-position leg, pos
  continuing from 8192 by NULL-offset semantics is not
  re-asserted here -- lseek coverage is the adv/prt
  stages' job); `rcv` drains sv[1] byte-exact 8192.
- **Partial-transfer accounting.** `prt` lseek(sfd, 6144)
  then sendfile(pfd[1], sfd, NULL, 8192) -> rc=2048
  (short, honest), pos -> 8192, drain 2048 bytes equal
  the pattern's tail from 6144.
- **The refusal taxonomy.** `eag` fills the NONBLOCK
  pipe to ring capacity (fill=65536) then sendfile ->
  -EAGAIN; drain confirms 65536 bytes pending. `esp`
  sendfile(dfd, pfd[0], &offv, 64) -- a pipe as in_fd
  with &offset -> -ESPIPE. `eiv` three -EINVAL shapes:
  (a) the same pipe in_fd but NULL offset -> -EINVAL
  (the ESPIPE check is offset-gated), (b) &offv=-5 ->
  -EINVAL, (c) O_APPEND out_fd -> -EINVAL. `epi` sets
  SIGPIPE to SIG_IGN via rt_sigaction, then sendfile
  into a socketpair whose peer is closed -> -EPIPE.
  `ebd` in_fd=42 -> -EBADF. `eft` offset pointer
  0xdeadb000 -> -EFAULT.
- **The ledger + aggregate.** `cnt` prints the transfer
  ledger `sf=12 sg=4 rf=8` (12 sendfile calls: 4
  byte-moving goods sfp/off/sfs/prt, 8 refusals
  eag/esp/eiv x3/epi/ebd/eft); `all` emits all 19 stage
  verdicts + ok=1.

Emit discipline: every counted `w25snd <stage>` mark
emits only after its own rc check; aborts emit
`w25snd fail <stage>` (the `fail` token sits between the
prefix and the stage name so a fail line cannot alias a
counted mark); the `w25snz` hush preamble is uncounted;
single COM1 writer, no fork.

VERDICT FIXED on real KVM (carrier
`kernel/logs/w25-sendfile/carrier-release.
host-smp1-m768.log`, sha256
9f2d65163b82ce4b29a6fb8b012588f7bd65ddcaf483f53281553f48d92bb723,
122,180 lines, iteration 1 terminal_marker=observed,
marker_misses=0):

  [guest] w25snd all pw=1 mnt=1 mkf=1 pip=1 sfp=1 drn=1
    adv=1 off=1 sfs=1 rcv=1 prt=1 eag=1 esp=1 eiv=1
    epi=1 ebd=1 eft=1 ok=1
  [vmm_smoke] w25snd done: ini=1 pw=1 mnt=1 mkf=1 pip=1
    sfp=1 drn=1 adv=1 off=1 sfs=1 rcv=1 prt=1 eag=1
    esp=1 eiv=1 epi=1 ebd=1 eft=1 cnt=1 all=1 sf=12
    sg=4 rf=8

see the carrier sidecar for the verbatim wire
(`kernel/logs/w25-sendfile/carrier-release.
host-smp1-m768.log`) and the solo-integration sidecar
`kernel/logs/solo-integration/w25-sendfile.cmd.txt` for
the invocation chain, the host-probe tail, and the gate
tails.
