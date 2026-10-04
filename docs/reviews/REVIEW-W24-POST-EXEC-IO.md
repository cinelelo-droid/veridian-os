# REVIEW: w24-post-exec-io -- hostile independent re-derivation

Lane `rev-w24-post-exec-io` (branch `rev/w24-post-exec-io`).
Subject: `w24-post-exec-io` merged on `wave1/integration` at
`ee44fefe5` (impl tip `652e96c5e`). Doc
`docs/tracku/W24_POST_EXEC_IO.md`; carriers
`kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log`
(BROKEN-state bound, sha256
`3d6261f5a0787a9ed9f5ed294ed4c205dadd9616d0a18baa2c6e79c4a4682cc7`,
340,209 lines) and
`kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log`
(FIXED, sha256
`c3417c59f0d9ab704e4029d83fbeab90d10e38a2690c901271090dec2c77c477`,
607,133 lines) -- both match the committed `.cmd.txt` records;
impl pin `kernel/tests/r01a-host/src/r_w24_post_exec_io.rs`;
impl delta `vmm_smoke/src/linux_leg.rs` (the `w24_reirq`
pending-cause re-post + the refusal `w15_inj_in_flight` mark).

Basis: independent re-derivation from the committed carrier
bytes, the merged `vmm_smoke`/`kernel/src` sources, and the
merge's own tree -- never the lane doc's own narration. Every
logged line quoted here was extracted from the committed log
bytes.

## VERDICT: REVISE -- 0 critical / 0 major / 4 minor / 2 notes

The mechanism claims are SOUND end to end, including all three
refutation targets (below). The strand diagnosis re-derives
verbatim: the door-occupancy probe verdict `(ok, ok)` at the
bound, `w16 def` never printed, `defer=0`, `ks=1`, zero
entry-fails, the `staged_inject_tail` consume-side strand named
by elimination, and the kernel machinery it names (`vm.rs`
exception-commit demote of a parked `>=32` head; `vmxrun.rs`
32-park aging demote + `h>=32 && fresh` rotation + tail-pop on
an empty head) is verbatim present. The FIX evidence re-derives:
32 `w24 reirq` prints fired, every reposted vector committed
`w10 inject ... ok=1`, zero `w15 park bound:` on the release
carrier, and the cf9 door chain `p=0xcf9 rd @exit=60932` ->
`wr v=0x2` -> `wr v=0xe` -> `w17r reset req cf9` ->
`SYS_VM_RESET gen=1` is verbatim on the wire. The PARTIAL leg is
honest: no `w14 done:` echo, gen-2's exit-free residual freeze
named. The probe instruments are provably reverted (zero probe
prints on the release carrier; no probe symbols in the committed
source).

The defects are all committed-evidence narration class: the doc
and TRACK-U print wrong counts and one carrier-fact
attribution that the frozen bytes contradict (F-1..F-4 below,
plus two notes). None of them touch the mechanism or the
FIXED/PARTIAL verdict.

## Per-claim re-derivation

### (a) The strand diagnosis -- VERIFIED (count defected, F-1)

- Door-occupancy probe verdict verbatim:
  `w24 injchk v=0x78 r=ok` + `w24 injchk v=0xe r=ok` at
  probe-log 340069-340070 -- at the bound a door inject of a
  fresh ext-int AND a fresh exception BOTH commit, proving
  `staged_inject`/`pending_vector` empty both ways and the tail
  door-invisible.
- `w16 def` (the tail-requeue branch print, budget 400): zero
  hits the entire probe run. `w16intx done: ... defer=0`: the
  door refused no commit all run. Zero entry-fail exits
  (reason 0x21..0x24) all run. `w21 vecirq v=0x25 ... ks=1`:
  the guest's /proc/interrupts ledger counted the boot-time
  request only.
