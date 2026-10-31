# REVIEW: w25-epoll (hostile independent review)

Lane reviewed: `feat/w25-epoll`, merged onto
`wave1/integration` at merge `83c74d96a` (parents `d0d93906c` /
`8b93c31ec`; the lane tip is 2 commits on recorded merge-base
`278cb16ad`). This review lane cut from
`origin/wave1/integration` tip `528b8c25d` -- the epoll merge
plus the w25-fifo-pipe union and its heal, so every anchor
below is verified against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log`
(sha256 `e349ee7088866ec15b240c1123c24e35d8615a5013e07f547fbe229b272dca45`,
98,011 lines -- recomputed on this tree, byte-identical to the
sidecar's `iter1_log_sha256` claim and to the carrier's own
embedded `.cmd.txt` record), invocation
`kernel/logs/solo-integration/w25-epoll.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes
and the merged source, never from the lane's own report or
pins. Each of the 19 `w25ep`/`w25mz` wire marks was re-extracted
at its own line number and traced to its emitter literal in the
committed `w25-epoll-init.c`. The persona's syscall numbers and
ABI constants were re-checked against the x86_64 syscall table
rather than trusted. The lane-local door's wrappers were
cross-read against the persona's actual calls. The 17 census
arms were audited at both uart scan sites with their
`<stage> fail` exclusions. The persona was rebuilt
byte-for-byte from the committed sources and matched the
sidecar's recorded artifact hashes (init `04822a47...`,
initramfs `4937dce9...`). The FEATURED union ELF was rebuilt
at the merge tip and at parent `d0d93906c` to attribute the
+1-page stage_span growth causally. The gcc gate claim was
re-run both ways (`-fsyntax-only` and a real `-Os` build). The
merge window `d0d93906c..83c74d96a` was enumerated
file-by-file for production bytes.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 4 notes

