# REVIEW: w17-inject-starvation (hostile independent review)

Lane: `rev-w17-inject-starvation` (branch `rev/w17-inject-starvation`)
Subject: `feat/w17-inject-starvation`, PR #229, impl head `794f2801922de47380743374f45b978e901fa943`
Doc under review: `docs/tracku/W17_INJECT_STARVATION.md`
Canonical log under review: `kernel/logs/w17-inject-starvation/carrier-release.host-smp1-m768.log`
Scope: read-only on production files and lane files; every claim re-derived independently from source and the canonical log. Merge-base vs `wave1/integration`: `633a9206980064b165f467cad78a56ea9bb3b7bc`.

Verdict: **SOUND** -- 0 critical / 0 major / 0 minor / 3 notes.

Every mechanical claim in `W17_INJECT_STARVATION.md` re-derives from the diff and
the canonical log. The admit rule, the starvation bound, the pending-preserve,
the entry-bounce relatch, the tail dedupe/drop censuses, the union-conflict
survivals, and every quoted log line checked out verbatim at the claimed
positions. The three notes below document reachable-vs-dead scope limits and a
wiring carry that never fires -- none changes the verdict.

## Verified claims (independent re-derivation)

### C-1 `inject_demotable` admits only `vector<32` over `staged>=32`, both door arms + door pre-pass -- SOUND

`kernel/src/vm.rs` `VmObject::inject_demotable(vcpu, vector)` (L1479-1496):
first-line `if vector >= 32 { return false; }`, then per-backend
`matches!(vcpu.staged_inject, Some(v) if v >= 32)` on `ModelOnly` and `Vmx`;
`Svm` arm returns `false` (a V_IRQ arm cannot demote -- correct, it has no
staging tail). The door pre-pass in `cap/space.rs` (L11386-11404) computes
`occupied = (pending.is_some() && !pending_demotable) || latched.any(
inject_occupied && !inject_demotable)` and still returns `InjectOccupied` for
every other shape. Door commit order (L11406-11415): skip the Vm-level latch
write when `pending_demotable`, then `inject_interrupt_vcpu` per latched vCPU.
Both `inject_interrupt_vcpu` arms (ModelOnly L1507-1600, Vmx L1624-1716) carry
the identical demote block: dedupe `.any(|(v,_)| *v == staged)` -> `W17_TAIL_DUP`
("w17 tail dup vec={:#x}", vm.rs:1543/1591/1659/1707); else `push((staged,
staged_inject_code.take()))` -> on err `W17_DEMOTE_DROP` + "w17 demote drop",
on ok `W17_DEMOTED` + "w17 demote vec={:#x} exc={:#x}" (vm.rs:1565/1681); then
`vcpu.staged_inject = None` before the unchanged occupied check and the
supersede/`staged_inject = Some(vector)` write with `staged_inject_age = 0`.
No arm admits `vector>=32`, no arm demotes `staged<32`. Verified.

### C-2 `staged_inject_age` + `W17_STAGED_INJECT_MAX_PARK=32` demotes honestly, re-park write preserved verbatim -- SOUND

`kernel/src/arch/x86_64/vmxrun.rs` L141 `W17_STAGED_INJECT_MAX_PARK: u32 = 32`;
bound arm L596-656 computes
`age = if deferred_vector == staged_slot { staged_inject_age.saturating_add(1) } else { 1 }`,
and inside `if age <= W17_STAGED_INJECT_MAX_PARK` re-parks verbatim:
`(*vcpu).staged_inject = deferred_vector; (*vcpu).staged_inject_age = age;`
plus `reported_exception = exc` restore when `exc.is_some()`. Past the bound:
tail dedupe -> `W17_TAIL_DUP` + `staged_inject_age = 0`; tail push fail ->
`W17_STARVE_DROP` + "w17 starve drop"; else `W17_STARVE_DEMOTED` +
"w17 demote vec={:#x} age={}" (vmxrun.rs:651). Log shows the bound firing
exactly as coded: `w17 demote vec=0x40 age=33` x8 (L12672-14028, the
still-blocked vector cycling demote->tail-pop->re-park) -- `age=33` = the
first pass past `<=32`, the count re-starts at 0 after each demote
(`staged_inject_age = 0` in all three bound-exit arms). Age semantics
verified: door writes/relatches/demotes reset to 0, same-vector re-park
increments, different-vector park starts at 1.

### C-3 `staged.or(pending)` pending-preservation -- no path eats `pending_vector` -- SOUND

