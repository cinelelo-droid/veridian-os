# FIX lane `w25-broker-dropbomb` -- F-PU-5

Branch `feat/w25-broker-dropbomb`, cut at `wave1/integration` tip
`1f5e79d42` (merge corr-w25-enosys-frontier PR #709). Closes the
conditional P2 audit finding F-PU-5
(`docs/tracku/AUDIT_FINDINGS.md`): `DeviceBroker::revoke_device`
dropped the armed `DropBomb` session guard on error arms.

Scoped grant: `kernel/src/platform/broker/broker.rs` +
`kernel/src/platform/broker/session.rs` only -- session.rs read
first and left UNTOUCHED (`defuse()` was already the documented
disarm method; no new API was needed). `kernel/src/syscall/` door
code is sibling-owned -- zero bytes touched.

## F-PU-5 (P2) -- revoke_device dropped the armed DropBomb on error arms

**Defect.** `revoke_device` takes the `DriverSession` by value --
the session arrives with its `DropBomb` armed (session.rs:38-43:
armed on take, defused only on explicit commit; a `Drop` while
armed panics "DriverSession dropped without being revoked by the
broker (lifecycle leak)"). Two early-return arms in the function
dropped the still-armed bomb:

1. `let index = self.find_index(session.id)?;` -- an unknown /
   mismatched device id propagated `Err(UnknownDevice)` while
   `session` went out of scope armed -> panic instead of the
   error return the `Result<(), BrokerError>` signature promises.
   (The finding's cited arm; "mismatched-session path" -- a
   caller revoking with a stale or wrong session handle.)
2. `self.attachment_epoch[index].checked_add(1).ok_or(
   BrokerError::DeviceCapacityExceeded)?;` -- the same defect
   shape one arm later: u64 epoch overflow propagated by `?`
   under an armed bomb. Reachability is astronomically remote,
   but the architect ruling (2026-10-08, F-SYS2-4 precedent) is
   explicit: panic-on-error-arm is a defect regardless of
   reachability.

The two refused-revoke arms between them (not-Bound/Active ->
`InvalidStateTransition`, generation-mismatch ->
`ResourceGrantMismatch`) already ran `session.bomb.defuse()`
before returning -- the defect was inconsistent arm coverage,
not a missing mechanism.

**Fix.** Both propagation arms converted to the file's own
match-idiom (`bind_driver`'s `find_index` call sites already
use `match`): the lookup arm and the epoch arm now run
`session.bomb.defuse()` BEFORE `return Err(..)`, and the real
error is returned unswallowed (`Err(e)` from the lookup, never
remapped). `let mut session = session;` moves above the lookup
so the bomb is reachable for disarming on the first arm.

**Early-return enumeration** (arm = the by-value move into
`revoke_device`; commit = the terminal `session.bomb.defuse();
drop(session); Ok(())` tail):

| # | site | arm | disposition |
|---|------|-----|-------------|
| 1 | `find_index(session.id)` | `Err(e)` (UnknownDevice) | FIXED -- defuse then `return Err(e)` |
| 2 | `states[index]` not Bound/Active | `InvalidStateTransition` | already disarmed -- kept |
| 3 | `generation != generations[index]` | `ResourceGrantMismatch` | already disarmed -- kept |
| 4 | `attachment_epoch.checked_add(1)` | `DeviceCapacityExceeded` | FIXED -- defuse then `return Err(..)` |
| -- | commit tail | `defuse(); drop(session); Ok(())` | unchanged |

Zero `?` operators remain in the function body; exactly four
`return` sites exist, every one immediately disarmed. No
`mem::forget`, no lifecycle restructure -- the session is
dropped through the same door in every outcome, defused first.

**Needle.** `Err(e) => { session.bomb.defuse(); return Err(e); }`
on the lookup; `None => { session.bomb.defuse(); return Err(
BrokerError::DeviceCapacityExceeded); }` on the epoch arm;
`session.bomb.defuse();return` x4 and `session.bomb.defuse()`
x5 (4 arms + commit) in the function window; zero `?`.

**Sibling consumers audited** (no second defect of the class):
- `release_provisioned` -- `if let Ok(index)` shape, never a
  propagation arm; bomb defused unconditionally before drop.
- `retire_session` -- unconditional `defuse(); drop(session);`.
- `bind_driver` -- its `find_index` Err arm returns the session
  inside the error tuple (`return Err((e, session))`): the armed
  bomb rides out live to the caller and is moved (never
  re-armed) through the typestate transition; no drop happens.

**Residual disclosure.** None within the grant. The epoch arm
returning `Err` still leaves `states[index]` already flipped to
`Revoked` (the state write precedes the epoch bump in the
original order, kept verbatim) -- the same pre-fix shape, a
rollback-free ordering question for a different finding if the
architect cares; out of F-PU-5's panic-vs-error scope.

## Discipline kept

- Grant: `broker.rs` edited; `session.rs` read-only (the
  `defuse()` API was sufficient -- no disarm method added).
  ZERO `kernel/src/syscall/` bytes, ZERO other kernel/src files.
- `docs/tracku/AUDIT_FINDINGS.md` F-PU-5 row: `-- | CONDITIONAL`
  -> `w25-broker-dropbomb | IN-LANE -- ruling 2026-10-08:
  panic-on-error-arm is a defect regardless of reachability
  (F-SYS2-4 precedent)` (the V-03 conditional-to-in-lane shape).
- US-ASCII on every authored surface; the F-9 doc comment's
  pre-existing em-dash is context, not an authored byte.

## Gates

1. `cargo check -p veridian-kernel --target x86_64-unknown-none`
   x4 profiles (default / virtio / bringup-self-tests /
   iommu-program) -- all PASS.
2. `bash tools/check-abi-freeze.sh` -- PASS (exit 0).
3. `rustfmt --edition 2021` on broker.rs -- the file carries 8
   pre-existing drift hunks (imports :1/:12, :216/:224/:269/
   :279/:303/:311); ZERO hunks inside the lane window
   (:564-612); authored hunks format-clean.
4. Host pins `cargo test --lib r_fix_w25_broker_dropbomb` +
   full `--lib` serial gate -- verbatim tails in the sidecar.
5. Pins: `r_fix_w25_broker_dropbomb` (10 tests) -- the lexical
   arm census plus a verbatim splice of the post-fix
   `revoke_device` compiled and DRIVEN on-host: scripted
   `find_index` Err, state gate, generation mismatch, epoch
   overflow, and the commit path; a defuse counter proves the
   disarm ran on every arm (a reintroduced `?` panics the drive).
