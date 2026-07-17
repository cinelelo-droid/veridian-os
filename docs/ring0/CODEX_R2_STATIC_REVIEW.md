# R0.2B-I.3A-R2 static review

Base reviewed: `c63927e9c89fafd6459b513454129693ce4eff02`.
Implementation commits reviewed in this worktree: A (`16b9dc7`), B
(`aca8e24`) and C (`a5680f3`); this review is completed by commit D.  No
rejected I.3A-R1 commit is an ancestor or a source of copied implementation.

## Authority and terminalization

`kernel/src/arch/x86_64/bootstrap_authority.rs` is the sole definition of the
packed authority word: `epoch[63:8]`, `state[7:4]`, `cause[3:0]`.  Its encoder
and decoder reject all non-canonical combinations, including empty states with
an epoch/cause and active states with a cause.  `bootstrap_slot.rs` has one
normative `AtomicU64`; payload data and `observed_epoch` are transport and
diagnostic data only.

The replaced patterns were: payload/observed-epoch permission checks,
independent post-expiry acceptance, store terminalization, and an
authority-only Online helper.  `ApBootstrapControl::arbitrate_deadline_expiry`
and `terminalize_pre_authorization` now use bounded CAS arbitration against
the canonical word.  `wait_for_ap_stage` accepts an expired target only when
the arbitration reports `TargetWon`; there is no final independent load.
Terminal predecessor information is returned from the winning CAS and emitted
by the BSP.  A late AP gets `LateTransitionRejected`, emits the typed marker,
and spins without panicking.

## Online transaction and effects

`ApBootstrapState::Online` is exactly `OnlineCommitted`.  The only
post-authorization path is `ApBootstrapControl::help_online_commit`, with at
most three iterations:

1. execute idempotent A.1 ready/online mask publication, then CAS
   `OnlineAuthorized -> A1EffectsPublished`;
2. execute idempotent TLB registration, then CAS
   `A1EffectsPublished -> TlbEffectsPublished`;
3. CAS `TlbEffectsPublished -> OnlineCommitted`.

The old A.1 stage/sequence/serial side effects are not in this transaction;
they are telemetry and non-idempotent.  `scheduler::init_ap_idle` remains
before `OnlineAuthorized`.  The TLB registration audit found no allocation,
wait, IPI, blocking operation or local-CPU-only dependency: it publishes the
passed logical CPU/PML4 and atomically ORs the online mask.  It is therefore
safe for either AP or BSP to execute once-or-more before the certifying CAS.

`r02bi3ar2_help_online_commit` contains no I/O, allocation, clock read or
wait in its critical transaction.  Fault pauses occur only in fault-gated AP
closures; a BSP helper can complete the same bounded transaction.  The
fault-only late-AP release flag is not authority: it is written only after the
BSP's terminal CAS and the AP must still lose its canonical CAS.

The first `smp=2` runtime reproduction exposed a real AP/BSP helping race:
after an idempotent effect, one helper could lose the certifying CAS because
the other helper had already completed it.  The helper now treats that precise
`WrongState` result as an already-helped transition and re-observes the packed
word within the existing three-transition bound; all other errors remain
terminal errors.  The host regression
`concurrent_helpers_treat_a_lost_effect_cas_as_already_helped` uses two scoped
threads and a barrier to force the race.

The compile-gate review also found that the R2 diagnostic terminal marker and
the post-authorization helper had leaked into builds without
`r02b-i2-bootstrap-slot`.  Those references are now fully cfg-gated.  This
preserves the legacy `bringup-self-tests` profile without granting it R2
authority or changing its historical ready-flag path.

## R0.1C.2 composed regression

The F runner now builds `init` with `r01c2-runtime` whenever the kernel uses
`r01c2-smp-migration`, matching the canonical disk builder.  Its old sender
waited for a fourth endpoint round-trip after the bidirectional handoff;
under the linearizable AP admission timing that wait could remain blocked even
though the kernel had completed both legitimate migrations.  The opt-in RX
fixture now issues its one-shot, existing AP3-to-AP2 held-message stimulus
immediately after the verified contention handoff.  The scheduler continues
to perform the real bounded rollback; neither the fixture nor R2 fabricates
ownership, a marker, or a scheduler state.

## Structural checks

The review searched the R2 implementation for `help_authority`, direct
authority stores, normative `observed_epoch` use, and `|| true` in the new
verifier.  Results: no authority-only helper, no direct authority store after
initialization, no SMP permission use of `observed_epoch`, and no soft-pass
construct.  `tools/verify-r02b-i3ar2-log.sh` requires one complete final-mask
line, exact AP count/mask, and serial `INIT -> Online commit -> deadline
honored` closure for every AP.  It rejects overlap, duplicate final markers,
missing commit/honor markers, and post-terminal Online markers.

The runtime marker `AP Online commit` is emitted only after
`is_online_committed()`.  The matching deadline-success marker is emitted
after that commit; the final online mask is emitted once, after all serial
attempts, and is checked against the selected logical IDs plus BSP.

## Required evidence

Static review is not runtime close-out.  Commit D must be checked with the
full host harness, the synthetic verifier, clean diff/lock checks, then the
specified KVM success, helping, terminal, late-AP, and historical regression
matrix.  I.3B remains outside this review.