vmxrun.rs L301-366 consume tuple `(inject_vector, exc, staged_slot)`: takes
`staged`, takes `pending`, `head = staged.or(pending)`, then the preserve
block: `sv != pv` -> tail dedupe (`W17_TAIL_DUP`, "w17 tail dup vec={:#x}") /
`push((pv, None))` -> `W17_PEND_QUEUED` ("w17 pend queued") / on push err
restore `(*vm).irq_injection.pending_vector = Some(pv)` + `W17_PEND_KEPT`
("w17 pend keep"); `sv == pv` -> `W17_PEND_DUP` (same commit's shadow rides
the staged head -- correct: the door writes both). Reachability audited:
`pv<32` can never reach the queue (door refuses exc-behind-pending-exc and the
demotable admit requires `pv>=32`), so `(pv, None)`'s dead code slot loses
nothing. Latch serialization audited: door commits hold EVERY populated vCPU's
latch across occupancy-check + writes (space.rs L11333-11362, F-VMM-1-2) and
`run` holds its own latch across the whole in-flight span, so the two tail
producers (door demote, consume) cannot interleave. Log: `w17 tail dup
vec=0xec` at L28782 -- pending LAPIC tick queued while staged `0xec` was
demoted to the tail by the #UD reflect two lines earlier; never-twice held.

### C-4 Entry-bounce relatch on both fail surfaces -- SOUND

Surface 1 (vmxrun.rs L793-803, inside `status != 0`): `if intr_info & (1u64
<< 31) != 0 { staged_inject = inject_vector; staged_inject_code =
exc.and_then(|(v,c)| if Some(v) == inject_vector { c } else { None });
staged_inject_age = 0; }`. Surface 2 (~L847): `entry_failed = ctx.reason &
(1u64 << 31) != 0` gate, identical three writes. Deferred heads cannot collide
with either surface: they produce `intr_info = (0,0)` (bit 31 clear), so the
armed-bit guard never fires on a re-parked vector; an armed head means the
slot was taken (not re-parked). `staged_inject_age = 0` on relatch verified.

### C-5 Tail dedupe / never-twice / full-tail drops counted -- SOUND

Five producers, all dedupe-guarded or counted: door demote x2
(`W17_TAIL_DUP`/`W17_DEMOTE_DROP`), consume requeue (`W17_TAIL_DUP` /
`W17_TAIL_DROP` + "w17 tail drop"), pend-queue (`W17_TAIL_DUP` /
`W17_PEND_KEPT` restore), bound demote (`W17_TAIL_DUP` / `W17_STARVE_DROP`).
Every fallible `push`/`insert` path is counted; `insert(0, ...)` after
`remove(pos)` cannot fail (a slot was just freed). `position(|(v,_)| *v < 32)`
promotion pulls queued exceptions ahead of an armed async head -- the
`*v < 32` priority rule `inject_demotable` cites exists verbatim at
vmxrun.rs:376.

### C-6 Log evidence verbatim at claimed positions -- SOUND

Canonical log: sha256 `52f602989a74255f797cb8acd5a680af22bd0f06ea49a2e3de74b8a16ce93665`,
84,141 lines, 14,001 VM-exit lines (independent recounts all match).
`interrupt inject slot occupied` appears exactly 3x (L22707, L32816, L33564 --
pre-fix-position early refusals, not the livelock). The #UD-past-tick sequence:
L28778 `w10 inject vec=0xec exits=3261 ok=1`; L28779 `w4 exception vector=0x6
rip=0xffffffff81205f43` + `w17 demote vec=0xec exc=0x6`; L28782 `w17 tail dup
vec=0xec`; L28783 `w16 del vec=0x6 ty=3` -- exception committed and delivered
while the tick re-parked/queued. `w16 del vec=0xec` x47 (40 at the
halt-swallow rip `0xffffffff822b56cf`, others spread). Full w17 census (25
marker lines -- 16 demotes + 9 tail dups; zero `w17 pend`/`w17 relatch`/`w17
phantom`/`w17 starve`/`w17 demote drop`/`w17 tail drop` on this run): door
demotes `vec=0x40 exc=0xe` x3 (L12495, 12988, 21682), `vec=0xec exc=0x6` x2
(L28779, 32982), `vec=0xec exc=0xe` x2 (L32413, 33013), `vec=0x30 exc=0xe` x1
(L32737, userland #PF at rip=0x49d890); bound demotes `vec=0x40 age=33` x8
(L12672-14028). Door demotes split into two classes by the pending latch:
when `pending_demotable` fired (pending held the very ext-int being
demoted), the demote is followed ~3 lines later by a `w17 tail dup` of the
same vector -- the pend-preserve absorbing the latched shadow live (the
tail copy absorbs the latch, never-twice held): L28779->28782,
32413->32416, 32982->32985, 33013->33016 (vec=0xec) and L32737->32740
(vec=0x30). When pending was free (the exc commit wrote the latch
normally, `sv==pv` shadow rides the staged head), no tail dup follows --
the three `vec=0x40 exc=0xe` demotes at L12495, 12988, 21682. The three
solo `tail dup vec=0x30` (L33258, 33498, 33501) and the last `tail dup
vec=0xec` (L33574) are consume-side requeue absorbs. All `vec=0x40`
demotes precede `w16 del vec=0x40 ty=0` at L22711 -- the churned vector
still landed. WARN evidence: `ioremap.c:206` WARN at
L29025, Call Trace at L29039, `__parse_discovery_table`/`uncore_discovery`/
`intel_uncore_init` in trace -- guest progressed PAST the WARN region the
probe lane froze at. Teardown counts at L84141. impl's own 9/9 pins green at
this head (ran `r_w17_inject_starvation`).

### C-7 Union-conflict semantics not reverted -- SOUND

intst superset gate `intst & 0b0111 == 0 && rflags & 0x200` intact at
vmxrun.rs:498; `last_exit_hlt` shadow clear with the `!= u64::MAX` fail-closed
guard intact at L480-495; requeue-vs-park predicate disjointness preserved
(`else if !halted && guest_intst & 0xf != 0` vs trailing `else`, L501/554);
phantom census on both `guest_intst == u64::MAX` arms (ext-int L463-475, NMI
L568-577). `deferred_ext = ty == 0 && intst & 0b0100 == 0` on both defer arms;
window arm `proc | 0b100`/`& !0b100` at L676-690; intr-info write L695; SVM
arm untouched (V_IRQ stays the only channel -- coherent: pending IS the SVM
consume path, nothing to preserve).

## Findings

### N-W17IS-REV-1 (n): ModelOnly tail is a dead-letter queue

`inject_demotable` admits and the door demote pushes to `staged_inject_tail`
on `ModelOnly` vCPUs exactly as on VMX, and `inject_pending_demotable` admits
exception commits past a pending ext-int identically -- but the ModelOnly run
arm (vm.rs L1917-1957) consumes `staged_inject`/`staged_msr`/`staged_io`/
`pending_vector` into `let _ = (...)` and returns `Ok(VmExit::Halt)` without
ever touching `staged_inject_tail`. A demoted or pend-queued vector on
ModelOnly lands in a queue nothing drains: the "re-competes through the
consume path's own priority rules" claim is VMX-only. Impact: bounded (tail
caps at 4, every push counted) and ModelOnly discards injects by design
anyway -- documentation-scope note, not a defect. Fix direction if ever
wanted: either drain the tail in the ModelOnly arm or make
`inject_demotable` ModelOnly return `false` so the door refuses visibly.

