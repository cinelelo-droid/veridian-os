# W25-OPENAT2 -- first openat2(2) RESOLVE_* path-resolution end-to-end

This lane lands the first **native** exercise of the guest's
openat2(2) door as the measured object end to end. openat2
(x86_64 nr 437) is the four-argument extensible open: dirfd,
path, a user `struct open_how {flags, mode, resolve}`, and the
caller-declared struct size. Prior lanes only ever opened
paths through classic open/openat -- the resolve=0 semantics
openat2 shares; the resolve-mask variants (the whole point of
the syscall) were never the measured thing.

The `set` leg stages the fixtures on the writable rootfs:
mkdir /jail (the IN_ROOT jail), /o2real.txt carrying "O2" +
/jail/inner.txt carrying "I" (the byte contrast between a
clamped and an escaped walk), and the two-hop symlink chain
/o2l2 -> /o2l1 -> /o2real.txt. `oa2` probes nr-437 presence
with a plain resolve=0 open of the real file -- a
-ENOSYS/-EPERM refusal would post the honest bound
`w25o2 bnd rc=<neg>` and park (the buildroot linux 7.1.13
payload carries openat2, so the probe mints a real fd).
`bas` is the resolve=0 baseline: openat2 through the symlink
chain mints a real fd and reads the "O2" bytes verbatim --
the same walk classic open performs; the minted fd stays open
for the nml leg's magic-link target.

The four resolve legs each record the refusal rc **verbatim**
against a resolve=0 contrast on the same path:

- `nsl` RESOLVE_NO_SYMLINKS on /o2l2: the walk refuses the
  first symlink hop -> `-ELOOP` (-40).
- `xdv` RESOLVE_NO_XDEV on /dev/null: /dev sits on the
  devtmpfs the hush mounts -- crossing the rootfs -> devtmpfs
  mount boundary -> `-EXDEV` (-18); resolve=0 mints the fd.
- `irt` RESOLVE_IN_ROOT on the /jail dirfd: "../../inner.txt"
  tries to escape twice -- IN_ROOT clamps each `..` AT the
  jail root, so the walk lands /jail/inner.txt: a real fd and
  the "I" byte (0x49). The resolve=0 contrast escapes the
  jail for real and reads /inner.txt off the true root --
  `-ENOENT` (-2) verbatim (the file only exists inside the
  jail).
- `nml` RESOLVE_NO_MAGICLINKS on /proc/self/fd/<kfd> (the
  path string built at runtime from the still-open bas fd, so
  the fd number is never assumed): the proc-fd magic link is
  refused -> `-ELOOP` (-40); resolve=0 re-opens the kfd's
  file through the magic door.

The `inv` leg bounds the door itself: an unknown resolve bit
(0x40, outside the defined 0x3f mask) -> `-EINVAL` (-22); an
oversized open_how (usize 40 > the kernel's 24) with a
**non-zero** extension tail -> `-E2BIG` (-7) under
copy_struct_from_user's zero-tail rule (an all-zero tail
would be legal forward-compat, so the bound deliberately
dirties it). `all` aggregates; park.

The guest personality is `tools/linux-guest/src/w25-openat2-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-openat2-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-openat2-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img`: the fixtures are
the cpio's own rootfs (the w25-chroot-pivot precedent).

## Stage wire (verbatim marks)

