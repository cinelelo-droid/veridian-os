# REVIEW: w25-unix-socket (hostile independent review)

Lane reviewed: `feat/w25-unix-socket`, merged onto
`wave1/integration` at merge `1751b6438` (parents `eb86f8ab9` /
`234ff9e71`; the lane tip branched off `1fa3fa2b9`, verified an
ancestor of the lane tip). This review lane cut from
`origin/wave1/integration` tip `f1f5cf8ad` -- merge
`1751b6438` plus the integrator heal commit, verified
byte-for-byte below.

Carrier:
`kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log`
(sha256 `34a477909920fef3c762c546c0c51fad24532ca06051f37aa2d558958596f4aa`,
88,143 lines -- recomputed on this tree, byte-identical to the
sidecar's `iter1_log_sha256` claim and to the carrier's own
embedded `.cmd.txt` record), invocation
`kernel/logs/solo-integration/w25-unix-socket.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes
and the merged source, never from the lane's own report or pins.
The persona was rebuilt independently from the committed
sources (gcc `-static -nostdlib` build of `w25-unix-init.c` +
the newc cpio writer) and matched the sidecar's recorded
artifact hashes byte-for-byte (init `b7c0fea0...`, initramfs
`5ea4dec7...`). The FEATURED union ELF was rebuilt on this
tree with the recorded flags to re-measure PT_LOAD pages, and
the parent tip (`eb86f8ab9`) was rebuilt the same way to
attribute the +1 page growth causally. The lane-local socket
door was audited at the ABI level, the cpio image was listed
byte-for-byte, the merge delta was enumerated file-by-file,
and the tcg A/B serials were diffed line-by-line rather than
trusting the lane's sameness claim.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 4 notes

The substantive claim is TRUE and pinned: the first AF_UNIX
end-to-end ran inside the real Alpine guest -- socketpair
creation, stream bytes byte-exact in both directions on one
pair, readiness proven through BOTH the select and poll ABIs
(empty->ready flips measured), and SCM_RIGHTS ancillary fd
passing with the strongest possible evidence: the received fd
`g` is a NEW number (`g=6` vs `f=5`) that names the SAME open
file description, proven by the shared file offset
(`read(g)` continues at "ux" where a fresh-path open would
re-read "Li"). Six record/latent findings are filed as
`defect_*` pins asserting the FIXED state (expected-red until
a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All thirteen persona marks re-extracted from the committed
carrier and each traced to its committed emitter (the
stale-log class -- a log that outlives edited emitters -- is
DISPROVEN; every mark byte-matches the code that produces it
at the reviewed sha):

- `:30318` `w25uz printk-mute rc=1` -- printk mute write rc
  (hush mark, consume-only, not census-armed).
- `:31234` `w25uz echo-off n/a` -- tty echo disable (hush).
- `:32005` `w25uz mounts=0` -- mount error bitmask (hush;
  `m_e` is an error-flag mask, the family-established idiom
  `w25mx mounts=`/`w25pz mounts=` share it -- waived).
- `:32975` `w25ux init pid=1 ppid=0` -- persona entry; both
  fields derive from getpid/getppid.
- `:33901` `w25ux sp a=3 b=4 rc=0` -- socketpair returned 0
  with fds 3/4 (stdio taken; honest numbering). All three
  fields measured; `ok_sp` additionally demands `a != b`.
- `:35024` `w25ux sel pre=0 n=1 fd=4 rdy=1` -- the select
  empty->ready flip: `pre=0` (the pre-write select returned 0
  ready), write "W25UX-A2B" on `a`, `n=1` (post-write select
  returned 1), `fd=4` (the armed fd is `b`), `rdy=1`
  (FD_ISSET true). All derived.
- `:35972` `w25ux a2b w=9 r=9 ok=1` -- `r=9` is the measured
  read length; `w=9` is a guarded literal (the `rn != 9`
  check parks `a2b fail` before the mark prints); `ok=1`
  derives from `rc == 9 && ux_bytes_eq(rbuf, "W25UX-A2B", 9)`
  -- byte-exact payload equality, not just a count.
- `:36964` `w25ux pol pre=0 n=1 ev=1` -- the poll
  empty->POLLIN flip on `a`: `pre=0`/`n=1` measured returns,
  `ev=1` is the derived `(revents & POLLIN) != 0`.
- `:37911` `w25ux b2a w=9 r=9 ok=1` -- mirror drain,
  `W25UX-B2A` byte-exact.
- `:38771` `w25ux scs rc=1 f=5` -- sendmsg accepted the
  1-byte payload plus the cmsg (`f=5` is the real fd number
  of the ostype open -- 3/4 taken by the pair).
- `:39785` `w25ux scr rc=1 g=6 cmsg=1` -- recvmsg returned the
  payload byte `rbuf[0]=='F'`; the receiver's cmsghdr parsed
  `level==SOL_SOCKET && type==SCM_RIGHTS && len>=CMSG_LEN4`,
  `g=6` was unpacked from the cmsg data, and `ok_scr` asserts
  `g != f` -- a NEW fd number, the load-bearing semantic.
- `:40887` `w25ux off pre=Lin dat=ux ok=1` -- `dat=` prints
  the buffer read through `g`: "ux" -- ostype bytes 3..5.
  The pre-read consumed "Lin" (offset 3); `read(g)` at "ux"
  proves `g` shares `f`'s open file description. `pre=Lin`
  is a literal fenced by the `ux_bytes_eq(rbuf,"Lin",3)`
  guard + `off fail` park (waived, same class as the w25mf
  ro=1 literal).
- `:42693` `w25ux all sp=1 ... off=1 ok=1` -- every field is
  the derived stage boolean; `ok=1` is a literal reachable
  only post-parks (a failed stage prints `<stage> fail` and
  parks before `all`).
- `:88135` the census line (below); `:88143` the teardown
  `exiting; teardown via SYS_PROCESS_EXIT` as the carrier's
  last line.

Wire order verified: init < sp < sel < a2b < pol < b2a < scs
< scr < off < all < census < teardown -- the same order the
TRACK-U row asserts.

### Claim 2: the socket work is real syscalls, not stubs

The lane-local door (`tools/linux-guest/src/w25-unix-uart.h`)
wires the real ABI: `W25_SYS_poll 7`, `select 23`,
`sendmsg 46`, `recvmsg 47`, `socketpair 53`; `AF_UNIX 1`,
`SOCK_STREAM 1`, `POLLIN 0x0001`, `SOL_SOCKET 1`,
`SCM_RIGHTS 1`; and `struct w25_msghdr`/`w25_cmsghdr`/
`w25_pollfd`/`w25_iovec` match the kernel ABI layouts
(name/namelen/iov/iovlen/control/controllen/flags; len/level/
type with CMSG_HDR=16, CMSG_LEN4=20, CMSG_SPACE4=24). The
persona issues the real call sequence through the door:
socketpair -> select(pre) -> write(a) -> select(post) ->
read(b) -> poll(pre) -> write(b) -> poll(post) -> read(a) ->
open(ostype) -> read(f,3) -> sendmsg(a,cmsg[f]) -> recvmsg(b)
-> read(g). The guest kernel that ran it is Alpine
`6.6.14-0-virt` (carrier `:7241`: `buildozer@build-3-19-x86_64`,
Alpine gcc 13.2.1) -- AF_UNIX, /proc, and devtmpfs all
demonstrably function in the evidence. F-W25UX-REV-6 files
the door's one latent ABI nit (select timeout typed
`timespec` where the kernel reads `timeval` -- identical
layout, wrong units for nonzero timeouts).

### Claim 3: SCM_RIGHTS passes the same open file description

The sender fills `cm->level = SOL_SOCKET`, `cm->type =
SCM_RIGHTS`, and packs `f` at `cbuf + W25_CMSG_HDR`; the
receiver parses the returned cmsghdr out of `rctl` and
unpacks `g` from the data offset. The semantics claim --
`g` names the SAME description, not a duplicate name for the
same path -- is proven by the shared offset: `f` was read 3
bytes before the send ("Lin", guarded at init.c:259);
`read(g)` yields "ux", the continuation bytes, which a
fresh-path descriptor cannot produce. The `scr` mark reads
the rctl cmsghdr without first checking `msg_r.controllen`
(waived -- fenced by the downstream `off` offset-continuation
read; a garbage g could not yield "ux").

### Claim 4: census fields map to evidence; a suppressed leg cannot pass

Eight `w25ux_*` counters sit beside the w25mm block; each
stage's arm is `contains("w25ux <stage> ") &&
!contains("<stage> fail")` at BOTH uart scan sites (the
THR-fed live-line arm and the tail-flush mirror on
`uart.pending()`), so a late mark cannot escape and a failed
stage can never count. Suppressing any stage drops that
counter AND parks the persona before `all`, so the `all`
mark can never follow a stubbed leg. The census print
(`w25ux done: sp= sel= a2b= pol= b2a= scs= scr= off=`) emits
once after the `w25mm done:` block and cannot self-match the
arms (the print uses `done:`+`sp=`, arms match `w25ux sp `
with trailing space). A suppressed stage therefore moves the
census in that field plus all downstream arms -- the census
cannot pass with a stubbed leg. Verified: all sixteen arm
sites and all sixteen fail exclusions present in
`linux_leg.rs` at this sha.

### Claim 5: the persona reproduces byte-for-byte

`tools/linux-guest/pack-w25-unix-initramfs.sh` builds `init`
with `gcc -static -nostdlib -ffreestanding -Os` from the
committed `w25-unix-init.c` + `w25-unix-uart.h` (which
includes the shared `w25-proc-uart.h`), then hand-writes a
newc cpio (`struct.pack` records) containing dev/, proc/,
init, dev/console (5:1), dev/null (1:3), dev/ttyS0 (4:64) --
no busybox, no external archiver. Rebuilt independently on
this box: init sha256 `b7c0fea0...` and initramfs sha256
`5ea4dec7...` match the sidecar's recorded values
byte-for-byte. Source shas of the committed bytes:
init.c `bec2b08d...`, door `df5b029d...`, pack `abdf74bd...`.

### Claim 6: zero production bytes in the merge

`git diff --name-only eb86f8ab9 f1f5cf8ad` (merge + heal):
every delta path is test-domain -- tools/linux-guest x3,
vmm_smoke census arms, init/src/loader.rs stage_span re-aim,
the impl pin file + lib.rs admits, docs/tracku +
docs/tracku-adjacent evidence, TRACK-U row, .gitignore
negations, kernel/logs carrier + tcg-a-b + sidecar, and the
heal's r_audit_merge24/32 re-aims. ZERO kernel/src + shared +
libveridian bytes -- verified by enumeration, not trust.

### Claim 7: the FEATURED stage_span demand re-derives

The brief-required re-derivation: on this tree, the release
build (`cargo build -p vmm_smoke --target
x86_64-unknown-none --release --features w22-virtio-console`
with the recorded agent.ld link flags) produces LOADs
memsz 0x64000 (100 pages) + 0xc700 (13) + 0xa958 (11) = 124
PT_LOAD pages; +16 stack +1 DDENV = demand 141; band
3888..4029 inside the 4096 fence. `init/src/loader.rs`
carries exactly `limit: 4029` with the recorded formula.
The causal attribution also holds: a parent-tip build at
`eb86f8ab9` measures 123 PT_LOAD pages (99+13+11) = demand
140 -> the w25ux arms grew the first LOAD exactly one page,
precisely as the loader comment records. (The doc's "+4
pages vs the w25-mount-fs tip" is filed as F-W25UX-REV-5:
the true growth vs that tip is +2.)

### Claim 8: census totals vs TRACK-U row

The `| w25-unix-socket |` END row quotes the census verbatim
(`w25ux all sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1
ok=1`; `w25ux done: sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1
off=1`), names the same-OFD proof (`g != f`, `dat=ux`), the
re-aim (`limit: 4028 -> 4029`, demand 141), the bookkeeping
set (MODS/ROWS/END lib.rs admits, .gitignore +2, tools +3),
the gate list, "8 tests" (matches `r_w25_unix_socket.rs`'s
eight `#[test]` fns), and "Verdict FIXED" -- every field
verified independently. The row's "branched off tip
`1fa3fa2b9`" claim verified: `1fa3fa2b9` is an ancestor of
lane tip `234ff9e71`.

