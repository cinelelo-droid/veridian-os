# W25-LANDLOCK -- first Landlock LSM self-restriction end-to-end in the guest

This lane lands the first **Landlock** path in the guest: the
unprivileged stackable LSM that lets a process confine its own
filesystem reach. `landlock_create_ruleset` (x86_64 nr 444)
mints a ruleset descriptor whose `handled_access_fs` is the
ABI-capped filesystem mask the kernel's OWN reported ABI
supports; `landlock_add_rule` (nr 445) binds a
`LANDLOCK_RULE_PATH_BENEATH` grant -- read+list+execute
beneath the packed `/llprobe` probe dir; `prctl
(PR_SET_NO_NEW_PRIVS)` then `landlock_restrict_self` (nr 446)
enforces the ruleset on the persona itself. After
enforcement, `open("/llprobe/data.txt")` reads inside the
grant while `open("/dev/null")` answers `-EACCES` verbatim --
the LSM's verdict observed raw on the wire.

Differentiated from the sibling lanes: `w25-fileio-persist`
and `w25-mount-fs` already proved file paths under the guest,
and `w25-seccomp` ran the seccomp syscall-filter door, but
the LSM self-restriction itself -- a ruleset the process
chooses for itself -- never ran. This is also the first leg
whose refusal bound must drop privileges to be honest:
`/init` rides uid 0 in the init user namespace, where
CAP_SYS_ADMIN bypasses the `no_new_privs` gate, so a root
`restrict_self` would *succeed*, never `-EPERM`. The bound
therefore rides a forked child that `setuid(65534)`s first
(drops every capability), observes `restrict_self -> -EPERM`,
and reports the errno as ONE byte on a pipe back to the
parent -- the child never touches COM1, so the wire stays
single-writer.

