# REVIEW: W16-PF-DELIVERY -- hostile independent review

Lane reviewed: `feat/w16-pf-delivery` (PR #223) -- controlled
recoverable page-fault delivery into guest USERSPACE end to
end under the VMX leg: `VM-exit #PF -> inject door -> guest
IDT #PF entry with correct CR2 + error code -> guest resolves
and CONTINUES`, with four mechanical gaps claimed closed:
(1) CR2 shadow via `reported_pf_qual` + `vmx::write_cr2`,
(2) SDM error-code rule via `staged_inject_code` +
`staged_inject_tail Vec<(u8, Option<u32>), 4>`,
(3) exception-ahead-of-async ordering in the consume path,
(4) halt-swallow via `last_exit_hlt` clearing a stale
block-by-STI shadow. Reviewed at the semantic-union merge
commit `633a92069` ("merge: feat/w16-pf-delivery ->
wave1/integration (semantic union x corr-nohz)"; lane commits
`bb2c79db6` + `dc8b0339a` over base `e010e66e5`) -- the merge
carries corr-nohz's refusal machinery: inject arms refuse
`Err(VmmError::InjectOccupied)` on an occupied `staged_inject`,
the ext-int arm pairs the pf halt-swallow with nohz's
deliverability gate, running-blocked re-queues to
`staged_inject_tail`, halted/masked/phantom park to the staged
slot, and the lane's arm-level tail push was merged out as
unreachable (re-aimed pin). Read-only on production + lane
files; this lane adds review files only.

## Verdict: REVISE -- 0c / 2M / 2m / 3n

The headline claim re-derives SOUND: the canonical carrier
log `kernel/logs/w16-pf-delivery/carrier-release
.host-smp1-m768.log` verifies sha256
`b985ebbbb68e15fa0f790d8b5f4d697dff5e3b8db785a8961a7c0b6c175d
3158` (37,745 lines, both recorded verbatim), the probe chain
is verbatim and in order (`pfprobe touch
va=0x7f1b2b30a000` :34697 -> `VM-exit reason=0x0
qual=0x7f1b2b30a000 rip=0x401086` :34701 -> `touched wr`
:35133; `read va=0x7f1b2b30b000` :35684 -> `reason=0x0
qual=0x7f1b2b30b000` :35688; `touch2 va=0x7f1b2b30c000`
:36260 -> `reason=0x0 qual=0x7f1b2b30c000` :36264 ->
`touched wr2` :36706; `sink=0` :37097; `continued` :37518),
the census tail is verbatim (`w15 done: halt_entries=256
wake_deliveries=0 resumed_exits=255 park_polls=2048`
:37739; `user_exits=958 init_exits=958 first_rip=0x40216f
@exit=3908` :37740; `w16 done: pf_exits=232` :37741), every
mechanism exists in merged code as described, and all four
code-closed gaps behave as pinned where the log exercises
them. The falsification sweep mostly FAILED to break the
claim (receipt cannot be faked; the u64::MAX guard holds;
bit11 pairing is right; the bounce class is real invalid
guest state) -- but it surfaced one M-grade mechanism hole
the merge made permanent and one M-grade semantic inversion
the union introduced silently:

- **F-1 (M)**: the `w16 inj v=0xe` census literal means the
  OPPOSITE at merged truth -- the lane printed it behind
  `is_ok()` (each committed reflect; the canonical log's 48
  lines are commits because the log was produced by the lane
  build -- the merged tail prints `w16 done: window_exits=` /
  `w16intx done: io_raise=... defer=... credit=` never appear
  in it), while merged `linux_leg.rs` prints the identical
  literal inside the door-refusal `else` arm
  (`w16_deferred += 1`) and the surviving comment still reads
  "w16 inj marks each committed reflect". The pinned needle
  `leg_census_surface_present` stays green while the marker's
  meaning inverted -- the semantic union silently changed
  what a pinned artifact records.

- **F-2 (M)**: an armed event is silently dropped when the
  entry bounces. `w16 del vec=0x40 ty=0 rip=0x1000` :12160 --
  the event was consumed off `staged_inject` and written to
  `0x4016`; the entry bounced `reason=0x80000021` (invalid
  guest state; image `intst=0x0` -- the gate had passed it)
  at :12162; the bounce path only skips `advance_guest_rip`
  and the next entry's unconditional `0x4016` write replaces
  the armed event. `vec=0x40` appears exactly once in the del
  ledger and is never re-delivered or re-latched -- the same
  silent-loss class the deferred-latch machinery exists to
  kill, on a path it does not cover.

- **F-3 (m)**: bounce count miscount. Doc, sidecar, and
  TRACK-U say "Three `reason=0x80000021` ... bounces" while
  describing "one early at rip=0x1000, three retries at
  rip=0xffffffff81976cb6" -- 1+3=4; the log carries exactly 4
  occurrences (:12162, :33537, :33544, :33551) and exactly 4
  `entry-fail image:` lines. The headline figure undercounts
  its own described set.

- **F-4 (m)**: the printed-census claim is bound-exhausted
  before the evidence window. `w16 del` (bound 64) ends at
  :29531 and `w16 pfd`/`w16 inj` (bound 48) end at :32731;
  the probe window opens at :34697. The doc's "each user
  fault witnessed, armed, and delivered" (`w16 pfd` -> `w16
  inj` -> `w16 del`) describes a chain that physically cannot
  appear for the ring-3 faults it cites -- the probe evidence
  is exit-plus-progress only. The claim stands on that basis;
  the printed-chain narrative overstates coverage.

- **F-5 (n)**: gaps (2) and (3) are closed in code but
  unexercised in the canonical run -- `w16 def`=0, `[HYP] w16
  inject defer`=0, `irq-window exit`=0: the tail never held
  an element, promotion never ran, and under merged truth the
  only tail producer pushes `(vector, None)` so the tail's
  `Option<u32>` code slot is vestigial.

- **F-6 (n)**: tail-full drops are silent -- both
  `staged_inject_tail.push((vector, None))` (running-blocked
  defer) and `insert(0, (h, None))` (exception promotion
  demoting the ext-int head) discard the result under `let _
  =`, so at cap-4 full a vector evaporates unrecorded --
  against the "a refused collision class is louder, never
  silently queued" doctrine the merge comment itself cites.

- **F-7 (n)**: the tail can hold the same vector twice --
  door occupancy checks `staged_inject` + `pending_vector`,
  never the tail, so a same-vector re-commit while a copy
  sits deferred (a level-triggered re-assert or a second
  producer) yields a duplicate queue entry and a future
  double delivery.

Falsifications that did NOT hold: (a) the probe receipt
cannot be faked -- `touched wr`/`sink=0`/`continued` require
the faulting store and load to retire inside the guest, the
exit `qual` equals the announced VA so CR2 carried the right
address, no re-faults at any probe VA appear between exit
and resume (only `reason=0x1e` EPT churn at unrelated
GPAs), and a wrong-vector or code-less injection would have
bounced the entry (`vm_instruction_error=0x7` for ty=3
without bit11) or killed the probe -- none occurred; (b) the
halt-swallow is double-guarded -- on a fail-closed
`u64::MAX` vmread no write runs, `deliverable` reads false,
the vector parks on `deferred_vector`, and `deferred_ext`
reads false so the window is not armed; (d) the bit11 rule
is airtight -- code rides only vector-matched
`reported_exception`/`staged_inject_code`, the tail only ever
carries ext-ints (`(v, None)`), and any code-set vector that
somehow arrived code-free would fail loudly at VM-entry, not
silently; (e) the bounce CLASS is honestly identified
(invalid guest state, recoverable on retry, image lines
verbatim) -- only the count is wrong; (f) the union kept the
pinned mechanism surface intact except for the deliberately
re-aimed tail push and the silently inverted `w16 inj`
semantics (F-1).

## Re-derivations (zero trust, against committed artifacts)

### Claim: the numbers are verbatim -- SOUND

Every figure re-grepped and re-counted from the committed
canonical log, not trusted:

- `pf_exits=232` (`w16 done: pf_exits=232` :37741) -- the
  leg's counter of vec-14 exception-arm hits. Independent
  bound: 234 `VM-exit reason=0x0` total, of which at least
  one is vec `0x6` (`w16 del vec=0x6 ty=3` once) and the
  remaining two are non-14 exceptions the exit line does not
  name -- 232 sits inside the observable band.
- `user_exits=958 init_exits=958 first_rip=0x40216f
  @exit=3908 last_rip=0x479363` (:37740) -- verbatim; the
  `w15 userspace` excd dump at :32428 names the same
  `vec=0xe rip=0x40216f cpl=3` first fault.
- `halt_entries=256 wake_deliveries=0 resumed_exits=255
  park_polls=2048` (:37739) -- verbatim. `wake_deliveries`
  counts park-loop pick commits (0); the 255 are
  `resumed_exits` -- entries resumed into an in-flight armed
  wake committed during the previous exit's service, which is
  exactly the halt-swallow path (46 of the 64 printed `w16
  del` are `vec=0xec` arms at the `pv_native_safe_halt` rip
  `0xffffffff822b56cf`, the stale-STI-shadow site).
- Bounce ledger: 4 `reason=0x80000021` exits (:12162
  rip=0x1000 `intst=0x0`; :33537/:33544/:33551
  rip=0xffffffff81976cb6 `intst=0x0`) + 4 `entry-fail image:`
  lines; each followed by a `w4 exit 15 p0=0x80000021`
  uncounted flap and a clean retry (the run completes).
- Print ledgers: `w16 del vec=` =64 (bound; 12x0x30, 1x0x40,
  1x0x6 ty=3, 4x0xe ty=3, 46x0xec), `w16 pfd`=48, `w16 inj
  v=0xe`=48, `w16 def`=0, `w16 inject defer`=0, `irq-window
  exit`=0, `VM-entry failed`=0, `w4 exception vector=0x8`=0
  (zero #DF, zero triple fault).
- Generating binary: the log is the LANE build -- the merged
  leg's tail prints (`w16 done: window_exits=`, `w16intx
  done: io_raise=... defer=... credit=`) exist in merged
  `linux_leg.rs` (:7363-7413) and appear nowhere in the log;
  the log's tail is exactly the lane-head print set. Under
  lane-head semantics `w16 inj` printed behind `is_ok()` --
  the log's 48 lines are commit records, self-consistent
  with the doc; the inversion lives only in merged code
  (F-1).

### Claim: the four gaps closed in code -- SOUND (mechanism verbatim)

- CR2 shadow: `reported_pf_qual: Option<u64>` (vm.rs :610)
  latched from every vec-14 exit qualification (vmxrun.rs
  :807-809), restored via `vmx::write_cr2(cr2)`
  (vmx.rs :2041) inside `without_interrupts` on BOTH the
  vmlaunch and vmresume paths (vmxrun.rs :543-564), verbatim
  per-entry, never cleared -- correctly, since the guest's
  CR2 only moves at the next fault.
- Error-code rule: `staged_inject_code: Option<u32>` set at
  commit from the vector-matched `reported_exception`
  (vm.rs :1448-1518, both ModelOnly and Vmx arms identical),
  consumed with the head, and the entry writes
  `(vector | ty<<8 | ((ty==3 && code.is_some())<<11) |
  1<<31)` + `0x4018` unconditionally (vmxrun.rs :~430,
  :509-512). bit11 sets iff ty==3 AND a code exists -- the
  SDM code set {8,10,11,12,13,14,17,21} can only arrive
  carrying its code, and a hypothetical code-free
  code-vector fails loudly at VM-entry error 7, not
  silently. NMI (ty=2) and ext-int (ty=0) arms pair nothing.
- Ordering: consume path vmxrun.rs :278-316 -- `staged.take()`
  -> `pending_vector.take()` -> `head = staged.or(pending)`
  (dedup-safe: the door sets both to the same vector); empty
  head pops `tail.remove(0)`; a `h >= 32` head with an
  exception in the tail swaps via
  `position(|(v,_)| *v < 32)` -> `remove` + `insert(0)`;
  the `v == hv` reported-exception merge pairs the code.
  Exception-in-tail beats armed ext-int head -- the ordering
  claim holds in code (unexercised: F-5).
- Halt swallow: `last_exit_hlt` latches per-run on
  `Ok(VmExit::Halt)` (vm.rs :1801); the ext-int arm
  (vmxrun.rs :377-441) reads `guest_intst = vmread(0x4824)
  .unwrap_or(u64::MAX)`, and `halted && guest_intst & 0xf
  != 0` clears the stale shadow `vmwrite(0x4824,
  guest_intst & !0xf)` ONLY behind `guest_intst !=
  u64::MAX` -- the fail-closed read is never written (F-(b)
  verified). `deliverable = intst & 0b0111 == 0 &&
  rflags & 0x200 != 0` (nohz's gate); running-blocked
  pushes `(vector, None)` to the tail + arms the window;
  halted/masked/phantom parks to `staged_inject =
  deferred_vector`; NMI blocked-by-NMI defers unarmed;
  exceptions deliver unconditionally.

### Claim: merged union dropped a leg -- MOSTLY SOUND (F-1, F-2)

Every pinned mechanism survives the merge: the tail-push pin
was re-aimed with an honest comment, the refusal arms are
where the merge says they are, and the consume/park/window
code is verbatim. Two holes: the `w16 inj` literal's meaning
inverted without any marker change or comment update (F-1),
and the entry-bounce path still drops an armed-and-consumed
event (F-2) -- a drop the deferred-latch machinery cannot
see because the vector left the latches before the bounce.

## Findings

### F-W16PF-REV-1 (M): the `w16 inj` census literal means refusal at merged truth

The lane build printed `w16 inj v=0xe` inside the
`vm_inject_interrupt(vm_cptr, vec8).is_ok()` arm -- each
COMMITTED reflect (lane head `dc8b0339a`, exception arm).
The canonical log's 48 lines are that build's commit
records. Merged truth prints the identical literal inside
the `else` arm -- the REFUSED reflect, beside
`w16_deferred += 1` (linux_leg.rs :6930-6937), while the
declaration comment at :4260 still reads "w16 inj marks
each committed reflect" and the lane doc's chain read
(`w16 pfd -> w16 inj -> w16 del`, "witnessed, armed, and
delivered") describes commit semantics. The frozen pin
`leg_census_surface_present` asserts only the literal's
presence, so it stays green across the inversion. Any
re-derivation on merged code reads refusals as commits.
Correct state: the commit marker prints behind `is_ok()`
again and the refusal arm carries its own named marker (or
no print, letting `w16_deferred` count) so that `w16 inj`
never appears on a path that did not commit.

### F-W16PF-REV-2 (M): an armed event dies silently on an entry bounce

Verbatim (:12160-12162):

```
[HYP] w16 del vec=0x40 ty=0 rip=0x1000
[HYP] VM-entry vmresume phys=0x2c3f000
[HYP] VM-exit reason=0x80000021 qual=0x0 rip=0x1000 -> stop
[HYP] entry-fail image: efer=0x0 entry=0x11fb intst=0x0 ...
```

`w16 del` fires when the event is WRITTEN to `0x4016`
(census definition: "each event the entry actually
writes"). The entry then failed the guest-state check --
`reason=0x80000021` with `intst=0x0` (deliverability had
passed legitimately) -- and the consumed `staged_inject`
slot was already empty. The bounce path only skips
`advance_guest_rip`; nothing re-latches the vector, and the
next entry's unconditional `0x4016` write replaces the
armed event. `vec=0x40` appears exactly once in the whole
del ledger and is never delivered again. This is the same
silent-loss class the lane's own deferred-latch family
exists to kill -- here the loss happens AFTER the write,
outside every latch the machinery watches. Correct state:
on `entry_failed`, the consumed head (+ its code and the
paired `reported_exception` if that was its source) is
re-latched into `staged_inject`/`staged_inject_code`, or an
explicitly-named bounce-drop census marks the loss.

### F-W16PF-REV-3 (m): the bounce count undercounts its own described set

Doc, sidecar, and TRACK-U all write "Three
`reason=0x80000021` invalid-guest-state entry bounces are
observed (one early at `rip=0x1000`, three retries at
`rip=0xffffffff81976cb6`)" -- the parenthetical itself
describes 1+3=4 events, and the log carries exactly 4
occurrences and 4 `entry-fail image:` lines (see ledger in
Re-derivations). The classification is honest (invalid
guest state, recoverable, retry lands); the count is wrong
under either reading ("three" vs 1+3). Correct state: the
text says four (or "one early + three retries" without the
"Three" head count).

### F-W16PF-REV-4 (m): the printed witness chain is bound-exhausted before the evidence window

`w16 del` prints a bounded 64 (last :29531), `w16 pfd` and
`w16 inj` a bounded 48 (last :32731). The probe window --
the claim's evidence -- opens at :34697. The doc's delivery
chain "`w16 pfd ...` `w16 inj v=0xe`, `w16 del vec=0xe
ty=3` -- each user fault witnessed, armed, and delivered"
describes prints that cannot exist for the ring-3 faults it
cites; what the window actually carries is `announce ->
reason=0x0 exit with qual=VA -> progress prints`, which IS
sufficient (F-(a) verdict) but is not the cited chain. The
four vec-0xe `w16 del` prints (:12495-21668) are all
kernel-rip faults, none ring-3. Correct state: the doc
scopes the printed chain to the pre-window census or names
the bounds.

### F-W16PF-REV-5 (n): the queue-side gaps are closed in code, unexercised in evidence

`w16 def`=0: no running-blocked defer ever pushed to the
tail, so `staged_inject_tail` never held an element, the
exception-promotion never ran, and the tail's code slot
never carried a code (under merged truth its only producer
pushes `(vector, None)` -- the `Option<u32>` is vestigial;
the lane's code-carrying push was merged out as
unreachable). The claims hold as code-review claims; the
canonical run demonstrates gaps (1) and (4) but not (2)/(3).

### F-W16PF-REV-6 (n): tail-full drops are silent

`let _ = (*vcpu).staged_inject_tail.push((vector, None))`
(running-blocked defer) and `let _ = ...insert(0, (h,
None))` (promotion demoting the ext-int head) both discard
`Result` -- at cap-4 full the vector evaporates with no
census and no error, contradicting the "refused collision
class is louder, never silently queued" doctrine the merge
comment cites to justify the re-aim. Latent in the
canonical run (def=0). Correct state: the push/insert
result is checked -- refuse, park, or count the drop.

### F-W16PF-REV-7 (n): the tail can hold the same vector twice

Door occupancy (`cap/space.rs` :11312-11392) tests
`pending_vector.is_some()` plus per-vCPU
`inject_occupied` (staged_inject) -- never the tail. A
vector deferred to the tail is therefore invisible to the
door: a second commit of the same vector (a level-triggered
re-assert while blocked, or a second producer) lands a
duplicate queue entry, and both copies deliver. Not
exercised; exotic but structurally open. Correct state:
the tail participates in occupancy/dedup, or the doc names
the edge.

## Verbatim evidence

`kernel/logs/rev-w16-pf-delivery/` carries verbatim slices
of the canonical log: `evidence-bounce1-vec40-drop.log`
(the armed-then-bounced vec=0x40 sequence), `evidence-
bounce-ledger.log` (all 4 `reason=0x80000021` + 4
entry-fail images + probe-window exits),
`evidence-census-bound.log` (the tail of the `w16 del` /
`pfd` / `inj` ledgers, all ending before :32731),
`evidence-probe-window.log` (the full
touch/read/touch2/sink/continued chain), and
`evidence-census-tail.log` (the three `done:` lines).

## Lanes' rules observed

Review files only: this doc + the evidence slices above +
`kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs`
(expected-red `defect_*` pins asserting the corrected state
for F-1/F-2/F-3/F-4/F-6, plus green re-derivation pins for
the claims that held) + `pub mod` admit at lib.rs END +
sorted MODS/ROWS inserts + TRACK-U `| w16-pf-delivery-rev |`
END row + sidecar `kernel/logs/solo-integration/
rev-w16-pf-delivery.cmd.txt` + `.gitignore` negation for
this directory's `*.log`. Zero production/lane bytes.

## Corrective addendum (corr-w16-pf-delivery)

The corrective lane `corr/w16-pf-delivery` (branched off
`wave1/integration` tip `db3121b0e`, the merge commit this
review examined) lands the fix each leg/doc-scope defect pin
names: rev1/rev3/rev4/rev5 flip green on that tree with zero
edits to this file's findings or the review pin file. The
`kernel/src` machinery findings -- rev2's entry-bounce
re-latch, the tail-mechanism half of rev5, rev6's silent
tail-full drops, rev7's tail-blind door occupancy -- are
assigned to the `w17-inject-starvation` lane, which rewrites
that queue machinery; this lane records the assignment and
touches no `kernel/src` byte.

| id | status | closure |
| --- | --- | --- |
| F-W16PF-REV-1 | CLOSED | `w16 inj` prints behind `is_ok()` again -- only committed reflects carry it; the refusal `else` arm prints its own `w16 ref` literal beside the `w16_deferred += 1` bump (substring-distinct: `w16 inj-defer` would have kept the banned `w16 inj` substring inside the pin's 1,500-byte post-else window), and the census declaration comment names both markers; `r_w16_pf_delivery::leg_census_surface_present` holds verbatim on the retained literal, so no pin re-aim was owed |
| F-W16PF-REV-2 | ASSIGNED-TO-W17 | the `entry_failed` path in `vmxrun` still drops the consumed `staged_inject` head without re-latch -- `kernel/src` machinery owned by `w17-inject-starvation`, which rewrites the armed-event/queue path; `defect_m_pfrev_rev2_bounce_re_latch` stays red on this tree by assignment and closes there |
| F-W16PF-REV-3 | CLOSED | the count is four on every surface that states it -- lane doc (`Four reason=0x80000021` ... one early `rip=0x1000`, three retries `rip=0xffffffff81976cb6`), the impl sidecar `w16-pf-delivery.cmd.txt`, the `| w16-pf-delivery |` TRACK-U row, and the `r_w16_pf_delivery` header comments (re-aim tagged); the canonical log's 4 `reason=0x80000021` + 4 `entry-fail image:` lines stand as ground truth |
| F-W16PF-REV-4 | CLOSED | the lane doc now names the bound honestly: the printed census chain is bounded-exhausted (`w16 del` bound 64 last prints :29531, `w16 pfd`/`w16 inj` bound 48 last print :32731) before the ring-3 probe window opens at :34697, so probe faults leave no census prints; each ring-3 delivery is proven by the announce -> `reason=0x0` exit-qual -> progress-print receipt, not by a printed chain line |
| F-W16PF-REV-5 | CLOSED | doc-scope half closed: the lane doc names gaps (2)/(3) code-closed but unexercised in the canonical run (`w16 def`=0, `[HYP] w16 inject defer`=0, `irq-window exit`=0; the tail never held an element) and assigns the tail machinery itself (incl. the vestigial `Option<u32>` code slot) to `w17-inject-starvation` |
| F-W16PF-REV-6 | ASSIGNED-TO-W17 | the tail-full `let _ =` discards on `push`/`insert(0, ..)` are `kernel/src` machinery owned by `w17-inject-starvation`; `defect_n_pfrev_rev6_tail_full_silent` stays red on this tree by assignment |
| F-W16PF-REV-7 | ASSIGNED-TO-W17 | the tail's invisibility to door occupancy (a second commit of an already-queued vector lands a duplicate entry) rides the same w17 queue rewrite; recorded, not fixed here |

In-scope defect pins green on the corr tree:
`defect_m_pfrev_rev1_inj_marker_inverted`,
`defect_m_pfrev_rev3_bounce_count`,
`defect_m_pfrev_rev4_census_bound_scope`,
`defect_n_pfrev_rev5_unexercised_tail_scope`. Still red by
assignment (w17-inject-starvation):
`defect_m_pfrev_rev2_bounce_re_latch`,
`defect_n_pfrev_rev6_tail_full_silent`.
