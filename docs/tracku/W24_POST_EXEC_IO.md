# W24 -- post-exec-io: closing the post-exec session bound

Lane verdict: **FIXED on the bound; PARTIAL on the staged-dd
illustration** -- the dead-park class is closed (no `w15 park
bound:` ever printed; the guest executed `cf9rst cf9` verbatim and
reset past the canonical freeze), while the literal `dd` retire
echo is unobserved in stock order (reset-preempted by design)
and a NEW residual bound surfaced on generation 2 (named below).
Evidence logs:
`kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log`
(the FIXED-state canonical carrier -- fix code only, probes reverted)
and `kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log`
(the occupancy-probe record -- the `w24` instruments are reverted
before commit; the log is the lane's verbatim mechanism evidence).

## The bound being closed (from w24-init-progress)

The merged-tip carrier parked the guest at the post-exec session: the
staged `/bin/sh` commands execute (dd pid 60 `st=0x102`, od pid 61,
dd's 16 KiB sector-0 readahead bio `w11 svc type=0 sector=0x0
bytes=16384 status=0`, used entry guest-visible `um=2`, MSI 0x25
committed `w10 inject vec=0x25 exits=60025 ok=1`) yet two consumer
legs never landed:

1. **COM1 silent after `w21 conprobe done`** -- zero post-exec bytes on
   the wire (no `# ` prompt, no `w13-rx`/`w14-done`/`w20-alive` echo).
2. **The blk completion never retires** -- `um=2` published, `ok=1`
   committed, yet dd stays `st=0x102` and the used entry is never
   consumed.

## The wire-state facts (frozen logs, exit-exact)

- Last COM1 byte: `[guest] w21 conprobe done`.
- Last IER arm `0x7` (RDAI|THREI|RLSI) before the bound; no `0x5`
  (drain+re-arm) cycle ever followed.
- Last TSCD arm ~exit 59975; `due=25315 fires=25315` at bound -- every
  armed deadline fired and committed; `pend=0x0 irr=0x0x0`, `apolls=0`
  (park took the disarmed arm: tsc_deadline stayed 0 for all 2048
  polls -- the guest never re-armed its tick after the last fire,
  consistent with pid1 in wait4 + dd in D-state and nothing else to
  schedule).
- `w14 irq inject addr=0xfee00000 data=0x25` + `w10 inject vec=0x25
  exits=60030 ok=1` (probe run; canonical: exits=60025).
- `w21 blk ring ai=2 last=2 used=2 uev=1 af=0x0 eold=2 md=0x25
  mc=0x0 ma=0xfee00000 ab=0x465c800 ub=0x465c940 um=2 uf=0x0
  ul=0x1001` -- the publish is byte-correct guest-side (id=chain.head
  + len + used.idx ordering, `queue.rs::complete`). The `w24 uring`
  slot dump shows used[0] `id=0x0 len=0x1001` and used[1]
  `id=0x0 len=0x4001` -- exactly the two published completions
  (the 4 KiB boot read and the 16 KiB+1 readahead).
- `w21 vecirq v=0x25 ... irq=31 ... ks=1` -- the guest's own
  /proc/interrupts count for vector 0x25: **dispatched exactly once**
  (the boot-time request). The second committed delivery never
  reached `do_IRQ` at all -- not a stale ring, not an index mismatch:
  the guest never saw the vector.
- `w16 task` census at the bound: pid 1 `sh` `ax=0x3d` (wait4 --
  waiting on the dd child), pid 60 `dd` `st=0x102` (D-state on the
  bio), pid 61 `od` `st=0x1` (pipe-read waiting on dd's output).
- `w16 done: window_exits=4` all run; `w16 def` (the tail-requeue
  branch's print, budget 400) **count = 0 the entire run**; zero
  entry-fail exits (VMX reason 0x21..0x24) all run;
  `w16intx ... defer=0` -- the door refused no commit all run.

## Root cause -- leg (a): silent COM1

COM1 is never structurally dead. `w24 uart ... thr=13119` -- 13,119
guest bytes reached the TX port across the run, and `dllwr=3` counts
only the early DLAB-window writes (the divisor latches at init);
`lcr=0x13` at the bound has DLAB clear. The post-conprobe silence is
not a routing or port-failure bound: stdout is `/dev/console` ->
ttyS0 verbatim (`init`: `exec /bin/sh < /dev/console > /dev/console
2>&1`), and nothing was pending to print -- the staged script's
foreground `dd` held the pipeline (the shell cannot reach the
`echo w14-done` byte position until the D-state child exits), and
every later script byte (already delivered, `rx_delivered=583`) sits
behind that wait in the shell's parse. The silence is the SYMPTOM of
leg (b), not a second bound.

## Root cause -- leg (b): unretired blk completion

The committed vector stranded between the door and the guest's
dispatch -- a consume-side starvation class, not a ring defect:

1. The blk svc published `um=2` and emitted `Inject{0xfee00000,
   0x25}`; `msi_write` latched it; the pre-match arm committed
   `vm_inject_interrupt(0x25)` ok=1 at exit 60030. The kernel staged
   `staged_inject = 0x25` (slot proven free by the `ok=1`).
2. Between the commit (exit 60025) and the hlt exit at
   0xffffffff822b56ce the run produced 42 counted exits --
   **every single one reason=0x0** (exception class: the
   demand-fault storm -- 41 at advancing userspace rips plus one
   at kernel rip `0xffffffff822ac270`, a CPL0 #PF `err=0x2`; each
   carrying its own reflected 0xe commit).
3. Each entry's consume evaluated the staged 0x25 against the
   deliverability gate (`intst & 7 == 0 && rflags.IF`), and it lost
   its head slot early in the storm -- either a deferred-park
   repark that aged out (`deferred_vector` -> age++ -> demote at
   33) or a `vec<32` commit demoting the staged ext-int head --
   and landed in **`staged_inject_tail`**. The tail promotes to
   head ONLY on an entry whose staged+pending slots are both
   empty -- but every post-commit entry's head was a fresh 0xe
   reflect (`ty=3` delivers unconditionally, no IF gate), so the
   ext-int never re-took the front. `w16 def = 0` rules out the
   running-block requeue branch, `ks=1` rules out delivery, and
   the `w24 injchk` probes name the residue class: at the bound
   the door's occupancy read was **empty both ways** (`v=0x78
   r=ok`, `v=0xe r=ok` -- neither `staged_inject` nor
   `pending_vector` held an occupant, and `inject_occupied`
   cannot see the tail). Stranded in the tail is the only consume
   branch consistent with every wire fact.
4. The guest's fault storm ended, it executed `sti;hlt` at
   0xffffffff822b56ce, and the entry stream stopped. Whatever the
   consume still held -- tail-stranded or parked -- no consume pass
   ever runs again: the park poll's only entry-forcer is the
   `w15_inj_in_flight` drain arm, and that flag clears at the FIRST
   counted exit after the commit (the model's "in flight" window ends
   one consume early -- exactly the gap between *consumed* and
   *delivered*).
5. Dead park: 2048 polls, `pend=0x0 irr=0x0`, LAPIC deadline unarmed,
   `w16intx park fire pin=2` masked-drops every ~48 polls (the
   cadence leg, a red herring), bound.

The bound is consume-side, not guest-side: the ring bytes are
correct, the handler is registered (`act=0xffff88800455ba80`), the
door commit succeeded -- the vector simply never landed on a
deliverable entry head before the entry stream dried up.

## The probe (occupancy-probe discipline -- reverted pre-commit)

- `uart16550`: `thr_fwd`/`dll_wr` write-side counters +
  `w24_probe_state()` (lcr/mcr/dll/scr/thr/dllwr).
- `linux_leg` bound dumps: `w24 aring`/`uring`, `w24 lapic`
  (lvtt/svr/tmict/tmcct/pend/dl/tsc/fires/duela/ipi), `w24 uart`
  (ird + probe state), `w24 hpet` (fired/cnt/claim); pid1 `ax=`
  orig_rax; `w24_due_last` exit stamp on every `take_due`;
  `w21_vecirq_dump` at the bound (per-vector kstat =
  /proc/interrupts counts -- `ks=1` is the guest's own dispatch
  ledger).
- `w24 injchk`: a door inject at the bound -- `InjectOccupied` iff
  the door still held a pending/staged vector (the tail is
  door-invisible). VERDICT `(ok, ok)`: both probes committed --
  the stage was empty, so the 0x25's strand is `staged_inject_tail`
  (the demote/rotation channel), not a deferred-park repark.
- Feed-gate order probe (diagnosis only): w14 queued right behind
  w13 so the dd-park bound lands on boot1 cheaply. NOTE -- an
  assumption this probe carried did not hold on the fixed run:
  `cf9rst` IS a real static binary in the initramfs (a raw
  ioperm+outb cf9 door writer), and on the release carrier's
  generation 1 it exec'd cleanly -- `w21rst door p=0xcf9 rd` then
  `wr v=0x2`, `wr v=0xe` -> `w17r reset req cf9` -> `SYS_VM_RESET`
  at exit 60936, BEFORE the w14 tail ran (the stock order puts dd
  last by design -- w24-third-reset-bound's deliberate
  `w13->w15->w20->door->w17->w14` FIFO so resets preempt the
  unbounded blk probe). On the BROKEN probe/canonical runs the
  `cf9rst` exec line never arrived at all -- the committed probe
  carrier carries zero `cf9rst`/`w21ctf9`/`can't access` hits;
  the dead-park froze the shell pipeline before the script's door
  exec was ever emitted, so dd ran to the bound because the
  strand starved it, not because a garbled write ate the exec.
  (The byte-garbled remnant `/bin/sh: can't access w21ctf9 cft9
  prye` is release-carrier-only -- gen-1's exec line there, at
  :344689.) The dd pipeline is therefore not reachable in stock
  order on any
  generation where a door exec survives -- the PARTIAL leg of the
  verdict.

## The close -- pending-cause re-post (model side; kernel/src frozen)

A queue event whose `ISR_QUEUE` bit still stands is a cause the
parked guest could not have retired -- the ISR byte clears only on
the guest's own read, and a parked guest cannot read it (under MSI
the guest never reads it at all, so the bit stands for the park's
duration -- the stride + cap bound the noise an already-retired
edge would make). While parked, the model re-posts the function's
last emitted `(addr,data)` MSI-X message on a bounded cadence
(`w24_reirq`: every 16 polls, max 8 per function), re-latching it
into the LAPIC's ipi latch where the park's own wake pick commits
it. For the proven strand class -- `staged_inject_tail` -- the
re-committed fresh head pushes to the tail's END while the tail's
OLDEST element rotates to the consume front (the `h>=32 && fresh`
rotation): the first drain entry after the re-post delivers the
stranded vector itself, and the re-post rides behind it as a
harmless duplicate edge (the guest's own `vring_interrupt`
no-op). On the fixed carrier the re-posts fired -- 32 `w24 reirq`
prints total (8 rounds x blk/net/rng/con): 29 inside the
canonical bound's own park (after `w21 conprobe done`) and 3 in
an early pre-conprobe park -- and the re-latched vectors
committed through the door as `w10 inject
vec=0x25/0x29/0x24/0x22 ok=1` plus the
LAPIC timer `vec=0xec`. (The `w15 wake` print is the wake pick's
own verbatim but its budget caps at 16 lines/run -- evidence pins
on the `w10 inject` commits instead, which are uncapped. For the
residual deferred-park class a
refused wake-commit now marks `w15_inj_in_flight` -- a door
refusal IS the occupancy report -- so the drain arm gives the
staged occupant the next entry; unexercised on this carrier,
kept for the class.)

Either way the consume stream resumes on a stalled door; a delivery
unblocks dd -> `echo w14dd` round-trips the device -> `w14-done`
prints -> verbatim console evidence. A delivered-then-reposted edge
is the guest's own `vring_interrupt` no-op; the budgets keep the
bound honest -- a dead guest still hits 2048 polls named.

## What the fixed carrier shows (verbatim)

- Gen-1, same exit window as the canonical dead-park: every
  transport's `ISR_QUEUE` stood -> `w24 reirq` fired 32 times
  (blk `v=0x25` x8, net `v=0x29` x8, rng `v=0x24` x8, con
  `v=0x21` x1 + `v=0x22` x7) -- 29 inside the bound's own park
  (after `w21 conprobe done`), 3 in an early pre-conprobe park;
  the re-latched messages committed `w10 inject ... ok=1`.
- The canonical bound never formed: zero `w15 park bound:` lines
  all run (canonical printed `2048 polls` at ~60075 exits).
- The guest stayed alive and EXECUTED staged commands past the
  bound point: COM1 carries `[guest] /bin/sh: can't access
  w21ctf9 cft9 prye` (the byte-garbled remnant line), then the
  real door exec -- `w21rst door p=0xcf9 rd @exit=60932` +
  `wr v=0x2` + `wr v=0xe` -> `w17r reset req cf9` ->
  `SYS_VM_RESET gen=1` -- a staged command's own door write, on
  the wire, past the freeze.
- Verbatim staged output on COM1 (leg a's evidence target):
  the `w21 d |` device-table rows (`/dev/console`, `hvc`,
  `serial_8250`, `pty_*`), `w21 conprobe done` on gen-1, and
  `veridian-ldd guest: w19 rngprobe end` on both generations.
- Block i/o kept retiring across the reset: `w11 svc` and
  `w14 irq inject` activity on both gens (gen-2's own boot reads
  svc'd `status=0` and consumed -- initramfs re-unpacked, conprobe
  re-ran) -- with one errored gen-2 queue submission named:
  `w11 svc err` at :344751, the first svc attempt after the
  gen-1 reset commit.

## Residual bound (named, for a follow-up lane)

Generation 2 froze mid-conprobe: the `w21 d |` dump stopped after
`serial_8250` (line 607077) and the log went silent for 30+
minutes while the host CPU burned ~100% -- ZERO VM-exits, i.e.
an exit-free runnable-side wait, not a park. The park-gated
re-post cannot reach a guest that never parks; if the wait is a
non-parked door strand (a committed vector consumed by neither
entry stream nor park), it is the same tail class one step
earlier in the pipeline. Harvested kill at 607,133 lines /
~109,125 exits. The `w14 done:` completion census and terminal
marker never printed -- the end-of-run census pins stay honest
about that.

## Regression legs in the same boot

Device enumeration intact across the run -- the `present:`
lines are gen-1 only (all five at :12594-12598; none printed
on gen-2): `w11 virtio-blk present: pci 00:02.0 id 0x1042`,
`w13 virtio-rng present: pci 00:04.0 id 0x1044`,
`w22 virtio-console present: pci 00:05.0 id 0x1043`; gen-2's
intactness is activity-evidenced -- `w14 irq inject` fires
across both gens, per-gen feeds re-arm (`w24 door fed gen=1`,
`w24 s17 fed gen=1`), `w19 rngprobe end` re-ran on gen-2, and
`w11 svc` traffic ran on gen-2. PARTIAL: the run was harvested inside the gen-2
residual wedge, so the end-of-run `dok=`/`fires=` census never
printed -- those asserts were dropped from the pin rather than
asserted blind.
