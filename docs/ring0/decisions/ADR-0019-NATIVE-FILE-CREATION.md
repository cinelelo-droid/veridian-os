# ADR-0019: Native exclusive file creation and named open

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: D3_VFS_OPEN_NAMED 0x54 and
  D3_VFS_CREATE_NEW_NAMED 0x55.
- Add this decision-file hash and its section-13 record row.
- No old constant, function signature, struct, syscall, register,
  feature or version change. These opcodes belong to the VFS endpoint.

## Named descriptor requests

Both requests are `[op, name0..3]` with at least five declared words
and a HELLO-bound caller session. Names use the existing canonical
d3_tagged_name_ok validator, including names 5/7 that legacy resolvers
refuse. Success is exactly ACK in the low u32 and descriptor in the
high u32, bounded by the existing eight-descriptor table. OPEN_NAMED
opens an ordinary caller-owned descriptor with cursor zero. It does
not acquire an EXEC lease or authorize execution.

CREATE_NEW_NAMED creates and opens only an absent RAM name. EXISTS
refuses without truncating contents, attrs, generations or cursors.
File and descriptor capacity are checked before claiming a file;
other typed refusals precede creation. Initial size and attrs are zero.
The existing single-dispatch admission, generation, session ownership,
storage admission and scrub rules apply. CREATE_NEW and legacy CREATE
retain their original name restrictions and reply/overwrite semantics.
The block VFS checks declared extent and refuses named creation with
READ_ONLY. Its persistent write policy remains unchanged.

## Native producer and failures

The SDK creates only canonical tmp: paths, at most 64KiB. It holds
the same per-provider process guard as reads and metadata. A producer
must fill exactly the supplied slice, at most 40 bytes; only an exact
WRITE ACK advances the acknowledged count. An exact final descriptor
FSTAT is required. Empty creation invokes no producer or WRITE.
The reader uses OPEN_NAMED and existing FSTAT/READ_TAGGED/NEXT_TAGGED,
so cat/cksum can consume every canonical name metadata can expose.

Each IPC is bounded to one scheduler second; creation has a total
60-second scheduler budget. Cleanup separately attempts a known fd
CLOSE, epoch CLOSE and endpoint revoke, each IPC bounded to one second.
Success requires acknowledged cleanup. Explicit HELLO refusal never
closes another caller's epoch; ambiguous HELLO gets epoch cleanup.
No mutation or consuming operation is retried after an ambiguous reply.

Failures carry the primary error, creation provenance (not-created,
possible, created), exact acknowledged-byte count and cleanup status.
After an ambiguous CREATE the name may exist and the unknown descriptor
is released through epoch CLOSE; no descriptor is guessed. After a
lost WRITE ACK actual stored bytes can exceed the acknowledged count.
No automatic DELETE, rollback, exclusive content lease, transactional
whole-file write, pathname stability or durability is promised. Other
callers can mutate/delete/recreate names under existing provider rules.

## Native program

genfile consumes DDENV argv: `run genfile tmp:name size [pattern]`.
Size is decimal 0..65536. The default content repeats bytes 0..255;
a nonempty optional argv pattern repeats verbatim across frame boundaries.
No heap, full-file buffer, stdin or Linux runtime is used. Native
console OUTPUT reports success or failure provenance without taking
the shell's input epoch. Exit codes are 0 success, 2 bad usage/size,
1 service, write or output failure. Output failure can follow successful
file creation; it does not roll back the file. Creation never grants EXEC.