### Claim 9: sidecar invocation + record consistency

`w25-unix-socket.cmd.txt` CARRIER section's recorded
invocation (`VMM_SMOKE_FEATURES=w22-virtio-console`,
`--cpu host --smp 1 --memory 768`, `--run-root
target/w25-run`) matches the carrier's own `.cmd.txt`
record (smp=1, memory_mib=768, carrier_cpu=host,
backend=nested-VMX-KVM-Intel, qemu command names
`target/w25-run/esp`), and both surfaces carry the carrier
sha256. GOAL EVIDENCE's per-line cites re-verified verbatim
(marks at :30318/:31234/:32005/:32975/:33901/:35024/:35972/
:36964/:37911/:38771/:39785/:40887/:42693, census :88134-
:88135, teardown :88143 -- all exact). SECOND PASS paired
arithmetic is self-consistent (head 9940p/708f vs base
9958p/682f at merge-base `1fa3fa2b9`: -18 pass delta = -26
newly-red +8 own green tests; the 26 classified names all
read as sanctioned classes -- 21 committed-delta scope pins,
4 audit loader-arm pins, 1 stage_span literal supersession).
The base choice (merge-base, not merge tip) is the impl-lane
convention -- it measures this lane's own delta cleanly and
the classification set is consistent with that scope; the
heals landed after the record. Gates: abi-freeze PASS
verbatim, FEATURED build PASS, rustfmt clean -- verified.

