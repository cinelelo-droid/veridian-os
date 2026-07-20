# Final Patch Classification

```
SHA256        = 8e7cbdc4c127e184e83435c525853a293dc852f04bfefd340e95fd361cdc16cf
format        = ordinary diff (NOT format-patch; no From/Subject)
base          = 8babec2548a9662358a0795f1be2ffddafffb9c9
path count    = 11
functional    = 8 (src/*.rs)
docs          = 3 (PORT_MANIFEST.md, README.md, VFS_PROTO.md)
new files     = 0
deleted files = 0
binary paths  = 0
application   = git apply --index -> exit 0 (clean)
```

This is a modification-only patch over the base; it does not by itself
reconstruct the whole tree, but applied to the base it yields the final source.

Functional paths (derived from the patch, matching the expected list):
src/client.rs, src/fd_table.rs, src/inprocess_transport.rs, src/ipc.rs,
src/lib.rs, src/mock_transport.rs, src/security.rs, src/server.rs
