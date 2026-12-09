# Lane 8 adversarial verify, wave 26 (base 08077b1f6, TESTED only)

Fresh verification of the wave-26 merges. Tests and docs only; no
production change. QEMU absent on host: nothing here claims BOOTED or
INTERACTIVELY VALIDATED. Evidence ceiling is TESTED.

Gates: lane8_wave26 filter 8 pass; lane8_ filter 254 pass
(host cargo from /tmp, CARGO_BUILD_JOBS=3, shared target dir,
RUST_MIN_STACK=67108864). E820 numbers also recomputed by an
independent python pass over the vmx/linux_boot literals (/tmp).

## 1. Pre-collect preflight (Lane 3 proc25, e63b528e8) — PASS

Overflow-before-clear holds. destroy_cspace pre-collects candidates
read-only into a fixed 256-entry vec (space.rs:1567-1580): the loop
reads through space.cnode(id) and cnode.get(i), and the single push
refuses with "cspace object overflow" (space.rs:1574-1576) before
the mapped refusal (space.rs:1581-1591), which is before Phase 2
(space.rs:1593), before the sole CDT lock (space.rs:1596), before
the sole slot clear via cnode.remove(i) (space.rs:1601), and before
Phase 3 frees (space.rs:1635). The pre-collect window contains no
cnode_mut, remove, CDT lock, revoke, or PMM free. A >256-object
cspace therefore errors with every slot intact, as does a mapped
candidate; the owner unmaps and retries. This flips the pre-fix
order, where the push and its overflow sat inside the Phase 2 CDT
block after revokes and slot clears.

Lock scope re-verified. CAP_SPACE is locked once at entry
(space.rs:1514) and the guard is never dropped inside destroy, so
it is held across pre-collect, the refusal, Phase 2, and the Phase 3
PMM frees. CDT.lock() occurs exactly once in destroy, inside the
Phase 2 block, and never in pre-collect or Phase 3. Adjacent note:
the distinct Phase 3 "untyped range overflow" (64-entry ranges vec)
still fires post-clear by construction; it is a different refusal
from the 256-candidate overflow pinned here.

Duplicate candidates: PASS on double-free, LOW on report counts.
Pre-collect dedups nothing, so the same object held in two slots
enters candidates twice, unchanged from before the fix. No double
PMM free follows: the untyped arm re-reads the extent through
space.untyped(obj_id) and frees only inside the if-let-Some guard
(space.rs:1646-1661), and the frame arm re-reads through
frames.get((obj_id - 1)).and_then(as_ref) under the same guard
(space.rs:1695-1715); the first pass clears the registry slot, so
a duplicate pass reads None and frees nothing. The Endpoint arm
has no extent guard (clear plus report increment run
unconditionally), so a duplicated endpoint or notification
inflates the destroy report count. No phys effect; recorded LOW.

## 2. Locked release variant (Lane 7 sec24, bd3767c4f) — PASS

Queue provenance holds at all three sites. The three locked sites
inside do_switch_inner (scheduler.rs:2035, :2076, :2081) pass the
identical (q, cpu) pair the function received, and
release_unentered_claim_locked (scheduler.rs:1322-1327) requeues
through push_ready_checked_inner(q, cpu, idx, identity) on that
held queue with no enqueue_ready_identity and no CORE_QUEUES
touch, so no self-relock is possible there. Every do_switch_inner
door supplies the guard honestly for the same cpu variable it
passes: yield_now locks CORE_QUEUES[cpu] (scheduler.rs:2314) and
forwards through reschedule_current_inner; timer_tick try-locks
CORE_QUEUES[cpu] (scheduler.rs:2128) and forwards through
timer_tick_inner then reschedule_current_inner, both unchanged
(q, cpu) pass-throughs; block_current locks at scheduler.rs:2329;
suspend_thread_identity snapshots the assigned cpu, locks
CORE_QUEUES[cpu] at scheduler.rs:2791, and revalidates assignment
before its Running-arm switch; fastpath_switch locks at
scheduler.rs:3891. Census: five do_switch_inner calls total (two
via reschedule, three direct), all paired. Caveat, truthful: CoreQueue
carries no cpu-owner field (its only owner field is fpu_owner), so
push_ready_checked_inner cannot detect a mismatched queue object;
the pairing is a call-site invariant, and all five doors were
checked by hand for this pin.

