# W18 -- starve-bound: the write-#PF storm is a pre-merge artifact

Lane `w18-starve-bound`. Base `origin/wave1/integration`
@bb51ff1de (w17-inject-starvation impl+rev both merged). Carrier
recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log`;
probe log
`kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.probe.log`;
sidecar
`kernel/logs/solo-integration/w18-starve-bound.cmd.txt`.

## The question

The w17-clean-reboot lane's canonical log closed on
`w17r starve bound: 512 refused injects rip=0xffffffff822ac270
vec=14` -- a write-#PF reflect (CR2 `0x4dc45d`, err=0x2) refused
`interrupt inject slot occupied` on every one of 512 consecutive
attempts while the guest's own LVTT TSC-deadline inject
(vec=0xec) was claimed to hold `staged_inject`. PR #229 merged
the fix for exactly this class. The brief: WHY does the write-#PF
still starve?

## Root cause: the artifact predates the fix

The canonical log was produced by `e23461e68` (the
w17-clean-reboot close). `git merge-base --is-ancestor 794f28019
e23461e68` is FALSE -- the tree that ran that QEMU lacked the
entire w17 machinery: no `inject_demotable`, no
`inject_pending_demotable`, no `W17_STAGED_INJECT_MAX_PARK`, no
pending-preserve, no tail dedupe, no entry-fail relatch. On that
tree `vm_inject_interrupt`'s occupancy pre-pass refused ANY
latched slot, so a parked vec=0xec refused every vec=14 reflect
indefinitely. The storm was real; it was simply recorded before
the fix existed.

The log's own census void proves the binary carried no w17 code:
across the artifact's 39,719 lines (corr (w18-starve-bound):
F-W18SB-REV-1 -- the figure previously cited here transposed the
sibling w17-inject-starvation log's 84,141-line size) the counts
of `w16 inject defer`,
`w16 def`, `w17 demote`, `w17 relatch`, `w17 phantom`,
`w17 tail dup`, `w17 tail drop`, `w17 starve drop`,
`w17 pend queued`, `w17 pend keep` are ALL ZERO. On merged truth
a parked 0xec MUST emit at least one of these -- it reparks with
`w16 inject defer` census or demotes at `age=33`. Zero is only
consistent with a kernel that predates the prints.

## Merged-truth verification (this lane, zero production bytes)

The briefed invariant -- an exception reflect must never starve
indefinitely behind ANY parked interrupt class -- is discharged
by four cooperating pieces already on the merge target:

1. **Door admit** (`kernel/src/cap/space.rs` + `kernel/src/vm.rs`):
   the pre-pass computes `occupied` as
   `pending.is_some() && !pending_demotable` OR any vCPU
   `inject_occupied && !inject_demotable(vector)`;
   `inject_demotable` admits exactly `vector < 32` over
   `staged >= 32`, and `inject_pending_demotable` the same rule on
   the Vm latch. A vec=14 commit past a parked 0xec STAGES, on
   both levels, and `inject_interrupt_vcpu` demotes the ext-int
   head (with its captured code) onto `staged_inject_tail`.
2. **Park bound** (`kernel/src/arch/x86_64/vmxrun.rs`): the
   deferred re-park ages the head
   (`staged_inject_age.saturating_add(1)`); past
   `W17_STAGED_INJECT_MAX_PARK` (32) the vector demotes to the
   tail or drops with census -- the slot frees. A parked
   *non-demotable* occupant (staged <32, e.g. an NMI behind a
   blocked-by-NMI shadow) rides the same bound: worst case a
   vec=14 commit waits ~34 consume passes for the free window,
   never indefinitely.
3. **Pending take** (`vmxrun.rs` consume): `staged.or(pending)`
   no longer eats a latched commit -- a pending <32 becomes head
   on the next consume; an exception head arms ty=3
   unconditionally and always delivers.
4. **Tail promotion**: `<32` elements of `staged_inject_tail`
   promote ahead of a >=32 head, and every tail push dedupes /
   drops with census.

The residual refuse classes (corr (w18-starve-bound):
F-W18SB-REV-2 -- the occupied pre-pass rejects more than the
single class this paragraph used to name; vm.rs's
`inject_demotable` comment enumerates them) are:

- vector<32 over staged<32 -- an exception-class commit refused
  behind a staged exception or NMI head (piece 2's own
  vec=14-behind-NMI case);
- >=32 over <32 -- an async commit refused behind a staged
  exception/NMI head;
- >=32 over >=32 -- an async commit refused behind a parked
  ext-int head (the class this paragraph used to call the whole
  residual);
- the non-demotable pending-latch shapes -- any vector over a
  `pv<32` latch, and `>=32` over `pv>=32` (a `pv<32` latch is
  unreachable past the door, but the formula refuses it);
- any commit over an SVM `V_IRQ` still armed -- SVM has no
  demote path.

Every staged-head refuse is bounded: the occupant's own re-park
ages it and demotes it at `W17_STAGED_INJECT_MAX_PARK` (32), so
the free window arrives in ~34 consume passes worst-case. The
admit side is the correct priority: exceptions must win, asyncs
must wait. The wait is NOT uniformly bounded, though (corr
(w18-starve-bound): F-W18SB-REV-3 -- the deep-audit's proven
F-DA-1 trace in `kernel/logs/deep-interrupt-audit/`'s
DEEP-AUDIT-INTERRUPT-DELIVERY.md L133-163, pin
`defect_da1_older_tail_cannot_starve_behind_new_commits` still
expected-red on this tree): once an admitted `>=32` commit is
queued in `staged_inject_tail`, the door never inspects the tail
and `T[0]` promotion only fires when consume finds `head=None`,
so fresh commits can out-compete an older tail element
indefinitely. Exceptions never enter that tail -- the lane's
exception-scoped invariant stands; the honest residual is
bounded refusal at the door plus proven-unbounded starvation
inside the tail channel.

## Occupancy probe (instrumented, reverted)

To catch the refuse site red-handed this lane ran one carrier
pass with a bounded dump inside `vm_inject_interrupt`'s
`if occupied {` arm (removed before commit; the only production
diff this lane ever carried). The captured image:

```
[HYP] w18 occ vec=0x30 pend=None
[HYP] w18 occ vcpu staged=Some(236) age=6 code=None taillen=0 tail0=None rexc=None
[VM] SYS_VM_INJECT_INTERRUPT: interrupt inject slot occupied
```

`vec=0x30` refused behind `staged=0xec age=6` -- a mid-cycle
parked LVTT correctly refusing an async commit, not an exception
starving. The same run shows the storm's exact shape closed:

- `[HYP] w17 demote vec=0xec exc=0xe` (twice) -- a vec=14 reflect
  commit demoted the parked 0xec head through the door-side arm
  (corr (w18-starve-bound): F-W18SB-REV-4 -- `exc=` prints the
  COMMITTING vector, the print's args being `(staged, vector)`,
  so `exc=0xe` is vector 14 itself; the tail element carries the
  demoted head's own `staged_inject_code`, `None` for the
  ext-int 0xec, while the committing exception's code rides the
  new staged head's `staged_inject_code`);
- `[HYP] w17 demote vec=0xec age=33` (periodic) -- the park bound
  frees the slot even without a competing commit;
- 32 committed `w16 inj v=0xe` reflects; the guest ran past the
  pre-fix death point (e820, earlycon, timer init) into ring-3
  userspace exits (`rip=0x40...`, cpl=3).

## Canonical evidence

`kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log`
(sha256 `71311ec6fffb3b7a...`, 71,260 lines) -- the unmodified
merged tree. The verdict is unqualified:

- `w16 inj v=0xe` x32, `w16 ref v=0xe` x0 -- every presented
  reflect committed; `pf_exits=32` delivered end to end.
- `[HYP] w17 demote vec=0xec exc=0xe` x2 (:25341, :25952) -- the
  exact storm shape, closed: a vec=14 reflect commit demoted the
  parked 0xec head through the door-side arm (`exc=0xe` is the
  committing vector; the demoted head's `staged_inject_code` --
  `None` -- rides the tail element, and the commit's code lands
  on the new staged head; corr (w18-starve-bound), F-W18SB-REV-4).
- `[HYP] w17 demote vec=0xec age=33` x4 + `w17 tail dup` x2 --
  the park bound and dedupe exercised on schedule.
- `interrupt inject slot occupied` x1 (:26931) -- the single
  async-class refuse (the intx credit fire behind a mid-cycle
  park); the pre-fix log recorded one per reflect, 512 deep.
- `w17r starve bound` x0; `w16intx ... defer=1` -- one deferred
  inject total where the pre-fix run counted 512.
- `w15 done: kernel_hi=1 user_exits=68 init_exits=68` -- the
  guest reached ring-3 userspace (first_rip=0x401780 @exit=3989),
  far past the pre-fix death point at `0xffffffff822ac270`.
- `w4 run done: exits=12291 guest_bytes=1577` + clean
  `SYS_PROCESS_EXIT` teardown -- the pre-fix run died at
  exits=5090 inside the storm (corr (w18-starve-bound):
  F-W18SB-REV-1 -- the committed log's `w4 run done` at :39696).

## Honest notes

- The probe log (`*.probe.log`) was produced by an instrumented
  kernel whose `w18 occ` dump is NOT in this tree; it is kept as
  occupancy evidence for the analysis above.
- The storm rip `0xffffffff822ac270` is timing-dependent (the
  guest must take the write-#PF while a park cycle is mid-flight);
  it does not appear verbatim in the canonical, but the class it
  named -- vec<32 reflect behind a parked >=32 head -- recurred
  and committed every time.
- W17 invariants hold by construction (zero production bytes):
  never-twice tail dedupe, pending preservation, relatch on both
  entry-fail surfaces, `<32` promotion. Pins re-assert the shapes.
