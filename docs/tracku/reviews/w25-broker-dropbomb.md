# Review: w25-broker-dropbomb (rev-w25-broker-dropbomb)

Hostile independent review of the `w25-broker-dropbomb` merge
`0592b932e` ("merge w25-broker-dropbomb (PR #713)", Merge:
`c44261d53` `53a2b6c38`), reviewed at merged tip `b4e44487a` on
`wave1-integration` (dash -- the remote also carries
`wave1/integration` slash at `1f5e79d42` without the merges; the
dispatch's "wave1/integration TIP" resolves to the dash line the
merge actually landed on). Lane head `7ed8010fa` (records at
`53a2b6c38`). Nothing trusted; every claim re-derived from the
merged tree. Zero production bytes -- review, not patch.

**VERDICT: REVISE -- 0C/0M/0m/1n.**

The F-PU-5 fix verifies SOUND on every substantive axis: the
exit census is complete, every error arm disarms before
returning, the commit tail is unchanged and sole-success,
sibling consumers are clean, the disclosed residual is benign,
scope is confined, session.rs is untouched, and the fix pin set
is non-vacuous. The single finding is a pin-attribution nit in
the fix lane's own sibling check.

## Hostile method

- Census re-derived independently (not trusting the fix lane's
  counts): `revoke_device` window `pub fn revoke_device<` ..
  `/// F-11: abort path` (broker.rs:564-626), `//` comments
  stripped, whitespace collapsed, every `return`/exit point
  enumerated (`kernel/logs/rev-w25-broker-dropbomb/
  census-rederiv.txt`).
- Per-consumer windows audited beyond the claimed three --
  provision_device, bind_driver, activate_device,
  activate_factory_device, release_provisioned, retire_session,
  bootstrap_devices (`sibling-windows.txt`).
- Merge fidelity: `git diff 0592b932e^2..0592b932e` on
  broker.rs is EMPTY (merged file == lane-tip file); kernel/src
  merge-window delta is exactly `[broker.rs]`; session.rs's
  merge-window diff is empty; no heals have touched the
  reviewed files since the merge (`scope-diff.txt`).
- Residual mechanism-checked against provision_device's
  re-admission gate and deliver_mmio's duplicate gate rather
  than accepting the disclosure.
- Fix-pin non-vacuity audited textually: the census pin's
  literal counts, the splice drive's verbatim-fn compile, the
  five scenario marks, and the DEFUSES counter.

## Checklist verdicts (dispatch item by item)

1. **Census of early returns is COMPLETE.** Re-derived: exactly
   four `return` sites in the arm->commit span --
   find_index Err arm (:569), Bound/Active lifecycle gate
   (:573), generation-mismatch gate (:577), attachment_epoch
   `checked_add(1)` overflow arm (:601). Each carries
   `session.bomb.defuse();` as the immediate in-arm predecessor
   of its `return`. Zero `?` in stripped code, zero
   `mem::forget`. The only panic-capable ops inside the span are
   `[T;512]`/`[T;64]` array indexing and `issued_mmio` slicing
   whose bounds are structural invariants (index provenance =
   find_index Ok arm over manifest position; `issued_mmio_count`
   bounded by deliver_mmio's `>= MAX_ISSUED_MMIO` gate, the only
   incrementer) -- an OOB there is a broken-invariant abort under
   panic=abort, not an error return, and an unwind drop would
   panic identically. No other exit class exists: no fallible
   calls, no loop breaks, no destructuring drops of the armed
   session.
2. **Disarm protocol correct.** All four error arms run
   `session.bomb.defuse()` unconditionally BEFORE `return
   Err(..)`; the real error propagates unswallowed
   (`return Err(e)` at :569, `return Err(BrokerError::*)` at
   :573/:577/:601). One defuse per arm, no double-defuse (defuse
   is idempotent anyway -- `self.armed = false`), no
   defuse-then-use (each defuse's successor token is `return`;
   the tail defuse's successor is `drop(session)` --
   consumption, not use). session.rs is untouched in the merge
   window; `defuse()` (:33-35), `Drop`-panics-while-armed
   (:38-43), and `transition()`'s `bomb: self.bomb` carry (:102)
   are the documented protocol.
3. **Commit tail unchanged.** `session.bomb.defuse();
   drop(session); Ok(())` verbatim at :620-623 -- the sole `Ok`
   in the span, still the only success path.