### Claim 10: the tcg-boot-smoke A/B is a defensible classified no-op

The head and base-eb86f8ab9 arms both recorded
`VERDICT: BOOT-FAIL` with the identical 7-marker
missing set and a byte-identical terminal 4-line stall
signature (`[uart] claimed by 19` / `U3WIRE` / `U` -- last-4
sha256 equal). The stall is base-carried chronic (it exists
on the merge parent without any lane bytes), so the lane is
not the cause; the classification matches the family's
w13-era disposition. What is NOT true is the record's
"serial.log tails identical" phrasing -- the serials differ
on 84 lines across 34 hunks; only the signature is
identical (F-W25UX-REV-4).

## Findings

### F-W25UX-REV-1 (m) -- the doc names a guest kernel that never ran this wire

`docs/tracku/W25_UNIX_SOCKET.md` line 11: "The guest kernel
(Buildroot linux 7.1.13, `CONFIG_UNIX=y`, `CONFIG_NET=y`,
`CONFIG_PROC_FS=y`, `CONFIG_DEVTMPFS=y`)". The carrier's own
`Linux version` line at :7241 proves the stock Alpine
`6.6.14-0-virt` payload booted (`buildozer@build-3-19-x86_64`,
Alpine gcc), and the lane's own sidecar CARRIER block names
the same. Buildroot 7.1.13 is the w25-mount-fs family's
carrier -- the sentence reads copied across lanes. The
.config attributes are all evidence-true (AF_UNIX, /proc,
devtmpfs demonstrably work on the wire), so the mechanism
claim survives; but the named kernel identity is wrong, and
for a kernel-behavior e2e the carrier identity is
load-bearing -- a reader would believe Buildroot 7.1.13 was
the proven platform. FIXED: the doc names the
carrier-proven kernel (or drops the Buildroot identity).
Pin: `defect_m_w25ux_rev1_doc_names_proven_guest_kernel`.

