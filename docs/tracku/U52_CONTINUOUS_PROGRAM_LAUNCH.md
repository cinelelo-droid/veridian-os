# U52: Keep launching programs in the same boot

The shell can keep opening programs after earlier programs finish. The
previous append-only process history filled its twenty records after
about thirteen program launches in the native boot composition, causing
`proc-table full` even when execution bands were available.

## Implementation

The table still has twenty records. The shell confirms an exact terminal
PID, state and exit code after validating the complete STATUS reply. Only
confirmed terminal records of spawned programs become eligible for reuse.
Recording a new process in a full table retires the oldest eligible row,
keeps the remaining rows in PID order, and appends a fresh live record.
Live processes, boot services and unconfirmed results remain protected.

[ADR-0022](../ring0/decisions/ADR-0022-TERMINAL-PROCESS-ACKNOWLEDGEMENT.md)
adds ACK_TERMINAL 0x7F to the existing version-4 PM endpoint. The existing
HELLO, sender binding and designated-client gate apply; spawned readers
cannot grant reuse credit. Old operations, request arrays, row shapes,
syscalls and negotiated versions retain their frozen definitions.

PIDs increase without reuse and skip 119 and 120, which alias the raw
pull protocol's ERR and DONE words. Allocation refuses after the u32 PID
budget instead of wrapping. A new record never inherits an old code,
name or acknowledgement flag.

The shell's eight-job table retains already observed terminal results
after PM retires their history. `wait` can return that cached result only
for the same PID and only after an explicit NO_SUCH_PID reply. Missing
live or unobserved results remain errors. A lost or refused 400 ms
acknowledgement reports deferred cleanup, preserves the child's known
result and never relaunches or retries the acknowledgement automatically.
The foreground SDK also validates row count, exact PID, EOF and state
before accepting a terminal result.

## Validation

`tools/check-u52-host.py` runs the actual table, PM acknowledgement helper,
shell backend and foreground reporting code with IPC/status input hooks.
It covers fixed-capacity reuse across 2000 records, protected live/seed/
unconfirmed rows, exact result matching, permission/version/shape refusal,
PID bounds, stale-result isolation and lost acknowledgement replies.

`tools/run-u52-tcg.py` exercises one native QEMU TCG boot: twenty consecutive
foreground launches while one background process remains live, a bounded
`ps` snapshot, retained `jobs`/`wait` results, numeric-PID kill, and the U51
disk-to-RAM checksum and explicit executable installation scenarios.
Required native output and actual exit codes are checked together. The
observer reports whether it crosses the reserved PID values; the 2000-record
host gate verifies that crossing and skipping. Earlier unsuccessful trials
are retained with their actual outcome.

The final bounded native boot passed 63 commands and 44 distinct process
PIDs. The production-body gate passed 71, the carried launch gate 113 and
selected integration regressions 625, with 43 individually reproduced
historical exclusions. Both required Cargo checks passed.

Completed gate counts, source/image hashes, raw UART and exact commands
are recorded in [the sidecar](../../kernel/logs/solo-integration/u52.cmd.txt)
and [kernel/logs/u52/](../../kernel/logs/u52/). Selected source regressions
name inherited exclusions; they do not constitute a full-suite claim.

## Limits

There are still four concurrent execution bands, twenty PM records and
eight shell jobs. Unconfirmed terminal results can still exhaust the PM
table; that refusal protects results whose collection is uncertain.
`ps` exposes bounded recent history, while known shell jobs retain their
terminal result until `jobs -c`. Arbitrary historical PIDs are not an
unbounded archive. Missing cleanup confirmation is visible and can leave
records occupied. Filesystem persistence, hardware, KVM and SMP are not
claimed. Ring0 and the parked retention task remain unchanged.

A longer native trial completed 52 consecutive foreground launches with
two background jobs, then refused a new spawn at `failed stack scratch
frame`. The loader combines retype and scratch-map failure in this marker.
Its existing delegated bootstrap allocator consumes a finite monotonic
untyped budget, and revoking a band does not rewind that budget. Physical
resource reuse remains a separate finding; this lane removes the earlier
process-record limit and does not promise unlimited native launches.
`--sequential-launches 90` keeps that longer trial reproducible.