4. **Sibling consumers clean** -- audited wider than claimed:
   - `bind_driver` (:459-479): both Err arms return the armed
     session by value (`Err(e) => return Err((e, session))`
     :469, `Err((BrokerError::InvalidStateTransition, session))`
     :473) -- caller owns disarm; the Ok arm moves the bomb via
     `session.transition(driver)` :470 (carried inside
     transition(), session.rs:102). Zero defuse -- correct, the
     session must move or return.
   - `activate_device` (:481-514) + `activate_factory_device`
     (:517-553): find_index Err -> `(e, session)`, Bound-gate Err
     -> `(InvalidStateTransition, session)`, driver Err ->
     `states[index]=Failed` + `(e, session)`; Ok rebuilds carry
     `bomb: session.bomb,` (:506, :545). Every exit returns or
     moves the armed session.
   - `release_provisioned` (:633-672): ZERO returns/`?`;
     unconditional tail `session.bomb.defuse(); drop(session);`;
     epoch bump best-effort. The find_index miss arm is safe on
     the invariant that only manifest-pushed sessions arm.
   - `retire_session` (:673-679): unconditional defuse+drop,
     zero exits.
   - `provision_device` (:120-188): the armed session
     materialises ONLY in the `Ok(DriverSession{.. bomb:
     DropBomb::armed()})` tail (:182); the deliver_dma_domain Err
     arm rolls back state/generation/attachment-pair/epoch before
     `return Err` -- no bomb exists on any error exit.
   - `bootstrap_devices` (:681-727): arms only just-created
     sessions; every failure path routes to a defuse door
     (instantiate Err -> release_provisioned; bind Err ->
     release_provisioned; activate Err -> retire_session). The
     `i >= results.len()` capacity `return` fires BEFORE any
     session exists in that iteration and is unreachable anyway
     (PlatformManifest = DeviceTree<512> == results.len()).
5. **Disclosed residual benign** -- mechanism-checked, not taken
   on faith: the epoch-overflow Err arm leaves `states[index]`
   flipped to `Revoked` (the state write :588 precedes the epoch
   bump :598 -- the disclosed pre-fix ordering). Benign because
   (i) the handle is consumed by value (`session: DriverSession`
   + `#[must_use]`), so no same-session retry can observe it;
   (ii) `provision_device`'s gate rejects every state EXCEPT
     Unprovisioned and Revoked (`previous_state != Unprovisioned
     && != Revoked -> DeviceAlreadyProvisioned` :126-131), so a
     fresh provision admits Revoked, flips it to Provisioned
     (:150), writes a new generation (:149) and bumps the epoch
     (:160) -- any stale token mismatches;
   (iii) the `issued_mmio` entry left behind is fail-CLOSED:
     deliver_mmio's `owner == Some(id)` gate returns
     `ResourceAlreadyDelivered` (:392-394) -- the device's MMIO
     stays refused until a successful revoke prunes the entry;
     stuck, never leaked. The arm is unreachable in practice
     (u64 epoch cycles). Disclosed accurately; also noted:
     revoke's no-rollback ordering is the mirror of
     provision_device's full-rollback arm -- an asymmetry, but a
     pre-existing one, out of F-PU-5's panic-vs-error scope.
6. **Scope confined.** Merge-window kernel/src delta =
   `[broker.rs]` only; session.rs read-only (0-line diff). No
   heals on the reviewed files since the merge.
7. **Fix pins assert real invariants, non-vacuous** -- with one
   attribution nit (F-1). The census pin's literal counts (4
   returns / 5 defuses / 4 disarm-first / zero `?`) trip on any
   reintroduced `?` or dropped defuse; the splice drive compiles
   the verbatim production fn into a rustc harness and exercises
   all five arms with a counted DEFUSES + armed-drop-panics
   stub, so it cannot pass while a disarm is missing; the
   disarm-protocol pin watches session.rs's shape verbatim; the
   merge-evidence pin watches ancestry.

## Findings