The guest personality is
`tools/linux-guest/src/w25-landlock-init.c` (static
`-nostdlib` init; whole-line marks on COM1 via the lane-local
`w25-landlock-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-landlock-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img` member: a Landlock
ruleset is pure in-kernel state; the image carries `/init` +
the dev nodes + `/proc` + the `/llprobe` grant dir +
`data.txt` alone.

KERNEL CONFIG DELTA (disclosed): buildroot's x86_64 defconfig
ships `# CONFIG_SECURITY_LANDLOCK is not set` -- without it
the `landlock_create_ruleset` ABI probe answers `-ENOSYS`
verbatim. The lane appends `CONFIG_SECURITY_LANDLOCK=y` to
`tools/linux-guest/linux.fragment` (lane recipe territory --
the w25-fanotify precedent: `CONFIG_FANOTIFY=y` landed the
same way against the same defconfig-absent class, itself on
the w19-rng-bind `CONFIG_HW_RANDOM` precedent). The LSM core
`CONFIG_SECURITY=y` was already on and the stock `CONFIG_LSM`
list already names `landlock` first, so the single line is
the whole delta. ZERO kernel/src bytes -- this is the guest
kernel's kconfig fragment, not VeridianOS source.

The persona is single-writer end to end: the `epm` child
reports through its pipe byte and never emits, so wire order
IS the causal order `ini < cre < rul < inv < epm < nnp < rst
< rin < rou < all`.

## Stage wire (verbatim marks)

```
w25ll ini pid=1 ppid=0
w25ll cre fd=<fd> abi=<n> ok=1
    # landlock_create_ruleset(0, 0, CREATE_RULESET_VERSION)
    # reads the kernel ABI verbatim; then create_ruleset
    # (&attr, 8, 0) mints the ruleset fd with
    # handled_access_fs = the ABI-capped mask
    # (ABI1 0x1fff / ABI2 0x3fff / ABI3 0x7fff / ABI4+ 0xffff)
w25ll rul rc=0 ok=1          # O_PATH("/llprobe") + add_rule
    # LANDLOCK_RULE_PATH_BENEATH granting
    # READ_FILE|READ_DIR|EXECUTE beneath it
w25ll inv r1=-22 r2=-22 ok=1
    # create_ruleset(&attr, 0, 0) size-0 attr -> -EINVAL AND
    # add_rule(rfd, 99, ...) unknown rule type -> -EINVAL
w25ll epm rc=-1 xst=0 ok=1
    # the setuid'd child's restrict_self answered -EPERM
    # (errno byte over the pipe); wait4 reaped xst=0
w25ll nnp rc=0 ok=1          # prctl(PR_SET_NO_NEW_PRIVS, 1)
w25ll rst rc=0 ok=1          # landlock_restrict_self(rfd, 0)
    # -- enforcement engaged
w25ll rin fd=<fd> rd=<n> ok=1
    # open("/llprobe/data.txt") + read INSIDE the grant
w25ll rou rc=-13 ok=1        # open("/dev/null") OUTSIDE the
    # grant -> -EACCES verbatim (the LSM's verdict)
w25ll all cre=1 rul=1 inv=1 epm=1 nnp=1 rst=1 rin=1 rou=1 ok=1
```

Honest bound: if the guest kernel refuses the Landlock door
(`-ENOSYS`/`-EOPNOTSUPP` at the ABI probe or the mint, or
`-EINVAL` on either), the persona prints `w25ll cre rc=<neg>
ok=0` verbatim, then `w25ll bnd rc=<neg>`, and parks -- the
lane bounds at the refusal, never a fabricated pass. On this
carrier kernel (`CONFIG_SECURITY_LANDLOCK=y`, fragment
disclosed above) the bound is unused and `bnd` stays 0.
Structural aborts print `w25ll fail <stage>` with the `fail`
token BEFORE the stage tag so a fail mark can never
substring-match a counted `w25ll <stage> ` needle.

## Syscall door (x86_64)

`prctl`=157, `setuid`=105, `landlock_create_ruleset`=444,
`landlock_add_rule`=445, `landlock_restrict_self`=446 in the
lane-local `w25-landlock-uart.h` (plus `pipe`/`fork`/`wait4`/
`open`/`read`/`write`/`close`/`ioctl`/`mount`/`pause`/
`getpid`/`getppid`/`exit_group` on the shared
`w25-proc-uart.h` -- byte-frozen by sibling rev pins,
included only). `PR_SET_NO_NEW_PRIVS`=38,
`LANDLOCK_CREATE_RULESET_VERSION`=1,
`LANDLOCK_RULE_PATH_BENEATH`=1, `O_PATH`=0o10000000;
`struct w25_ll_ruleset_attr` is 24 bytes (the size-8 mint
passes only the ABI-1 head field), `struct
w25_ll_path_beneath_attr` is 16 bytes (`allowed_access` @0,
`parent_fd` @8). EPERM=1, EACCES=13, EINVAL=22, ENOSYS=38,
EOPNOTSUPP=95.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed):
the union leg paces earlier generations' door-script bytes
onto COM1 RX during the run. This carrier's fed mark is
`w24 m fed gen=0 @exits=1` (:9589) alone -- the w25fp
generation's door script stayed staged-but-unfired this
run: its zero-fielded `w25fp done:` census records `stq=220`
staged bytes (:103409) and no `w25fp fed` mark exists in
the log. Inert for this lane -- the persona opens
`/dev/ttyS0` only for the ECHO-off ioctl and never reads
the console.

## Census

The leg counts all eleven stage markers in both the THR-line
arm and the tail-flush mirror (`w25ll <stage> ` needles with
trailing space, so `w25ll fail <stage>` lines can never alias
a stage) and prints
`w25ll done: ini= cre= rul= inv= epm= nnp= rst= rin= rou= bnd= all=`
at census time, strictly after the w25-pidfd `w25pf done:`
line. `bnd` counts the refusal mark -- 0 on a passing run, 1
iff the kernel refused the door (and then the later stage
fields are 0 too: the lane BOUND, it did not pass).

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the lane-tip tree: the
eleven `w25ll` census arms plus the `w25ll done` print grew
the first LOAD one page (122 -> 123) -- 149 PT_LOAD pages
(123+15+11) + 16 stack + DDENV = demand 166, band
`3888..4054` inside fence headroom `4054..4096`
(`init/src/loader.rs` `limit: 4053` re-aimed to `4054`;
provenance segment appended to the limit comment chain,
lane-tip agent.ld ELF sha256
`3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a`).

Evidence: `kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_landlock.rs`.
Sidecar: `kernel/logs/solo-integration/w25-landlock.cmd.txt`.
