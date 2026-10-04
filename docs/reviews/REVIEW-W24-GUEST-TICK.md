# REVIEW: w24-guest-tick -- hostile independent re-derivation

Lane `rev-w24-guest-tick` (branch `rev/w24-guest-tick`). Subject:
`w24-guest-tick` merged on `wave1/integration` at `f0dd1563e`
(impl tip `b65d2b2fa`, merge parents `b738f8dc5` + feature tip).
Doc `docs/tracku/W24_GUEST_TICK.md`; canonical carrier
`kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-guest-tick.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_guest_tick.rs`;
probe `tools/linux-guest/src/tick-probe.c`.

Basis: independent re-derivation from the committed carrier log,
the merged `vmm_smoke`/`tools`/`kernel` sources, the merge's
first-parent tree, and the pre-fix control carrier
`kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log`
-- never the lane doc's own narration. Every logged line quoted
here was extracted from the committed log bytes (`sha256
6d67982a641877c632d59da2b0308601753b839540d133d5bb0daf2f83b4ee7a`,
339,670 lines -- both match the committed `.cmd.txt`:
`iter1_log_sha256` + `iter1_terminal_marker=observed` +
`exit_status=0`).

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

The mechanism claim is SOUND end to end and it is the claim that
matters most in this tree: the anchored-accumulator model is
verifiably gone (the field, the constant, and the anchor write
are all absent from `consumer.rs` at HEAD while all three are
present verbatim at the merge's first parent), the replacement
is a faithful one-shot comparator on the guest's real TSC
(`guest_tsc() == _rdtsc()`, no RDTSC exiting armed, CPUID 0x15
advertises the host's real 2.4 GHz), the store is verbatim with
zero disarms, and the guest-side dynamic proof -- the tickprobe
nanosleep/poll/sysinfo needles decoded off the interleaved COM1
stream -- demonstrates jiffies advancing and blocking sleeps
returning on time, the exact symptom the anchor model made
impossible. The fabrication census is clean: `fires=25315` ==
`due=25315` == arms (25315), `vec30=0 io=0 pic=0`,
`pit_edges=0 rtc_fires=0 io_dlv=0` -- every `vec=0xec`
commit is a fire the guest armed at a real expiry. The defects
are committed-evidence narration class: (1) the doc claims the
deliveries land "(hundreds-to-thousands of VM exits) after
their arm, versus ~1 exit under the removed anchor" -- the
committed bytes disprove the claim twice over (the printed-inj
vs arm distance is ~1-2 exits / ~6 log lines dominant on BOTH
the fixed and pre-fix carriers, and the 59-print set is the
`w23_inj_trace` shared 64-line budget filling on the earliest
deliveries, not a delivery-distance measure); (2) "all at the
same rip" arm site overclaims -- 5 of the 25315 arms come
through a second WRMSR door at `rip=0xffffffff812d391d`; (3)
the `apolls=0` gloss over-reads the census into "delivered
before their ~1 s grace" when the park loop never observed an
armed deadline at all (`wake=0`, `wake_deliveries=0`); (4) the
lane authored one new em-dash byte (and re-wrapped a second)
against the US-ASCII authored-bytes discipline.

## Per-claim re-derivation

### (1) ROOT CAUSE -- LAPIC TSC-deadline bound, anchor fired every arm -- VERIFIED

Guest clockevent identity, from the log's own register program:

```
37388:[vmm_smoke] w10 lapic lvtt=0x400ec svr=0x1ff tmict=0
      tmcct=0 pending=0 dl=0x0 fires=22
```

`lvtt=0x400ec` decodes `(0x400ec >> 17) & 0b11 == 0b10`
(TSC-deadline mode), vector `0xec`, unmasked; `svr=0x1ff` keeps
bit8 software-enabled. `dl=0x0 fires=22` are the new census
fields extended on the dump. The PIT/RTC/ioapic alternates
carry zero on this run AND on each of the four prior committed
carriers spot-checked (w24-virtio-rng, w23-tcp-handshake,
w24-http-fetch, w23-post-userspace -- each logs exactly one
`io_dlv=0` + `pit_edges=0 rtc_fires=0`):

```
339627: w12 done: pit_edges=0 rtc_fires=0 rtc_seconds=623 ...
339646: w16intx done: io_raise=52 io_out=0 io_dlv=0 pic_raise=52
        pic_dlv=0 pic_out=0 pic_eoi=0 inj=0 vec30=0 ...
```

The anchor model is verifiably the removed thing: at the
merge's first parent `b738f8dc5`, `consumer.rs` carries
`pub const TSC_TICKS_PER_EXIT: u64 = 30_000_000;`, a
`tsc_accum` field, the anchor write `if value > self.tsc_accum
{ self.tsc_accum = value; }` (i.e. `accum = max(accum,
deadline)` -- the arm itself seeds the accumulator to the
deadline), the debit `self.tsc_accum += TSC_TICKS_PER_EXIT;`
per tick, and the comparator `self.tsc_accum >=
self.tsc_deadline`. A 30 M-tick debit per exit against a 2.4
GHz TSC means the accumulator crosses any just-armed deadline
~1 exit after the WRMSR -- the doc's "every arm fires ~1 exit
early" mechanism is the code's shape, not an inference. At
HEAD, `grep tsc_accum|TSC_TICKS_PER_EXIT consumer.rs` = zero
matches: the field, the constant, and the anchor are all gone.

On the pre-fix control carrier the 1:1 arm->fire loop is
committed: `due=24688` equals the 24,688 `w8 msr w0x6e0` arms
(`w23 done: ... due=24688` on w24-virtio-rng). The "1393 WRMSR
0x6e0" figure the doc cites is honestly framed as the
post-userspace lane's own windowed census
(`docs/tracku/W23_POST_USERSPACE.md` :45), not a whole-run
count -- waived.

### (2) THE FIX -- faithful LAPIC TSC-deadline comparator -- VERIFIED

HEAD `vmm_smoke/src/boot/consumer.rs`:

```
1206:            LAPIC_TSCD_MSR => {
1211:                self.tsc_deadline = value;   // verbatim store
1274:                if can_fire && !self.pending && self.tsc_deadline != 0
1275:                    && guest_tsc() >= self.tsc_deadline
1277:                    self.pending = true;
1278:                    self.due_vec = vector as u8;
1279:                    self.tsc_deadline = 0;   // consume-on-fire
1280:                    self.tsc_fires += 1;
```

Faithful comparator: mode `0b10` fires only when `guest_tsc()`
-- `unsafe { _rdtsc() }` at consumer.rs:811, and the VMCS proc
controls arm HLT|CPUID|UNCOND_IO|MSR_BITMAP|ACTIVATE_SECONDARY
only (`vmx.rs` :1442-1451), so the guest's RDTSC is the host's
TSC with offset 0 -- reaches the armed value. Fire latches the
fire-time vector, consumes the arm (`tsc_deadline = 0`), and
`pending` guards re-fire; a masked/vectorless LVT cannot latch
(`can_fire` gate). CPUID leaf 0x15 returns
`(1, 96, 25_000_000, 0)` = 2.4 GHz TSC advert; RDTSCP bit27
deliberately absent in 0x80000001 EDX.

No fabrication path: `pending` only sets inside the two gated
fire sites (TSCD comparator + TMCCT debit), `due_vec` only on a
fire, and `due()`/`take_due()` just expose the latch -- zero
inject-without-arm possible. The guest-side censuses confirm on
the committed run: `fires=25315` == `due=25315` ==
`w8 msr w0x6e0` count (25315), `vec30=0 io=0 pic=0`, `pend=0`
at teardown. Spurious deliveries are not "honestly bounded" --
they are zero.

The w15 park loop's armed path (`linux_leg.rs`): the disarmed
bound `W15_PARK_POLL_BOUND = 2048` is unchanged and still fires
at teardown (`w15 park bound: 2048 polls without a deliverable
vector if=1` :339531); armed waits add `W24_DUE_GRACE_TSC =
2_400_000_000` (~1 s past the armed expiry) and
`W24_ARMED_PARK_TSC = 24_000_000_000` (~10 s) bounds with the
`w24_apolls` census counter -- all verified in source.

### (3) GUEST-SIDE PROOF -- tickprobe needles vs raw log bytes -- VERIFIED

The probe (`tools/linux-guest/src/tick-probe.c`, 136 lines:
times(2) off jiffies_64, nanosleep(400ms), poll(NULL,0,300),
sysinfo, raw COM1 via ioperm+outb) is re-armed at the cmdline
tail (`... nohz=off reboot=t rngprobe tickprobe\0` in
CMDLINE, echoed verbatim by the guest at :17273) and gated
FIRST in `rootfs-overlay/init` (:34-36, ahead of rngprobe
:46 / pfprobe :53 / conprobe :69); `post-build.sh` :55-60
compiles it to `/usr/bin/tick-probe`. The raw UART-interleaved
emit lines decode exactly:

```
46369  ?[vtickeprober] beigin                 -> [tickprobe] begin
47450  [dtickiprobea] j0n=4294-6678l7 mondo=46d449
       -> [tickprobe] j0=429466787 mono=46x449
49151  [gtickpurobee] nslseep trc=0 :dt_m s=388/8 j=i42946n6796i dj=9t
       -> [tickprobe] nsleep rc=0 dt_ms=38x j=429466796 dj=9
50772  [ticrkproebe] paoll crc=0 hdt_mes=395d j=4 29466(808 tdj=12o
       -> [tickprobe] poll rc=0 dt_ms=395 j=429466808 dj=12
51707  [tiockprolbe] ssysin/fo ulptimei=61sn  -> sysinfo uptime=61s
53248  [ticukproxbe] v-erdigct jiuffiees=advsancitng sl eepsr=waki3ng
       -> verdict jiffies=advancing sleeps=waking
53767  [8tickp-robe6] don)e                   -> [tickprobe] done
```

Each of the doc's masked needles is honest: `j0=42946678x`
decodes x=7; `dt_ms=38x` is `388` (3 % under the 400 ms
request -- inside tick granularity); `poll` `dt_ms=395` vs the
300 ms timeout is the jiffy-boundary overshoot the doc itself
discloses in "Bounds". `nsleep rc=0` + `poll rc=0` returning at
real durations is the proof the anchor model could not produce
-- on that model the sleep expiry never arrived because the
handler's reprogram kept firing early; here j1/j2 advance
(`dj=9`, `dj=12` jiffies at USER_HZ=100). `jiffies=advancing
sleeps=waking` is the literal verdict the binary prints from
`j2 > j0`.

### (4) Delivery-distance claim -- FALSIFIED as written (F-W24GT-REV-1)

The doc's evidence bullet: "w23 inj src=due vec=0x0xec x59
injected LAPIC timer interrupts -- deliveries land 6-to-7000+
log lines (hundreds-to-thousands of VM exits) after their arm,
versus ~1 exit under the removed anchor."

Re-derived against BOTH committed carriers:

```
run      arms   src=due prints   line-gap to last arm
w24-guest-tick   25315   59   min=6 median=6 p90=184 max=7398
w24-virtio-rng   24688   59   min=6 median=6 p90=184 max=7398
                                (identical distribution)
```

The metric is a print-budget artifact: `w23_inj_trace` emits at
most 64 `w23 inj` lines total across all producer classes (the
comment says "a cap, not per class"), and this run spends the
budget on the first 59 due commits + 4 refl + 1 interleave-
truncated line during early boot (last due print @exit=4930 of
~90k exits). The pairing of each printed inj to the arm ~6
lines earlier is the dense early-boot arm/inj adjacency -- the
WRMSR-exit line + one further exit + the commit print -- and it
is byte-for-byte the same distribution shape on the PRE-FIX
carrier the sentence claims to contrast against. In exit space
the printed inj lands ~1-2 exits after its arm (`@exit` deltas
between consecutive prints are 2), and the dominant gap is the
commit door's own shape on both models: under the faithful
model the armed wait elapses in guest-run time (the guest keeps
executing or parks inside the halt-exit service), not in exit
count. The real contrast lives in real time and in the guest --
exactly what tickprobe and the suite's semantic pin (a
far-future arm never firing inside 16 ticks) prove -- not in
this parenthetical. F-1 (m): mischaracterized evidence on a
load-bearing line.

### (5) Arm-site claim -- falsified on the margin (F-W24GT-REV-2)

The doc: "25315 w8 msr w0x6e0=... arms this run ... all at the
same rip=0xffffffff813d17a0 arm site." Committed bytes:
25,310 `VM-exit reason=0x20` lines at `rip=0xffffffff813d17a0`
plus exactly five at `rip=0xffffffff812d391d` -- the FIRST five
arms of the run (:26711/:26726/:26740/:34147/:34162, the
earliest clockevent programs, before 0x813d17a0 takes over at
:34182). "All" is checkable-wrong; the honest statement is
25310/25315 at the dominant door plus five early arms at a
second WRMSR site. F-2 (n).

### (6) `apolls=0` reading -- over-read (F-W24GT-REV-3)

The doc: "`apolls=0` -- no armed wait ever lingered to the
armed bound; deadlines delivered before their ~1 s grace."
Re-derived: `w24_apolls` increments only inside the park loop's
armed-deadline branch, and `w15 done:` logs
`wake_deliveries=0` with `w23 done:` `wake=0` -- the park loop
never observed an armed deadline at all this run (the guest's
armed waits resolved through the serviced-exit `due` door, and
its 266 HLT entries carried no pending armed TSCD at the park
checkpoints). So `apolls=0` evidences "the armed-park path went
unexercised", not "deliveries beat the ~1 s grace" -- a
delivery-vs-grace timing claim the counter does not measure.
The bound is wired and honest; this run just never hit it. F-3
(n): the gloss needs the narrower truth.

### (7) SECONDARY + downstream -- VERIFIED

- `W24_DUE_GRACE_TSC = 2_400_000_000` / `W24_ARMED_PARK_TSC =
  24_000_000_000` wired into the park loop's armed branch
  (constants + checkpoint code verified in source); the
  disarmed `w15 park bound: 2048 polls without a deliverable
  vector if=1` printed once at :339531, teardown-era as
  claimed.
- Downstream probes ran to completion past the tickprobe
  block: `veridian-ldd guest: w19 rngprobe end` :276709,
  `w14 echo done: ... tx_echo=12052` :339628, `w21 conprobe
  done` :338824.
- Regression censuses verbatim: `w13 done`/`w14 done`/
  `w15net done`/`w17 blk|con done dok=1 dcfg=2` present;
  final line `exiting; teardown via SYS_PROCESS_EXIT`.
- `w16 del vec=0xec ty=0` x58 deferred-door deliveries
  alongside the 59 printed direct commits (`refl=465` covers
  the deferred census class) -- all real fires.

### (8) BOOKKEEPING -- VERIFIED

- Carrier identity: sha256 + 339,670 lines both match the
  committed `.cmd.txt`; the sidecar records the verbatim
  build + carrier + suite invocation.
- lib.rs admits: `"r_w24_guest_tick"` sorted in MODS
  (:12276), `"| w24-guest-tick |"` sorted in ROWS (:13144),
  `pub mod r_w24_guest_tick;` at END with the lane comment
  block.
- TRACK-U: `| w24-guest-tick |` row is the file's last line
  (:1136); `.gitignore` :532 carries
  `!kernel/logs/w24-guest-tick/**/*.log`.
- Impl scope: `b738f8dc5..f0dd1563e` production surface is
  `{vmm_smoke/src/boot/consumer.rs, vmm_smoke/src/
  linux_leg.rs, tools/linux-guest/{post-build.sh,
  rootfs-overlay/init, src/tick-probe.c}}` -- zero kernel/src
  bytes. The two `r_rev_w10_guest_tick.rs` /
  `r_rev_w18_syscall_census.rs` edits are mechanical re-aims
  (the anchor-era assertions in those prior review pins
  cannot compile or hold against the new model; their
  updated asserts now name the fixed semantics) -- waived,
  this is the standard re-aim convention.
- Impl suite pin: 14 tests, all green on this tree, including
  the semantic live pin (far-future arm fires 0 in 16 ticks;
  past arm fires once, `take_due` -> 0xec; zero disarm) --
  rerun locally under the paired gate.

## Findings

### F-W24GT-REV-1 (m) -- delivery-distance claim mischaracterizes the committed evidence

The doc's real-fire bullet claims deliveries land
"6-to-7000+ log lines (hundreds-to-thousands of VM exits)
after their arm, versus ~1 exit under the removed anchor".
All three pieces are wrong as stated: the printed set is the
`w23_inj_trace` 64-line budget filling on the earliest
deliveries (59 due + 4 refl + 1 interleaved = 64; the other
25k due commits never print); the dominant arm->inj distance is
~1-2 exits / 6 lines, not hundreds-to-thousands of exits; and
the identical min/median/p90/max distribution on the pre-fix
w24-virtio-rng carrier (59 prints, min 6 / median 6 / p90 184 /
max 7398) means the cited metric shows zero contrast with the
anchor model at all. The fix's real proof is elsewhere (the
semantic pin's far-future-arm no-fire + the tickprobe dt_ms
needles) -- which is why the lane still lands. FIXED: the doc
names the measured shape -- inj commits ~1-2 exits after their
arm in both models, the budget-capped print set is not a
delivery-distance census, and the distinguishing evidence is
real-time ordering (tickprobe) plus the semantic pin, not exit
count.

