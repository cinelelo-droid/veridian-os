# ADR-0016: Native binary transfer and installation

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: append D3_VFS_READ_TAGGED
  (0x4E), D3_VFS_NEXT_TAGGED (0x4F), D3_VFS_CREATE_NEW (0x50),
  D3_VFS_FSTAT (0x51), D3_VFS_ERR_EXISTS (15).
- Add this decision-file hash and its section-13 amendment row.
- No syscall, shared struct/function body, register map, feature or
  protocol version changes. Existing op values and shapes stay intact.

## Semantics

The capability endpoint selects the service contract. Values 0x50/0x51
extend the VFS family on VFS endpoints; ASSIST endpoints retain their
own meanings for those values. This amendment records that extension
past the original v2 VFS band.

READ_TAGGED takes `[op, fd, len]`. The fd is an ordinary session-owned
handle. Length zero is malformed; larger lengths clamp to 4096. The
same native provider read leg fills the existing per-session stage and
advances the fd cursor. The reply is CHUNK with the actual byte count
in its upper u32. Both tmpfs and the block-backed VFS serve it.

NEXT_TAGGED takes `[op]`, returning CHUNK with up to four little-endian
data bytes in its upper u32, zero padded at the final tail. EOF is exact
DONE, repeatable until another operation. Provider-private cursors are
independent of the legacy raw pull. Mixing raw and tagged NEXT refuses
MALFORMED and abandons both cursors. Other operations, epoch CLOSE and
confirmed-dead reclamation abandon the tagged cursor. Legacy READ/BULK,
LS/STAT and NEXT retain their wire and U43 EXEC_READ remains unchanged.

CREATE_NEW takes `[op, name0..name3]`, with the existing flat-name
grammar. tmpfs checks absence and both fd tables before creating an
empty file with attributes zero, then replies ACK with its fd in the
upper u32. An existing name returns EXISTS without changing its bytes,
cursor, generation or attrs. The single provider dispatcher makes this
absence-and-create step atomic. The block-backed VFS refuses READ_ONLY.

FSTAT takes `[op, fd]`, applies the same ownership/generation gates as
READ, and returns ACK with the regular file length in its upper u32.
Larger lengths refuse FILE_TOO_LARGE. It queries the open handle and
represents lengths 53/55 which legacy named STAT refuses.

The shell uses FSTAT, tagged reads and CREATE_NEW for cp/mv and the new
`install <src> <tmp:dst>`. It checks exact counts, tail padding, EOF,
WRITE acknowledgments and both fd CLOSEs before an install's explicit
boot-class ATTR_EXEC grant. No grant is implied by ordinary copying.
Bounds are 64KiB per transfer, 512-byte client windows, 60 scheduler
seconds total, one second per call and up to three additional cleanup
calls. Cursor-changing operations are not retried after a lapse.

This is a bounded copy, not a source snapshot, atomic replacement or
signature scheme. Concurrent changes can cause refusal or affect copied
content; the existing ATTR grant authorizes the current named file.
An acknowledged creation followed by failure triggers fd cleanup and
destination DELETE. Unacknowledged deletion is reported as a possible
partial destination. An ambiguous CREATE is never deleted by name,
since ownership was not acknowledged. An ambiguous ATTR may have granted
execution if subsequent deletion also fails. No false rollback claim.

RAM files remain volatile; VRD1FS stays read-only through its native
service door. No Linux dependency, new device claim or hardware claim.
