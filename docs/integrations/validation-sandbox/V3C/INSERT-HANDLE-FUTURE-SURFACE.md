# InsertHandle future surface

`InsertHandle` remains `BLOCKED-ON-LIVE-SURFACE`. The old
`VfsServer::ValidationVfsFixtureHarness::install_handle(&mut self, ...)` design is retired: a
server-only receiver cannot own `VfsClient.fd_table`, transport/request state,
or D4 registries.

The frozen ownership-coherent surface is:

```rust
pub fn install_handle<T: VfsTransport>(
    &mut self,
    server: &mut VfsServer,
    client: &mut VfsClient<T>,
    ids: &mut dyn ValidationVfsIdRegistry,
    pid: ProcessId,
    model_object: ModelObjectId,
    rights: VfsRights,
    flags: OpenFlags,
    mode: FileMode,
) -> VfsResult<ValidationFixtureInstall>
```

The harness resolves `model_object` to a fixture node before mutation,
reserves all resources, opens the driver fixture, commits server state, then
allocates the client FD and commits D4 registrations. The last fallible step
is client-FD allocation; all partial states have named reverse compensation.
The `(pid, model_object)` pair is the duplicate key. The returned value
contains the normalized object identity as well as the live handle and client
FD. The future surface is exclusive and single-threaded, and implementation
is unauthorized until the live API exists.