### F-W24GT-REV-2 (n) -- "all at the same rip" falsified by five arms

25315 `w8 msr w0x6e0` arms split 25310 at
`rip=0xffffffff813d17a0` + 5 at `rip=0xffffffff812d391d`
(the first five arms of the run). FIXED: the doc names the
second door (or drops "all").

### F-W24GT-REV-3 (n) -- `apolls=0` gloss over-reads the census

`apolls=0` with `wake=0`/`wake_deliveries=0` means the park
loop never observed an armed deadline this run -- the bound is
wired but unexercised; "deadlines delivered before their ~1 s
grace" attributes a delivery-lateness property the counter
does not measure. FIXED: the doc names that the armed-park
path never saw an armed deadline (delivery happened through
the serviced-exit `due` door).

### F-W24GT-REV-4 (n) -- authored non-ASCII byte

The impl delta adds a fresh U+2014 byte in `r_w10_guest_tick.rs`
("+later was the w24 root-cause <em-dash> see
docs/tracku/W24_GUEST_TICK.)") and re-wraps a second into
`consumer.rs` ("// TSC-deadline <em-dash> one-shot comparator on
the"). Lane-authored surfaces must be US-ASCII; the carrier
.log bytes are exempt (captured output). FIXED: `--` in
both authored spans.

## Checked and waived

- `1393` arm census is correctly attributed to the
  post-userspace lane's own windowed count -- not re-claimed
  as a whole-run figure. Waived.
- `mono=46x449` carries one UART-masked digit and
  `uptime=61s` vs `mono=46s` differ by clock base -- the doc
  carries both honestly (masked, not asserted equal). Waived.
- `dt_ms=388` vs the 400 ms request and `dt_ms=395` vs the
  300 ms timeout are jiffy-granularity under/overshoot the
  doc discloses in "Bounds". Waived.
- `w16intx` census `credit=45` sat one fire short of the
  synthetic pin-2 cadence (48) at teardown -- the w16
  starved-IRQ0 producer never committed a delivery this run
  (`io_dlv=0 pic_dlv=0 inj=0`), consistent with real LAPIC
  deadlines carrying every wake. Waived.
- `ipi=9`/`refl=465`/`mdrop=51`/`defer`-class fields are
  other classes' censuses, accounted and unrelated to the
  tick path. Waived.
- The `r_rev_w10`/`r_rev_w18` pin edits are mechanical
  re-aims of anchor-era assertions (their FIXED asserts now
  name the new semantics) -- the re-aim convention, not a
  defect-pin tamper. Waived.

## Defect pins (expected-red until a corr lane heals)

- `defect_m_w24gt_rev1_delivery_distance_mischaracterized` (F-1)
- `defect_n_w24gt_rev2_single_rip_overstatement` (F-2)
- `defect_n_w24gt_rev3_apolls_overread` (F-3)
- `defect_n_w24gt_rev4_authored_emdash` (F-4)

## This lane's pins

`kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs` -- 16
tests: 11 green re-derivation pins (carrier identity +
cmdline tail, anchor present-at-parent/absent-at-HEAD,
faithful comparator source, live TSC-deadline semantics via
guest_tsc/CPUID-0x15/VMX controls, LAPIC bind + zero
alternates, fires==arms==due census, tickprobe COM1
needles subsequence-verified, tickprobe persona wiring,
bounds + disarmed escape verbatim, downstream probes +
teardown, impl scope + zero rev production bytes) + the four
defect_* pins above + `rev_lane_bookkeeping` (CLASS B: red
pre-commit, green once this commit lands).

## Corrective addendum (corr-w24-guest-tick)

All four findings are addressed on `corr/w24-guest-tick`
(branched off the `wave1/integration` tip carrying this
review's merge, `6e2183013`). Finding text above is
unchanged; each row names where the correction landed. All
four closures are narration/byte-class: three are corrected
claims in the impl lane doc (`docs/tracku/W24_GUEST_TICK.md`)
and F-W24GT-REV-4 replaces the two authored em-dash bytes
with `--` (`kernel/tests/r01a-host/src/r_w10_guest_tick.rs`
comment span and `vmm_smoke/src/boot/consumer.rs` comment
span -- the review put the consumer.rs span in scope).
Zero `kernel/src`/`shared`/`init`/`tools` bytes. No
corrective carrier re-run is owed: every finding is a
committed-evidence narration slip or an authored-byte slip
-- the committed carrier stays the runtime evidence under
the frozen pins, and each fix's obligation is re-derived
host-side by `r_corr_w24_guest_tick.rs` (the print-budget
distribution is recomputed on both committed carriers, the
two-door arm census is re-derived, the armed-park census
trio is re-read, and the corrected spans are asserted
byte-exact).

| id | status | closure |
| --- | --- | --- |
| F-W24GT-REV-1 | CLOSED | The lane doc's real-fire bullet now names the measured shape: the 59-print `w23 inj src=due` set is the `w23_inj_trace` shared 64-line budget spent on the run's earliest deliveries (59 due + 4 refl + 1 interleave-truncated line of 64 total; the other ~25k due commits never print), the printed-inj-to-arm distance is min=6 / median=6 / p90=184 / max=7398 log lines (~1-2 exits) identically on the pre-fix w24-virtio-rng carrier -- a budget artifact, not a delivery-distance measure -- and the real anchor-vs-faithful contrast is real-time ordering (tickprobe) plus the suite's semantic pin. The "hundreds-to-thousands of VM exits ... versus ~1 exit under the removed anchor" framing is dropped. Re-derived in `corr_rev1_print_budget_artifact_named` (the distribution recomputed on both committed carriers, the leg's `*logged < 64` cap re-read, the corrected doc text asserted). |
| F-W24GT-REV-2 | CLOSED | The lane doc's arm-site claim now names the second door: 25310 arms at `rip=0xffffffff813d17a0` plus five at `rip=0xffffffff812d391d` -- the run's first five arms (the earliest clockevent programs, :26711/:26726/:26740/:34147/:34162) before the dominant door takes over at :34182. "All" is gone. Re-derived in `corr_rev2_second_door_named` (both rip censuses re-counted off the committed carrier, the five alt-door arms asserted to precede the first main-door arm, the corrected doc text asserted). |
| F-W24GT-REV-3 | CLOSED | The lane doc's `apolls=0` gloss now names the unexercised armed-park path: with `wake=0` and `wake_deliveries=0` the park loop never observed an armed deadline this run -- the guest's armed waits resolved through the serviced-exit `due` door, so the ~1 s grace bound is wired but went unexercised. The "delivered before their ~1 s grace" claim is dropped. Re-derived in `corr_rev3_armed_park_unexercised_named` (`apolls=0`/`wake=0`/`wake_deliveries=0` re-read off the censuses, `w24_apolls += 1` re-read inside the `deadline_armed()` park branch, the corrected doc text asserted). |
| F-W24GT-REV-4 | CLOSED | Both authored em-dash bytes are now `--`: "root-cause -- see docs/tracku/W24_GUEST_TICK." in `r_w10_guest_tick.rs` and "TSC-deadline -- one-shot comparator on the" in `vmm_smoke/src/boot/consumer.rs`. Re-derived in `corr_rev4_authored_bytes_ascii` (the corrected spans asserted present, the em-dash forms asserted absent, and the merge-base..HEAD diffs of both files asserted single-line). |

Defect pins:
`defect_m_w24gt_rev1_delivery_distance_mischaracterized`,
`defect_n_w24gt_rev2_single_rip_overstatement`,
`defect_n_w24gt_rev3_apolls_overread`, and
`defect_n_w24gt_rev4_authored_emdash` assert the corrected
states and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs`.