### N-W17IS-REV-2 (n): pend-keep restore writes the Vm-level latch under one vCPU latch

On tail-full during pend-queue, the consume restores
`(*vm).irq_injection.pending_vector = Some(pv)` (vmxrun.rs:343) under the
running vCPU's own latch only. `pending_vector` is Vm-level state the
F-VMM-1-2 contract guards with an all-vCPU-latches hold on the WRITE side
(the door), while every run arm consumes it under its own latch. On a
multi-vCPU Vm a sibling run's consume can take the restored latch before the
deferring vCPU re-polls -- the kept ext-int migrates to whichever consume
fires first (which is the pre-existing "first consumer wins" semantics for
`pending_vector`, so the restore adds no NEW class, but the "kept" wording in
docs implies it stays for the same vCPU). Unreachable on the canonical
evidence (`--smp 1`, one vCPU) and on every shipped config to date. Note only.

### N-W17IS-REV-3 (n): tail `Option<u32>` code slot wired end-to-end, never Some on a reachable path

`staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>` carries a code per
element, and the plumbing is honest: door demote pushes `staged_inject_code
.take()`, tail-pop restores `head_code = next.1`, and `exc` falls back to
`(hv, head_code)`. But the only producers of a Some-code element would be
demoted `staged<32` heads carrying codes -- and `inject_demotable`/`inject_
interrupt_vcpu` only demote `staged >= 32`, which never carries a code
(door-staged commits write `staged_inject_code = None`; relatched exc heads
are `<32` and never demoted). Every reachable push stores `None`: pend-queue
`(pv, None)` (pv<32 unreachable per C-3), requeue `(vector, None)`, promote
`insert(0, (h, None))` (h>=32). The slot is honest plumbing with no live
producer -- a (u8) tail would be equally correct today; keep it only if a
future exc-demote lane needs it. Note only.

## Deliverables

- This doc: `kernel/logs/rev-w17-inject-starvation/REVIEW-W17-INJECT-STARVATION.md`
- Pins: `kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs` --
  re-derivation pins (SOUND class: assert the verified mechanism/evidence
  verbatim), `n_w17is_rev*` pins binding the three notes' current truth,
  bookkeeping pin. Zero `defect_*` pins -- no defect found to pin against.
- `lib.rs` x3 admits: sorted MODS `r_rev_w17_inject_starvation`, sorted ROWS
  `| w17-inject-starvation-rev |`, END `pub mod` decl + lane comment.
- TRACK-U END row + sidecar `kernel/logs/solo-integration/rev-w17-inject-starvation.cmd.txt`
  + `.gitignore` negation for the review log dir.
