# ADR-0017: Native program output alongside the input owner

Ratified by the second architect under the user's implementation
directive, 2026-10-12. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/console_contract.rs]`: append CONSOLE_OP_OUTPUT
  (0x69), CONSOLE_REQUEST_OPS_EXT (one-element extension array).
- `[fns shared/src/console_contract.rs]`: console_op_known recognizes
  the extension; console_op_name names OUTPUT. Their signatures stay.
- Add this decision-file hash and its section-13 row.
- No syscall, register, shared struct or feature-matrix change. The
  original CONSOLE_REQUEST_OPS_V1, reply alphabet, errors, version/window
  [1,1] and all prior op shapes stay intact.

## Output authority and input ownership

OUTPUT is `[op, byte_len, data0..data5]`, at most eight request words.
The length is 1..48 and the declared message must contain at least
`2 + ceil(byte_len/8)` words. Invalid length/extent refuses MALFORMED
before UART access. All deposited caps are revoked before dispatch,
including refused OUTPUTs, just as on existing requests.

Any holder of the console endpoint's send authority may append these
bytes without opening an input epoch. The new arm precedes the old
NO_HELLO/BUSY gates and does not alter their behavior for prior ops.
It never binds or closes an epoch, consumes RX, or acquires a device.
Input remains exclusively owned by the HELLO-bound caller. Boot and
spawned clients use the same operation; kernel badges are not reminted.

The console uses its existing claimed COM1 TX leg, including bounded
THRE polling. Successful replies are ACK with the exact written count;
a fault is the existing FAULT code. An emitted prefix may remain after
TX failure or a lost reply. Clients do not retry an ambiguous append.
Calls serialize in the console dispatcher; terminal input echo and
independent writes can interleave. No whole-line atomicity is promised.

## Native SDK and utilities

userland_rt exposes bounded tagged file reads and stateless stdout.
The native read wrapper admits one SDK reader per provider per process
through atomic guards, rejecting nested/concurrent SDK reads before
HELLO. Legacy clients must not share that caller epoch while it is held.
FD CLOSE, epoch CLOSE and endpoint revoke are attempted on normal error
paths; successful reads require all cleanup acknowledgments. No request
which consumes data or emits output is retried after a lapse.

Files are flat, at most 64KiB per read, in 512-byte windows; each call
is bounded to one scheduler second and each read/output operation to
60 scheduler seconds. Registry lookups are single bounded requests
with exact one-cap validation; rejected deposits are revoked. No native
program is granted spawn, devices, untyped allocation or EXEC authority.

Native cat streams bytes to this output door. Native cksum implements
the POSIX CRC/length calculation and output for one named file, emitting
its result only after complete input and acknowledged cleanup. Both use
argv, the ordinary delegated program pack and kernel-carried exit status.
They live in-repo and run without Linux. This is terminal output, not
inherited stdin, native process pipes or shell capture of child output.
No new kernel mechanism or hardware claim.
