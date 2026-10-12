# U49: Bounded native program launch

The shell now uses one bounded RUN/RUNV codec for packaged and explicitly
executable tmpfs programs. Each request has a maximum 400,000-microsecond
deadline, with a five-second total staging budget after HELLO. Timed runs
clip that budget to the command's original deadline. Discovery, HELLO,
cleanup and subsequent child waiting retain their existing separate bounds;
five seconds is not a bound for the entire command.

All argument/environment fields are validated before the first launch
request. The codec checks the header count, each non-final ARG cursor and
a nonzero final PID. It sends at most one header and sixteen ARG requests,
even with a stationary clock, and refuses clock overflow/regression.
A kernel IPC timeout is distinguished from other transport lapses.
The shell's existing preflight and exported-variable policy remain.

A failure before a committing request reports launch=not-started. A lost
or malformed reply after bare RUN or the final ARG reports launch=possible:
a child may exist, its PID is unconfirmed, and the shell neither retries
the launch nor invents a job, wait or kill target. A typed pm refusal keeps
its existing error class. Every outcome returns through the parent epoch's
CLOSE/revoke path, so an incomplete ARG stage is not intentionally retained.

No wire or syscall change. Explicit tmpfs EXEC permission, immutable
execution snapshot, ELF validation and the pm process ownership remain.
Legacy libveridian helpers and the U43 tmpfs compatibility client remain
available; shell dispatch now uses the new codec and bounded runtime call.

The [host driver](../../tools/check-u49-host.py) executes production pm
ARG/tmpfs handlers, storage and the actual shell command/diagnostic bodies.
IPC, time, registry/capabilities and final child creation are host hooks.
The [TCG driver](../../tools/run-u49-tcg.py) requires actual exit status or
an explicit launch failure followed by prompt recovery, recording those
as distinct outcomes. Evidence and execution bounds are recorded in the
[sidecar](../../kernel/logs/solo-integration/u49.cmd.txt).

Validation: 279 distinct production-body host cases and 358 selected
regressions pass, with the same 29 inherited exclusions. Default/featured
builds and the full ABI gate pass. The native image preserves the existing
shell demand of 99/100 pages and all other staging/pack limits.

TCG boot and help complete, but run bye 7 produces no following prompt
within the 120-second observation bound. Child creation, entry into the
bounded launch requests and prompt recovery are unconfirmed. This phase
does not establish a fix for that native execution frontier. The image
and host source receipts match the implementation commit; exact raw UART
and both source-root comparisons are preserved in
[validation receipts](../../kernel/logs/u49/validation.json).
