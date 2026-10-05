# REVIEW: w25-unshare (hostile independent review)

Lane `rev-w25-unshare`, branched off
`origin/wave1/integration` at review-cut `e2f08f05c` --
which IS the impl self-union (parents `80d0f35ac`
integration / `7f38c7014` lane); the merge is the tip, so
every anchor is verified against exactly the bytes that
landed.

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-unshare-init.c` -- the
  eleven-stage -nostdlib persona (616 lines).
- `tools/linux-guest/src/w25-unshare-uart.h` -- the
  lane-local door (namespace uapi: syscall numbers +
  CLONE_NEW* bits, over the frozen shared door).
- `tools/linux-guest/pack-w25-unshare-initramfs.sh` -- the
  standalone newc cpio packer (95 lines).
- `kernel/tests/r01a-host/src/r_w25_unshare.rs` -- the
  nine impl pins.
- `docs/tracku/W25_UNSHARE.md`, the TRACK-U
  `| w25-unshare |` row, the lane sidecar
  `kernel/logs/solo-integration/w25-unshare.cmd.txt`, and
  the census arms in `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log`
  (sha256
  `eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8ade68c00fc48cd2c`,
  93,728 lines, `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`, zero `w25un fail`
  marks, clean `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT` tail).
- The `init/src/loader.rs:2804` stage_span mega-line and
  the `lib.rs` admits.

## Verdict: REVISE -- 0 critical / 0 major / 0 minor / 2 notes

Every substantive claim re-derives verbatim from the
committed carrier and source: the first Linux namespace
path end-to-end in the guest is REAL -- unshare
(CLONE_NEWNS|CLONE_NEWUTS) rc=0, the /proc/self/ns inode
diffs are exactly the two classes the flags asked (mnt
4026531841->4026531995, uts 4026531838->4026531996,
pid/net byte-identical), sethostname lands on the new UTS
("w25un-ns" read back live), setns through the nsp-pinned
fds rejoins the ORIGINAL objects with the original
hostname restored (proven by live re-parse, not stale
reuse), the unprivileged child records the kernel's real
answers (NEWPID -EPERM, NEWNET -EPERM, NEWUSER 0 -- the
designed-open door, proven real not stubbed, and the
order-sensitive post-userns triple -EPERM), and the
parent's unshare(NEWPID|CLONE_PARENT) answers -EINVAL on
the version-invariant invalid combo. Emit-after-check is
clean at ALL eleven arm sites (no unconditional mark --
the class that burned w25rl's spn). The stage_span prov
entry is verbatim-appended at the END of the mega-line's
chain and its demand-159 claim reproduces byte-identically
under this review's own FEATURED union ELF rebuild. The
merge carries zero kernel/src/shared/libveridian bytes.

Two notes: a falsified carrier line count ("93,730" on
three claims surfaces vs the true 93,728 -- the
F-W25RL-REV-5 class), and a pack-script header that names
CLONE_THREAD where the code sends CLONE_PARENT.

## Claim-by-claim re-derivation

### The mark chain is verbatim, ordered, and singleton

Every `w25un <stage>` mark sits at its own carrier line,
in the claimed wire order, each emitted exactly once:

```
:33060  w25un ini pid=1 ppid=0 ok=1
:35152  w25un nsp mnt=4026531841 pid=4026531836
        net=4026531840 uts=4026531838 ok=1
:36034  w25un uns rc=0 ok=1
:38567  w25un dif mnt=4026531995 pid=4026531836
        net=4026531840 uts=4026531996
        dm=1 dp=0 dn=0 du=1 ok=1
:39977  w25un hnm rc=0 old=(none) new=w25un-ns ok=1
:41475  w25un sns rc1=0 rc2=0 dm=0 du=0 hst=(none) ok=1
:42414  w25un npd rc=-1 ok=1
:43317  w25un nnt rc=-1 ok=1
:44199  w25un nus rc=0 ok=1
:45103  w25un ncb rc=-1 ok=1
:46028  w25un inv rc=-22 ok=1
:48253  w25un all ini=1 nsp=1 uns=1 dif=1 hnm=1 sns=1
        npd=1 nnt=1 nus=1 ncb=1 inv=1 ok=1
:93720  [vmm_smoke] w25un done: ini=1 nsp=1 uns=1 dif=1
        hnm=1 sns=1 npd=1 nnt=1 nus=1 ncb=1 inv=1 all=1