Wrong-cpu refusal holds. push_ready_checked_inner
(scheduler.rs:1358-1425) validates twice, and each validation
requires identity match, Ready state, not dying, no active cpu,
and assigned_cpu == cpu (scheduler.rs:1372 and :1391), all before
the link into q.ready; a thread assigned to another cpu is refused
with a stale-event count and never linked. The shared
unclaim_to_ready guard (scheduler.rs:1332-1344) likewise requires
Running plus active_on_cpu == cpu before publishing Ready.
Residual, pre-documented by sec24 and unchanged here: in the
set_affinity race the locked variant discards the refusal result,
leaving the thread Ready with its new assignment queued nowhere,
instead of the old deadlock. Recorded by Lane 7 for a separate
fix; not introduced by the locked variant.

execute_switch site unchanged. The unlocked
release_unentered_claim(new_idx, cpu) census stays exactly one,
at scheduler.rs:4417 in execute_switch (scheduler.rs:4401), inside
the defensive cpu>=4 arm. No CORE_QUEUES token appears before the
call in that function, so no queue lock is held there, and the
unlocked variant requeues through enqueue_ready_identity, which
locks CORE_QUEUES[cpu] itself (scheduler.rs:1433). Correct as-is.

## 3. emit_display census (Lane 1 shell24, 139e407c5) — PASS

Exhaustive classification of production emit( sites in
init/src/shell_filecmds.rs before the test module: twelve sites.
Two sit inside emit_display itself (shell_filecmds.rs:148
printable byte, :150 question mark) behind
the 0x20..=0x7E gate (:147). One is sanctioned verbatim data:
run_cat emits file chunks at shell_filecmds.rs:254 with no
emit_display in its body, documented as data-faithful. The other
nine are message sites emitting only literals (slash, CRLF,
joiners, the conditional sentence), constant usage helpers
(usage_ls/usage_cat return byte literals), or match-arm reason
literals. Every variable message byte goes through emit_display:
ls entry name once (shell_filecmds.rs:159), conditional cmd once
(:169), error cmd twice and error path once (:192, :197, :199);
five sanitized emissions total, and no emit(name), emit(cmd), or
emit(path) remains. run_ls has no direct emit site; entries route
through write_ls_entry with entry.name_bytes() (shell_filecmds.rs:226).
The claim "every variable-byte emission goes through it" therefore
holds for message bytes, with run_cat file data the single
classified exception.

## 4. E820 recompute (Lane 4 linuxboot25, d0ff5004e) — PASS

Independent recompute from vmx literals, cross-checked in python
and in the Rust pin against compiled linux_boot constants.
Encoding constants: count offset 0x01e8, table offset 0x02d0,
entry size 20 (vmx.rs:297-299); types RAM=1, RESERVED=2
(vmx.rs:300-301); table ends at 0x30c inside the 4 KiB page.
The literal at vmx.rs:1314-1326 carries three typed entries and
the count byte stores e820.len() (:1327). Evaluated entries:
(0, 0x90000, RAM=1), (0x90000, 0x70000, RESERVED=2),
(0x100000, 0x7f00000, RAM=1). Count 3, lengths sum to 0x8000000
(128 MiB guest RAM), contiguous with no gap or overlap, last end
at RAM end. ACPI chain recomputed from linux_boot text offsets
and lengths (RSDP 0xe0000+36, RSDT 0xe0030+44, FADT 0xe0060+220,
MADT 0xe0140+52, XSDT 0xe0180+52, DSDT 0xe01c0+65, FACS
0xe0208+36, chain end 0xe022c): every table sits inside the
RESERVED entry [0x90000, 0x100000) and inside no usable RAM entry.
Matches Lane 4's builder pins; no miscount or overlap found.

Pins: kernel/tests/r01a-host/src/lane8_wave26_pins.rs (8 tests,
registered in lib.rs). No production code changed.
