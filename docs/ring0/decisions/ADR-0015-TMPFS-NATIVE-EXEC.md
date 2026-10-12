# ADR-0015: Native execution from tmpfs

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire
amendment; implements PLAN-TRACKU-NEXT ruling 5 and Wave B2.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: append D3_VFS_EXEC_OPEN
  (0x4C), D3_VFS_EXEC_READ (0x4D), D3_VFS_ERR_BUSY (14).
- `[consts shared/src/spawn_contract.rs]`: SPAWN_VERSION and
  SPAWN_VERSION_MAX become 4; append SPAWN_OP_RUN_TMP (0x7D),
  SPAWN_OP_RUN_TMPV (0x7E), SPAWN_REQUEST_OPS_V4, and error codes
  NOT_EXECUTABLE (17), FS_UNAVAILABLE (18), FS_BUSY (19), FS_IO
  (20), plus SPAWN_ERR_CODES_V4.
- The decision-file row for this record is added. No syscall body,
  syscall row, shared struct, register map or feature matrix changes.
  All existing op values/shapes, error values and v1-v3 arrays remain.

## Semantics

The boot-authorized shell grants EXEC through existing ATTR. Writing
does not grant execution. EXEC_OPEN atomically verifies that grant
and creates a generation-bound read lease. Until its last lease ends,
file WRITE, CREATE/truncate, DELETE and non-query ATTR return BUSY.
Normal handle reads remain available. Existing CLOSE, epoch teardown
and confirmed-dead session cleanup discard the lease with its handle.

EXEC_READ accepts only a leased handle and returns up to four bytes
as CHUNK with a u32 payload. The final partial word is zero padded;
EOF is exact DONE. Unlike raw NEXT payloads, arbitrary binary bytes
cannot impersonate a wire terminator or transport lapse.

RUN_TMP/RUN_TMPV need v4 and the existing pm boot-client authority.
The name is a flat tmpfs file name, at most 28 bytes, without `tmp:`.
RUN_TMPV uses RUNV's header and ARG staging; file/grant resolution is
at final ARG, not at arm time. The committed private snapshot is
validated before any pool acquire or child-object creation. The
permission authorizes that snapshot, not continuous mutable backing.

Bounds: 64KiB private pm buffer, at most 16 program headers, existing
24 PT_LOAD-page budget, 30 scheduler-clock seconds for the read,
one second per call and two bounded cleanup calls. ELF must be static
x86_64 little-endian ET_EXEC, without dynamic/interpreter headers,
overlapping page mappings, writable executable segments, kernel-half
addresses or stack/DDENV collisions. Entry must be file-backed and
executable. Existing native loader and lifecycle handle accepted images.

The grant authorizes a file and is not a signature or content digest.
Existing writes outside a lease retain existing ATTR semantics. RAM
files are volatile; block-backed VRD1FS remains read-only. Existing
generic READ/NEXT and `cp` retain their documented raw-word ambiguity;
the new exec read itself is binary safe. No new hardware claim.
