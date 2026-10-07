# w25-perf-event -- perf_event_open(2) end-to-end in the guest

Lane `w25-perf-event` proves the perf_event_open(2) door --
syscall nr 298, the kernel's per-task/CPU counter-minting
syscall -- end-to-end inside the guest's own Linux kernel
under the VeridianOS KVM carrier for the first time.
TRACK-U checked: nr 298 was never called by any persona in
the corpus (perf counters were never the measured object;
`par=` is the guest kernel's perf_event_paranoid sysctl
read verbatim off the /proc the persona mounted).

Dispatch note: the dispatched brief file
`/home/ubuntu/brief_w25_perf_event.txt` is unreadable on
this box (absent); per convention the dispatch message
itself is the authoritative spec and this contract was
reconstructed from the dispatch + merged sibling
conventions (docs/tracku/W25_*.md + the TRACK-U rows).

## Persona

`tools/linux-guest/src/w25-perf-event-init.c` -- one static
binary (-static -nostdlib -ffreestanding -fno-stack-protector
-fno-pie -no-pie -Os) packed as a standalone initramfs by
`tools/linux-guest/pack-w25-perf-event-initramfs.sh` (newc
cpio, dev/console + dev/ttyS0 + dev/null + dev/zero nodes,
/init at root, no busybox). Lane-local door header
`tools/linux-guest/src/w25-perf-event-uart.h` over the
shared `w25-proc-uart.h` + `w25-pt-uart.h`. Single COM1
writer: every mark prints `w25pe <stage> <fields> ok=N`
only AFTER its own rc check carries the rc verbatim; any
abort prints `w25pe fail <stage>` and parks. The `w25xz`
prefix is the uncounted hush channel (printk-mute /
echo-off / mounts) -- those lines are never counted.

The kernel side is real on both ends: the guest's
sys_perf_event_open walks kernel/events/core.c's
perf_ioctl / perf_read paths on a pid-1 root task, whose
CAP_SYS_ADMIN bypasses perf_event_paranoid on host and
guest alike (host probe at paranoid=4, guest par=2 --
parity is honest).

## The chain (22 counted marks, wire order)

- `ini` -- identity: pid=1 ppid=0 (the persona IS /init)
  + `par=` verbatim from /proc/sys/kernel/perf_event_paranoid
  (2 in this guest image).
- `szl` / `szb` -- the attr.size taxonomy: size 8 under
  PERF_ATTR_SIZE_VER0(64) and size 4224 over PAGE_SIZE both
  land -E2BIG (rc=-7). Honest-mechanics headline: the man
  page's EINVAL claim is not what kernel/events/core.c's
  err_size path answers on a real kernel -- the host probe
  measured -E2BIG on 6.8.0-1061-aws and the guest agrees.
- `typ` -- attr.type 0xdeadbeef misses the PMU idr -> -ENOENT.
- `flg` -- flags outside PERF_FLAG_ALL -> -EINVAL.
- `pcc` -- pid=-1 with cpu=-1 (the per-cpu form requires a
  nonnegative cpu) -> -EINVAL.
- `cpb` -- cpu 1024 beyond the map -> -EINVAL.
- `gfb` / `gnp` -- group_fd 9999 (bad descriptor) and group_fd
  on a live /dev/null descriptor both -> -EBADF.
- `swn` -- PERF_TYPE_SOFTWARE with config 0xdeadbeef off the
  swevent table -> -ENOENT (same door unknown-type takes).
- `opn` -- the real open: PERF_TYPE_SOFTWARE +
  PERF_COUNT_SW_CPU_CLOCK, pid 0 self-monitoring, disabled=1
  + PERF_FORMAT_TOTAL_TIME_ENABLED|RUNNING|ID -> fd=3.
- `idr` -- PERF_EVENT_IOC_ID answers the event's nonzero id.
- `ioc` -- command word 0x2460 outside the perf ioctl table
  -> -ENOTTY. The stage ships this one ioctl only (the cnt
  ledger's ioc=5 counts IDR + this word + ENABLE + DISABLE +
  RESET); the host probe's extra ioctl on a bad descriptor
  (iocg rc=-9) is probe-only and never shipped in the persona.
- `cex` -- a PERF_FLAG_FD_CLOEXEC open -> F_GETFD reads
  FD_CLOEXEC back (cx=1).
- `ena` -- PERF_EVENT_IOC_ENABLE + a busy window + the 32-byte
  {value,time_enabled,time_running,id} read: v1=1015661 ns
  > 0 -- the guest's scheduler really counted cpu clock for
  the persona's own task.
- `dis` -- PERF_EVENT_IOC_DISABLE freezes the counter: two
  reads across a second busy window identical (fz=1).
- `rst` -- PERF_EVENT_IOC_RESET zeroes the count (zv=0).
- `grp` -- a PERF_FORMAT_GROUP|PERF_FORMAT_ID leader + one
  child opened on it: the leader's read returns the group
  image {nr, {value,id} x nr} = 40 bytes, nr=2 (gl=1 gc=1).
