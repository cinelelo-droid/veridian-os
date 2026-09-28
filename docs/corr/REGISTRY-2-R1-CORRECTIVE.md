# corr/registry-2-r1 — the audit/registry-2 corrective

Lane `corr/registry-2-r1`, branched off `origin/hoplite/parion-f1e092d0`
(tip `1cf87fa4`). Repairs the three defects `audit/registry-2` found on
the COMPOSED registry surface; the EXPECTED-RED pins in
`kernel/tests/r01a-host/src/r_audit_registry2.rs` now assert the
repaired shape and pass.

## F-ARG2-1 (major) — type-blind REGISTER deposit brokering

The defect: REGISTER stored `out.cap_slots[0]` verbatim and
`reply_leg_delivered_cap` narrowed only `Endpoint|Notification` — every
other cap type was delivered to LOOKUP callers verbatim with GRANT
intact, letting a registrar broker e.g. `R|W|G` bootstrap untypeds
(retype authority) to any resolver on an unscoped row.

The fix is **kernel-side** (`kernel/src/cap/space.rs`): the `_` arm now
delivers `cap.mint(CapRights::NONE, 0)` — an inert copy (the reply still
commits, so the caller unblocks with a dud cap rather than wedging on a
refusal). Registry-side options could not close the hole: `RecvOutput`
carries no cap type, there is no cap-type introspection syscall, and
rejecting non-Endpoint deposits required one — a §13/ABI wire change,
which the lane rules forbid. The send legs are untouched: a door
deposited into a serving domain still arrives verbatim (RW|GRANT) for
re-serving. The only in-tree reply-leg cap producer is the registry's
`reply_msg.cap_transfer[0]`, which always mints `Endpoint` — in-tree
behavior is unchanged.

## F-ARG2-2 (minor) — member pin bound to live-owner, not identity

The defect: the member disjunct resolved the member's *name* to a live
owner per LOOKUP, and `claim_tombstone` accepted any badge-0 claimant
over a membered tombstone — reclaiming a dead member's name silently
inherited member-owner resolve authority.

Rows are now 6-tuples carrying `member_tid`: the member's owner tid is
recorded once — eagerly at REGISTER/claim-tombstone (a tombstone carries
its previously-bound tid across the death boundary), lazily at the first
live consult in `lookup()` — and **never rebound**. The member disjunct
compares `out.sender_tid == member_tid` instead of a live `member_owner`
resolve. Kernel tids are never recycled, so a bound dead tid admits
nobody; reclaiming a dead member's name yields a fresh tid that fails
the pin. Residual (documented): if the member service respawns, the pin
stays bound to the dead tid until the row re-registers — fail-closed,
never permissive.

## F-ARG2-3 (minor) — OP_NOTIFY_EXIT caller gate

The defect: the only caller gate was `out.badge != 0` — every badge-0
domain could drive the scratch-TCB liveness probe (a successful bind
rewrites the live target's priority to 128).

The gate is now `registry.janitor_tid() == Some(out.sender_tid)` —
`janitor_tid()` is the live owner of the `pm` row
(`SPAWN_SERVICE_NAME` via `member_owner`, fail-closed when pm is dead or
unregistered). init's advisory `notify_pm_exit` report is now refused:
dead rows still drain (the lazy sweep, the per-hit consult, and the
capacity sweep), and a respawned pm's fresh REGISTER tombstones the
stale row, so only promptness of the report path is lost.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — 6759 passed, 0 failed.
- `./tools/check-abi-freeze.sh` — PASS (frozen surface identical).
- `cargo check -p veridian-kernel` + `cargo check -p registry` — clean.