### F-W25UX-REV-2 (m) -- the gcc gate record misattributes the unused-helper set

The sidecar GATES record: "`-fsyntax-only` ... clean -- zero
warnings on the touched .c (only the pre-existing
unused-helper warnings the byte-identical shared header
emits for every persona)". Two problems, verified on this
tree: (a) the recorded `-fsyntax-only` invocation emits ZERO
warnings at all -- gcc 13 does not emit unused-function
warnings under syntax-only (they need codegen); the
parenthetical describes the real-build warning set, not what
the recorded command produced; (b) the real pack build emits
`w25_socket defined but not used` from the LANE-LOCAL
`w25-unix-uart.h:112` -- a dead helper this lane authored,
which "the byte-identical shared header" cannot emit (the
shared header is byte-identical to prior lanes and its
warning set is fixed; this warning is the lane's own). The
recorded gate evidence misattributes the warning set and
hides the lane's own dead code. FIXED: the record names the
lane-local helper, or the helper is removed (which makes the
recorded claim true). Pin:
`defect_m_w25ux_rev2_gate_record_names_own_helper`.

### F-W25UX-REV-3 (n) -- the socket door carries a dead `w25_socket` helper

`w25-unix-uart.h:112` defines `static long w25_socket(int,
int, int)` -- the plain socket(2) door. Nothing calls it:
the persona creates the pair via `w25_socketpair` (nr 53)
and passes descriptors via sendmsg/recvmsg. It is dead code
in new lane bytes and warns on every real gcc build of any
persona including this door. FIXED: the dead helper is gone.
Pin: `defect_n_w25ux_rev3_socket_door_dead_helper`.

### F-W25UX-REV-4 (n) -- the A/B record overstates the serial sameness

The sidecar's CI CLASSIFICATION claims "(paired local A/B,
serial.log tails identical)". The committed serials differ
on 84 lines across 34 hunks (head 476 lines vs base 470,
different log_sha256/log_bytes in their own `.cmd.txt`
records); the tails differ in content until the terminal
4-line stall signature, which alone is byte-identical. The
load-bearing facts (same 7-marker missing set, same
`VERDICT: BOOT-FAIL`, same claimed-mode stall, stall
present on the merge parent = base-carried) are all true --
the classification is right; the sameness claim is not.
(Adjacent terminology nit, folded in: the sidecar calls
`eb86f8ab9` "the merge-base tip" -- it is the merge's first
parent; the merge-base is `1fa3fa2b9`. The A/B methodology
-- diffing against the parent the stall would be carried
from -- is right.) FIXED: the record bounds the sameness to
the stall signature / missing-marker set. Pin:
`defect_n_w25ux_rev4_ab_record_bounds_sameness`.

