# ADR-0002: SharedFrame IPC transfer and lifecycle boundary

## Status

Provisional and blocked for implementation.

## Context

`SharedFrame` is represented as a capability type, but the current Ring 0
contract does not define a public creation path, authority model, mapping
lifecycle, unmap operation, ownership rule, or materialized mapping-revoke
protocol. Those omissions make a mapping-affecting implementation unsafe to
infer from the ordinary IPC capability transaction.

## Provisional partial contract

If a `SharedFrame` capability exists through a future legitimate production
operation, an IPC transfer may transfer only that capability. `SYS_SEND` must
not create mappings, choose virtual addresses, or modify any address space.

The transfer uses the existing ordinary-capability transaction semantics:

- rights never increase;
- source and destination are validated before commit;
- destination slots and CDT state change all-or-nothing; and
- a failure makes neither a destination capability nor partial transaction
  state visible.

This is a capability-transfer rule only. It is not a shared-memory
implementation.

## Explicit non-decisions

- This phase adds no public `Frame` to `SharedFrame` conversion.
- It adds no rights, syscalls, handle types, or ABI changes.
- A test-only helper is not a substitute for a legitimate production creation
  operation.
- There is no mapping lifecycle, public unmap operation, VMM-side rollback, or
  address-space ownership protocol.

## Revocation boundary

Revoking a `SharedFrame` capability prevents future operations through that
capability and its invalidated derivatives. It does not automatically remove
mappings already installed through a future mapping interface. Removing such
mappings requires an explicit unmap and lifecycle protocol with its own
ordering, ownership, failure, and rollback rules.

## Consequences

The existing ordinary IPC transaction must continue to reject `SharedFrame`
until a future phase establishes that the capability can be created
legitimately and that its transfer has no undeclared VMM side effects. No
claim is made here about complete shared memory, mapping revocation, or VMM
rollback.

## Decisions required before implementation

1. Define an ABI-stable creation/retype authority and object ownership model.
2. Define map, unmap, remap, and teardown semantics, including address-space
   ownership and virtual-address selection authority.
3. Define revocation interaction with installed mappings and observable fault
   behavior.
4. Define transaction boundaries and rollback for VMM/page-table side effects.
5. Define concurrency, TLB-shootdown, and teardown ordering requirements.
6. Add production-path tests and runtime evidence for each failure boundary.

