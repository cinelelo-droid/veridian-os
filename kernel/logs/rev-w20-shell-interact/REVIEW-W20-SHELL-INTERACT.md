# REVIEW: w20-shell-interact (hostile independent review)

Lane: `rev-w20-shell-interact` (branch `rev/w20-shell-interact`)
Subject: `feat/w20-shell-interact`, PR #277, merged at `94ccdf77c`
into `wave1/integration` (first parent `a8da8c34c`).
Docs under review: `docs/tracku/W20_SHELL_INTERACT.md`, the
`| w20-shell-interact |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w20-shell-interact.cmd.txt`, pin file
`kernel/tests/r01a-host/src/r_w20_shell_interact.rs`, and the
`vmm_smoke`/`init` diff (loader `stage_span` 4001->4002 re-aim,
CMDLINE ` rngprobe` drop, w20 census/uwr/feed machinery).
Canonical log under review:
`kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log`
(sha256 `b13921ed6b47bc6635410c052ef2d1dd53884249d4c848c86c6a2bff338ff5d5`,
101,499 lines -- both re-derived verbatim from the committed file).
Cross-check log: `kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`
(the rngprobe stall window the impl cites).
Scope: read-only on production files and lane files; every claim
re-derived independently from source and committed artifacts.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 3 notes

The milestone claim itself is SOUND and re-derives in full. The
named bound -- console-open gap -- is real and correctly placed:
the guest booted pid1 as `comm=0x6873` ("sh", genuine guest-memory
decode), the 16550 at 0x3f8 passed autoconfig and carried all
guest output through `pfprobe continued` (line 56187), and then
every open-path signature is absent: zero traced non-THR register
writes after exit 5568, `armed=0` (IER.RDAI never latched -- a
measured model-state field, not a tracer inference), `scq=0
script=0/52` (the whole 52-byte staged script undrained), and zero
`[guest]` lines after `pfprobe continued` anywhere in the
45k-line tail. Interrupt-class, wait-class, and register-file
defects are each ruled out by committed census fields. The
stage_span re-aim (demand 114 = 97 PT_LOAD + 16 domain stack +
1 DDENV) re-derives byte-exact on a carrier-flagged build, and
the rngprobe drop is honest about the mechanism (~2k carrier
lines per guest line verified against the w19 log).