- The exception-exit storm between the `vec=0x25` commit
  (`w10 inject vec=0x25 exits=60025 ok=1`, probe 339805) and
  the parking hlt at `rip=0xffffffff822b56ce` (probe 340021):
  **42** `reason=0x0` exits, not 41 -- 41 at advancing
  userspace rips plus ONE at kernel rip `0xffffffff822ac270`
  (a CPL0 #PF, err=0x2). Every one is a ty=3 exception commit;
  each commit demotes a parked `>=32` head into
  `staged_inject_tail` (`kernel/src/vm.rs` -- demote at
  `inject_interrupt_vcpu`, tail-dup absorb, ordinal-preserving
  `insert(0)` when `staged_inject_age > 0`), so the committed
  0x25 kept losing its head slot while the consume stream ran.
- The tail promotes to head only on an entry whose staged and
  pending slots are both empty (`vmxrun.rs` consume: pop
  `staged_inject_tail.first()` iff `head.is_none()`); every
  post-commit entry's head was the fresh 0xe reflect (ty=3
  arms unconditionally, no IF gate), so the ext-int never
  re-took the front. The storm ended at `sti;hlt`, the entry
  stream died, and the only park-side entry-forcer is the
  `w15_inj_in_flight` drain arm -- a leg-local flag cleared at
  the resume (declared 9444, cleared 10502, checked in the
  park loop 13540). Dead park verbatim: `w15 park bound: 2048
  polls without a deliverable vector if=1` at probe 340037;
  `w15 done: halt_entries=266 wake_deliveries=0
  resumed_exits=265 park_polls=2313 slot_drains=265`;
  `w24 lapic ... pend=0 dl=0 fires=25315 duela=59957`;
  `w23 done: ... due=25315 ... fires=25315 apolls=0`;
  `w23 rte: pend=0x0x0 irr=0x0x0`.
- F-1 (m): "exactly 41 counted exits -- every single one
  reason=0x0 ... demand-fault storm at advancing userspace
  rips" (doc claim 2 + TRACK-U "exactly 41 `reason=0x0`
  exception exits") is falsified on the frozen carrier: the
  count is 42, and one of them is a kernel-rip #PF at
  `0xffffffff822ac270`, not a userspace rip. The mechanism
  (each exit a fresh ty=3 reflect head) is untouched.

### (b) The FIXED evidence -- VERIFIED (census defected, F-2)

- `w24 reirq` prints on the release carrier: 32 total --
  blk x8 all `v=0x25`, net x8 all `v=0x29`, rng x8 all
  `v=0x24`, con x8 = `v=0x21` x1 (n=1) + `v=0x22` x7
  (n=2..8). Placement: 29 inside the canonical bound's own
  park (lines 340982-342333, after `w21 conprobe done` at
  339353) + 3 in an early pre-conprobe park (lines
  47752-47754: blk n=1, rng n=1, con n=1 `v=0x21`).
- The reposted vectors committed through the door:
  `w10 inject vec=0x29 exits=60237 ok=1` and further
  `vec=0x25/0x29/0x24/0x22 ok=1` commits post-repost (release
  340902-342333 region), plus the LAPIC timer `vec=0xec`
  (33 `ok=1` commits; one serviced-path refusal `ok=0` at
  `w16 irq-window exit @exits=60239` -- a different arm than
  the park wake-commit, see refutation 2).
- Zero `w15 park bound:` lines on the release carrier (the
  canonical dead-park never re-formed).
- The cf9 door chain verbatim: `[guest] /bin/sh: can't access
  w21ctf9 cft9 prye` at 344689 (the byte-garbled remnant),
  then `w21rst door p=0xcf9 rd @exit=60932` (344701), `wr
  v=0x2 @exit=60934` (344713), `wr v=0xe @exit=60936`
  (344725), `w17r reset req cf9 v=14 @exits=60936` (344726),
  `SYS_VM_RESET gen=1 total=1 ...` (344734) -- a staged
  command's own door write on the wire past the canonical
  ~60068 freeze.
