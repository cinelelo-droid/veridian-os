# ADR-0020: Native canonical RAM-file removal

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: D3_VFS_DELETE_NAMED 0x56.
- Add this decision-file hash and its section-13 record row.
- No old constant, function signature, struct, syscall, register,
  feature or version change. The opcode belongs to the VFS endpoint.

## Request and native lifetime rules

DELETE_NAMED is `[op, name0..3]`, with at least five declared words
and a HELLO-bound caller session. It uses the existing canonical
d3_tagged_name_ok validator, including names 5/7. Success is exact
ACK with no payload. Typed provider refusals precede removal.

The operation uses the same RAM deletion arm as legacy DELETE.
An active EXEC lease refuses BUSY before touching contents or attrs.
All resident pages, including padding, are scrubbed before freeing
the file slot. Existing open descriptors become invalid immediately;
generation checks keep them invalid after slot/name reuse. This is
the existing native deletion policy, not POSIX open-unlink retention.
Recreation starts with attrs zero and grants no execution authority.
Deletion allocates no descriptor, page, cursor or new service state.
It can reclaim a full file table or arena without additional capacity.

Legacy DELETE keeps its old resolver restrictions and exact ACK.
Deletion authority is unchanged: the existing delivered tmpfs endpoint
and caller session govern the operation. The block VFS checks argument
extent and refuses DELETE_NAMED with READ_ONLY, preserving DQ-RM-4.

## SDK provenance and bounded cleanup

services::remove_file accepts canonical tmp: paths and holds the same
per-provider process guard as reads, creation and metadata. Bare/blk:
names refuse READ_ONLY before registry lookup. The generic removal
codec uses a 60-second scheduler budget and one-second IPC deadlines.
It acquires no descriptor or metadata snapshot.

Failures carry the primary error, removal provenance (not-removed,
possible, removed) and cleanup status. The mutation is marked possible
only when it is actually submitted. Only exact ACK proves removal;
a lost or malformed response stays possible. Typed refusal remains
not-removed. No ambiguous mutation is retried: another caller could
recreate the name before a retry and lose its different object.

Epoch CLOSE and endpoint revoke are attempted even after transfer
deadline expiry, with a separate one-second bound for CLOSE. Success
requires acknowledged cleanup. Explicit HELLO refusal never closes
a foreign epoch; ambiguous HELLO gets cleanup without DELETE.
Cleanup failure after an ACK reports removed, retaining that known
effect. A primary refusal/deadline/protocol error survives cleanup
failure. Provenance describes the object at the submitted name;
it does not promise continued pathname absence or restoration.

## Native rm

`run rm tmp:name` consumes one DDENV pathname. It is an in-repo native
program using the ordinary delegated pack, console OUTPUT and exit
status. Exit is 0 for acknowledged removal/cleanup/output, 2 for bad
argument count, 1 for path/service/removal/cleanup/output failure.
Diagnostics state error, removal provenance and cleanup status.
Output failure can follow completed removal and does not restore
the file. No recursive/multiple-name transaction, directory traversal,
stdin, heap allocation, Linux runtime or persistent write is added.
