# CancelDelivery Error Branches (V3C.R3)

`CANCEL-ERROR-BRANCHES.tsv` is the source-backed branch catalogue for Copy
and Move cancellation. Wire/header validation is separated from delivery
state errors. Direct live branches are `NotFound`, `Unsupported` and
`InternalError`; `PermissionDenied` is not invented as a direct live cancel
branch and may appear only through an explicitly named adapter ownership
precheck.

The table covers absent records, wrong ownership/state, mode mismatch,
downstream prepare/driver failures, and the four wire validation errors.
