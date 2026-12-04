# F-GC-2 remote leg — decision memo (no code)

**Status:** DECISION REQUESTED. Not implemented. Lane 7's TSS-remote
disarm was written and reverted unvalidated; this memo asks for a ruling
before any of it lands.
**Baseline:** `alpha/integration` @ `3ccab05b9`.
**Finding:** `docs/tracku/AUDIT_FINDINGS.md:1070,1315` (F-GC-2, severity
`m`), still `OPEN` for the remote half only.

---

## 1. What the code does today

`recompute_ioport_ranges` (`kernel/src/syscall/mod.rs:9086-9112`) sweeps
every TCB's `allowed_io_ranges` under `CAP_SPACE`, then:

```
:9109   drop(space);
:9110   crate::serial::uart_claim_poll();
:9111   scheduler::refresh_current_ioport_ranges();
```

`refresh_current_ioport_ranges` (`sched/scheduler.rs:3894-3910`) reads
`CORE_QUEUES[cpu].current` **for the caller's own CPU**, takes that
thread's `THREADS` slot, and installs its ranges through
`tss::replace_local_ioport_ranges(cpu, …)` (`arch/x86_64/tss.rs:134`).

So the bookkeeping half of a revocation is global, and the enforcing half
is local. The IOPB is per-CPU TSS memory that the processor re-reads on
every `IN`/`OUT`; the only two places it is rewritten are that refresh and
the dispatch rebuild (`sched/scheduler.rs` `do_switch_inner`, both the
repick `:2392` and the real switch `:2459`).

## 2. What that means for a victim mid-timeslice on another CPU

Thread T is running ring 3 on CPU 1 with an IoPort grant for
`[0x3F8, 0x3FF]`. CPU 0 revokes T's IoPort cap (same cspace root — a
sibling thread, or the claim teardown path). After the sweep:

- T's `allowed_io_ranges` is empty — the capability system says the
  authority is gone;
- `uart_claim_poll` has already re-derived the UART claim, i.e. the
  kernel considers the port free for another domain;
- CPU 1's `CORE_TSS[1].iopb` still clears the deny bits for
  `0x3F8..=0x3FF`, because nothing on CPU 0 writes another CPU's TSS.

T therefore continues to pass hardware `IN`/`OUT` on a port the
capability system has withdrawn — and that the kernel may already have
handed to someone else. The window ends at T's next dispatch on CPU 1.

**Bound.** A preempting tick normally ends it within one timeslice (the
dispatch rebuild reads the post-sweep table). The window is *unbounded*
if CPU 1 stops taking timer interrupts for T — e.g. T blocks the tick's
lock probe and the arm is re-driven repeatedly, or the tick is starved
under load. So the correct statement is "bounded by the scheduler tick,
not by the revocation".

**Severity/why it still matters.** The consequence is not memory
corruption; it is *authority retention across a revocation* — exactly the
privilege-boundary property the capability model exists to provide. It is
also a confused-deputy enabler: the revoked port may have been re-granted
to another domain in the meantime, so two domains can drive one device.

**Reachability.** Requires ≥2 CPUs running application threads. APs do
enter the scheduler (`arch/x86_64/smp.rs:2251` `init_ap_idle`, then
`OnlineAuthorized`). It is therefore **not** reachable on the demonstrated
native path: the TCG fixture is pinned to one CPU
(`tools/run-userland-tcg.sh:170` die "TCG fixture is pinned to -smp 1").
`tools/run-qemu.ps1:431-433` uses `-smp 1` under WHPX and `-smp 4`
otherwise, so an SMP boot is available, but it is not the gate the fleet
runs.

## 3. Candidate designs

### D1 — IPI-driven TSS disarm

A kernel IPI whose handler, on the target CPU, rebuilds
`CORE_TSS[cpu].iopb` from the resident thread's recomputed ranges. The
sweep sends it to each CPU whose resident thread lost ranges.

- **Closes the window?** Yes — latency is IPI delivery, not a timeslice.
- **Exactness.** Best possible: the handler runs on the owning CPU and
  can take `CORE_QUEUES[cpu]` → `THREADS[idx]` in the ratified order, so
  it installs the *correct* ranges for whatever is actually resident.
  No over-deny, no under-deny.
- **Cost.** A new vector + IDT entry + handler, or a new arm on an
  existing kernel IPI. The revocation path gains an IPI send. Needs a
  wedged-target policy: if the target never acknowledges, the revocation
  must not hang — the natural rule is "quarantine the CPU and treat its
  resident thread's authority as void", which is a new failure mode to
  design and test.
- **Risk.** IPI handlers run in interrupt context; the handler must never
  take `CAP_SPACE` (the sweeper may hold it) — it must read only the
  `THREADS` table. That is satisfiable but must be stated as an
  invariant, not assumed.

### D1′ — Targeted kick, reuse dispatch (variant of D1)

Instead of a new handler, send the **existing** reschedule/kick IPI
(`VCPU_KICK_IPI_VECTOR = 254`, `smp.rs:2481`; `send_ipi_to_logical`,
`smp.rs:2565`) to the target CPU. The resulting dispatch performs the
rebuild that already exists at `scheduler.rs:2459`.

