# ADR-0021: Binary-safe tagged block reads

Ratified by the second architect under the user's implementation
directive, 2026-10-13. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/d3_contract.rs]`: D3_OP_LOAD_RANGE_TAGGED 0x57
  and D3_OP_NEXT_RANGE_TAGGED 0x58, on the registered `blk` endpoint.
- Add this decision-file hash and its section-13 record row.
- No old constant, function signature, structure, syscall, register,
  feature or version change. Legacy LOAD_RANGE/NEXT keep their raw
  sentinel restrictions, reply shape, cursor and authority rules.

## Request and reply

LOAD_RANGE_TAGGED is `[op, lba, count]`, at least three declared words.
Count is 1..=4 sectors of 512 bytes, bounded to the existing 2048-byte
stage. An overflowing `lba + count`, missing arguments or out-of-range
count refuses MALFORMED before device access. Device failure refuses IO
and leaves the new cursor unarmed. Success performs one read_sectors
request and answers exact `d3_vfs_val(CHUNK, count*512)`.

NEXT_RANGE_TAGGED is `[op]`. Its reply is one word: low 32 bits CHUNK,
high 32 bits the next four little-endian bytes. Every u32 payload is
representable, including raw DONE/ERR and all kernel-error bit patterns.
At the exact staged end it replies `d3_vfs_val(DONE, 0)`; this EOF is
repeatable. An unarmed cursor refuses BAD_HANDLE. There is no multiword
reply, cap transfer, buffer mapping or additional stage allocation.

## Authority and cursor lifetime

The existing HELLO-bound opener and recorded in-domain probe tid are
the only riders allowed on either new operation. The sender tid is
kernel-delivered. Foreign calls refuse busy and never read the device
or disclose staged bytes. The new cursor lapses on every operation
other than NEXT_RANGE_TAGGED, on ERR, CLOSE, or a new range request.
A new tagged range abandons the old raw cursor; raw operations abandon
the tagged cursor. Thus mixed pulls cannot consume the other mode's
staged data. Existing raw behavior remains unchanged.

The driver consumes actual handle/IRQ/DMA slots from DDENV. Its one
claim window moves from 64..71 to 63..71 to fit the optional INTx cap
without overlapping sync 71/72, evidence 73, signal copies 74..77 or
the service band 96..102. This is a local spawn-spec placement change,
not a frozen slot-layout mutation or additional grant. QEMU attaches
the device explicitly at the already-declared 00:03.0 / record 0x1800.
The inventory and reserved-span refusal mechanisms remain intact.

## Consumer and evidence bounds

The domain-arm VFS selects the new verbs. It validates exact byte count,
every CHUNK class and exact DONE(0), consumes the entire sector extent
even for a shorter caller buffer, and restarts the whole immutable
range after a missing/malformed pull. A NEXT is never retried alone,
because its reply may have been lost after advancing the cursor.
There is no fallback to a binary-unsafe raw pull. Read failure returns
IO; filesystem writes remain read-only under the existing VFS policy.

Range attempts remain capped at 16. A maximum range needs 512 pulls
plus LOAD and EOF. LOAD retains the existing IPC reply deadline; NEXT
retains the named PULL_TIMEOUT_US=0 (unarmed wait). This is a request
count bound, not an aggregate wall-clock bound. Native evidence has
the runner's boot and command bounds. Host hooks substitute device,
IPC and scheduler effects; QEMU TCG is the native evidence scope.