**F-BDB-REV-1 (n)** --
`kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs:268-279`:
`fix_pu5_sibling_consumers_clean` needles `bomb:session.bomb,`
inside a window `pub fn bind_driver<` .. `/// F-11: revocation
applies` that spans bind_driver + activate_device +
activate_factory_device. The literal lands ONLY at
broker.rs:506 and :545 (the activate fns' rebuild sites) --
bind_driver's own body carries `Ok(session.transition(driver))`
and the bomb rides inside `transition()` (session.rs:102
`bomb: self.bomb`). The pin's comment and assert-message claim
"the armed bomb MOVES through the bind transition" /
"bind_driver no longer moves the armed bomb forward" -- vacuous
for that claim in both directions: bind_driver could drop the
bomb and the pin stays green (the activate literal still
fires); the activate fns could switch to `session.transition(..)`
and the pin goes red while the real claim still holds. A second
assert in the same fn, `Err(e)=>returnErr((e,session))`, does
land in bind_driver (:469) -- but bind_driver's OTHER Err arm
(`Err((BrokerError::InvalidStateTransition,session))` :473) is
never asserted; same window-boundary sloppiness.
**Mechanism:** window anchored wider than the claim; needle
binds to a different fn than the assert names.
**Evidence:** `bomb:session.bomb,` absent from bind_driver's own
body (:459-479, verified flat), present at :506/:545 inside the
same window; `Ok(session.transition(driver))` is bind_driver's
real carry; session.rs:102 `bomb: self.bomb` is the move.
**FIXED:** the sibling pin proves bind_driver's own carry (a
`session.transition` needle in a bind-scoped window, or the
session.rs `bomb: self.bomb` carry), or re-binds the claim to
the activate_* field-carry shape it actually measures.
Expected-red pin: `defect_n_w25bdb_rev1_bind_window_overclaim`.
Severity n: the pinned production behavior is itself verified
sound (bind_driver does move the bomb); only the assertion's
attribution is wrong -- corr heals the pin file, no production
edit.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs` -- 10
tests: 9 green re-derivation pins + 1 expected-red defect pin.

Green: `merge_identity_and_records`, `arm_census_rederived`,
`every_error_exit_disarms_first`, `disarm_protocol_unchanged`,
`sibling_consumers_independently_clean`,
`residual_mechanism_verified`, `scope_merge_fidelity`,
`fix_pins_nonvacuous`, `bookkeeping_and_ascii`.

Expected-red: `defect_n_w25bdb_rev1_bind_window_overclaim`
(asserts the healed shape of F-1; flips green only when corr
lands the re-aim).

## Residuals

None new. The F-PU-5 residual (states[index] left at Revoked on
the unreachable epoch-overflow arm) is disclosed by the lane doc
and verified benign above.

## Evidence

`kernel/logs/rev-w25-broker-dropbomb/`: `census-rederiv.txt`
(this review's own exit census + panic-capable-op sweep),
`sibling-windows.txt` (per-consumer windows + disposition map),
`scope-diff.txt` (merge fidelity + zero heals since),
`own-pins.log` (this module's run), `suite-failed-diff.txt`
(paired comm classification), `abi-freeze.txt` (gate tail).
Sidecar: `kernel/logs/solo-integration/rev-w25-broker-dropbomb.cmd.txt`.

## Corrective addendum (corr-w25-broker-dropbomb)

Corrective lane `corr-w25-broker-dropbomb` (branch
`corr/w25-broker-dropbomb`, forked at `origin/wave1-integration`
dash tip `a31977f03` -- this review's merge `74fc9e458` had
already landed, so no fuse was needed) heals the one open
finding; the corr doc is `docs/tracku/CORR_W25_BROKER_DROPBOMB.md`
and the corr pin module is
`kernel/tests/r01a-host/src/r_corr_w25_broker_dropbomb.rs`
(6 tests). The heal is pin-file-only -- zero kernel/src bytes.

| id | status | closure |
| --- | --- | --- |
| F-BDB-REV-1 | CLOSED | `fix_pu5_sibling_consumers_clean`'s window split at `pub fn activate_device<`: the bind-scoped window `pub fn bind_driver<` .. `pub fn activate_device<` now needles bind_driver's true carry `Ok(session.transition(driver))` (the armed bomb rides inside `transition()` -- session.rs:102 `bomb: self.bomb`) plus BOTH Err-arm tuple returns including the `Err((BrokerError::InvalidStateTransition,session))` arm this review noted was never asserted; the activate pair's own window `pub fn activate_device<` .. `/// F-11: revocation applies` owns the `bomb:session.bomb,` count (exactly 2, at :506/:545). The stale bind-window `contains("bomb:session.bomb,")` needle is gone -- the literal is asserted only where it lands. |

Defect pins: `defect_n_w25bdb_rev1_bind_window_overclaim` flips
green under this lane's heal -- module filter
`r_rev_w25_broker_dropbomb` runs 10/10.
