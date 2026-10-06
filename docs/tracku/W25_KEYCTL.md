# W25-KEYCTL -- first kernel-keyring (keyctl(2)/
# add_key(2)/request_key(2)) end-to-end in the guest

This lane lands the first **kernel keyring** path in the
guest: `add_key(2)` into the session keyring, `keyctl(2)`'s
SEARCH / READ / DESCRIBE / UPDATE / LINK / UNLINK /
INVALIDATE / CLEAR verbs, and `request_key(2)`, exercised
natively by the guest kernel for its own caller. No
`add_key`/`request_key`/`keyctl` mark exists anywhere in the
tree -- the kernel's own key retention service ABI was
unexercised until this persona.

A keyring needs no setup beyond a caller: the session ring
(`KEY_SPEC_SESSION_KEYRING`) and the process ring
(`KEY_SPEC_PROCESS_KEYRING`) are both created on demand by
the first call that names them, so the persona goes straight
to the verbs. Two keys ride the wire -- `w25kc-alpha` (the
search/read/update operand) and `w25kc-beta` (the
link/unlink/invalidate operand) -- each a "user"-type key
with a distinct payload so every byte compare is
load-bearing.

The lane proves the whole contract honestly:

- `add_key("user", desc, payload, plen,
  KEY_SPEC_SESSION_KEYRING)` returns a real serial (rc>0)
  verbatim -- the session keyring springs into existence for
  this call.
- A second `add_key` of the SAME type+desc records `same=`
  -- whether the serial echoes the first add's. On this
  kernel class the resident key is updated in place and the
  SAME serial returns (update semantics, not
  dedup-by-new-serial); the `red` leg's byte-exact re-read
  of the NEW payload proves the update landed.
- `keyctl(KEYCTL_SEARCH, SESSION, "user", desc, 0)` returns
  the key's serial verbatim; a bogus description answers
  `-ENOKEY` verbatim.
- `keyctl(KEYCTL_READ, serial, buf, cap)` returns `plen`
  with the payload bytes byte-identical to what the update
  stored (cross-verified, never fabricated). The
  short-buffer probe offers `plen-1`: on this kernel class
  the call returns datalen and copies NOTHING into the
  caller's buffer (`keyctl_read_key`'s `ret > buflen` break
  before `copy_to_user`) -- `srd=` the verbatim rc, `tch=0`
  the untouched buffer, the honest bound.
- `keyctl(KEYCTL_DESCRIBE, serial, buf, cap)` returns the
  length of the kernel's own `"type;uid;gid;perm;desc"`
  string, printed verbatim in `txt=` -- the "user" type and
  the description must both ride it.
- `keyctl(KEYCTL_UPDATE, serial, payload3, len3)` returns 0;
  the re-read shows the new payload bytes byte-identical.
- `request_key("user", desc, NULL, SESSION)` finds the
  resident key and returns its serial -- no callout fired.
  The absent-desc `request_key` WITH a callout string rides
  the kernel's `/sbin/request-key` upcall path; there is no
  helper binary in this initramfs, so the honest answer is a
  negative errno (-ENOENT observed on the host smoke;
  -ENOKEY is the no-callout miss class) -- recorded
  verbatim in `absc=`.
- `keyctl(KEYCTL_LINK, serial2, KEY_SPEC_PROCESS_KEYRING)`
  creates the process keyring on demand and links the second
  serial -- rc 0. `KEYCTL_UNLINK` drops it -- rc 0; the
  repeat unlink answers an honest `-ENOENT` in `re=`.
- `keyctl(KEYCTL_INVALIDATE, serial2)` returns 0 for an own
  key (the honest -EPERM/-ENOENT refusals are accepted and
  recorded); the repeat invalidate of the now-gone serial
  answers `-ENOKEY` verbatim in `re=`.
