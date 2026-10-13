# ADR-0022: Acknowledged terminal process history

Ratified by the second architect under the user's implementation
directive, 2026-10-13. ABI-FREEZE-1.0 section 13 additive wire amendment.

## Frozen rows touched

- `[consts shared/src/spawn_contract.rs]`: SPAWN_OP_ACK_TERMINAL 0x7F.
- Add this decision-file hash and its section-13 record row.
- No old constant, array, function signature, structure, version,
  syscall, register or feature row changes. Existing request arrays
  keep their original amendment groups. The new op is served on the
  existing pm endpoint in negotiated version4; old servers refuse it
  as UNKNOWN_OP. No automatic acknowledgement follows an old STATUS.

## Request and authority

ACK_TERMINAL is `[op, pid, packed_state]`, at least three declared
words with all remaining words zero. Packed state uses the existing
row format `state | exit_code<<32`. The existing HELLO-bound sender
check applies before dispatch. Only pm-designated boot clients may
acknowledge, under the same kernel-tid/boot-name gate as RUN/KILL.
Spawned-program readers and unrecorded caller classes refuse FORBIDDEN;
version below4 refuses UNSUPPORTED_VERSION.

An unknown PID refuses NO_SUCH_PID. A boot seed row refuses NOT_SPAWNED,
a live spawned row refuses BUSY, and an unknown terminal class or a
nonmatching state/code refuses MALFORMED. None grants reuse credit.
Success is exact ACK(0) and marks only that terminal spawned result
acknowledged. Repeating the same confirmation on a retained row is
idempotent. There is no kill, cap release, authority delegation or
kernel effect in this operation. It lapses any current row/ARG stream
under the existing non-NEXT/non-ARG rules.

## Reuse and retained results

The table stays bounded to twenty records. STATUS and LIST preserve
their existing row/reply shapes and remain read operations. A confirmed
terminal row remains queryable until a new spawn needs a full table's
space. Only then does recording retire the oldest acknowledged terminal
spawned row, compact the remaining rows in PID order, and append a
completely fresh live row. Live rows, seed rows and unacknowledged
terminal results are never evicted. Without an eligible row, the
existing typed record/pool refusal remains in force.

The PID counter is monotonic and never reuses identifiers. PID values
equal to the old raw pull ERR/DONE sentinels (0x77/0x78) are skipped.
IDs remain within the ACK payload's u32 range; exhausting that wire
budget refuses recording rather than wrapping/truncating. The existing
record-refusal path remains PROC_TABLE_FULL. Retired PIDs return
NO_SUCH_PID on later STATUS; the caller explicitly acknowledged their
release eligibility. No unbounded process history is promised.

The shell acknowledges only validated terminal observations: after
foreground result reporting, or after exact STATUS count/PID/row/EOF
validation in its process controller. Acknowledgement uses a400ms
deadline and is attempted once. Missing/refused/malformed confirmation
reports deferred cleanup without changing the known result, retrying
the operation, relaunching the program, or releasing a live row.

Background jobs keep their already-observed terminal state in the
existing eight-entry shell job table. If a later STATUS confirms
NO_SUCH_PID, wait can return that retained observation; a job still
known only as live remains unavailable. Other errors do not become
terminal success. Thus pressure retirement cannot turn a known completed
job into a new process or lose its cached exit code. jobs -c retains its
explicit terminal-only clearing policy.

## Evidence boundary

Production table/dispatcher/client/controller tests use host IO, clock
and receive hooks. Native evidence uses QEMU TCG/max/smp1 and real
process exit/status/kill plus filesystem commands in one sustained boot.
This is process-record recovery, not larger RAM, more simultaneously
live programs, an unbounded PID namespace, hardware or KVM support.
