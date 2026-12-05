# ADR-0017: IPC wait guards during switch-out (ABI amendment marker)

ABI-FREEZE-1.0 section 8 amendment record for the Solo/Wave lifecycle merge.

## Surface touched

- `[dispatch kernel/src/syscall/mod.rs]`: body hashes for `SYS_SEND` (row 1),
  `SYS_RECV` (row 2), `SYS_CALL` (row 33), `SYS_REPLY_RECV` (row 34),
  `SYS_NBSEND` (row 89), and `SYS_NBRECV` (row 90).

## Semantics

The switch-out fence preserves a blocked thread's exact logical wait target
until its context save completes. IPC guards must recognize that target,
not discard a generation-valid waiter already popped from its endpoint just
because its physical state is `SwitchingOut`. A queued CALL changing from
send-wait to reply-wait updates the fence's target without releasing the
context-save fence or making the thread runnable.

The commit, sender/receiver revalidation, bound-notification and reply-loss
paths use the same logical-wait predicate. Ready, suspended, inactive and
preemption fences remain ineligible; a fenced wait requires an active owner
and its recorded blocked target. Existing generation, timeout, reply binding,
notification, rights, receive-window and copyout checks remain in force.

There is no register-map, message layout, syscall number, error-alphabet or
capability-authority change. This amendment covers the body changes needed
to retain the existing IPC behavior while incorporating the base branch's
context-save fence; it does not waive any frozen-surface gate.