### F-W25UX-REV-5 (n) -- the "+4 pages vs the w25-mount-fs tip" comparison is off by two

The doc's re-aim provenance: "the first PT_LOAD grew one
page vs the union tip before this lane's arms landed (+4
pages vs the w25-mount-fs tip)". At the mount-fs merge
(`ab34c4e5a`, and its lane tip `a2d6a852d`) the first LOAD
was 98 pages (122 PT_LOAD total, demand 139, `limit: 4027`);
at this tip it is 100 pages (124 total, demand 141, `limit:
4029`) -- +2 either way. "+4" fits only vs the tip BEFORE
mount-fs landed (120 -> 124). FIXED: the comparison number
matches the named tip. Pin:
`defect_n_w25ux_rev5_mount_fs_page_growth_is_two`.

### F-W25UX-REV-6 (n) -- `w25_select` types its timeout `timespec`, the kernel reads `timeval`

`w25-unix-uart.h:105`: `w25_select(..., struct w25_timespec
*tv)`. The shared header's `struct w25_timespec { long
tv_sec; long tv_nsec; }` is correct for nanosleep (its own
use at w25-proc-uart.h:216) -- but sys_select(2) reads a
`struct timeval` ({tv_sec, tv_usec}). Layout-identical, so
the `{0,0}` the persona passes today is fine; a successor
passing a nonzero timeout gets nsec read as usec -- a 10^3
unit trap authored into new door code. FIXED: the door
types the select timeout `struct w25_timeval`. Pin:
`defect_n_w25ux_rev6_select_timeout_timeval`.

## Checked and waived

- Stale-log class: every mark's text byte-matches its
  committed emitter at `f1f5cf8ad`; the census print order
  matches `linux_leg.rs`. Disproven.
- Fabricated-carrier class: the carrier sha256 recomputes
  identically and matches the sidecar + the embedded
  `.cmd.txt`; the persona rebuilds byte-identical to the
  recorded artifact hashes. Disproven.
- Guarded literals `w=9`, `pre=Lin`, `ok=1`: each literal is
  fenced by a preceding check + `<stage> fail` park (the
  `rn != 9` write check, the `ux_bytes_eq(rbuf,"Lin",3)`
  guard, and `all`'s reachability), so a literal can never
  misreport. Waived (same class as w25mf's `ro=1`, but here
  the fence is direct rather than via an independent
  verifier -- still honest-by-construction).
- `scr` reads the `rctl` cmsghdr before checking
  `msg_r.controllen`: a malicious kernel could shrink the
  control buffer; the received `g` is fenced by the
  downstream `off` offset-continuation read (a garbage `g`
  cannot yield "ux"). Waived.
- `w25uz mounts=` prints a mount-error bitmask under a
  count-like name: the family-established hush idiom
  (`w25mx`/`w25pz` share it verbatim), consume-only and
  never census-armed. Waived.
- `w18 nr=2 seen=1 done=0` / `nr=165 seen=1 done=1`: the w18
  census is an exit-frame sampler (samples=6 slots=1), not a
  per-call counter; the persona's several opens/mounts
  legitimately sample once. Waived.
- `timestamp_start == timestamp_end` on the carrier's
  `.cmd.txt`: the shared run harness stamps both at end --
  systemic across every carrier record in the tree
  (w25-mount-fs, w25-udp-datagram, w25-signal-delivery all
  identical pattern), not this lane's record. Waived.
- Paired-suite base = merge-base `1fa3fa2b9`, not the merge
  tip: the impl-lane convention measures the lane's own
  delta with zero foreign drift; the 26-name classification
  is consistent with that scope and the heals were
  integration fixups recorded in the merge message. Waived.
- `~4.5KB` persona size claim vs the 10,720-byte init file:
  `size` reports 4,527 dec bytes of loadable sections -- the
  claim measures text+data, not file bytes. Waived.
- `census has no `ok` field / `fd`/`ev`/`rdy` fields fold
  derived booleans into the print: the derived value IS what
  the census counts (the arm counts the mark, the mark
  already encodes the derived fields). Waived.
