# W25-MOUNT-API -- first new-mount-API (fsopen/fsconfig/
# fsmount/move_mount/open_tree) end-to-end in the guest

This lane lands the first **fs-context mount API** path in
the guest: the five-call chain linux 5.2 introduced to
replace the monolithic mount(2) -- `fsopen` mints the
filesystem context, `fsconfig` feeds parameters and creates
the superblock, `fsmount` mints the detached-mount fd,
`move_mount` attaches it, `open_tree` mints detached clones.
Every mount that has landed before used classic mount(2) --
no fsopen/fsconfig/fsmount/move_mount/open_tree mark existed
anywhere in the tree: the kernel's own new-API path was
unexercised until this persona.

A bare initramfs has no second filesystem to mount through,
so the persona drives tmpfs -- CONFIG_TMPFS=y is already in
the staged kernel's linux.fragment (no config delta). The
whole chain is verifiable by numbers only the real doors can
produce:

- `fsopen("tmpfs", FSOPEN_CLOEXEC)` returns a real
  fs_context fd; `fsopen("w25ma-nosuch", 0)` -- a name the
  kernel never registered -- is refused `-ENODEV` (or
  `-ENOENT`), the honest bound for a filesystem that
  resolves nothing.
- `fsconfig(fsfd, FSCONFIG_SET_STRING, "size", "4m", 0)`
  lands a parameter on the still-open context; a second
  `fsconfig(fsfd, FSCONFIG_CMD_CREATE)` creates the tmpfs
  superblock.
- The wrong-stage sequence errors print verbatim:
  `FSCONFIG_CMD_CREATE` on an already-created context and
  `FSCONFIG_SET_STRING` after creation both answer `-EBUSY`
  (`-EINVAL` is also recorded honestly if the kernel's
  staging differs).
- `fsmount(fsfd, FSMOUNT_CLOEXEC, 0)` mints the
  detached-mount fd; `move_mount(mfd, "", AT_FDCWD,
  "/w25ma-tgt", MOVE_MOUNT_F_EMPTY_PATH)` attaches it.
- The mount is REAL: a file written at the target reads
  back byte-exact, stat sees `st_size=2`, and `statfs`
  reports `f_type=TMPFS_MAGIC` (0x01021994) with
  `f_blocks=1024` -- the `size=4m` fsconfig landing
  verbatim (4 MiB in 4 KiB blocks; the default-half-ram
  answer would be a different number entirely).
- `open_tree(AT_FDCWD, "/", OPEN_TREE_CLOEXEC |
  OPEN_TREE_CLONE)` mints a detached clone of the rootfs
  mount (CLONE, not AT_RECURSIVE -- submounts stay out).
  The guest runs as pid-1 full-caps root in its own
  mountns so "/" clones cleanly; a scoped-down world that
  refuses (locked children under the source -- the userns
  EINVAL bound seen on the host smoke) falls back to
  cloning `/w25ma-src`, which the fixture seeded with
  `tag.txt`, and records both rc's verbatim (`rc=` the "/"
  attempt, `fb=` the fallback).
- `move_mount(trf, "", AT_FDCWD, "/w25ma-cln",
  MOVE_MOUNT_F_EMPTY_PATH)` attaches the detached clone --
  the bind-mount equivalent through the new API. The proof
  is a stat through the clone: `/w25ma-cln/init` (the
  persona's own binary, inode + size verbatim) when "/"
  cloned, else `/w25ma-cln/tag.txt` under the fallback.
- Teardown closes the minted fds FIRST -- a still-open
  fs_context/fsmount/open_tree fd pins its mount and
  `umount2` then answers `-EBUSY` (host-verified) -- then
  `umount2` both attach points rc 0, and the post-umount
  stat of `/w25ma-tgt/probe.txt` MUST go `-ENOENT` (the
  negative leg a fake attach could not produce: the name
  now resolves on the cpio rootfs where no such file ever
  existed).

The honest-bound door is `w25ma bnd rc=<errno>`: an
`-ENOSYS`/`-EPERM`/`-ENODEV` answer at a mint parks the
persona after one bound mark; the leg asserts `bnd=0` in
the census as proof every door answered.

## Stage wire (verbatim marks)

```
w25ma ini pid=1 ppid=0 clk=0
w25ma dir t=0 c=0 s=0 tg=2 ok=1
    # mkdir /w25ma-tgt /w25ma-cln /w25ma-src + tag.txt write
w25ma fso fd=<fsfd> ok=1         # fsopen("tmpfs", CLOEXEC)
w25ma fsb rc=-19 ok=1            # fsopen bogus -> -ENODEV
w25ma cfg rc=0 ok=1              # SET_STRING size=4m
w25ma cre rc=0 ok=1              # CMD_CREATE -> superblock
w25ma seq c2=-16 s2=-16 ok=1     # create-again + set-after-create
w25ma fsm fd=<mfd> ok=1          # fsmount detached fd
w25ma mov rc=0 ok=1              # move_mount -> /w25ma-tgt
w25ma rw wr=2 typ=01021994 blk=1024 sz=2 n=2 ok=1
    # write/stat/read + statfs TMPFS_MAGIC + 4m verbatim
w25ma otr rc=<rc> fb=<rc|-1> fd=<treefd> ok=1
    # open_tree CLONE; fb=-1 when "/" cloned (fb is the
    # fallback attempt, -1 = never fired)
w25ma cln rc=0 st=0 ino=<n> sz=<n> ok=1
    # move_mount clone -> /w25ma-cln + witness stat
w25ma um2 u1=0 u2=0 neg=-2 cl=0 ok=1
    # closes-first teardown + post-umount -ENOENT
w25ma cnt mounts=2 umounts=2 files=1 ok=1
w25ma all ini=1 dir=1 fso=1 fsb=1 cfg=1 cre=1 seq=1 fsm=1 \
         mov=1 rw=1 otr=1 cln=1 um2=1 cnt=1 ok=1
```

Host-side smoke (private user+mount namespace, `unshare
-Urm`) verified the whole syscall chain verbatim before the
carrier ran: fsopen real fd, bogus name -ENODEV, SET_STRING
+ CMD_CREATE rc 0, the wrong-stage -EBUSY pair, fsmount +
move_mount attach, statfs TMPFS_MAGIC + f_blocks=1024, the
write/stat/read path, open_tree("/") -EINVAL under a userns
(locked children -- the documented bound the fallback
covers) with the /w25ma-src clone succeeding, and the
close-before-umount ordering (a held mount fd answers
umount2 -EBUSY).

## Census

The leg counts every stage mark (`ini dir fso fsb cfg cre
seq fsm mov rw otr cln um2 cnt all`) plus the `bnd` refusal
door at both arm sites -- the THR-line drain and the
tail-flush mirror -- and prints the per-stage ledger as
`w25ma done: ini=1 dir=1 ... bnd=0 all=1` strictly after
the `w25nl done:` census block. The
mounts_seen/umounts_seen/files_seen ledgers ride with it:
the `w25ma cnt ` mark's `mounts=`/`umounts=`/`files=`
fields are parsed verbatim at both sites and tail the done
line.

## Evidence

`kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log`
(verbatim carrier output; the `.cmd.txt` sibling records
the invocation). Pins:
`kernel/tests/r01a-host/src/r_w25_mount_api.rs`.