```
w25o2 ini pid=1 ppid=0                 # /init is pid 1
w25o2 set mk=0 f1=3 w1=2 f2=3 w2=1 l1=0 l2=0 ok=1
                                       # /jail + /o2real.txt "O2" + /jail/inner.txt "I"
                                       # + /o2l2 -> /o2l1 -> /o2real.txt chain
w25o2 oa2 rc=3 ok=1                    # nr-437 presence probe: resolve=0 open mints fd
w25o2 bas fd=3 n=2 m=1 ok=1            # resolve=0 through the chain: fd + "O2" bytes
w25o2 nsl rc=-40 ok=1                  # NO_SYMLINKS on the chain -> -ELOOP
w25o2 xdv rc=-18 r0=4 ok=1             # NO_XDEV on /dev/null -> -EXDEV; resolve=0 mints
w25o2 irt jfd=4 fd=5 n=1 b=00000049 r0=-2 ok=1
                                       # IN_ROOT clamps `..` at the /jail root: the "I"
                                       # byte; resolve=0 escapes to /inner.txt -> -ENOENT
w25o2 nml rc=-40 r0=4 ok=1             # NO_MAGICLINKS on /proc/self/fd/<kfd> -> -ELOOP;
                                       # resolve=0 re-opens through the magic door
w25o2 inv r1=-22 r2=-7 ok=1            # unknown resolve bit -> -EINVAL; oversized
                                       # open_how + dirty tail -> -E2BIG
w25o2 all set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1 nml=1 inv=1 ok=1
```

Emit-after-check throughout: every counted `w25o2 <stage>`
line posts only after its own rc check. The abort-capable
stages (set/oa2/bas) print `w25o2 fail <stage>` and park on a
structural failure -- the fail token sits BEFORE the stage
tag so a fail mark can never substring-match a counted
`w25o2 <stage> ` needle. The single process makes wire order
the causal order `ini < set < oa2 < bas < nsl < xdv < irt <
nml < inv < all`.

## Syscall door (x86_64)

`mkdir`=83, `symlink`=88, `openat2`=437 in the lane-local
`w25-openat2-uart.h`; `open`/`read`/`write`/`close`/`ioctl`/
`mount`/`pause`/`getpid`/`getppid`/`exit_group` ride the
shared `w25-proc-uart.h`. The RESOLVE_* mask
(RESOLVE_NO_XDEV 0x01, RESOLVE_NO_MAGICLINKS 0x02,
RESOLVE_NO_SYMLINKS 0x04, RESOLVE_BENEATH 0x08,
RESOLVE_IN_ROOT 0x10, RESOLVE_CACHED 0x20), the open_how
three-u64 layout, the
O_CREAT/O_TRUNC/O_DIRECTORY octals, AT_FDCWD, and the
EPERM/ENOENT/E2BIG/EAGAIN/EXDEV/EINVAL/ENOSYS/ELOOP errno
constants live in the same door.

## Census

The leg counts all eleven stage markers in both the THR-line
arm and the tail-flush mirror (`w25o2 <stage> ` needles;
every needle trailing-space so `w25o2 fail <stage>` can never
alias) and prints `w25o2 done: ini= set= oa2= bas= nsl= xdv=
irt= nml= inv= bnd= all=` at census time, strictly after
`w25pf done:` (chronological append). `bnd` is the
-ENOSYS/-EPERM honest-bound counter -- 0 on a passing run.

Hush disclosure: the persona's printk-mute/echo-off/mount
chatter rides the UNCOUNTED `w25oz` prefix -- those lines can
garble under pre-mute byte loss but can never form a
`w25o2 <stage> ` needle.

Staged-feed disclosure (the F-W25FP-REV-3 precedent): this
union carrier also carries sibling lanes' staged scripts onto
the guest's COM1 RX. Inert by construction: the persona opens
/dev/ttyS0 only for the ECHO-off ioctl and never reads the
console, so the staged bytes sit unread to teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on this tree: the eleven
`w25o2` census arms plus the `w25o2 done` print grew the
union ELF's first PT_LOAD one page (122 -> 123) -- 149
PT_LOAD pages (123+15+11) + 16 stack + DDENV = demand 166,
band `3888..4054` inside fence headroom `4054..4096`
(`init/src/loader.rs` `limit: 4053` -> `4054` re-aimed;
agent.ld ELF sha256
`88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12`).
The measure is provenance-recorded verbatim in the loader's
comment chain. The superseded `limit: 4053` armed-literal
asserts in sibling pins (r_w25_pidfd x1, r_w25_timerfd x3)
are the sanctioned superseded-literal expected-reds.

Evidence: `kernel/logs/w25-openat2/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_openat2.rs`.
Sidecar: `kernel/logs/solo-integration/w25-openat2.cmd.txt`.