- "merge-base tip eb86f8ab9" terminology: folded into
  F-W25UX-REV-4's record-imprecision class.

## Defect pins

- `defect_m_w25ux_rev1_doc_names_proven_guest_kernel` --
  demands the doc stop attributing the wire to Buildroot
  7.1.13.
- `defect_m_w25ux_rev2_gate_record_names_own_helper` --
  demands the gate record name `w25_socket` (or the helper's
  removal making the recorded claim true).
- `defect_n_w25ux_rev3_socket_door_dead_helper` -- demands
  the dead `w25_socket` helper be gone.
- `defect_n_w25ux_rev4_ab_record_bounds_sameness` -- demands
  the record stop claiming identical serial.log tails.
- `defect_n_w25ux_rev5_mount_fs_page_growth_is_two` --
  demands the doc correct the +4 pages comparison.
- `defect_n_w25ux_rev6_select_timeout_timeval` -- demands
  the door type the select timeout as `struct w25_timeval`.

All six assert the FIXED state and stay expected-red until a
corr lane; each re-anchors on the surrounding surface so a
fix cannot accidentally pass by deleting the record.


## Corrective addendum (corr-w25-unix-socket)

All six findings are addressed on `corr/w25-unix-socket`
(branched off `24dd6804f`, the `wave1/integration` tip that
is this review's own merge). Finding text above is unchanged;
the rows name where each correction landed. F-REV-1/F-REV-5 are
claim-text corrections on the lane doc; F-REV-4 (plus its folded
terminology nit) is claim-text on the lane sidecar; F-REV-3 and
F-REV-6 are source corrections on the lane-local door
(`tools/linux-guest/src/w25-unix-uart.h` loses the dead
`w25_socket` helper and types the select timeout
`struct w25_timeval`; the persona's tv0 follows in
`w25-unix-init.c`); F-REV-2 closes by the record-true
direction -- with the helper removed, the recorded warning set
IS the pre-existing shared-header set (re-derived by live gcc
invocations: `-fsyntax-only` emits zero warnings and the real
`-c` build warns on no lane-local byte). No corrective carrier
re-run is owed: every fix is record-text or compile-time-only,
so the emitted wire bytes on every exercised path are unchanged
and the committed carrier stays the runtime evidence under the
frozen pins. The frozen persona-source sha256 asserts in
`persona_reproduces_from_committed_source` supersede-red at
head -- they pinned the pre-fix source bytes the defect pins
demanded changed; classified, never edited. Zero
`kernel/src`/`shared`/`init`/`libveridian` bytes and zero
`vmm_smoke` bytes.

| id | status | closure |
| --- | --- | --- |
| F-W25UX-REV-1 | CLOSED | `docs/tracku/W25_UNIX_SOCKET.md` now names the carrier-proven Alpine `6.6.14-0-virt` guest kernel (the carrier's own `Linux version` line :7241 and the sidecar CARRIER block agree); the evidence-true .config attribute list stands. Re-derived in `corr_rev1_doc_names_proven_guest_kernel` (carrier + sidecar identities re-read, doc names the proven kernel, the wrong identity verified absent). |
| F-W25UX-REV-2 | CLOSED | Record-true direction: the lane-local dead helper is removed, so the recorded "only the pre-existing unused-helper warnings the byte-identical shared header emits" set is now literally complete for the real build. Re-derived in `corr_rev2_gate_record_true_of_build` by live gcc invocations on this tree (`-fsyntax-only` emits zero warnings; the real `-c` build emits no warning sourced in `w25-unix-uart.h` -- only the pre-existing shared-header helpers warn, exactly as recorded). |
| F-W25UX-REV-3 | CLOSED | The dead `w25_socket` helper is gone from `tools/linux-guest/src/w25-unix-uart.h`, together with its now-unreferenced nr-41 define and comment line; the door keeps the five wrappers the persona uses (poll/select/socketpair/sendmsg/recvmsg) and no caller of the removed helper exists. Re-derived in `corr_rev3_dead_helper_gone`. |
| F-W25UX-REV-4 | CLOSED | The sidecar's CI classification now bounds the sameness to the terminal 4-line stall signature + the 7-marker missing set + the BOOT-FAIL verdict (the serials' 84-line/34-hunk diff is named, not hidden), and `eb86f8ab9` is named the merge's first parent -- the merge-base is `1fa3fa2b9`. Re-derived in `corr_rev4_ab_sameness_bounded` (the committed serials re-read: 476 vs 470 lines, differing content, byte-identical last-4 tails; both .cmd.txt records re-anchored on mode=claimed/BOOT-FAIL/missing-marker). |
| F-W25UX-REV-5 | CLOSED | The doc's re-aim provenance now counts the mount-fs comparison correctly: +2 pages vs the w25-mount-fs tip (98 -> 100 first-LOAD, 122 -> 124 total). Re-derived in `corr_rev5_mount_fs_page_growth_is_two` from the frozen tips -- `git show ab34c4e5a:init/src/loader.rs` records limit 4027 / 122 PT_LOAD (98+13+11) / demand 139, the live loader keeps this lane's 124 PT_LOAD (100+13+11) / demand 141 record. |
| F-W25UX-REV-6 | CLOSED | The door declares `struct w25_timeval {tv_sec, tv_usec}` and `w25_select` types its timeout with it; the persona's `tv0` is the timeval type (`tv_usec`), the call site verbatim. Layout-identical to timespec (two longs), so the {0,0} the wire recorded is unchanged -- the frozen carrier stays the runtime evidence. Re-derived in `corr_rev6_select_timeout_timeval` (the type + typed param + persona field re-read, the nsec field gone, the carrier sha256 re-verified verbatim). |

Defect pins: `defect_m_w25ux_rev1_doc_names_proven_guest_kernel`,
`defect_m_w25ux_rev2_gate_record_names_own_helper`,
`defect_n_w25ux_rev3_socket_door_dead_helper`,
`defect_n_w25ux_rev4_ab_record_bounds_sameness`,
`defect_n_w25ux_rev5_mount_fs_page_growth_is_two`, and
`defect_n_w25ux_rev6_select_timeout_timeval` assert the
corrected states; all six flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs`.
