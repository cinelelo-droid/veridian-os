# ADR-0018: Tagged native metadata snapshots

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: D3_VFS_LS_TAGGED 0x52,
  D3_VFS_STAT_TAGGED 0x53, D3_VFS_METADATA_BYTES 56 and
  D3_VFS_METADATA_MAX 16.
- `[fns shared/src/d3_contract.rs]`: new d3_tagged_name_ok signature.
- Add this decision-file hash and its section-13 record row.
- No old constant, function, struct, syscall, register or feature
  changes. D3 version 2 and all legacy wires remain. Opcodes are scoped
  to the VFS endpoint; numerical overlap with ASSIST is not a mux.

## Request and snapshot

LS_TAGGED is `[op]`; STAT_TAGGED is `[op, name0..3]`. Both require the
existing HELLO-bound caller session and declared argument extent.
Success is CHUNK with the exact row count in its high u32. STAT_TAGGED
has count 1, or the existing NOT_FOUND refusal. A complete listing has
0..16 rows; overflow refuses FILE_TOO_LARGE, never truncates.

Each 56-byte row is name[32], u64 byte length, u64 type and u64 attrs,
all numeric fields little-endian. NEXT_TAGGED serves four bytes per
CHUNK, then exact DONE. Raw NEXT mixed with a tagged pull refuses
MALFORMED and lapses the cursor, as already defined for binary reads.
Non-pull requests and epoch close clear it. No new cursor, stage buffer,
descriptor, device authority or EXEC grant is allocated.

The provider copies its entire result into the existing caller stage
in one dispatch. Later mutation by another caller does not rewrite that
staged snapshot; other sessions retain independent stages. This is
metadata at the request, not a file-content snapshot, stable pathname,
open descriptor, generation lease or multi-request transaction.

Type uses the existing FILE/DIR vocabulary. Current flat providers
emit FILE only. DIR is reserved and requires zero size/attrs. Attrs
use the existing EXEC bit, without Unix owner or permission inventions.
Tmpfs reports its actual file attrs; the RO VFS fixture reports zero,
which is not a RAM execution permission grant.

## Tagged names and clients

d3_tagged_name_ok requires a nonempty canonical NUL-padded name of at
most 32 bytes. It retains the existing separator, interior-NUL, parent
name, control-byte 1..4 and leading/trailing whitespace restrictions.
It omits the old packed-u64 sentinel restriction because bytes move
in tagged words. Names `5` and `7`, and sizes 53/55, are metadata here.
The legacy name resolver and raw LS/STAT still refuse their prior
unservable cases; this amendment does not extend legacy OPEN or reads.

The native SDK holds the same per-provider process guard used by its
file reader. It validates row count, every CHUNK, final DONE, canonical
names, types, attrs, uniqueness and a named STAT's exact returned name.
No row escapes before full validation, epoch CLOSE and endpoint revoke
succeed. Rows are sorted by name bytes. Calls are bounded to one
scheduler second and the request to 60 scheduler seconds; consuming
pulls are never retried. Ambiguous HELLO gets cleanup; explicit refusal
does not close foreign epochs. Cleanup after a primary error is
attempted, not guaranteed, and retains the primary error.

Native ls/stat receive DDENV argv and use the ordinary delegated pack
and existing exit status. Output uses the U45 console door, escapes
nonprintable bytes and backslash, and never acquires input ownership.
Current roots are flat `tmp:`/`blk:`; no directory traversal, persistent
writes, Linux guest, native process pipes or hardware claim is added.
