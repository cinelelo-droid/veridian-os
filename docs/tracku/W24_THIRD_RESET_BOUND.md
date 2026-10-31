# W24 -- the third-generation reset bound (`w24-third-reset-bound`)

The brief: root-cause and close the residual bound
`w21-cf9-reset` named -- on generation 2 (the third reset
attempt, the stock `reboot -f` path) the triple fault never
composed as a counted w17r reset req: the run landed on
`w9 tight-loop bound: 4096 exits` instead. Both earlier doors
(cf9 v=14, kbd v=254) latched reqs and committed; the third
identical mechanism did not. Why does the door bound arm fail
on gen>=2?

Canonical log:
`kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log`.
Parent evidence:
`kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`
(324,868 lines; the w21 lane's own committed run).

## Root cause (three stacked failures, all leg-side)

### 1. The deliverability cascade predicts; it never observes

`w19_deliver_verdict` decides whether a reflected exception can
be delivered by *probing*: does the vector's IDT gate translate
(`w19_gate_state`), is the push window's five-slot frame present
(`w22_push_dead` under the resolved site `w22_push_rsp`). A
`Miss` is the only dead evidence the cascade believes; a `Hole`
(gmap cannot read the table page) and a `Hit` are both treated
as deliverable.

On gen-2's stock reboot, the guest reached
`machine_real_restart`: trampoline pgd `cr3=0x9c000`, compat-32
code (`cs_ar=0xc09b`, L=0), the refused `wrmsr efer` at
rip=0x9a039 (`w21 efer wrmsr #GP` -- LMA stays on at
efer=0xd01), and the staged #GP's delivery faulted at the push
window (`qual=0x193d98`, inside `[rsp-0x28, rsp)` for
rsp=0x193da8). Every subsequent exit is the same delivery
faulting again: reason-0 exception, same rip, same vector. On
silicon each failed delivery advances the in-CPU cascade
(fault -> #DF -> triple) inside one pass; in our model each
bounce re-enters the leg and the verdict -- which only consults
its predictions -- kept answering Inject. 4096 replays later
the w9 tight-loop bound ended the run: the triple never
composed, so the w17r door never latched.

The leg observably cannot see the gap from its own inputs: the
kernel only surfaces `(class, p0=vector|err<<8, p1=0)` for
exception exits -- no exit qualification (the `qual=0x193d98`
in `[HYP]` lines is kernel-internal, never packed for the leg)
-- and the page-table walks the probes run check only the
present bit, not writability, and treat an unreadable
table page (`Hole`) as deliverable-by-default
("inconclusive-means-OK", the w19 design polarity). Whether the
true micro-fault is a not-present push page the walk misreads,
a read-only leaf a push cannot write (cr0.WP=0 aside), an
SS.limit violation the probes never model (compat-mode pushes
are ESP-relative and limit-checked), or a composed-model
translation shadow (the w19 PDPTR class) -- the cascade's
predictions cannot be made complete for all of them. The fix
therefore adds the *observed* layer, not another probe.

### 2. The door bound capped the door itself

`W17R_MAX_RESETS = 2` gates the commit arm, the Triple arm,
the BoundDoor arm, and the SHUTDOWN arm alike: even if a third
req had latched, `w17r_commit >= 2` would have dropped it
uncommitted (`w19 bound: triple past reset door`). The w21 log
carries `w17r done: reqs=2 ... commit=2 gen=2` -- the door was
simply out of budget.

### 3. The unbounded w14 blk pipeline starved the reset stream

Surfaced while re-running the carrier for this lane's fix --
the census below is an observation from those pre-fix re-runs,
not committed evidence (no committed log under
`kernel/logs/w24-third-reset-bound/` carries these numbers;
the lane dir holds the canonical post-fix cmd.txt/log pair
only): on
this payload/host the generation-0 guest parks dead
(`w15 park bound: 2048 polls without a deliverable vector
if=1`, exits=53480) with **every** staged input byte consumed
(`rx_in=583`, `rbr_reads=587`, `oe=0` -- the serial driver's
backup-poll drain pulled all of them) yet **nothing executed**:
`w17r done: reqs=0 commit=0`, no `w21rst door`, no echo,
`w20 done: rx_lines=0 prompt=0`.

The w16 task census names the wedge: pid1 `sh` blocked in
`wait4` (`do_wait`/`kernel_wait4`/`__do_sys_wait4` in the
kernel stack), pid=58 `dd` in `st=0x102` (TASK_KILLABLE --
`io_schedule`, a bio that never completes), pid=59 `od`
blocked on the pipe. Those are the w14 script's first pipeline
(`dd if=/dev/vda bs=1 skip=510 count=2 | od -A n -t x1`): its
bio reached the virtio-blk engine and completed model-side
(`w21 blk ring ai=3 used=3`, `w14 irq inject addr=0xfee00000
data=0x22` -- the used-ring MSI latched and committed,
`w10 inject vec=0x22 ok=1`), but the guest-side reap
did not finish inside the park's real-time budget. The guest
then halted with zero armed wake sources: no LAPIC deadline
pending (`peek_due` empty for all 2048 polls), PIT's ioapic
RTE[2] masked (`w23 fire pin=2 out=masked-drop`), PIC masked
(`pic_dlv=0`) -- a genuinely dry park, so the bound fired
honestly while `dd`'s completion was still mid-flight in the
guest's softirq chain.

Every later script byte -- the w15 net probe, the w20 shell
probe, the generation's `cf9rst` door write, the `reboot -f`
reset driver -- sat consumed-but-unread behind `dd`'s hang:
the tty read buffer held them, the shell never reached them.
Two consecutive runs landed identically (exits 53480 and
53477), so the stall is systematic for this payload/host
pairing, not timing luck. The w21 lane's own run escaped it
because its generation-0 pipeline completed inside the bound's
slack (~19.8k exits to the door vs our ~53.4k of probe churn
first).

## The fix (vmm_smoke only -- zero kernel/src bytes)

Four pieces, all in `vmm_smoke/src/linux_leg.rs` plus one
init-side span re-aim:

1. **The stale-delivery streak.** Post-commit exception exits
   carry (rip,vec) bookkeeping: `w24_dlv_streak` increments on
   consecutive exception exits at an identical (rip,vec) --
   identical rip means zero guest progress, so each one is one
   observed delivery fault. A guest-instruction exit
   (IO/MSR/UNKNOWN -- proof the staged inject landed and the
   guest executed) resets the streak; HALT/PAUSE parks,
   EXTERNAL_INTERRUPT deliveries, KICK/TIMER wakeups are not
   guest progress and leave it. The streak is per-boot state --
   it resets in the w17r commit block beside the other per-boot
   latches.
2. **Verdict promotion.** When the streak reaches
   `W24_DLVRY_BOUNCE_BOUND = 8` -- deep past the three cascade
   stages silicon walks -- a guard-first arm on the verdict
   match takes the Triple arm's own latch for an Inject or
   BoundDf verdict: the delivery has provably faulted on every
   stage, and the honest terminal is the reset door the
   hardware's cascade converges to. The arm prints
   `w24 dlvry: stale-delivery v=.. rip=.. streak=.. -> triple`
   then runs the identical req/commit path the deterministic
   Triple arm rides (`w17r reset req triple @exits=`). The
   scrutinee `let inj_vec = match w19_deliver_verdict` keeps
   its verbatim shape so the cascade's own review pins hold. The gate is surgical:
   post-commit only (`w17r_commit != 0` arms the counting), a
   supervisor delivery (`CPL0` -- a userspace demand-fault storm
   at one rip is a handler fixing pages between exits, not a
   dead delivery), and a trampoline-region rip (`< 0x100000` --
   the only code that ever runs there post-commit is the reboot
   teardown this bound names; a dead-delivery wedge elsewhere
   stays an honest residual under `w9`, not a silent promote).
3. **`W17R_MAX_RESETS` 2 -> 3.** The third boot generation
   exercises the same native reset the first two committed; its
   delivery collapse is a real triple the door must count.
4. **Feed-order fix: the unbounded probe rides the tail.** The
   input FIFO becomes `w13 -> w15 -> w20 -> door -> w17 -> w14`:
   the w14 blk-probe script (the only stream containing
   *unbounded* guest commands -- `dd`/`sync` bios that can park
   in `io_schedule` forever on a slow reap) moves behind the
   reset driver, so a guest-side blk stall can no longer starve
   the doors. The w15 probe's commands are all bounded
   (`udhcpc -n -q`, `ping -c1 -W2`) and the w20 probe is pure
   shell text, so both keep their evidence slots ahead of the
   doors; the reset still preempts the w14 pipeline by design
   -- in every generation the door or the reboot path fires
   first and `dd` is never reached. The cost is honest and
   visible: `w14 done` lines go quiet on this lane's log
   (a zero-work probe ledger, not a hidden failure).
5. **Span re-aim** (`init/src/loader.rs`): the w24 machinery
   added a PT_LOAD page -- `stage_span` 4014 -> 4015.

Plus a bounded forensic dump, `w24 dexc` (budget 12, once per
storm site on the first confirmed bounce, trampoline-region
rips < 0x100000 only): the reported vector+code, live
cr0/cr3/cr4/efer/idtr/gdtr, the full CS/SS/TR image (a
compat-mode push consults SS.limit, which the push probes
never model), the cascade's own gate verdicts for vec/8/14
with raw walk chains, the resolved push site, and every
push-window slot's raw chain -- so the logged evidence names
why delivery faults where the probes say alive, whatever the
micro-fault turns out to be.

And the bound-surfacing instruments that named failure class 3
above: `w24 door fed gen=<n> @exits=` / `w24 s17 fed gen=<n>`
feed-completion markers (one line per generation, when the
generation's door script and the reboot driver finish
staging), and a `w24 park:` dump inside the `w15 park bound`
arm printing the live uart state (ier/lsr/rbr/queue/hold/
reads/overruns/delivered/claim/line) plus every script offset
-- so a parked run names verbatim which bytes made the wire
and which state swallowed them.

## Evidence

All line numbers cite the committed carrier log
`kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log`
(1,089,452 lines; host KVM, smp1, 768M, release).

- Gen-0: `w24 door fed gen=0 @exits=12169` / `w24 s17 fed
  gen=0 @exits=14420` -> `w21rst door p=0xcf9 rd` / `wr v=0x2`
  / `wr v=0xe` -> `w17r reset req cf9 v=14 @exits=54099` ->
  `[VM] SYS_VM_RESET gen=1` -> `w17r reset commit n=1
  @exits=54100 gen=1`.
- Gen-1: `w24 door fed gen=1 @exits=61040` / `w24 s17 fed
  gen=1 @exits=63297` -> `w21rst door p=0x64 rd` / `wr v=0xfe`
  -> `w17r reset req kbd v=254 @exits=102834` ->
  `w17r reset commit n=2 @exits=102835 gen=2`.
- Gen-2 (the lane's target): `w24 door fed gen=2
  @exits=102836` / `w24 s17 fed gen=2 @exits=111764` -> the
  stock `reboot -f` path reaches the real-mode teardown with
  the IDTR torn down and faults a kernel #GP:
  `w19 wedge: rip=0xffffffff812d0590 cr0=0x80050033
  cs=0x10@0x0+0xffffffff`, `idt=0x0+0x0`, both gate walks
  `np:blim` -> the cascade's own deterministic verdict
  `w19 dlvry v=0xd -> triple` -> `w17r reset req triple
  @exits=150347` -> `[VM] SYS_VM_RESET gen=3` ->
  `w17r reset commit n=3 @exits=150347 gen=3`. The third
  native reset latches, counts, and commits -- verbatim.
- Gen-3: `w24 s17 fed gen=3 @exits=159271` -> the identical
  teardown composes `w19 dlvry v=0xd -> triple` again -> the
  now-exercised door bound answers it: `w19 bound: triple
  past reset door` (the fourth req, over the 3-cap).
- Tail: `w4 run done: exits=197859 guest_bytes=43451
  unsupported_msrs=0`, `w17r done: reqs=3 kbd=1 cf9=1
  triple=1 commit=3 defer=2 refused=0 gen=3 pending=0
  script=90/90`, `exiting; teardown via SYS_PROCESS_EXIT`.
  Zero `w9 tight-loop`, zero `w15 park bound`, zero
  `InjectOccupied` refusals (`refused=0`).

The mechanism that composed the third req on this carrier is
named plainly: the guest's reboot teardown cleared the IDTR
(`idt=0x0+0x0`, base and limit zeroed -- the
`machine_real_restart` real-mode IDT switch), so the
subsequent kernel #GP could not deliver *and* the #DF
escalation could not deliver -- both gate walks report
`np:blim` -- and `w19_deliver_verdict`'s own logic resolves
that state to `Triple` on the first pass. No delivery storm
occurred, so the stale-delivery promotion belt never fired
(zero `w24 dlvry:`/`w24 dexc` lines on this carrier). The
belt stays in-tree for the storm class the w21 carrier
exhibited (identical-rip replays with a still-mapped IDT);
whether this guest hits that class or the torn-IDT class is
timing-dependent -- w21's run reached the 0x9a039 trampoline
before faulting, this run faulted on a kernel-text rip
(0xffffffff812d0590) mid-teardown. What the reorder changed is
*that the reboot path executes at all*: both prior runs
starved every staged byte behind the w14 `dd` wedge.

The `w14 done` tail ledger (`in=4 out=0 wsec=0 ok=4`) is
boot-IO only: gen-3's `dd`/`w14dd` commands never ran because
the door bound ends the run at the bound site -- the probe
evidence is absent by design, exactly as the reorder's cost
section describes. The bound-surfacing instruments did their
job on the failing runs (the `w24 park:` dump named the
swallowed stream state) and print nothing on the fixed
carrier because no park bound fires.

## Honest residuals

- The promotion is an *observation* layer, not a prediction
  fix: the leg still cannot name WHICH delivery check silicon
  fails (the push-window leaf's W bit, an SS limit, or a
  composed-model shadow). The `w24 dexc` dump prints the
  verdict inputs verbatim so the residual is evidence, not
  theory.
- A `BoundDoor` verdict (vector the inject door cannot carry)
  already bounds on the reset door itself and needs no
  promotion.
- Pre-commit identical-rip exception storms (if any exist) stay
  un-escalated by design -- the promotion is post-commit only.
- The w14 blk pipeline's guest-side stall is *worked around*,
  not fixed: the bio/completion path between the virtio-blk
  used-ring MSI and the guest's `dd` reap is a real residual
  (the completion vector delivered `ok=1`; the reap side did
  not finish inside the park's real-time window). Tail-ordering
  the script removes the dependency this lane has on it; the
  stall itself -- a dry park the bound legitimately names --
  stays a named upstream bound for whoever owns the blk
  datapath.
- The w14 probe's evidence dies on this lane's log by design
  (the reset preempts it): the script still stages, its
  still-full offset shows in `w24 park:`, and `w14 done` reads
  as the zero-work ledger.

## Expected-red drift (integrator-owned)

Measured on the paired base-vs-head FAILED diff (base suite on
a clean `b738f8dc5` worktree: 562 failures; head: 570 on the
committed tree -- the 572 first recorded here was the dirty-tree
figure). The newly-red set this lane owes:

- `r_w21_cf9_reset::door_arm_semantics` -- the
  `W17R_MAX_RESETS: u64 = 2` literal cannot survive verbatim
  on the honest 2->3 raise; re-aim = the new `u64 = 3`.
- `r_w21_console_open::staged_door_contract` -- its
  `w14_script_off == W14_SCRIPT.len()` needle was the w15
  feed-gate's predecessor check; the reorder moved w14 to the
  tail so the gate now reads w13.
- Six merge-relative self-purity pins on the committed tree
  (r_rev_w16_nohz_broadcast::zero_production_bytes,
  r_rev_w16_unsafe_docs::bookkeeping,
  r_rev_w20_pdptr_shadow::zero_unowned_production_bytes,
  r_rev_w21_blk_write::zero_unowned_production_bytes,
  r_rev_w21_console_open::zero_unowned_production_bytes,
  r_rev_w22_blk_persist::zero_unowned_production_bytes) --
  their `merge-base HEAD origin/wave1/integration`..HEAD sweep
  asserts zero vmm_smoke/init bytes for THEIR lane's head, so
  any later lane that legitimately edits those dirs reads red
  by design; they green again at the next merge point.
  (The eight `review_bookkeeping` dirty-tree pins that were
  red pre-commit settled green at commit as predicted.)

Already-red siblings now carrying a second cause (stay red
either way): `r_w17_clean_reboot::commit_machinery_verbatim`,
`r_audit_merge20::merge_unions_verified`,
`r_rev_w17_clean_reboot::mechanism_verbatim_at_merge_tip`
(their own `u64 = 2` needles join the raise) and
`r_corr_w19_net_traffic::corr_rev6_stage_span_healed_upstream`
(stage_span literal 4014->4015).

Explicitly kept green: the promotion rides the verdict match's
scrutinee verbatim (`let inj_vec = match w19_deliver_verdict`
+ the multi-line call shape) as a guard-first arm, so
`r_w19_reset_trampoline::delivery_cascade_mechanism`,
`r_corr_w19_reset_trampoline::corr_rev1_escalated_inject_
carry_gated`, and `r_rev_w19_reset_trampoline`'s
defect_m_w19rt_rev1/rev2 pins stay green. Zero review-file
edits is the lane's hard bound; classified here and in the
sidecar.