- F-2 (m): "32 `w24 reirq` prints (8 rounds x
  blk/net/rng/con) inside the canonical bound's own exit
  window" (doc) and "32 `w24 reirq` prints fired inside the
  canonical bound window" (TRACK-U) falsified twice: only 29
  of the 32 fired inside that park (3 fired in an earlier
  park), and "con `v=0x22` x8" is wrong -- con reposted
  `v=0x21` once (its early-park n=1) and `v=0x22` seven times.
  The doc's own evidence claim inside the same sentence
  ("`w10 inject vec=0x25/0x29/0x24/0x22 ok=1`") is verbatim
  true.
- F-3 (m): "On the BROKEN probe/canonical runs the `cf9rst`
  exec line arrived byte-garbled (`can't access w21ctf9 cft9
  prye` class), so the door missed and dd ran to the bound" --
  on the committed probe carrier the exec line NEVER arrived:
  zero `cf9rst`/`w21ctf9`/`can't access` hits (the 34 `cf9`
  hits are hex substrings inside `w8 msr w0x6e0=` TSC values;
  the garbled remnant exists only in the release carrier at
  344689, the only log in the tree carrying it). The deeper
  truth the sentence gestures at is worse than "garbled": the
  dead-park froze the shell pipeline before the script's door
  exec was ever emitted -- dd ran to the bound because the
  strand starved it, not because a garbled write ate the exec.
- F-4 (m): TRACK-U "`w21 conprobe done` x2" -- the committed
  release carrier carries it exactly once (339353, gen-1;
  gen-2 froze mid-dump and never printed it).

### (c) The PARTIAL -- VERIFIED honest