The defects are narration-grade, not bound-grade. Two minor:
(F1) the uwr "every non-THR write" coverage claim overstates the
tracer -- the code gates `off != 0` and caps at 48, so DLAB-steered
DLL writes and any post-cap traffic are invisible, and "zero UART
register activity of any kind"/"zero port writes" are literally
false (post-5568 THR emission continued via pfprobe markers); the
bound survives only because `armed=0` is latched model state.
(F2) `/dev/kmsg` silence is inverted -- under `loglevel=3` a
plain-text devkmsg write lands at the default message level (4)
and is never console-emitted, so the "sharpest single datum"
actually discriminates nothing; /dev/console + /dev/ttyS0 silence
is the real discriminator. Three notes: (F3) the doc cites
uncommitted runs verbatim ("run 3" exits 6397/6480 vs committed
6398/6482; "run 2" rngprobe window claim contradicted by the w19
committed log's pfprobe arrival at ~82% of the same window);
(F4) the sidecar's "+7 gained on merged HEAD" list carries two
self-purity pins that are green at merged-tip state (literal tip
gained set is +5; +7 is branch-head-accurate only); (F5) a
citation-precision cluster (`v=0xe ... cpl=3` attributed to line
45498 which reads `vec=0xe` without cpl; "zero post-boot THR
emission" where pfprobe markers are post-boot THR bytes; "all
1713 printk bytes" where ~200 are raw-ioperm pfprobe bytes; "203
rtc-seconds of live churn afterward" where 203 is the run total).

## Verified claims (independent re-derivation)

### C-1 `comm=0x6873` = "sh" is a genuine guest-memory decode -- SOUND

Line 101373 (committed log, verbatim):
`w16 task pid=1 comm=0x68730x0 st=0x1 oncpu=0 stack=0xffffc9000000c000`
The w16 task walk reads `task+COMM` (COMM offset 0x7c8) out of the
guest's task list via `w9_read_lin_u64(gmap, cr3, ...)` -- the
census is walked from `init_task` (`w16 tasks head=0xffff888003dcb2e8`,
line 101372). Sibling entries decode correctly with no shared
format: pid=2 `comm=0x646461657268746b` = "kthreadd" (bytes
6b 74 68 72 65 61 64 64), pid=3 `comm=0x726f775f6c6f6f70...` =
"pool_wo...", pid=4..7 `comm=0x2f72656b726f776b...` =
"kworker/R2-*" variants. pid=1's `0x6873` little-endian = 0x73 0x68
= "s","h" = "sh". This is a decoded string from guest memory, not
an inference from the init script -- the census reports 100+ task
entries each with distinct raw comm values. `st=0x1` = TASK_INTERRUPTIBLE
(Linux task state bit 0), `oncpu=0` = not running. SOUND -- the
"sh parked interruptible" claim is guest-side evidence, not
init-script inference.

### C-2 The console-open gap: zero open-path engagement -- SOUND

Bound evidence, all committed-log verbatim:
- `w20 uwr off=1 v=0x0 @exit=5568` (line 41417) is the LAST traced
  non-THR write of 101,499 lines / 16,429 exits. The whole tail
  `w20 uwr` stream is the 8250 autoconfig burst: LCR 0x3 -> IER 0
  -> FCR 0 -> MCR 0x3 -> LCR 0x83 (DLAB) -> divisor pair -> LCR 0x13
  (line 13121-24556), MCR loopback 0xb/0x1 + IER 0xf selftest
  (@exit=5544-5548, lines 41285-41309), final IER=0 @5568.
  Trace histogram: off=1 x26, off=2 x4, off=3 x8, off=4 x7, off=7 x3,
  off=0 x0 (see F1 -- off=0 is excluded by the tracer gate itself).
- `w13 done: rx_delivered=0 rbr_reads=4 oe=0 irq_edges=0 inj4=0
  armed=0` (line 101469). `armed=0` is the load-bearing datum:
  `rdai_armed()` in `vmm_smoke/src/boot/uart16550.rs` reads the
  latched `self.ier & IER_RDAI` register bit, not traced traffic --
  any guest open of /dev/ttyS0 or /dev/console maps to
  `uart_startup()` which always writes IER with RDAI set. Zero latch
  means no open ever reached the modeled port. This measurement is
  independent of the tracer's coverage gaps (F1) and carries the
  bound on its own.
- `w20 done: scq=0 script=0/52 rx_lines=0 prompt=0 ier=48
  urd=4,13,498,2,2,1725,3,3` (line 101471). `scq=0` is the staged-
  script accept count from `queue_staged` (bounded `queue_input`
  accept); `script=0/52` = 0 of 52 staged bytes consumed. The feed
  gate in linux_leg.rs (`rdai_armed() && !IoApic::decode_rte(4).
  masked && prev_script_off == len`) never engaged because the first
  conjunct is false. `urd` decodes as per-offset read census:
  RBR x4, IER x13, IIR x498, LCR x2, MCR x2, LSR x1725, MSR x3,
  SCR x3 -- consistent with autoconfig polling (IIR/LSR reads) and
  the probe's four RBR touches; no DR-driven drain pattern.
- `w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0
  undecoded=0` (line 101466) -- zero IOAPIC deliveries the whole
  run, so no serial IRQ was ever owed or injected. `w16intx
  io_raise=17 io_dlv=0` confirms raises-without-delivery is the
  other legs' normal shape, not a UART-specific wedge.

### C-3 All three userspace console sinks silent -- SOUND

`grep -n '\[guest\]' | tail` gives line 56187
`veridian-ldd guest: w16 pfprobe continued` as the LAST `[guest]`
line in all 101,499 lines -- zero post-continued guest output.
The init script's banner echos (`tools/linux-guest/rootfs-overlay/init`)
write to /dev/console, /dev/ttyS0, and /dev/kmsg at the TOP of the
script before the pfprobe gate, then `exec /bin/sh < /dev/console
> /dev/console 2>&1`. None of the three banner writes reach the
carrier log, and no shell output follows. /dev/console + /dev/ttyS0
silence is the real discriminator (their writes would be THR
emissions the model would carry). The /dev/kmsg leg is the weak
one (F2): under `loglevel=3`, a plain-text kmsg write lands at
`default_message_loglevel` (4) and is printk-filtered even on a
healthy console binding, so its silence is mechanically expected
and carries no signal.

### C-4 Bound placement: early console alive, bound not earlier -- SOUND

The dispatch's CRITICAL check: did the bound shift earlier than
claimed? No. The early console path is alive in the committed log:
`earlycon: uart0 at I/O port 0x3f8` (line 22026), `printk: legacy
bootconsole [uart0] enabled` (line 22619), and kernel printk
`[guest]` lines continue through t=9.424s (`No irq handler for
0.48`, line 28991 -- emerg-level, the only class that survives
`loglevel=3`). The boot console stops emitting only because nothing
emerg-level was owed afterward -- `loglevel=3` suppresses the
KERN_INFO "ttyS0 registered as console" line, so its absence cannot
prove non-registration. autoconfig PASSED (SCR 0xa5/0x5a round-
trip @4997-5001, IER=0xf selftest @5548, divisor DLAB writes),
which proves a real 16550 answered at 0x3f8. The bound is correctly
placed at the open/binding layer: printk TX works, register-file
probes answer, but no open ever writes IER. Both residual
candidates in the doc -- (i) /dev/console resolving to a non-8250
console, (ii) ttyS0 probed-but-not-registered-as-console -- are
consistent with this exact signature and honestly stated as
unresolved.

### C-5 Interrupt/wait discrimination honest -- SOUND

Interrupt-class ruled out by measured fields, not by absence of
output: `armed=0` (IER.RDAI never latched -> no enabled pending
class -> INTR can't assert), `irq_edges=0`, `inj4=0`,
`ioapic_delivered=0`. Wait-class ruled out by `rtc_seconds=203` of
continued guest execution past the shell spawn -- a deadlocked
guest wouldn't keep its RTC advancing, and `w17r reqs=0 cf9=0
triple=0` rules out reboot/fallback-arm paths. Register-file-defect
ruled out because the autoconfig probes all answered correctly
(read census `urd` shows the SCR round-trip reads). Honest
discrimination.

### C-6 stage_span 4001->4002 (demand 114) re-derives -- SOUND

`init/src/loader.rs` carries `SlotSpan{base:3888, limit:4002}` with
an honest re-aim ledger (91->92->93->102->110->113->114 across
lanes). Demand = PT_LOAD page-span of the built union ELF +
`domain_stack_pages` + 1 DDENV page. Rebuilt `vmm_smoke` with the
carrier's own rustflags (`-Tagent.ld --entry=_start -z
max-page-size=4096 relocation-model=static code-model=small
--no-dynamic-linker`): 97 PT_LOAD headers -> 97 + 16
(`domain_stack_pages` returns 16 for "vmm_smoke.elf") + 1 = 114,
matching the code comment and the limit 4002 - 3888 = 114.
A plain `cargo build -p vmm_smoke` gives the wrong ELF (68 PT_LOAD,
demand 85) -- the doc's 114 is right only under carrier flags, which
the sidecar notes.

### C-7 rngprobe drop honest about mechanism; window claim over-cites -- SOUND with F3

CMDLINE is now `console=ttyS0,115200 earlycon=uart,io,0x3f8,115200
nokaslr rdinit=/init rodata=off pfprobe loglevel=3 nohz=off` --
` rngprobe` dropped verbatim. The stall mechanism re-derives:
`tools/linux-guest/src/rng-probe.c` emits via `ioperm(0x3f8,8,1)
+outb` raw COM1, and the w19 committed log shows ~2k carrier lines
of amplification per guest line (94 `[rngprobe]` lines over ~187k
carrier lines 59350->246696). The doc's stronger framing -- the
rngprobe "ate the 300s window" so pfprobe was "never reached" --
over-cites: in the committed w19 run pfprobe DID arrive at line
247798 (~82% through the same 300s window); "never reached" holds
for an uncommitted "run 2" only (F3).

### C-8 Pins + scope + suite -- SOUND

`r_w20_shell_interact.rs` runs 5/5 green (probe_feed_mechanism,
census_mechanism, carrier_log_bound_signature, docs_hold_mechanism,
lane_bookkeeping). `carrier_log_bound_signature` asserts
`w18 nr=59 seen=2 done=0` (the execve stuck-unreturned census),
last_uwr_exit<8000, and pfprobe-continued-is-last-`[guest]` -- all
verified against committed lines 46245/46672/41417/56187. Diff
scope: `git diff 94ccdf77c^1..94ccdf77c` = 10 files, zero
`kernel/src`/`shared`/`tools` bytes outside the named `tools/
linux-guest` + `init/src/loader.rs` re-aims; vmm_smoke is
test-domain. The `w18 nr=1 seen=1 done=1` (line 101492) census
matches the committed run.

## Findings

### F-W20SI-REV-1 (m) -- the uwr tracer's coverage is bounded; the doc claims it isn't

`vmm_smoke/src/linux_leg.rs:7330`: the uwr trace is emitted only
when `off != 0 && w20_ier_log < 48`. Two consequences the doc does
not carry:

1. `off != 0` excludes every DLAB-steered write at offset 0 --
   which is the DLL divisor write under LCR.DLAB, i.e. exactly the
   write class the doc counts as "non-THR register writes" (the
   autoconfig divisor pair IS off=0 traffic and is invisible in
   the trace; the visible `w20 uwr` stream shows the surrounding
   `off=3 v=0x83` DLAB-set at 13155 and `off=3` DLAB-clear at
   13172 with no traced write between them). Zero traced `off=0`
   writes in the whole log confirms the gate, not absence.
2. `w20_ier_log < 48` caps the trace at 48 entries; the committed
   census reads `ier=48` -- the cap is saturated, so the trace is
   structurally silent on a 49th+ write. The last traced write
   (@exit=5568) bounds only the traced prefix.

The doc's claims "the w20 uwr tracer prints every non-THR register
write", "zero UART register activity of any kind after exit 5568",
and "zero port writes ... to the run end" are therefore overclaimed
or literally false (post-5568 THR emission demonstrably continued --
the pfprobe markers at 47950/49321/53131/54205/55163/56187 are
themselves port writes). The bound still holds because `armed=0`
at line 101469 is measured model state (the latched IER bit), not
tracer output: any real open latches RDAI regardless of what the
capped trace printed. Corrected state: the doc names the tracer's
two bounds (off=0 exclusion, 48-entry cap) and anchors the zero-
engagement claim on `armed=0` + `scq=0` + `urd` instead of on
"every" traced write.

### F-W20SI-REV-2 (m) -- "/dev/kmsg silence is the sharpest single datum" inverts the evidence strength

`tools/linux-guest/rootfs-overlay/init` writes the banner to
/dev/kmsg as plain text (`echo ... > /dev/kmsg`). A plain-text
devkmsg write becomes a printk record at `default_message_loglevel`
(CONSOLE_LOGLEVEL_DEFAULT, 4); the run's own `loglevel=3` CMDLINE
suppresses every record below emerg level from console emission.
So on a perfectly healthy console binding, that kmsg write produces
zero output -- the silence is mechanically expected and
discriminates nothing. The doc calls it "the sharpest single
datum"; under this CMDLINE it is the weakest of the three sinks.
The real sharpest datum is /dev/console + /dev/ttyS0 silence
combined with `armed=0` (open-path) -- which the doc also carries,
so the bound is unaffected; only the ranking is inverted.
Corrected state: doc re-ranks the kmsg sink as loglevel-filtered
(no signal under `loglevel=3`) or drops the "sharpest" claim.

### F-W20SI-REV-3 (n) -- uncommitted-run evidence cited verbatim

Two citations point at runs other than the committed canonical
log, unmarked:

- The doc cites "w18 new nr=59 execve at exit 6397" and "w18 new
  nr=1 write(fd=1, 60 bytes) at exit 6480" -- in the committed log
  these are `@exit=6398` (line 46245) and `@exit=6482` (line
  46672, `dx=0x3c` = 60 confirmed). The doc frames them as "in
  run 3", i.e. an earlier uncommitted run -- fine as context, but
  presented beside committed-log citations without a marker.
- The doc says the rngprobe stall ran in "run 2" where the gate
  was never reached; the committed w19 log shows pfprobe arriving
  at line 247798 (~82% of the same 300s window) -- "never reached"
  is true only of the uncommitted run. The ~2k-lines-per-guest-
  line amplification mechanism itself verified SOUND (C-7).

Corrected state: run-3/run-2 citations marked as uncommitted-run
evidence, or re-cited to the committed line numbers (6398/6482,
w19 pfprobe @247798).

### F-W20SI-REV-4 (n) -- sidecar "+7 gained" is branch-head-accurate, not merged-tip

The sidecar reports "merged HEAD 8838 passed / 504 failed" and a
"+7 gained" FAILED-set diff whose EXPECTED-RED list carries seven
names. Two of the seven are head-relative self-purity pins
(`r_rev_w16_nohz_broadcast::zero_production_bytes`,
`r_rev_w16_unsafe_docs::bookkeeping`) that compute
`merge-base HEAD origin/wave1/integration..HEAD` -- red on a lane
branch head, green on the integration tip. Verified at this
review's base: both pass on the merged-tip tree. The literal
tip-state gained set is therefore +5; "+7" is accurate only for
the fused branch head that was measured pre-merge. Corrected
state: sidecar labels the gained set branch-head-accurate (or
re-states the tip-literal +5).

### F-W20SI-REV-5 (n) -- citation-precision cluster

Four loose citations, each individually trivial, same class:

- "w15 excd v=0xe ... cpl=3 from line 45498 on" -- line 45498 reads
  `w15 excd vec=0xe rip=0x40216f rsp=0x7ffcb20f0e00 fl=0x10202
  cs=0x33/0xa0fb ss=0x2b/0xc0f3` (the `vec=` format, no `cpl`);
  the first `v=0xe ... cpl=3` line is 45518. Two formats exist;
  the cite picked the wrong line.
- Sidecar "zero post-boot THR emission" -- the pfprobe markers
  (47950..56187) ARE post-boot THR emissions; the silence the lane
  means is post-`pfprobe continued` / post-console-open.
- "carried all 1713 printk bytes" -- ~200 of the 1713 guest bytes
  are raw `ioperm+outb` pfprobe bytes, not printk records; the
  byte count is correct, the class is not.
- "203 rtc-seconds of live churn afterward" -- `rtc_seconds=203`
  is the whole-run total, not the window after the shell spawn.

Corrected state: each cite tightened (vec=0xe at 45498 or v=0xe
at 45518; "post-pfprobe-continued THR"; "guest bytes"; rtc window
scoped to post-spawn).

## Bounds

The named bound (console-open gap) survives every finding: it is
anchored on `armed=0` (latched model register state), `scq=0
script=0/52` (staged-undrained count), zero post-continued
`[guest]` lines, and the passed autoconfig -- none of which depend
on the overclaimed tracer coverage (F1) or the kmsg ranking (F2).
The two residual candidates (non-8250 /dev/console resolution vs
ttyS0 probed-but-unregistered) are both consistent with the
zero-engagement signature and honestly left open. The bound does
NOT shift earlier: earlycon is alive through 9.42s and its later
silence is loglevel-explained, not a second gap.

This review is read-only on the impl lane's files: the corrected
states above pin doc/sidecar/TRACK-U narration only. Production
and lane code (`linux_leg.rs`, `uart16550.rs`, `init`, `loader.rs`)
is unchanged; no finding requires a code edit -- F1 asks only that
the doc stop attributing to the tracer coverage it does not have.

## Deliverables

- This review doc:
  `kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md`
- Evidence slices: `kernel/logs/rev-w20-shell-interact/evidence-slices.log`
  (verbatim committed-log lines behind every citation above)
- Host pins: `kernel/tests/r01a-host/src/r_rev_w20_shell_interact.rs`
  (+ `pub mod r_rev_w20_shell_interact;` at lib.rs END, sorted
  MODS/ROWS admits, `| w20-shell-interact-rev |` TRACK-U END row)
- Review sidecar:
  `kernel/logs/solo-integration/rev-w20-shell-interact.cmd.txt`
- TRACK-U review doc: `docs/tracku/REV_W20_SHELL_INTERACT.md`
- `.gitignore` negation `!kernel/logs/rev-w20-shell-interact/**/*.log`
- Gates: abi-freeze PASS, rustfmt on this lane's own files only,
  US-ASCII, suite green modulo the sanctioned expected-red set
  (which now includes this lane's five `defect_*` pins).

## Findings ledger

| Finding | State | Corrected state pinned |
| --- | --- | --- |
| F-W20SI-REV-1 | OPEN | doc names the tracer's off=0 exclusion + 48-cap and anchors zero-engagement on `armed=0`/`scq=0`/`urd`, not on "every non-THR write"/"zero port writes" -- `defect_m_w20si_rev1_uwr_tracer_is_bounded` |
| F-W20SI-REV-2 | OPEN | doc re-ranks /dev/kmsg as loglevel-filtered (no signal under `loglevel=3`) or drops "sharpest single datum" -- `defect_m_w20si_rev2_kmsg_is_loglevel_filtered` |
| F-W20SI-REV-3 | OPEN | run-3/run-2 citations marked uncommitted-run, or re-cited to committed exits 6398/6482 and w19 pfprobe @247798 -- `defect_n_w20si_rev3_uncommitted_run_citations` |
| F-W20SI-REV-4 | OPEN | sidecar labels the +7 gained set branch-head-accurate or re-states the tip-literal +5 -- `defect_n_w20si_rev4_gained_set_is_branch_head` |
| F-W20SI-REV-5 | OPEN | cites tightened: vec=0xe@45498 (or v=0xe@45518), "post-pfprobe-continued THR", "guest bytes" not "printk bytes", rtc window scoped post-spawn -- `defect_n_w20si_rev5_citation_cluster` |

## Corrective addendum (corr-w20-shell-interact)

All five findings are addressed on `corr/w20-shell-interact`
(branched off the wave1/integration tip carrying this review's
merge, 7e345cc36). Finding text above is unchanged; each row
names where the correction landed. corr (w20-shell-interact):
this leg is doc-side only -- every fix is a narration
correction on the shell-interact lane's own report machinery
(`docs/tracku/W20_SHELL_INTERACT.md` and the impl sidecar
`kernel/logs/solo-integration/w20-shell-interact.cmd.txt`).
Zero `kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes;
the tracer code is untouched -- F1 closes on the doc naming
the tracer's real bounds, not on changing the gate. No
corrective carrier re-run is owed: all five findings are
narration defects, and the committed canonical log stays the
runtime evidence (byte-identical under the frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W20SI-REV-1 | CLOSED | `docs/tracku/W20_SHELL_INTERACT.md` now names the tracer's two bounds verbatim -- the `off != 0` gate (DLAB-steered DLL divisor writes invisible; the visible trace brackets the divisor pair with `LCR 0x83`/`LCR 0x13` and nothing between) and the 48-entry cap (`ier=48` saturated, a 49th write untraced) -- and states that post-5568 port traffic continued via the pfprobe markers. The three overclaimed phrases are gone; zero-engagement anchors on measured `armed=0` + `scq=0 script=0/52` + the `urd` census. Re-derived in `corr_rev1`. |
| F-W20SI-REV-2 | CLOSED | the doc re-ranks the sinks: `/dev/console` + `/dev/ttyS0` silence taken with `armed=0` is named the discriminating datum, and `/dev/kmsg` is marked no-signal under `loglevel=3` (a plain-text devkmsg write lands at `default_message_loglevel` 4 and is console-filtered even on a healthy binding). The "sharpest" claim is gone. Re-derived in `corr_rev2`. |
| F-W20SI-REV-3 | CLOSED | the doc cites the committed values -- `w18 new nr=59` `@exit=6398` (line 46245) and `w18 new nr=1` `dx=0x3c` `@exit=6482` (line 46672) -- and the rngprobe wording is marked uncommitted-run evidence in the doc and the impl sidecar ("this lane's uncommitted run 2"), each naming the committed w19 run's `pfprobe begin` at line 247798 (~82% of the same window). Re-derived in `corr_rev3`. |
| F-W20SI-REV-4 | CLOSED | the impl sidecar labels the +7 gained set branch-head-accurate in both places it appears (GATES and the EXPECTED-RED header) and names the merged-tip literal set +5 -- the two w16 self-purity pins are green on the tip tree. Re-derived in `corr_rev4`. |
| F-W20SI-REV-5 | CLOSED | all four cites tightened: the doc reads `w15 excd vec=0xe` at 45498 and attributes the `v=0xe ... cpl=3` format to 45518; the sidecar reads "zero THR emission after `pfprobe continued`" with the pfprobe markers named as post-boot port writes; the doc reads "1713 guest bytes" with the ~200 raw-ioperm pfprobe bytes named; the rtc wording is scoped to `rtc_seconds=203` as the whole-run total. Re-derived in `corr_rev5`. |

Defect pins: `defect_m_w20si_rev1_uwr_tracer_is_bounded`,
`defect_m_w20si_rev2_kmsg_is_loglevel_filtered`,
`defect_n_w20si_rev3_uncommitted_run_citations`,
`defect_n_w20si_rev4_gained_set_is_branch_head`, and
`defect_n_w20si_rev5_citation_cluster` assert the corrected
state and flip green on this branch with zero edits to
`r_rev_w20_shell_interact.rs`. Addendum edits are marked
`corr (w20-shell-interact):`.