The substantive claim is TRUE and pinned: the first epoll
end-to-end ran inside the real Alpine guest -- an epoll
instance minted, a timerfd registered for EPOLLIN, a real
blocked `epoll_wait` released by a timer-wheel expiry
(`ela=2321` measured on CLOCK_MONOTONIC), level-triggered
re-report on an untouched ready state, silence after drain,
EPOLL_CTL_MOD rewriting the interest's cookie to 487, eventfd
double level-report + DEL silencing a plainly-readable fd, and
EPOLLET edge semantics proven both directions (partial drain
silent, new write re-fires). The census machinery honestly
recounts the raw marks at both uart scan sites. One code-level
identity defect and four record imprecisions are filed as
`defect_*` pins asserting the FIXED state (expected-red until
a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All nineteen persona marks re-extracted from the committed
carrier, each at its own line, in the order the wire produced
them, each byte-matching its committed emitter at the reviewed
sha (the stale-log class is disproven):

- `:30318` `w25mz printk-mute rc=1`, `:31234` `w25mz echo-off
  n/a`, `:32005` `w25mz mounts=0` -- the hush block
  (uncounted; echo-off records `n/a` because the persona's
  ttyS0 echo-off open was not the claimed mechanism -- the
  printk mute carried the quiet; honestly recorded).
- `:32975` `w25ep init pid=1 ppid=0` -- getpid/getppid
  fields.
- `:33857` `w25ep epc fd=3 rc=1` -- an epoll instance fd
  minted (stdio 0-2 taken; honest numbering). See F-1: the
  call that ran is `epoll_create(524288)`, not the claimed
  `epoll_create1(EPOLL_CLOEXEC)`.
- `:34738` `w25ep tfd fd=4 rc=1` -- timerfd_create returned
  fd 4.
- `:35510` `w25ep add rc=1` -- `epoll_ctl(ADD, EPOLLIN,
  data.fd=tfd)` rc==0.
- `:36281` `w25ep arm rc=1` -- `timerfd_settime` 500ms
  one-shot rc==0. See F-3: this arm's expiry is consumed in
  the emit gap; the measured wait observes a second silent
  re-arm at init.c:240.
- `:37867` `w25ep wt1 n=1 ev=1 dfd=4 ela=2321 ok=1` --
  `epoll_wait(5000)` returned one EPOLLIN carrying `data.fd=4`
  after 2321ms of CLOCK_MONOTONIC around the call. The
  sidecar's ~40x exit-trace dilation note is honest: a 500ms
  wheel arm posting at +2321ms of monotonic time is
  guest-observed reality, and `ok_wt1` demands `ela>=1` (a
  real block), never a bound.
- `:38837` `w25ep lvl n=1 ev=1 ok=1` -- the second wait with
  NO read in between re-reported the same fd: the
  level-triggered proof. See F-2: the code's bound is 250ms;
  the doc's `epoll_wait(2000)` is the evl leg's first wait
  transplanted.
- `:39994` `w25ep trd n=8 exp=1 w0=0 ok=1` -- `read(tfd)`
  returned the 8-byte u64 expiry count 1, then a bounded
  `epoll_wait(150)` reported nothing: the drained interest
  went silent (level reports track real readiness, not a
  latch).
- `:41280` `w25ep mod rc=1 n=1 dfd=487 ok=1` --
  `epoll_ctl(MOD, data=487)` rc==0, then a 400ms re-arm + wait
  returned the REWRITTEN cookie `dfd=487`: the registered
  interest's data was updated on the same fd (no re-ADD).
- `:42161` `w25ep efd fd=5 rc=1` -- `eventfd2(NONBLOCK|
  CLOEXEC)` returned fd 5.
- `:42933` `w25ep ead rc=1` -- `epoll_ctl(ADD)` the eventfd.
- `:44013` `w25ep evl n1=1 n2=1 v=1 ok=1` -- `write(efd, 1)`,
  two level re-reports (`n1=1`, `n2=1` on waits 2000/250),
  `read` returned the counter v=1.
- `:45037` `w25ep del rc=1 n=0 ok=1` -- `epoll_ctl(DEL)`, then
  `write(efd, 5)` (the fd is plainly readable), bounded
  `epoll_wait(150)` reported `n=0`: the deleted interest is
  silent. The `rc=1` in this mark's text is a hard-coded
  literal (init.c:410) -- fenced, because any `rc!=0` parks at
  `del fail` first (waived; family guarded-literal idiom).
- `:45963` `w25ep sp a=6 b=7 rc=1` -- `socketpair(AF_UNIX,
  SOCK_STREAM|NONBLOCK|CLOEXEC)` returned fds 6/7.
- `:46735` `w25ep eta rc=1` -- `epoll_ctl(ADD, EPOLLIN|
  EPOLLET)` on `sv[0]` rc==0.
- `:47836` `w25ep et1 n=1 ev=1 dfd=6 ok=1` -- `write("ab")` ->
  edge wait fires on the new transition, `dfd=6` = `sv[0]`.
- `:48872` `w25ep et2 rb=1 n=0 ok=1` -- `read` ONE byte ('a'),
  bounded `epoll_wait(200)` reported `n=0` while 'b' sits
  pending in the socket: the EPOLLET partial-drain silence --
  an edge impostor (level) would re-fire.
- `:49842` `w25ep et3 n=1 rb=2 ok=1` -- `write("c")` ->
  edge re-fires (`n=1`), drain-to-EAGAIN collected `rb=2`
  bytes ('b'+'c').
- `:52837` `w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1
  trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1
  et3=1 ok=1` -- every field derives from a recorded
  boolean; the aggregate cannot print `ok=1` with any leg
  suppressed.
- `:98003` census `[vmm_smoke] w25ep done: epc=1 ... et3=1`
  -- all 17 fields = 1, exactly once, after the w25fd block,
  before w18.
- `:98011` `exiting; teardown via SYS_PROCESS_EXIT` -- the
  file's last line.

Negative space checked: zero `w25ep <stage> fail` marks, zero
panic/Oops/BUG:/unhandled, zero `vec=0xd`; the 80 `vec=0xe`
records are all at :29334 or earlier (the pre-persona boot
window).

### Claim 2: the epoll work is real syscalls, not stubs

The lane-local door `w25-epoll-uart.h` wires real x86_64
syscall numbers -- verified against the syscall table, not
the comments:

- `socketpair` 53, `clock_gettime` 228, `epoll_wait` 232,
  `epoll_ctl` 233, `timerfd_create` 283, `timerfd_settime`
  286, `eventfd2` 290 -- all correct.
- `epoll_create1` bound to **213** -- WRONG: 213 is
  `epoll_create` (one ignored positive `size` argument);
  `epoll_create1(flags)` is 291. This is F-1: the persona's
  `w25_epoll_create1(W25_EPOLL_CLOEXEC)` dispatched
  `epoll_create(524288)` -- a real epoll instance (any
  positive size accepted, fd=3 minted, the entire downstream
  chain works), but the named syscall did not run and the
  EPOLL_CLOEXEC flag was consumed as the size hint, never
  applied (unobservable here -- pid 1 never execs -- but
  claimed on every surface).
- ABI constants correct: `EPOLLIN` 0x1, `EPOLLOUT` 0x4,
  `EPOLLET` 0x80000000, `EPOLL_CTL_ADD/DEL/MOD` 1/2/3,
  `EPOLL_CLOEXEC` 0x80000 (the right value, fed to the wrong
  syscall), `TFD_*`/`EFD_*` 0x800/0x80000, `AF_UNIX` 1,
  `SOCK_STREAM` 1, `SOCK_NONBLOCK` 0x800, `SOCK_CLOEXEC`
  0x80000, `CLOCK_MONOTONIC` 1.
- `struct w25_epoll_event` is the kernel's packed 12-byte
  shape (`u32 events @0; u64 data @4`,
  `__attribute__((packed))`) -- correct.
- Wrapper arg order verified: `epoll_ctl(epfd, op, fd, ev)`,
  `epoll_wait(epfd, evs, max, ms)`, `timerfd_settime(fd, fl,
  new, old)`, `socketpair(dom, ty, pr, sv)` -- all match the
  kernel ABIs.
- All 8 door wrappers are called by the persona; the header
  carries no lane-local dead code (unlike w25-unix-socket's
  `w25_socket`).
- The persona's `ok_*` booleans derive from recorded results
  (fd rcs, event counts/cookies/elapsed, byte counts,
  bounded-wait zeros); every abort-capable stage prints
  `<stage> fail` and parks, so a suppressed leg cannot reach
  `all`.

### Claim 3: census fields map to evidence; a suppressed leg cannot pass

- 17 counters `w25ep_epc .. w25ep_et3` declared at
  linux_leg.rs:12176-12192.
- Both uart scan sites carry the same 17 arms: the THR
  live-line site (~14846-14915,
  `uart.line(n).contains("w25ep <stage> ")`) and the
  tail-flush mirror (~18805-18873, `uart.line(uart.pending())`).
- The 10 abort-capable stages (epc/tfd/add/arm/mod/efd/ead/
  del/sp/eta) carry `&& !contains("<stage> fail")` at BOTH
  sites -- a fail mark can never count as its stage.
- The `w25ep done:` census print (line 20065) cannot
  self-match: its needle is `w25ep done: ` while the arms
  match `w25ep <stage> ` with a trailing space -- and no
  stage is named `done`.
- `init` and `all` are persona marks with no census arm: a
  lost init/all line cannot move the `w25ep done` tally
  (see F-4 for the doc's "seventeen-stage" count).
- The carrier's own sibling censuses corroborate
  independence: w25fd prints all-zeros beside w25ep's all-ones
  -- same persona, arms only moved by their own marks.

### Claim 4: the persona reproduces byte-for-byte

`pack-w25-epoll-initramfs.sh` builds `init` via gcc
`-static -nostdlib` from the committed .c/.h and writes the
newc (070701) cpio by hand (no busybox, no mkinitramfs; the
only `cpio` invocation is the `-it` listing for the record).
A clean rebuild on this box produced init sha256
`04822a473708ab72ace25cdd465c2e6ad515fb6f413a71ace3352cd4e33ddfcb`
and initramfs `4937dce9c113eb421e375918bca86b59a9a365540b2238cea63857fffd05925d`
-- byte-identical to the sidecar's recorded hashes. The
committed sources are the reviewed bytes (init.c
`423ba13a...`, uart.h `a3bbd8ca...`, pack.sh `47a96857...`).

### Claim 5: zero production bytes in the merge

`git diff --name-only d0d93906c 83c74d96a` enumerates 18
files -- the lane's persona/door/pack, census machinery in
`linux_leg.rs`, the pin file, doc, TRACK-U row, lib.rs
admits, .gitignore, sidecar + carrier logs, plus the
integrator's folded heals (re-aimed needles in
`r_audit_merge32.rs`, `r_corr_w25_fd_notify.rs`,
`r_rev_w25_fd_notify.rs`, `r_w25_fd_notify.rs`,
`r_w25_pthread.rs`, and the loader.rs `limit: 4031 -> 4032`
re-aim). ZERO kernel/src, shared/, libveridian bytes.

### Claim 6: the FEATURED stage_span demand re-derives

The w22-virtio-console-featured, agent.ld-linked release ELF
was rebuilt at the merge tip and at parent `d0d93906c`:

- merge tip: LOAD memsz 0x67000 (103p) + 0xcd90 (13p) +
  0xa958 (11p) = 127 PT_LOAD pages, demand 144 ->
  `limit: 4032`, band 3888..4032 inside fence 4096 -- matching
  the `Re-aim (w25-epoll) union` block recorded in loader.rs.
- parent: 126 PT_LOAD (102+13+11) = demand 143 -- the
  seventeen w25ep census arms + census print grew the first
  LOAD exactly +1 page, consistent with the lane's recorded
  re-aim (its own `limit: 4030 -> 4031` at the lane tip,
  whose tree predates the file-mmap union) and with the
  integrator's `4031 -> 4032` heal at merge.
- review cut 528b8c25d: the fifo-pipe union added one more
  page -> 128 PT_LOAD (104+13+11), demand 145,
  `limit: 4033`; the epoll union block remains verbatim in
  the loader comment chain.

### Claim 7: census totals vs TRACK-U row

The TRACK-U `| w25-epoll |` row quotes the `all` and `done`
lines verbatim (both re-verified against the carrier), names
"8 tests" (the impl pin file carries exactly 8 `#[test]`s),
and records its re-aim at lane-tip numbers (`4030 -> 4031`,
arm `5_238 -> 5_251`, 126 PT_LOAD/demand 143) -- true on the
lane-tip tree; the integrator's own re-aims at merge are the
documented convention, waived.

### Claim 8: sidecar invocation + record consistency

The impl sidecar's invocation
(`VMM_SMOKE_FEATURES=w22-virtio-console
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release --timeout 3600
--run-root target/w25-run`) matches the carrier `.cmd.txt`
record (`iter1_terminal_marker=observed`,
`iter1_log_sha256=e349ee70...`, `marker_misses=0`,
`exit_status=0`, `smp=1`, `memory_mib=768`, `carrier_cpu=host`).
The sidecar's BOUNDARIES block honestly discloses both the
wt1 silent re-arm and the CLOCK_MONOTONIC-bracket caveat --
the disclosure the doc's arm bullet omits (F-3). Its SECOND
PASS paired-suite record (head 10039p/712f vs base
10060p/683f -> 29 newly-red classified + 8 own green) is
arithmetic-consistent.

## Findings

### F-W25EP-REV-1 (m) -- the create door binds `epoll_create1` to nr 213 (`epoll_create`)

`tools/linux-guest/src/w25-epoll-uart.h:64` defines
`W25_SYS_epoll_create1    213`, and the door's own comment
table (:13) records "sys_epoll_create1(flags)  nr 213". On
x86_64, nr 213 is `sys_epoll_create` -- a legacy call taking
one positive `size` hint that is ignored -- while
`sys_epoll_create1(flags)` is nr 291. The persona's
`w25_epoll_create1(W25_EPOLL_CLOEXEC)` therefore invoked
`epoll_create(524288)`: a real epoll instance was minted
(fd=3, and every downstream claim -- ADD/MOD/DEL, level and
edge waits -- is genuinely proven against it), but:

1. The syscall named on every surface never ran. The claim
   propagates through the door comment (:2, :13), init.c
   (:8, :171), the pack script header (:5), the lane doc
   (:6 `epoll_create1` minting; :31 `epoll_create1/
   epoll_wait/epoll_ctl (213/232/233)`; :43
   `epoll_create1(EPOLL_CLOEXEC)`), the impl sidecar
   (:55, :127, :144 `epoll_create1 213`), the impl pin's own
   needles (`W25_SYS_epoll_create1    213` at :260,
   `w25_epoll_create1(W25_EPOLL_CLOEXEC)` at :192), and the
   TRACK-U impl row.
2. The `EPOLL_CLOEXEC` flag (0x80000, the correct constant)
   was consumed as `epoll_create`'s ignored size argument --
   its flag semantics never applied. (Unobservable on this
   wire: pid 1 never execs; but the surfaces claim it.)

The constant's nonzero value is what saved the wire:
`epoll_create` requires size>0, and 524288 qualifies. Had the
lane used `epoll_create1(0)`, nr 213 would have returned
-EINVAL and `epc fail` parked -- the defect hides precisely
because CLOEXEC's bit pattern is a valid size.

FIXED: the door binds `epoll_create1` to nr 291 (and the
impl pin's needle is re-aimed to match), so the named call
runs and the CLOEXEC flag is genuinely applied.

Pin: `defect_m_w25ep_rev1_create1_binds_nr_291`

### F-W25EP-REV-2 (n) -- the doc names `epoll_wait(2000)` for `lvl`; the code waits 250

W25_EPOLL.md:53 claims "`lvl` -- a second
`epoll_wait(2000)` with NO read in between". The committed
code at init.c:272 is `w25_epoll_wait((int)epfd, evs, 1,
250)`, and the impl sidecar's own per-mark record agrees
("a second epoll_wait(250)"). The 2000 figure is the `evl`
leg's first wait (init.c:375) transplanted. The mechanism is
unaffected -- the level re-report is real either way -- but
the documented bound is not the recorded one.

FIXED: the doc names the recorded bound (250).

Pin: `defect_n_w25ep_rev2_lvl_wait_is_250`

### F-W25EP-REV-3 (n) -- the doc's `arm` bullet omits the silent re-arm the wait measured

W25_EPOLL.md:47-48 claims the arm is "a 500ms one-shot,
adjacent to the wait so the arm itself is measured". What the
measured `wt1` wait actually observed is a SECOND, silent
`ep_arm_ms(tfd, 500)` inside the wt1 leg (init.c:240): the
marked arm's own 500ms expired in the emit gap under the
carrier's ~40x exit-trace dilation. The impl sidecar discloses
this twice ("the arm mark's own 500ms expires inside the emit
gap ... the leg re-arms a fresh one-shot adjacent to the
call"; BOUNDARIES "The wt1 arm is a silent re-arm adjacent to
the wait"), and the persona comment names it -- the doc
bullet alone asserts the marked arm is measured. (The
w25-fd-notify lane carried the same shape and its review
filed the same class.)

FIXED: the doc discloses the fresh re-arm adjacent to the
wait (or stops claiming the marked arm is measured).

Pin: `defect_n_w25ep_rev3_doc_discloses_wt1_rearm`

### F-W25EP-REV-4 (n) -- the doc's "seventeen-stage chain" lists 19 marks

W25_EPOLL.md:39 heads the wire list "The seventeen-stage
chain, one mark per stage" and then enumerates nineteen
marks: `init` + the seventeen census stages + `all`. `init`
and `all` carry no census arm (the `w25ep done` tally has no
field for them) -- a reader counting bullets gets 19, and
the chain's census coverage is the 17 counted stages between
the two uncounted bookends. The doc's own enumeration
contradicts its count.

FIXED: the doc calls it the nineteen-mark /
seventeen-census-stage chain (or otherwise scopes "stage"
to the armed set it counts).

Pin: `defect_n_w25ep_rev4_doc_counts_nineteen_marks`

### F-W25EP-REV-5 (n) -- the gcc gate record attributes warnings to the wrong command's output

The impl sidecar's gate record (line ~200) records
`gcc ... -fsyntax-only tools/linux-guest/src/w25-epoll-init.c`:
"clean -- zero errors on the touched .c (only the
pre-existing unused-helper warnings the byte-identical
shared header emits for every persona)". Re-run both ways at
the review cut: `-fsyntax-only` exits 0 emitting ZERO
warnings (gcc's -Wunused-function needs codegen), while the
real `-Os -c` build emits exactly 8 warnings, all genuinely
from the byte-identical shared `w25-proc-uart.h`
(w25_ln_hex8, w25_exit_group, w25_nanosleep, w25_wait4,
w25_execve, w25_fork, w25_dup2, w25_pipe). Unlike the
w25-unix-socket instance of this class, nothing is hidden --
no lane-local dead helper exists -- so this stays a record
imprecision: the parenthetical describes the real build's
warning set while parented to the command that emits none.

FIXED: the record bounds the warning set to the build that
produces it (or drops the parenthetical from the
syntax-only line).

Pin: `defect_n_w25ep_rev5_gate_record_bounds_warnings`

## Checked and waived

- `w25ep del rc=1` is a hard-coded literal in the emit text
  (init.c:410). Fenced: any nonzero ctl rc parks at
  `del fail` (:398) before the literal can print; `n=0` is a
  measured field beside it. Waived -- family
  guarded-literal idiom.
- `dfd=` prints `ev.data` truncated to u32 while the ABI
  field is u64 -- all exercised cookies (tfd=4, 487, sv[0]=6)
  fit u32, and the `ok` flags compare the full u64. Waived.
- `echo-off n/a` honestly records that the ttyS0 echo-off
  open was not the mechanism (printk mute carried the quiet);
  marks still clean. Waived.
- The `mod` phrasing "the entry was edited in place"
  overstates what the wire can distinguish (DEL+ADD would
  print the same dfd); the load-bearing semantic -- the
  registered interest's cookie was replaced without a second
  ADD -- is proven. Waived.
- `et`/`et2`/`et3` wait `maxevents=4` on a one-fd interest
  list -- harmless. Waived.
- The carrier lacks `w25fm`/`w25pt`/fifo census lines and the
  `w25pt done` print: the lane tip predates those unions
  (file-mmap/pthread/fifo-pipe all merged after base
  278cb16ad); mount-fs w25mf, fileio w25fp, mmap-fault w25mm,
  unix w25ux, fd-notify w25fd censuses print their unset
  idioms (all-zero / u64::MAX sentinels) -- expected for a
  persona that emits no such marks. Waived.
- The carrier `.cmd.txt`'s `features=` line names the
  runner's base set rather than echoing
  `VMM_SMOKE_FEATURES=w22-virtio-console`, and
  timestamp_start==end -- both systemic across all w25
  carriers, waived at every sibling review.
- TRACK-U's impl row records lane-tip numbers
  (`4030 -> 4031`, `5_238 -> 5_251`, 126/143) while the
  merged tree carries the integrator's re-aims
  (4032/5_259 at merge, 4033/5_260 at the cut) --
  row-truth-at-lane-tip convention, waived.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_epoll.rs` -- five
expected-red pins asserting the FIXED states above (each
re-anchors the surrounding buggy surface first, so the pin
cannot go green by deletion):

- `defect_m_w25ep_rev1_create1_binds_nr_291`
- `defect_n_w25ep_rev2_lvl_wait_is_250`
- `defect_n_w25ep_rev3_doc_discloses_wt1_rearm`
- `defect_n_w25ep_rev4_doc_counts_nineteen_marks`
- `defect_n_w25ep_rev5_gate_record_bounds_warnings`

## Corrective addendum (corr-w25-epoll)

Corrective lane `corr-w25-epoll` (PR `corr-w25-epoll: x5`,
base `wave1/integration`; branched off the fused tip
`a75b429b9`) closes all five findings; the review doc's
findings are untouched -- this addendum is append-only.

| id | status | closure |
| --- | --- | --- |
| F-W25EP-REV-1 (m) | CLOSED | `tools/linux-guest/src/w25-epoll-uart.h` binds `W25_SYS_epoll_create1` to nr 291 = `sys_epoll_create1(flags)` (the door comment table names it and carries the fix provenance); the rebuilt init ELF dispatches `mov $0x123,%eax; mov $0x80000,%edi; syscall` with zero `0xd5` (213) sites; the carrier was re-emitted on the merged tip and the corrected binary's own `w25ep epc fd=3 rc=1` is the named call dispatching (a wrong nr parks at `epc fail`); the lane doc (`(291/232/233)`), impl sidecar (`epoll_create1 291`), and impl pin needle name the bound nr. |
| F-W25EP-REV-2 (n) | CLOSED | `docs/tracku/W25_EPOLL.md`'s `lvl` bullet names the coded bound `epoll_wait(250)` (the 2000 was the evl leg's first wait transplanted); init.c and the impl sidecar's per-mark record already agreed at 250. |
| F-W25EP-REV-3 (n) | CLOSED | The `arm` bullet discloses the emit-gap expiry: the marked arm's own 500ms expires inside the ~40x exit-trace dilation before the wait runs, so the `wt1` leg re-arms a fresh silent one-shot adjacent to the call and `ela=` measures that re-arm (init.c carries exactly two `ep_arm_ms(tfd,500)` sites; the persona comment + impl sidecar BOUNDARIES already disclosed it). |
| F-W25EP-REV-4 (n) | CLOSED | The doc heads the wire list as the nineteen-mark chain -- the seventeen census-armed stages plus the uncounted `init`/`all` bookends (one mark per stage). |
| F-W25EP-REV-5 (n) | CLOSED | The impl sidecar's gcc gate record says the `-fsyntax-only` run emits zero warnings (the flag skips codegen, so `-Wunused-function` cannot fire) and bounds the 8 unused-helper warnings to the pack script's real `-Os` build -- all byte-identical shared `w25-proc-uart.h`; re-verified live on this tree. |

Defect pins: the five `defect_*` assertions in
`kernel/tests/r01a-host/src/r_rev_w25_epoll.rs` stand
unedited; the corr pin file
`kernel/tests/r01a-host/src/r_corr_w25_epoll.rs` re-derives
every closure (per-finding behavioral asserts, the
re-emitted carrier's iter1 consistency, defect-pin verbatim
audit, lane-scope delta, corr bookkeeping) -- 8 tests, all
green; the paired base-vs-head FAILED-set diff is exactly
the five defect flips (logs + sorted lists in
`kernel/logs/corr-w25-epoll/`; invocation + attribution in
`kernel/logs/solo-integration/corr-w25-epoll.cmd.txt`).
Carrier re-emitted on the merged tip:
`kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log`
(+ `.cmd.txt` iter1 fields regenerated) is the corrected
binary's own run; every surface that hashed the reviewed
emission verbatim was re-aimed, never weakened.
