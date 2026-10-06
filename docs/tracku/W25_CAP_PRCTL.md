# W25-CAP-PRCTL -- first POSIX-capabilities + prctl(2)
# (capget/capset/prctl) end-to-end in the guest

This lane lands the first **per-task capability and process-
control** path in the guest: `capget`, `capset`, and `prctl`
exercised natively by the guest kernel for its own caller.
The guest already proves the process-lifecycle surface --
fork/wait4/pipe by w25-process-lifecycle, names by comm
pins in earlier waves -- but no capget/capset/prctl mark
existed anywhere in the tree: the capability mask read, the
capset round-trip, the bounding-set read, the comm-name
read-back, and the dumpable mutation were all unexercised
until this persona. w25-acct's kid had already exercised
the comm-set door (`PR_SET_NAME "w25ackid"`, kernel-verified
in its acct_v3 record) and w25-landlock + w25-seccomp ran
`PR_SET_NO_NEW_PRIVS` -- the `PR_GET_NAME` read-back was
the novel comm door here.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-cap-prctl-uart.h` door header
(syscalls 125/126/157, the version-3 `w25cp_cap_hdr` /
`w25cp_cap_data` pair on datap[2], the prctl option numbers,
the CAP_CHOWN / CAP_SYS_BOOT / CAP_LAST_CAP constants, the
EPERM/ESRCH/EINVAL/ENOSYS constants).

The lane proves the whole contract honestly:

- `capget({_LINUX_CAPABILITY_VERSION_3, pid 1}, datap[2])`
  returns rc 0 with the live effective/permitted mask words
  printed verbatim (`e=`/`p=`/`e2=`/`p2=`) and `chw=1`
  reporting CAP_CHOWN present in effective AND permitted --
  decoded from the returned masks alone, never presumed.
- `capset(V3, self, the identical triples)` returns rc 0 --
  a round-trip write with no privilege mutation -- and a
  fresh capget verifies all six words byte-identical
  (`eq=1`). A foreign-pid capset is -EPERM by ABI, so the
  round-trip names self.
- Honest bounds verbatim: a bogus capget version magic earns
  `-EINVAL` while the kernel still writes
  _LINUX_CAPABILITY_VERSION_3 back into hdr.version on the
  way out (`vr=20080522` printed verbatim); a nonexistent
  pid earns `-ESRCH`; `prctl(PR_CAPBSET_READ, CAP_SYS_BOOT)`
  answers 0 or 1 verbatim (`rc=` recorded either way --
  never presumed); `PR_CAPBSET_READ` on cap 64 earns
  `-EINVAL`; `prctl(0x7777)` earns `-EINVAL`.
- `prctl(PR_SET_NAME, "w25cpname")` rc 0 then
  `prctl(PR_GET_NAME, buf)` rc 0 with the observed bytes
  printed verbatim (`txt=w25cpname`) and a byte-identical
  10-byte compare including the NUL (`eq=1`) -- the write
  is kernel-confirmed, not assumed.
- The one mutation: `prctl(PR_SET_DUMPABLE, 0)` rc 0 then
  `PR_GET_DUMPABLE` reads back `v=0`; the `cls` teardown leg
  restores dumpable to 1 and verifies `v=1` -- the task
  attributes end as they were found.
- `w25cp bnd` is the honest bound door: any -ENOSYS/-EPERM
  refusal emits the rc verbatim and parks -- a zero on the
  census line is the refusal door never having fired, not a
  skipped stage.

Every counted mark emits AFTER its own rc check carrying the
rc verbatim -- `w25cp <stage> ... ok=<0|1>` with a trailing
space, census arms in `vmm_smoke/src/linux_leg.rs` scanning
the stage needles at both the THR-line site and the
tail-flush mirror. The `[vmm_smoke] w25cp done:` census
line counts all fourteen stage marks plus the refusal-door
counter and the `cg`/`cs`/`pc` per-door call ledgers parsed
from the persona's own `cnt` mark (4 capget doors -- get,
set-verify, inv, esr -- 1 capset, 9 prctl).

Wire order is the causal proof:

    ini < get < set < inv < esr < snm < gnm < brd < bin < dmp < bad < cls < cnt < all

`ini` = persona identity (pid 1); `get`/`set` = the mask
read + round-trip; `inv`/`esr`/`bin`/`bad` = the honest
errnos; `snm`/`gnm` = the comm set + read-back; `brd` = the
bounding-set read; `dmp`/`cls` = the dumpable mutation +
restore teardown; `cnt` = the call ledger; `all` = the
aggregate.

The run's verbatim tail (carrier log):

    [guest] veridian-ldd guest: w25cp all ini=1 get=1 set=1 inv=1 esr=1 snm=1 gnm=1 brd=1 bin=1 dmp=1 bad=1 cls=1 cnt=1 ok=1
    [vmm_smoke] w25cp done: ini=1 get=1 set=1 inv=1 esr=1 snm=1 gnm=1 brd=1 bin=1 dmp=1 bad=1 bnd=0 cls=1 cnt=1 all=1 cg=4 cs=1 pc=9

Evidence: `kernel/logs/w25-cap-prctl/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-cap-prctl.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_cap_prctl.rs`.
stage_span: branched at `d588a472d` with `limit: 4060`
armed on demand 172; lane-tip FEATURED union ELF re-measure
(agent.ld-linked, readelf per-segment ceil(filesz/4096)
page-span + 16 stack + DDENV, `--features
w22-virtio-console`) gave 156 PT_LOAD pages (130+15+11) =
demand 173 (the fifteen w25cp census arms + the cg/cs/pc
ledger parses + `w25cp done` print grew the first LOAD one
page, 129 -> 130) -- `limit: 4060 -> 4061`, lane-tip ELF
sha256 `6a87e0310ae564266615effc8c5bcc4392ae26c67cd4728358
519d7627107f29`. Origin then advanced to `289eb8c21`
(w25-mount-api + rev-w25-process-vm + integrator heal);
fused by union (END-append surfaces theirs-then-mine) and
re-measured on the merged tree: the w25cp arms unioned on
top of w25ma's grew the first LOAD one more page (130 ->
131) -- 157 PT_LOAD pages (131+15+11) = demand 174, band
3888..4062 inside fence headroom 4062..4096; `limit: 4061
-> 4062`, merged-tip ELF sha256
`c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5
afbd0b`. The mega-line carries both clauses chronologically.
