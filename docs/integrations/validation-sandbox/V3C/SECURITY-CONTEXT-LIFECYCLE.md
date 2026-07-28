# Security-context lifecycle

V3C.R3 freezes `SetupSecurityContext` to the SHARED live surface:

`SecurityContextTable::create_shared_context(&mut self, credentials:
VfsCredentials) -> VfsResult<SecurityContextId>` with
`privately_owned=false`.

This is required because the model permits more than one
`BindProcessContext` operation to refer to the same context. Cleanup removes
process bindings and closes process-owned handles, but it does not reclaim a
shared context. `RemoveSecurityContext` is the explicit retirement operation
and remains `Busy` while any binding, handle, delegation, or pending delivery
references the context. Epoch 0 begins at creation and only explicit revoke
changes it.

`SetProcessCreds` is consequently context-scoped: every pid bound to the
context observes the updated credentials. D3 normalizes the model's per-pid
credential view by context id and compares the deterministic affected-pid set.
The private auto-reclamation path remains live evidence for cleanup of facade
created private contexts, but it is not the SetupSecurityContext contract.