- **Closes the window?** Yes — IPI + dispatch.
- **Exactness.** Same as D1, for free: the dispatch path is already the
  authoritative rebuild, so there is no second implementation to keep in
  sync — which is the same lesson as SEC-02.
- **Cost.** One forced context switch per affected CPU per revocation
  (scheduling churn, lost cache locality on an innocent CPU). No new
  vector, no new handler, no new lock order, no new failure mode beyond
  "kick undeliverable", for which the existing `remote_suspend_kick`
  deferral (`scheduler.rs:4107,4225,4257`) is the template.
- **Risk.** Foreign-side effect: it preempts whatever the target was
  running. Acceptable for a revocation, which should be rare; needs a
  note if it ever becomes hot.

### D2 — Revoke-and-wait

Do not touch the remote bitmap. Make the revoke *synchronous*: the door
records the revocation and does not report completion (or holds a
"revocation pending" result) until each affected CPU has passed a
dispatch boundary since the sweep, i.e. until the existing rebuild has
certainly run.

- **Closes the window?** **No.** It does not stop a single `IN`/`OUT`.
  It only stops the *revoker* from believing the revocation completed.
  The victim keeps the port until it happens to be scheduled out.
- **What it does buy.** A sound *completion contract*, which is useful
  layered on top of D1/D1′ so a caller can order "revoke, then hand the
  port to another domain" without a race.
- **Cost.** A deferral/retry protocol on a syscall that currently never
  blocks, a "revocation pending" ABI question, and an escalation for a
  victim that never quiesces (tick-starved) — which ends up needing a
  forced suspend, i.e. a kick again.
- **Verdict.** Insufficient alone. If the security requirement is
  "authority ceases at revoke time", only a forced off-CPU action closes
  it.

## 4. Validation each design needs

Common prerequisite: **an SMP boot**. TCG is pinned to one CPU, so none
of this is provable on the fleet's current gate. The vehicle is a
`-smp 4` KVM boot (`tools/run-qemu.ps1:433`); the existing multi-AP
KVM-gated items (AUD-055's "multi-AP runtime race exercise",
`THREAT_MODEL.md:259`) are the precedent for how such an item is carried
as *known-open with a named gate*.

| Design | What the gate must show |
|--------|-------------------------|
| D1 / D1′ | Victim spins ring 3 on CPU 1 issuing `IN` on the revoked port; CPU 0 revokes; the victim must fault/stop within N µs. Positive marker on the target CPU; negative control: with the kick suppressed, the `IN` keeps succeeding until the next tick (proves the test measures the fix, not the tick). Repeat under a tick-starved target. |
| D1 / D1′ (wedged) | Target CPU never takes the IPI → revocation must not hang; assert the documented quarantine/deny outcome and that the victim's authority is treated as void. |
| D2 | Revoke door reports completion only after the victim's dispatch; assert on the completion word and on dispatch counters; plus the never-quiescing victim case. |

None of this is expressible as a host test: the host harness has no
`CORE_TSS`, no APIC and no second CPU, and any host "model" of an IPI
would only test the model. Host-side, the honest coverage is the pure
*decision* function — "which CPUs must be disarmed, given
(changed thread, `active_on_cpu`) and the local CPU" — exactly the shape
used for SEC-02 and for `irq_mask::mask_if_unbound` (`syscall/irq_mask.rs`).

## 5. Recommendation

**D1′ (targeted kick, reuse the dispatch rebuild), with a documented
"kick undeliverable ⇒ treat the victim's authority as void / suspend"
escalation.** Rationale, in order:

1. It is the only one of the three that actually closes the window while
   adding no second definition of the rebuild: the enforcement stays at
   `scheduler.rs:2459`, which already reads the post-sweep table. This is
   the SEC-02 lesson applied — do not create a second derivation.
2. It reuses an existing vector, an existing sender, and the existing
   `remote_suspend_kick` deferral pattern, so the new failure surface is
   one item ("kick lost") rather than a new handler's lock discipline.
3. D1 (dedicated handler) is *more* code for the same guarantee. Worth
   revisiting only if revocation latency ever needs to beat one dispatch.
4. D2 should be layered later as the completion contract **only if** a
   caller needs "revocation provably complete before I reuse the port".
   It must not be mistaken for the fix.

**If the ruling is that an SMP gate is not going to exist this cycle**,
then the correct action is to keep F-GC-2 remote `OPEN`, record it as
known-open with an explicit "SMP/KVM gate required" note (the AUD-055
precedent), and *not* land D1′ — because an unvalidated cross-CPU
mechanism in the revocation path is a worse risk than a documented
latency window. That is the reason the earlier patch was reverted.

## 6. Explicit non-claims

- No runtime behaviour is claimed for any design; nothing was booted.
- The window is described from code reading plus the AP-reachability
  path (`smp.rs:2251`); it has not been observed on hardware.
- Severity `m` is the ledger's, and it is a *latency* finding: the port
  authority is withdrawn in every table the kernel consults; only the
  hardware bitmap lags.