- `mmp` -- mmap(9 pages = 1 metadata + 8 data) on the
  counter fd: metadata page version=0, data_offset=4096,
  data_size=32768 (8 pages of ring), munmap clean.
- `cls` -- last close -> 0.
- `cnt` -- the persona's own call ledger: pe=13
  perf_event_open calls (szl szb typ flg pcc cpb gfb gnp swn
  opn cex + grp leader/child), ioc=5 ioctls
  (IDR + bogus + ENABLE + DISABLE + RESET), rd=5 reads
  (ena v1 + dis pair + rst zv + grp image).
- `all` -- every per-stage verdict aggregated: `w25pe all
  ini=1 ... cls=1 ok=1`.

## Census

`vmm_smoke/src/linux_leg.rs` -- 25 fn-scoped `static
AtomicU64` counters (22 stages + pe/ioc/rd ledgers), the
THR-line arm and the tail-flush mirror each scanning the
22 needles unguarded (every needle carries a trailing
space so `w25pe fail <stage>` can never alias a counted
mark -- fail marks don't exist on a passing run). The
`w25pe done:` print lands strictly after `w25mc done:` in
source order. The `w25pe_dec_field` helper parses the
ledger fields off the cnt mark verbatim.

Stack-margin note (carrier run 1): the counters were first
wired as `let mut` locals in run(); the merged tip's
deepest virtio-console chain (SplitQueue::pop_avail,
probestack-guarded ~1934-byte frame) already sat ~192B
inside the agent's 16-page stack provision, and the +320B
frame delta pushed its stack probe one page under the
0x7ffffffe0000 floor -- thread-7 userfault cr2
0x7ffffffdff80, guest boot froze at exits=4712, no marks.
Fn-scoped statics keep identical count semantics at zero
frame cost; run 2 shipped all marks + the census.

## Evidence

- `kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log`
  -- 101,964 lines, sha256
  d2dce679038f7dc767a9470b075ca6aba883732c0982beb9cd0792d13983c754,
  iter1_terminal_marker=observed, marker_misses=0,
  exit_status=0, zero panic/BUG/Oops. All 22 marks ok=1 in
  wire order :33064..:56742; census `w25pe done:` :101956;
  teardown via SYS_PROCESS_EXIT :101964.
- `kernel/logs/w25-perf-event/host-probe.log` -- the
  verbatim host probe on 6.8.0-1061-aws at paranoid=4
  (CAP_SYS_ADMIN): every verdict the guest re-derived,
  including the -E2BIG size-door correction, the -ENOTTY
  bogus ioctl, the frozen-window DISABLE identity, the
  RESET zero, the 40-byte GROUP|ID image, and the mmap
  metadata page. Hardware/tracpoint doors opened as root
  context -- disclosed, not counted (a vPMU present under
  the carrier is not a uapi guarantee).
- `kernel/logs/solo-integration/w25-perf-event.cmd.txt` --
  sidecar (TIMESTAMP/RUNNER/BASE/BRANCH/PR/VERDICT/GOAL
  EVIDENCE/GATES/PAIRED ATTRIBUTION).
- Paired suite tails `kernel/logs/w25-perf-event/
  paired-suite-{base,head}.log` + `failed-{base,head}.txt`
  + `headonly-comm.txt`.

## Loader band

`init/src/loader.rs` stage_span `limit:` re-aimed
3888..4088 -> 3888..4091 on this lane's FEATURED union ELF
re-measure (agent.ld-linked, `--features w22-virtio-console`,
readelf per-PT_LOAD ceil page-span + 16 stack + DDENV):
185 PT_LOAD pages (157+17+11) = demand 202, sha256
4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c
-- band 3888..4091 inside fence headroom 4091..4096
(healed under corr-w25-perf-event F-7: the lane's original
record over-measured by one page -- under elf_load_pages'
per-segment arithmetic the byte-identical ELF measures 185
(157+17+11) = demand 202, the second LOAD's +320B staying
inside its existing 17-page span while the first LOAD grew
155 -> 157; armed 4091 sits one slot above the true minimum
4090, still inside the fence, safe direction).

## Pins + bookkeeping

`kernel/tests/r01a-host/src/r_w25_perf_event.rs` (8 tests):
machinery_intact_at_tip (statics decls + unguarded arms x2
+ census print order + ledger parses), guest_init_wired
(persona marks + 13 door call sites + header defines +
pack), carrier_log_perf_event_proof (all 22 marks verbatim
+ field-exact asserts + wire order), census_honest (done
fields == measured + singleton raw counts),
stage_span_reaimed, docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping.
`lib.rs` x3 (sorted MODS + sorted ROWS + END decl append +
lane comment). TRACK-U +1 END row `| w25-perf-event |`.
`.gitignore` +2 negations
`!kernel/logs/w25-perf-event/**/*.{log,txt}`.

Scope: ZERO kernel/src/shared/libveridian/init committed
bytes except the loader.rs comment clause; vmm_smoke is
declared test domain. PR base `wave1/integration`; do NOT
merge.
