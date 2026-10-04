# REVIEW W21-CF9-RESET -- hostile independent review

Lane under review: `feat/w21-cf9-reset`, impl head
`c1b5b8560` (base `f474f9020`, rebased over the
w22/w23/w24 window at PR time per the lane sidecar),
merged into `wave1/integration` at `b738f8dc5`
(first-parent side of the merge is the integration tip
`2e7d60435`; merge conflicts resolved in
TRACK-U-NATIVE-USERLAND.md + r01a-host lib.rs). Subject
surfaces: `docs/tracku/W21_CF9_RESET.md` (253 lines), the
committed canonical carrier
`kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`
(re-derived on disk: 324,869 lines, sha256
`bdf524daa7d3325e8460a2ea0c3ad0d84401904ca84e9cdd0721cb764d218c99`
-- see F-W21CF9-REV-1 for the recorded-vs-committed
mismatch), the sidecar
`kernel/logs/solo-integration/w21-cf9-reset.cmd.txt`, the
host pins `kernel/tests/r01a-host/src/r_w21_cf9_reset.rs`
(7 tests), and the merged source at tip. Cross-log control
re-derived on the committed w21-console-open carrier
`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`
(142,351 lines).

**VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 4 notes.**

Every mechanism claim re-derives SOUND end to end from the
committed artifacts: both native reset doors went e2e on
real guest PIO in one boot session -- `cf9rst cf9` wrote
0x02 then 0x0E to 0xCF9, the model's bit2-assert arm
(`v & 4 != 0`, faithful to QEMU `ich9_rst_cnt_write`)
latched `w17r reset req cf9 v=14`, SYS_VM_RESET committed
gen=1, and gen-2 reached userspace; `cf9rst kbd` polled
0x64 (the 0x04 status arm answers IBF-clear, so the poll
exits on the first read) then wrote 0xFE, the 8042 pulse
family predicate (`v >= 0xF0 && v & 1 == 0`) latched
`w17r reset req kbd v=254`, committed gen=2, and gen-3
reached userspace; gen-3's own stock `reboot -f`
(BOOT_EFI -> BOOT_BIOS on the HW-reduced FADT) parked on
the named bound `w9 tight-loop bound: 4096 exits` -- the
third triple honestly never composing as a counted w17r
req. The census needles verify verbatim
(`w17r done: reqs=2 kbd=1 cf9=1 triple=0 commit=2 defer=2
refused=0 gen=2 pending=0 script=90/90`,
`w21cf9 done: d60=0 krd=1 kwr=1 f92=0 crd=1 cwr=2` --
exactly the probe's five touches), all ~30 cited line
numbers are byte-exact, the two reset-time map fixes are
real (`w17r stale unmap n=7`/`n=5`, moved-BAR3 unmap,
armed-pin re-arm; gen-2/gen-3 committed all their BAR3
writes with zero `bar3 map failed`), latch hygiene at
commit is honest (shadow, notify trackers, post-userspace
latch, uart queue all re-armed), and the merge carries
zero kernel/src/shared bytes. The single defect is a
canonical-artifact identity slip: the doc and sidecar
record sha256 `1ad080fd...` + 324,868 lines, but the
committed file hashes `bdf524da...` at 324,869 lines --
the record re-derives exactly on the file minus its last
line (QEMU's own stderr `terminating on signal 15`
landing on the redirected fd). Four notes cover the
run-tree base drift (the carrier predates w23-irq-storm's
census surface), an unexercised ~390-line diagnostic arm,
a per-device print budget that does not re-arm at commit,
and two compressed commit cites. Zero production-byte
edits by this review lane; authored surfaces are US-ASCII.

## C-1 Door semantics -- SOUND

CF9 arm (`linux_leg.rs:10920-10946`): every 0xCF9 write
shadows `w17r_cf9_shadow = v` (the readback arm at
:11342-:11347 returns `u64::from(w17r_cf9_shadow)`), and
the request latches only on `v & 4 != 0` -- matching
QEMU `ich9_rst_cnt_write` (latch `val & 0xA`, assert on
bit2). The trace shows the canonical sequence verbatim:
`w21rst door p=0xcf9 rd` (:118765), `wr v=0x2` SYS_RST
prep (:118777), `wr v=0xe` FULL_RST assert (:118789) ->
`w17r reset req cf9 v=14` (:118790) -> `SYS_VM_RESET
gen=1` (:118798) -> `w17r reset commit n=1` (:118799) ->
`w17r stale unmap n=7` (:118800). The 0x02 prep byte
shadows without firing -- the re-aim is the lane's one
model change and it is correct.

8042 arm (:10896-:10910): write to port 0x64 with
`v >= 0xF0 && v & 1 == 0` -- exactly the 8042 pulse
command family 0xF0..0xFF with bit0 clear = P20/CPU-reset
line pulsed (matches QEMU pckbd and the spec). The probe
wrote 0xFE: `w21rst door p=0x64 rd` (the IBF poll,
:210893) -> `wr v=0xfe` (:210905) -> `w17r reset req kbd
v=254` (:210906) -> `SYS_VM_RESET gen=2` (:210914) ->
`commit n=2` (:210915) -> `stale unmap n=5` (:210916).
The 0x64 read arm returns 0x04 (system flag set, buffers
empty) so the guest's `inb(0x64) & 0x02` poll exits on
the first read -- `krd=1` confirms one status read.

Decommit discipline (:9090 area): `w17r_pending` defers
while `w15_inj_in_flight` (`defer=2`, one per req), caps
at `W17R_MAX_RESETS=2`, refuses otherwise. `defer=2` is
honest -- one defer per req while an inject was in
flight.

## C-2 Script/FIFO machinery -- SOUND

`W21_DOOR_SCRIPTS = [b"cf9rst cf9\n", b"cf9rst kbd\n",
b""]` (:9031) with `w21_phase` advancing
`(w21_phase+1).min(len-1)` inside the commit arm and
`w21_script_off = 0` per generation. The feed chain at
both sites (serviced leg :1318-:1336, the park-service
struct site) gates w21 behind `w20` drained and w17
behind BOTH w20 and w21 drained -- the door bytes land
before the w17 reboot driver's `reboot -f` each boot, and
`uart_rx` is rebuilt fresh at commit (:9266), so the
claimed splice ordering is real. `w17r done script=90/90`
shows the w17 script fully drained in gen-3. gen-0
typed cf9, gen-1 typed kbd, gen-2 typed nothing --
generation numbering in the doc counts boot sessions,
the census `gen=` counts commits; self-consistent.

The probe's raw-COM1 banners land byte-interleaved on the
shared wire (`[guest] ... w21cif9 cfp9 pr=e` :118753,
`[guest] w2s1cf9 kbd` :210809) -- the doc names the
interleave honestly and the pins bind the trapped-io
trace instead of the garbled markers. Honest.

## C-3 Census + bound -- SOUND

Pre-dispatch touch census (:10629-:10638): per-port
per-direction counters ahead of all dispatch arms, first
24 touches printed as `w21rst door` -- exactly 5 printed
(1 cf9 rd, 2 cf9 wr, 1 kbd rd, 1 kbd wr), matching
`w21cf9 done: d60=0 krd=1 kwr=1 f92=0 crd=1 cwr=2` byte
for byte (the probe takes ioperm on 0x60..0x67 but never
touches the 0x60 data port -> `d60=0`).

The stock-path claim is verified at census level and
cross-log: zero trapped touches of 0x60/0x64/0x92/0xCF9
in the committed w21-console-open carrier (142,351 lines;
the only `0xcf9`/`0x64` hits are hex substrings inside
`w8 msr` values and a virtio cfg-read VALUE, not port
touches), and this lane's own run counts only the probe's
five.

Bound: `w9 tight-loop bound: 4096 exits at rip=0x9a039
class=6` (:324619) after `reboot: Restarting system`
(:302666); `w19 bound: triple past reset door` = 0 hits
(the arm is reachable but unfired -- the named bound is
the tight-loop guard). Tail: `w4 run done: exits=58830`
(:324818), census pair (:324842/:324845), teardown
(:324865).

## C-4 Reset-commit map hygiene -- SOUND

`w17r stale unmap n=7` (:118800, gen-2) / `n=5` (:210916,
gen-3) over the tracked route set; `bar3 committed` =
11 total = 3 gen-1 + 4 gen-2 (:137257/:138440/:139591/
:141572 incl. w13's moved-base re-commit) + 4 gen-3
(:229106..:233339); `bar3 map failed` = 0. The armed-pin
re-arm path (`let armed = *pin_slot != 0;` -> re-bridge
via `gmem_map(gmem, pin_slot, guest_gpa)` on the new
`w1x_bar3_pin_slot` state) and the moved-base unmap are
all present and shaped as documented. `member snap=3540p`
(:12523) + `member restored=3539p` (:118804/:210920)
confirm the W19SB_SNAP_FRAMES 5->8 widen; the stale
post-userspace latch (`w15_first_user_*` + streak) is
cleared in the same commit arm (:9397 area).

## C-5 Scope, bookkeeping, ASCII -- SOUND

Merge scope `2e7d60435..b738f8dc5`: zero `kernel/src` and
zero `shared/` bytes; `init/src/loader.rs` touches only
the sanctioned stage_span re-aim (comment + `limit: 4010`
-> `4014`, demand 126 = base 122 + w21 +4). Sorted MODS
(`r_w21_cf9_reset` at :12267) / ROWS
(`| w21-cf9-reset |` at :13125) / END decl
(`pub mod r_w21_cf9_reset;` at :20345, EOF). TRACK-U END
row present (:1135). Authored diff lines US-ASCII clean
(doc, pin, sidecar). Merge union resolution is clean --
TRACK-U/lib.rs conflict hunks carry both parents' admits.

## Findings

### F-W21CF9-REV-1 (m) -- canonical artifact identity does not pair the committed bytes

The lane doc (:183-184) and the sidecar CARRIER line
record `sha256
1ad080fd7d7baf578eb873e3fa1bd8367bb8f4a741e078216372b3718f01c15e`
and 324,868 lines on both surfaces. The committed file is
324,869 lines and hashes
`bdf524daa7d3325e8460a2ea0c3ad0d84401904ca84e9cdd0721cb764d218c99`. Re-derivation: `head -n 324868` of the
committed file hashes exactly the recorded value -- the
record pairs the serial payload, excluding the file's
last line `qemu-system-x86_64: terminating on signal 15
from pid 545081 ()` (QEMU's own stderr byte landing on
the same redirected fd after the teardown tail). Sibling
convention records the committed file's sha (the
w24-http-fetch carrier's recorded `fbdede72...` recomputes
to its committed bytes, and its file ends on a guest
line). The identity a reader recomputes off the repo does
not match the record -- an evidence-binding slip, not a
fabricated claim: every substantive needle verifies and
the hashed payload is a strict prefix of the committed
bytes. Corrected state: every surface recording the
carrier identity (lane doc + sidecar; TRACK-U row carries
none) names the committed file's sha256 + 324,869-line
count, or names the stderr-line exclusion explicitly
alongside the real file identity. Defect pin:
`defect_m_w21cf9_rev1_carrier_identity_pairs`.

### F-W21CF9-REV-2 (n) -- `tr_tbl` per-device print budget is not re-armed at commit

The commit arm re-arms every per-generation diagnostic
budget (uart queue, `w10_inject_log`, `w17_ipi_gate`,
`w14_{blk,net,rng}.tr_irq` at :9380-:9382, the w15
userspace latches, `w17r_cf9_shadow` at :9276) EXCEPT the
per-device `w14 tbl` MSI-X-table print cap
(`c.tr_tbl < 12`, :4732). Cumulative across generations:
this run printed 36 (never hit the 12-per-device cap, so
later gens still printed) -- a stale-budget class that a
longer run could starve. No claim falsified. Corrected
state: `tr_tbl` re-armed alongside `tr_irq`, or the doc
names the cumulative-by-design budget. Defect pin:
`defect_n_w21cf9_rev2_tbl_budget_rearmed`.

### F-W21CF9-REV-3 (n) -- run-tree census drift vs the merged leg, unnamed in the doc

The carrier ran on the lane's branch-point lineage
(`f474f9020`, disclosed in the sidecar) which predates
`7a96e1ac1` (w23-irq-storm): the merged leg prints
`w23 done:`/`w23 rte:`/`w23 pic:` unconditionally at
teardown (:13916-:13978), yet the committed carrier
contains zero `w23` bytes -- its teardown jumps
`w16intx done` (:324837) straight to `w15 sys done`
(:324838). Its `vec30=66` + 34 guest `No irq handler for
0.48` lines are the pre-fix masked-RTE fabrication storm
on all three generations (0x64 contract probe + 0x32
guest-internal are the two documented residual classes).
The evidence is byte-honest for the tree that produced
it, but a reader re-deriving the merged leg's census
surface from this log will misread the storm against the
post-fix model. Corrected state: the doc names that the
carrier predates the w23-irq-storm census/fix window (or
a post-rebase carrier replaces it). Defect pin:
`defect_n_w21cf9_rev3_run_tree_census_named`.

### F-W21CF9-REV-4 (n) -- ~390 lines of unexercised diagnostics ride the diff

`w21_vecirq_dump` (the late-park arm's dump block --
w21 bars/vecirq/rngtbl/pdevres/msixva prints) is reachable
only from the post-commit halt-wake path and produced
zero bytes in the committed run (0 hits for all five
print families). The doc never claims it fired -- honest
-- but the lane carries ~390 lines of diegetic-only
machinery nobody has seen emit. Corrected state: the doc
names the dump as unexercised-in-run machinery (or the
arm is exercised/trimmed). Defect pin:
`defect_n_w21cf9_rev4_vecirq_dump_unexercised_named`.

### F-W21CF9-REV-5 (n) -- the two commit cites elide the printed `@exits=` field verbatim-shaped

The doc cites `w17r reset commit n=1 gen=1` (118799) and
`w17r reset commit n=2 gen=2` (210915); the real lines
are `w17r reset commit n=1 @exits=19851 gen=1` and
`n=2 @exits=37165 gen=2`. Every other citation is
byte-exact; these two present a compressed,
non-greppable form verbatim-shaped. Corrected state:
cite the verbatim bytes (with `@exits=`) or drop the
`gen=` field so the cite greps. Defect pin:
`defect_n_w21cf9_rev5_commit_cite_form`.

## Evidence

`kernel/logs/rev-w21-cf9-reset/evidence-slices.log`
(verbatim needle slices + the sha re-derivation +
cross-log census check), `source-audit.log` (merge scope,
arm sites, latch hygiene, run-tree census drift), and
`suite-failed-diff.txt` (paired base-vs-HEAD FAILED-name
diff). Host pins:
`kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs` (the
`*_rederived` tests verify the claims above; the five
`defect_*` pins assert the corrected states and stay red
until the corr lane). Sidecar:
`kernel/logs/solo-integration/rev-w21-cf9-reset.cmd.txt`.

## Corrective addendum (corr-w21-cf9-reset)

All five findings are addressed on `corr/w21-cf9-reset`
(branched off the `wave1/integration` tip carrying this
review's merge, `949063eeb`). Finding text above is
unchanged; each row names where the correction landed. Four
closures are doc/record-side (the impl lane doc
`docs/tracku/W21_CF9_RESET.md` and the impl sidecar
`kernel/logs/solo-integration/w21-cf9-reset.cmd.txt`);
F-W21CF9-REV-2 is a real diagnostic-budget re-arm in the
reset-commit arm (`vmm_smoke/src/linux_leg.rs`, the lane's
declared test domain). Zero `kernel/src`/`shared`/`init`/
`tools` bytes. No corrective carrier re-run is owed: every
finding is a record/narration slip or a bounded diagnostic
budget -- the committed carrier stays the runtime evidence
under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W21CF9-REV-1 | CLOSED | Both recording surfaces now pair the committed bytes: the lane doc's canonical-log line and the impl sidecar's CARRIER line name sha256 `bdf524daa7d3325e8460a2ea0c3ad0d84401904ca84e9cdd0721cb764d218c99` at 324,869 lines, and both name the earlier record as the payload minus the file's last line (QEMU's own stderr `terminating on signal 15` on the redirected fd; `head -n 324868` re-derives `1ad080fd...` exactly). The sidecar carries a `# CORRECTED by corr-w21-cf9-reset` header. Re-derived live in `corr_rev1_carrier_identity_repaired` (sha256sum + wc -l recomputed off the committed file). |
| F-W21CF9-REV-2 | CLOSED | Real fix, not narration: `w14_blk.tr_tbl = 0;` / `w14_net.tr_tbl = 0;` / `w14_rng.tr_tbl = 0;` now re-arm in the reset-commit arm alongside the `tr_irq` re-arms -- the `w14 tbl` MSI-X-table print cap (`c.tr_tbl < 12`) is per-generation again like every sibling diagnostic budget. `w14_con` polls no table (cfg-only census) and carries no budget to re-arm. Re-derived in `corr_rev2_tbl_budget_rearmed` (the cap, the three re-arms inside the commit-arm window, and the arm ordering re-read off the leg source). |
| F-W21CF9-REV-3 | CLOSED | The lane doc's new evidence-hygiene disclosures name the run-tree delta verbatim: the carrier ran on the `f474f9020` branch-point lineage predating `7a96e1ac1` (w23-irq-storm), the merged leg prints `w23 done:`/`w23 rte:`/`w23 pic:` unconditionally at teardown, the committed log carries zero `w23` bytes (teardown jumps `w16intx done` to `w15 sys done`), and its `vec30=66` + 34x `No irq handler for 0.48` lines are the pre-fix masked-RTE fabrication storm to be read as run-tree drift, not a merged-leg regression. Re-derived in `corr_rev3_run_tree_census_named` (leg print sites re-read, carrier re-censused: zero `w23` hits, `vec30=66` + 34x `0.48` verified). |
| F-W21CF9-REV-4 | CLOSED | The lane doc now names the machinery unexercised: `w21_vecirq_dump` (~390 lines, the `w21 bars`/`vecirq`/`rngtbl`/`pdevres`/`msixva` print families) is reachable only from the post-commit halt-wake arm (`w15_halt_probe_pending && exits - w17r_gen_exits >= 12_000`) and produced zero bytes in the committed run -- no claim depends on its output. Re-derived in `corr_rev4_vecirq_dump_named_unexercised` (single call site re-read off the leg, all five families re-censused to zero hits on the carrier). |
| F-W21CF9-REV-5 | CLOSED | The lane doc now cites the commit lines verbatim -- `w17r reset commit n=1 @exits=19851 gen=1` (118799) and `w17r reset commit n=2 @exits=37165 gen=2` (210915); no elided `commit n=1 gen=1`/`n=2 gen=2` form remains. Re-derived in `corr_rev5_commit_cites_verbatim` (both verbatim lines re-grepped off the carrier and off the doc). |

Defect pins:
`defect_m_w21cf9_rev1_carrier_identity_pairs`,
`defect_n_w21cf9_rev2_tbl_budget_rearmed`,
`defect_n_w21cf9_rev3_run_tree_census_named`,
`defect_n_w21cf9_rev4_vecirq_dump_unexercised_named`, and
`defect_n_w21cf9_rev5_commit_cite_form` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs`.