- No `w14 done:`/`w14-done` COM1 echo anywhere post-bound on
  the release carrier (the single `w14 done:` at 37383 is the
  gen-1 pre-bound all-zero census; the run-end census never
  printed, matching the doc's own honesty note).
- Gen-2 residual verbatim: last `[guest]` line is `w21 d |
  serial_8250` at 607077; the tail is live VM-exit lines
  (0x1e EPT vios at advancing userspace rips + 0x20 TSC arms
  + 0xc hlt-window rips) that simply stop mid-conprobe --
  consistent with the named exit-free residual (the runner's
  30+-min silent observation is not log-decidable, and the
  doc says "harvested", which is the honest framing).
- The probe instruments are reverted: zero `w24 injchk`,
  `w24 uart`, `w24 aring`/`uring`, `w24 lapic`, `w24 hpet`,
  `w24 park:`, `w21 vecirq`, `thr_fwd`, `dllwr` prints on the
  release carrier, and none of `w24_probe_state`/`thr_fwd`/
  `dll_wr`/`injchk`/`w24_due_last` symbols in committed
  `linux_leg.rs` (the surviving `w21_vecirq_dump` predates
  this lane -- added by w21-cf9-reset `c1b5b8560`). The 48
  `w16 pfd` hits on the release log are a pre-existing w16
  diagnostic, not a lane probe.
- TRACK-U exit censuses exact: "~60,035 exits" == 60,035
  `VM-exit reason` lines on the probe log; "~109,125 exits"
  == 109,125 on the release log; both sha256s and line counts
  match the committed `.cmd.txt` files.

### (d) Regression legs -- VERIFIED (two notes)

- `w14 irq inject` activity on both gens (gen-1 x38, gen-2
  x5); per-gen feeds re-arm (`w24 door fed gen=0` @12817 /
  `gen=1` @68555; `w24 s17 fed gen=0` @15068 / `gen=1`
  @70809); `w19 rngprobe end` twice (277234 + 574455, both
  generations); `w11 svc` on both gens (gen-1 x38, gen-2 x2
  incl. one `w11 svc err` at 344751 right after the reset
  commit).
- F-5 (n): the doc's "Block i/o kept retiring across the
  reset" narration elides the one errored gen-2 queue
  submission (`w11 svc err` at 344751, the first svc attempt
  after the gen-1 reset commit) -- worth naming since an
  errored dispatch is exactly the class the gen-2 residual
  bound could ride.
- F-6 (n): "Device enumeration intact on both gens" cites
  `present:` lines that exist only on gen-1 (all five at
  12594-12598; zero present-lines on gen-2). Gen-2's
  intactness is real but activity-evidenced (irq injects +
  svc traffic), not line-evidenced -- the citation scope
  overclaims.

## Refutation pass -- all three targets survive

1. **MSI fidelity of `w24_reirq`.** The repost re-writes the
   function's last observed `(addr,data)` MSI-X message
   (latched in `w14_deliver`'s Inject arm) into the LAPIC's
   `msi_write` path, gated on `isr & ISR_QUEUE != 0` (the
   device still reports pending work), `reirq_tick % 16`
   stride, `reirq >= 8` cap -- so it can only re-assert a
   message the fabric itself emitted, only while the device's
   own ISR byte says the cause is unretired. Not silicon
   edge-faithful (real MSI does not re-fire without a new
   edge), but the doc names it honestly as a pending-cause
   re-post: a dropped notification is re-asserted rather than
   a fresh edge fabricated. The `(addr,data)` pair is the
   whole message -- same vector, same LAPIC target -- so the
   repost is byte-identical to the lost delivery, and the
   guest's own `vring_interrupt` absorbs a delivered-twice
   edge as a no-op. SURVIVES: faithful to the message-pending
   abstraction MSI consumer code actually implements;
   bounded (stride + cap), honest (named as model widening).
2. **The park arm's in-flight mark.** On a refused park
   wake-commit (`vm_inject_interrupt` returns
   InjectOccupied -- the door's own occupancy report), the
   arm now sets `w15_inj_in_flight = true` alongside
   `w16_deferred += 1`. Next poll, the sole drain arm
   (`w15_slot_drains += 1; w15_resume_pending = true; break`)
   resumes the vCPU so the committed occupant consumes at
   entry; the refused latch stays latched and retries behind
   it. The flag is leg-local (cleared at the resume site,
   10502) and is set on every commit path, so it means "a
   committed occupant awaits a consume entry" -- the only
   re-gate channel. Stale re-gating refuted: a false mark
   would require a refusal with no occupant, which the door
   cannot report (refusal IS occupancy). The one `ok=0`
   refusal observed on the release carrier (vec=0xec
   @exits=60239) is the serviced irq-window path, not the
   park wake-commit -- consistent with the doc's
   "unexercised on this carrier" scope. SURVIVES.
3. **uart consistency.** `w24 uart ... thr=13119 dllwr=3
   lcr=0x13`: the THR write census shows 13,119 guest TX
   bytes reached the port across the run, `dllwr=3` counts
   only early DLAB-window divisor writes, `lcr=0x13` at the
   bound has DLAB clear (8N1, divisor latched). The last IER
   arm is `w20 uwr off=1 v=0x7 @exit=59954` (RDAI|THREI|RLSI)
   with zero uart writes after it -- the guest stayed fully
   armed to receive; nothing re-programmed it into a
   drain-only `0x5` state. Combined with `rx_delivered=583`
   (the whole staged script delivered) and the census
   (pid1 `ax=0x3d` wait4, dd `st=0x102` D-state, od `st=0x1`
   pipe-read), the "silence was the foreground dd" claim is
   consistent with every committed byte. SURVIVES.

## Checked and waived (not findings)

- "Last TSCD arm ~exit 59975": the last `w8 msr w0x6e0` arm
  print sits at ~exit 59954 and the bound lapic dump carries
  `duela=59957` -- the `~` covers the ~20-exit miss either
  way. The printed `exits` counter reached ~60068 while
  `VM-exit reason` lines total 60,035 (33 exits counted
  without reason prints); "~60075 exits" for the freeze and
  "~60,035 exits" for the run are both inside `~`.
- `pend=0x0 irr=0x0x0` in the doc vs the printed `w23 rte:
  pend=0x0x0 irr=0x0x0`: cosmetic format paraphrase.
- `w15 wake` printed zero times on the release carrier --
  consistent with the doc's own 16-line-budget note; the
  evidence correctly pins on the uncapped `w10 inject`
  commits.
- `w16 pfd` prints (48) on the release carrier: pre-existing
  w16 fault-decode diagnostics, not lane probes.
- `kernel/src` is untouched by the lane delta (zero bytes at
  `652e96c5e` outside `vmm_smoke/` + evidence + pins) -- the
  claimed "model-side only" scope verified.
- The `staged_inject_tail` strand assignment is the only
  consume branch consistent with the empty-both-ways door
  read: `staged_inject`/`pending_vector` provably free
  (injchk ok,ok), `w16 def`=0 rules out the requeue branch,
  `ks=1` rules out delivery.

## Findings census

| id | sev | claim | committed truth |
|----|-----|-------|-----------------|
| F-W24PEI-REV-1 | m | "exactly 41 counted exits ... advancing userspace rips" | 42 exits; 41 user rips + 1 kernel-rip #PF `0xffffffff822ac270` |
| F-W24PEI-REV-2 | m | "32 `w24 reirq` prints ... inside the canonical bound's own exit window"; "con `v=0x22` x8" | 29 inside + 3 early-park; con = `v=0x21` x1 + `v=0x22` x7 |
| F-W24PEI-REV-3 | m | "the `cf9rst` exec line arrived byte-garbled" on BROKEN probe/canonical runs | probe carrier carries NO cf9 exec line at all; garble is release-only (344689) |
| F-W24PEI-REV-4 | m | TRACK-U "`w21 conprobe done` x2" | exactly 1 (gen-1; gen-2 froze mid-dump) |
| F-W24PEI-REV-5 | n | "Block i/o kept retiring across the reset" | gen-2 `w11 svc err` at 344751 unnamed |
| F-W24PEI-REV-6 | n | "Device enumeration intact on both gens" cites `present:` lines | all 5 `present:` lines are gen-1 (12594-12598); gen-2 is activity-evidenced |

Verdict basis: the mechanism, the strand diagnosis, the FIX
evidence, the PARTIAL honesty, and all three refutation
targets are verbatim-sound; the defects are doc/TRACK-U
narration over committed bytes (wrong counts, wrong carrier
attribution) that a corr lane heals in text only -- REVISE.

## Defect pins (expected-red until corr-w24-post-exec-io)

`kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs` pins the
re-derived green states above plus six `defect_*` pins that
assert the corrected doc/TRACK-U state and stay red until the
corrective lane lands:

- `defect_m_w24pei_rev1_exit_count_off_by_one` (F-1)
- `defect_m_w24pei_rev2_reirq_window_and_con_vector` (F-2)
- `defect_m_w24pei_rev3_probe_run_garble_never_arrived` (F-3)
- `defect_m_w24pei_rev4_conprobe_done_x1` (F-4)
- `defect_n_w24pei_rev5_gen2_svc_err_unnamed` (F-5)
- `defect_n_w24pei_rev6_present_lines_gen1_only` (F-6)

Evidence slices + source audit + the paired suite FAILED diff:
`kernel/logs/rev-w24-post-exec-io/`. Sidecar:
`kernel/logs/solo-integration/rev-w24-post-exec-io.cmd.txt`.

## Corrective addendum (corr-w24-post-exec-io)

All six findings are addressed on `corr/w24-post-exec-io`
(branched off the `wave1/integration` tip carrying this
review's merge, `46efd095a`). Finding text above is unchanged;
the table names where each correction landed. Every finding is
committed-evidence narration class, so every closure is a
doc-naming correction on `docs/tracku/W24_POST_EXEC_IO.md` or
the lane's TRACK-U row -- zero `kernel/src`/`shared`/`init`/
`libveridian`/`tools`/`vmm_smoke` bytes, and the frozen review
pin file carries zero bytes in the lane delta. No corrective
carrier re-run is owed: every byte the findings cite is already
on the two committed carriers (the probe log's 42-exit storm
window + zero cf9-exec hits; the release log's 29+3 repost
split, single `w21 conprobe done`, gen-2 `w11 svc err` at
:344751, and gen-1-only `present:` block), so the committed
carriers stay the runtime evidence under the frozen pins and
each correction's obligation is re-derived host-side by
`r_corr_w24_post_exec_io.rs` (window censuses re-parsed off the
frozen logs, the corrected sentences re-read doc-side).

| id | status | closure |
| --- | --- | --- |
| F-W24PEI-REV-1 | CLOSED | `docs/tracku/W24_POST_EXEC_IO.md` leg (b) step 2 now reads "42 counted exits" and names "41 at advancing userspace rips plus one at kernel rip `0xffffffff822ac270`, a CPL0 #PF `err=0x2`"; the TRACK-U row now reads "42 `reason=0x0` exception exits followed the `vec=0x25` commit (41 at advancing userspace rips + one CPL0 #PF at kernel rip `0xffffffff822ac270`)". "exactly 41" is gone from both surfaces. Re-derived in `corr_rev1_storm_42_and_kernel_rip_named` (the commit-to-hlt window re-parsed off the probe carrier: 42 `reason=0x0`, 41 non-`0xffffffff` rips, one `0xffffffff822ac270`). |
| F-W24PEI-REV-2 | CLOSED | The lane doc's close now reads "32 `w24 reirq` prints total ... 29 inside the canonical bound's own park (after `w21 conprobe done`) and 3 in an early pre-conprobe park" and the verbatim-evidence bullet now reads con "`v=0x21` x1 + `v=0x22` x7"; the TRACK-U row now reads "32 `w24 reirq` prints fired (29 inside the canonical bound's own park + 3 in an early pre-conprobe park; con reposted `v=0x21` x1 + `v=0x22` x7)". Re-derived in `corr_rev2_reirq_split_and_con_vectors_named` (the per-transport vector census + the conprobe-anchored 3/29 park split re-parsed off the release carrier). |
| F-W24PEI-REV-3 | CLOSED | The lane doc's probe note now reads "On the BROKEN probe/canonical runs the `cf9rst` exec line never arrived at all -- the committed probe carrier carries zero `cf9rst`/`w21ctf9`/`can't access` hits; the dead-park froze the shell pipeline before the script's door exec was ever emitted, so dd ran to the bound because the strand starved it" and scopes the byte-garbled remnant to the release carrier (:344689). Re-derived in `corr_rev3_probe_exec_never_arrived_named` (zero cf9-exec needles on the probe carrier; the single release-carrier remnant re-asserted). |
| F-W24PEI-REV-4 | CLOSED | The TRACK-U row now reads "`w21 conprobe done` x1 (gen-1; gen-2 froze mid-dump)". Re-derived in `corr_rev4_conprobe_done_x1_named` (exactly one print on the release carrier, preceding `SYS_VM_RESET gen=1`). |
| F-W24PEI-REV-5 | CLOSED | The lane doc's regression bullet now names the errored gen-2 queue submission: "`w11 svc err` at :344751, the first svc attempt after the gen-1 reset commit". Re-derived in `corr_rev5_gen2_svc_err_named` (the single `w11 svc err` post-reset, verified as the first post-reset `w11 svc` line). |
| F-W24PEI-REV-6 | CLOSED | The lane doc's regression legs now scope the `present:` lines to gen-1 ("all five at :12594-12598; none printed on gen-2") and name gen-2's intactness activity-evidenced (`w14 irq inject` on both gens, per-gen feeds re-armed, `w19 rngprobe end` re-ran, `w11 svc` traffic). Re-derived in `corr_rev6_present_lines_scoped_gen1` (all five `present: pci` lines verified pre-reset). |

Defect pins: `defect_m_w24pei_rev1_exit_count_off_by_one`,
`defect_m_w24pei_rev2_reirq_window_and_con_vector`,
`defect_m_w24pei_rev3_probe_run_garble_never_arrived`,
`defect_m_w24pei_rev4_conprobe_done_x1`,
`defect_n_w24pei_rev5_gen2_svc_err_unnamed`, and
`defect_n_w24pei_rev6_present_lines_gen1_only` assert the
corrected states and flip green on this branch with zero edits
to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs`.
