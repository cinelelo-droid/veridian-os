# ADR-0015: Exit-status storage capacity (ABI amendment marker)

ABI-FREEZE-1.0 section 8 amendment record for the storage bound in
`ADR-0013-EXIT-STATUS-CHANNEL.md`.

## Surface touched

- `[decisions docs/ring0/decisions/]` — the document hash of
  `ADR-0013-EXIT-STATUS-CHANNEL.md` changes: its original eight-entry
  exit-status table is sized to scheduler `MAX_THREADS` (256 entries,
  6144 bytes on x86_64). `PENDING_EXIT_VSPACES` stays at eight entries.
- `SYS_TCB_EXIT_STATUS` (row 80) keeps its register map, rights check,
  generation-exact lookup, reap-once result and error alphabet.

## Rationale and limits

The boot gauntlet can leave eight unread terminal records before a
shell-spawned process exits. With the old capacity, `bye 7` could run
correctly but lose its status, making PM report the fallback `exited(0)`.
The scheduler-sized static table avoids that demonstrated pressure;
there is still no allocation or blocking on admission. First-terminal-wins,
same-index generation eviction and full-table drop-new semantics remain.
This does not close the documented full-table or post-pop re-stamp residuals.

The nine-record bringup regression and the TCG spawn/wait session exercise
the changed bound. No syscall number, wire layout or capability authority
changes with this amendment.
