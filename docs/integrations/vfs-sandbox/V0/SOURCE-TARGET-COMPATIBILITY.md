# Source-to-Target Compatibility Matrix

Full matrix: SOURCE-TARGET-COMPATIBILITY.tsv.

## Summary

- **Compatible / low-risk**: rights bits, request correlation, wire opcode
  adoption, bounded storage patterns, error mapping.
- **Adapter-required / medium-risk**: process ID, security-context ID,
  epoch, server/client transport (over kernel IPC), cleanup hooks.
- **Absent / high-risk (introduce)**: VFS fd/handle table, VFS wire ABI in
  target.
- **Conflict / high-risk (bridge post-D1)**: the handle-delivery concepts
  (COPY/MOVE/claim/cancel/ACK) and live snapshot hook exist only in the
  validation model, not in the live POSIX-style source. These are exactly the
  D2/D3/D4 prerequisites and must NOT be baked into production APIs.

## Key principle

No mapping is invented where the target type is absent. Handle-delivery
concepts are recorded as `conflict`/`absent` and deferred to the D2–D4 bridge.