- `keyctl(0x7777, ...)` -- an opcode past the kernel's
  option table -- answers `-EOPNOTSUPP` (observed) or the
  honest `-EINVAL`, verbatim.
- Teardown is `keyctl(KEYCTL_CLEAR, SESSION)` -- the session
  ring empties, rc verbatim; keys are not fds, so there is
  no close().

## Stage wire (verbatim marks)

```
w25kc ini pid=1 ppid=0 clk=<rc>
    # pid/ppid identity + a CLOCK_MONOTONIC read rc
w25kc adk rc=<serial> ok=1
    # add_key "user"/desc/P1 into the session ring --
    # created on demand; rc>0 IS the serial
w25kc ad2 rc=<serial> same=<0|1> ok=1
    # same type+desc again: on this kernel class the
    # resident key updates in place and SAME serial returns
w25kc sea rc=<serial> enk=-126 ok=1
    # SEARCH hits -> serial; bogus desc -> -ENOKEY verbatim
w25kc red rc=<plen2> bok=1 srd=<plen2> tch=0 ok=1
    # READ byte-exact vs the ad2 payload; the short probe
    # returns datalen and copies NOTHING (tch=0)
w25kc dsc rc=<len> txt=user;<uid>;<gid>;<perm>;w25kc-alpha ok=1
    # DESCRIBE: the kernel's own type;uid;gid;perm;desc
    # string verbatim
w25kc upd rc=0 rr=<plen3> ok=1
    # UPDATE -> 0; the re-read shows the new payload
w25kc req rc=<serial> absc=<-2|-126> ok=1
    # request_key found-desc -> serial; absent+callout ->
    # honest -ENOENT (no /sbin/request-key in the initramfs)
w25kc adb rc=<serial2> ok=1
    # second desc -> a distinct serial (the ring-op operand)
w25kc lnk rc=0 ok=1      # LINK serial2 -> PROCESS ring
w25kc unl rc=0 re=<-2> ok=1
    # UNLINK -> 0; the repeat unlink answers -ENOENT
w25kc inv rc=0 re=<-126> ok=1
    # INVALIDATE -> 0 (or honest -EPERM/-ENOENT); repeat ->
    # -ENOKEY
w25kc bad rc=<-95|-22> ok=1
    # keyctl(0x7777) -- opcode past the table, -EOPNOTSUPP
w25kc cls rc=0 ok=1      # KEYCTL_CLEAR the session ring
w25kc cnt adds=3 srch=2 reads=3 upds=1 reqs=2 ring=6 ok=1
w25kc all ini=1 adk=1 ad2=1 sea=1 red=1 dsc=1 upd=1 req=1 \
         adb=1 lnk=1 unl=1 inv=1 bad=1 cls=1 cnt=1 ok=1
```

Host syscall smoke (the plain syscalls, no namespaces)
verified every rc class verbatim before the carrier ran: the
same-serial update-in-place, the -ENOKEY bogus search, the
short-read returns-datalen-no-copy bound, the describe
string, update+re-read, the absent+callout request_key's
-ENOENT (no /sbin/request-key helper), link/unlink +
repeat-unlink -ENOENT, invalidate + repeat-invalidate
-ENOKEY, and opcode 0x7777's -EOPNOTSUPP.

## Census

The leg counts every stage mark (`ini adk ad2 sea red dsc
upd req adb lnk unl inv bad cls cnt all`) at both arm sites
-- the THR-line drain and the tail-flush mirror -- and
prints the per-stage ledger as `w25kc done: ini=1 adk=1 ...
all=1` strictly after `w25nl done:` in the census block.
The adds/searches/reads ledgers ride with it: the `w25kc
cnt ` mark's `adds=`/`srch=`/`reads=` fields are parsed
verbatim at both sites and tail the done line.

## Evidence

`kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log`
(verbatim carrier output; the `.cmd.txt` sibling records the
invocation). Pins:
`kernel/tests/r01a-host/src/r_w25_keyctl.rs`.