```

Each `contains("w25un <stage> ")` needle matches the log
exactly once; `w25un done:` once; `w25un fail` zero;
`w25nz ` three (the uncounted hush marks :30315/:31231/
:32002); panic/Oops/BUG:/vec=0xd all zero.

### (a) Emit-after-check: all eleven arms gated

Verified in the persona source, not just the log order:
every stage computes its `<stage>_ok` BEFORE
`un_stage_head(&ln, <stage>_ok, "<stage>")` -- ini
(pid==1 && ppid==0), nsp (4 readlinks + 2 fd pins +
gethostname all &=-folded), uns (rc==0), dif (4 re-parses
plus the dm==1 && du==1 && dp==0 && dn==0 bit check),
hnm (rc==0 && rc2==0 && streq && !streq-vs-old), sns
(setns rcs && live re-parse dm=0/du=0 && hostname streq),
npd/nnt/nus/ncb (ep_ok && krc[i] vs its bound), inv
(rc<0). The helper itself inserts `fail` between prefix
and stage when !ok, so `w25un <stage> ` can never alias
`w25un fail <stage>` -- and every failure path parks (or
has already printed the truth for the late bounds). The
`all` aggregate derives every field from a `<stage>_ok`
with zero literals -- the w25rl F-2 violation shape is
absent. Eleven `un_stage_head` call sites total; the
aggregate composes its own line (57a4f1188's claim holds).

### (b) The dif claim: bits match the recorded inode ids

nsp :35152 records the boot set verbatim (mnt
4026531841 / pid 4026531836 / net 4026531840 / uts
4026531838 -- the classic init_nsproxy inode set) AND
opens O_RDONLY fds on mnt+uts pinning the original
objects. dif :38567 re-parses all four live: mnt
1841->1995 and uts 1838->1996 NEW inodes while pid/net
stay byte-identical -- the printed dm=1 dp=0 dn=0 du=1
bits are arithmetically consistent with the printed inode
ids (`dm = ino2[0] != ino[0]` etc., computed live in
source), and dif_ok additionally requires exactly that
shape. Exactly the two classes CLONE_NEWNS|CLONE_NEWUTS
asked for.

### (c) The setns rejoin is identity, not stale re-read

sns re-associates via the nsp-pinned fds
(`w25_setns(fd_m, CLONE_NEWNS)` + `w25_setns(fd_u,
CLONE_NEWUTS)`), then re-parses /proc/self/ns/{mnt,uts}
LIVE into fresh rm/ruh buffers and gethostnames into a
re-zeroed hst_new. The ok bit requires `dm == 0 && du ==
0` -- the re-parsed inodes equal the SAVED nsp originals
-- plus `un_streq(hst_new, hst_old)` on the live
hostname. Carrier :41475 records rc1=0 rc2=0 dm=0 du=0
hst=(none). A stale-value fake is impossible here: dif
had just proven the live links held 1995/1996, so dm=0
can only come from the objects actually changing back.

### (d) NEWUSER=0 is the kernel's real answer

Cross-checked the committed guest kernel: the bzImage's
vmlinux (zlib payload at offset 16057, 33,856,000 bytes
decompressed) carries the full userns machinery in its
kallsyms -- unshare_userns, create_user_ns,
max_user_namespaces, copy_namespaces, copy_pid_ns,
copy_net_ns, the four *ns_install symbols, copy_utsname,
copy_mnt_ns, zap_pid_ns_processes, and every
__x64_sys_* door the leg uses. The causal chain rules out
a stub: npd/nnt's -EPERM prove the child's setuid(65534)
drop is real (a stub kernel wouldn't refuse), nus's 0
creates a REAL userns, and ncb's -EPERM is
order-dependent on that userns existing (the
unmapped-uid context refuses the privilege-requiring
classes inside the atomic triple) -- a no-op 0 could not
produce the order-sensitive refusal. The child ordering
(standalone NEWUSER before the triple) is load-bearing
and correct: pre-userns the triple is the `unshare -Urn`
container path; post-userns it refuses.

### (e) inv: the version-invariant invalid combo

The parent sends unshare(CLONE_NEWPID|CLONE_PARENT);
CLONE_PARENT is a real clone() flag but not an unshare
flag, so the ~known-mask gate fires -EINVAL before caps
on every kernel -- rc=-22 recorded verbatim. (The lane
correctly rejected THREAD, which is NOT a refusal under
caps on 6.x -- see F-2 for where the wrong name leaked
into prose.)

### (f) stage_span: band held, prov at END, measure reproduces

The loader mega-line carries `limit: 4047` (band
3888..4047 = 159 slots) with the `Re-aim (w25-unshare,
FEATURED re-measure)` entry verbatim-appended at the END
of the oldest-first chain. This review rebuilt the
FEATURED union ELF on the merged tip with the recorded
invocation (agent.ld-linked, `--features
w22-virtio-console`): sha256
`149fc41277f0e32c535bb040b7cd511c3ed4d415da0bf18edf639559db8e92f4`
-- BYTE-IDENTICAL to the lane's recorded ELF -- readelf
per-segment page-spans 117+14+11 = 142 PT_LOAD + 16 stack
+ 1 DDENV = demand 159. The band HELD exactly; the prov
claim is true (contrast the rlimit lane's falsified
measure, F-W25RL-REV-1).

### (g) Merge scope + pack reproduction + negative space

`git diff e2f08f05c^1..e2f08f05c -- kernel/src shared
libveridian` is empty; the lane-side merge diff touches
exactly the 13 sanctioned files (persona, uart header,
pack, linux_leg census, loader prov line, carrier pair,
sidecar, doc, lib.rs, pin file, TRACK-U, .gitignore).
init/src touched only at loader.rs. The pack script
reproduces byte-identical: init sha256
`a06437a1ce4f04d5de3d4632142e1e763c5cf34a865f2fbeada9c9f6b94f1ca2`,
cpio `225a8e61a8d453d5158be8a04fb6b868123bc11fd9bb22cd2e2077b4430175ca`.
The persona compiles clean under the recorded gcc line.
The impl's own 9 pins are green on the merged tip.

### (h) Paired diff classification (impl's own claim)

The impl sidecar's SECOND PASS records head 10697/822 vs
base@8740e6201 10718/792, 0 healed + 30 newly-red -- every
listed name is the committed-delta-window
production-scope class (corr_scope_*/zero_*/impl_scope/
lane_scope pins trip on ANY lane's own tools/linux-guest +
vmm_smoke + init bytes). Classification verified honest;
none are the lane's own pins bleeding.

## Findings

### F-W25UN-REV-1 (n) -- the carrier line count is falsified by 2

Three claims surfaces record the carrier as "93,730
lines": `docs/tracku/W25_UNSHARE.md` ("(93,730 lines;"),
the lane sidecar's carrier record ("lines: 93,730"), and
the TRACK-U `| w25-unshare |` row ("93,730 lines,"). The
committed carrier is 93,728 lines (`wc -l`; the sidecar's
own census citation is :93720 and the file ends :93728).
The count is falsified by two on every surface that
records it -- the same class as the merged precedent
F-W25RL-REV-5.

FIXED: every surface records the true 93,728.
Pin: `defect_n_w25un_rev1_carrier_line_count` -- asserts
the doc, the sidecar, and the TRACK-U row all carry
93,728 and none carries 93,730.

### F-W25UN-REV-2 (n) -- the pack header names the rejected flag

`tools/linux-guest/pack-w25-unshare-initramfs.sh`'s header
comment describes the bound as "the parent's
unshare(CLONE_NEWPID|CLONE_THREAD) invalid flag combo" --
but the code it packs sends CLONE_NEWPID|CLONE_PARENT, and
the lane's own w25-unshare-uart.h explains at length why
THREAD is NOT the version-invariant refusal (NEWPID|THREAD
can answer 0 under caps on 6.x; only the ~known-mask gate
that CLONE_PARENT exercises yields -EINVAL on every
kernel). The comment names the flag the lane itself
rejected -- a reader trusting the header would believe the
wrong bound was tested.

FIXED: the pack header names the CLONE_PARENT combo the
code sends.
Pin: `defect_n_w25un_rev2_pack_names_thread`.

## Dispositions

Both findings are lane-owned ledger/tooling nits: neither
falsifies evidence (the carrier, the ELF measure, the
pack reproduction, the kernel answers all verify true)
but both misstate facts a reader of the surfaces would
carry away. The defect_* pins assert the FIXED states and
stay expected-red until corr lands.

## Corrective addendum (corr-w25-unshare)

Lane `corr-w25-unshare`, branched off
`origin/wave1/integration` tip `6eaa8cd49` (this
review's own merge). Closure:

| id | status | closure |
|---|---|---|
| F-W25UN-REV-1 | CLOSED | All three claims surfaces now record the committed carrier's true 93,728 lines (`wc -l` re-derived): `docs/tracku/W25_UNSHARE.md`, the lane sidecar `kernel/logs/solo-integration/w25-unshare.cmd.txt` (`lines: 93,728`), and the TRACK-U `\| w25-unshare \|` row. |
| F-W25UN-REV-2 | CLOSED | `tools/linux-guest/pack-w25-unshare-initramfs.sh`'s header now names the `unshare(CLONE_NEWPID\|CLONE_PARENT)` combo the packed code sends (`w25-unshare-init.c`: `W25_CLONE_NEWPID \| W25_CLONE_PARENT`, carrier `inv rc=-22`); `w25-unshare-uart.h` already documents that THREAD is not the version-invariant refusal. |

Defect pins:
`defect_n_w25un_rev1_carrier_line_count`,
`defect_n_w25un_rev2_pack_names_thread` -- both
assertions untouched; both flip green on their own
re-derivations.
