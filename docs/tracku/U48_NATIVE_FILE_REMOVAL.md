# U48: Native RAM-file removal

U48 completes the native RAM-file lifecycle: services::remove_file
and an in-repo rm program can remove every canonical name created
by U47, including 5/7, reclaiming the existing shared RAM arena.

```
run genfile tmp:7 65536
run rm tmp:7
run genfile tmp:7 65536
run stat tmp:7
```

The new DELETE_NAMED 0x56 door uses canonical tagged names, caller
sessions and exact ACK. Its shared RAM deletion arm preserves the
existing live-EXEC-lease BUSY refusal, full-page scrub and generation
checks. Existing open descriptors become bad-handle after removal,
including after later recreation. Removing a file allocates no new
descriptor or RAM page. Recreated files have no inherited EXEC grant.
The block provider stays read-only, and the old shell rm builtin and
legacy DELETE keep their resolver restrictions.

The SDK accepts only tmp: destinations, shares the reader/creator/
metadata process guard and bounds the operation to 60 scheduler
seconds with one-second IPC calls. A failure carries its primary
error, removal provenance and cleanup status. If a reply is lost or
malformed, removal is possible, never assumed absent or automatically
retried. Another caller may recreate the name immediately; a retry
could remove that different object. No rollback or continued absence
is promised. A cleanup failure after exact ACK retains removed status.
Unexpected registry deposits are all revoked on failed lookup. If any
revoke is unacknowledged, creation/removal failures retain unavailable
as the primary error and report incomplete cleanup before mutation.

rm consumes one DDENV pathname and reports through console OUTPUT
without acquiring the shell's input epoch. Exit codes are 0 success,
2 bad argument count and 1 path/service/removal/cleanup/output failure.
Output failure can follow completed removal and does not restore it.
This native deletion policy invalidates old descriptors immediately;
it does not claim POSIX unlink semantics, directories or persistence.

[ADR-0020](../ring0/decisions/ADR-0020-NATIVE-FILE-REMOVAL.md) and the
section-13 gated manifest record the additive wire. The
[sidecar](../../kernel/logs/solo-integration/u48.cmd.txt) and
[artifact receipts](../../kernel/logs/u48/validation.json) record
actual validation and measured image bounds. The host runner executes
both production providers, actual storage/SDK and rm command body;
IPC, registry delivery, clock, UART ports and disk sectors are hooks.
The TCG runner starts with the new rm program and requires native
exit status, then exercises full-arena deletion/recreation. Host and
native build success alone do not establish native child creation,
capability delivery, hardware execution or a completed TCG lifecycle.
