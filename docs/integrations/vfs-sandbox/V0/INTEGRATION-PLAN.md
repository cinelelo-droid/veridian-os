# Integration Plan (rebuilt on FINAL Stage 7G.R1 source)

## VFS-1A (AUTHORIZED) — final wire/identity/protocol exact import

- final-source paths: src/ipc.rs, src/types.rs, src/error.rs
- target: crates/veridian-vfs-protocol (new no_std crate)
- dependencies: none
- tests: port the ipc/types/error unit tests (host cargo test)
- rollback: drop the crate
- hardening status: no kernel/hardening touch
- validation-hook status: none baked in
- forbidden: no server/client logic, no kernel change, no validation-model IDs

## Later phases (SEPARATELY GATED, not authorized)

2. delivery state core + bounded state (fd_table, memory, path, namespace, mount, fs_mock)
3. server lifecycle + security (server.rs, security.rs) incl. all 18 opcodes
4. client + transport (client.rs, inprocess/mock transports) — transport binding gated
5. main-repository integration tests
6. evidence / clean-room

Each later phase: exact final-source paths, target paths, dependencies, tests,
rollback point, hardening status, validation-hook status, forbidden changes.
The transport phase requires the HARDENING-BOUNDARY-DECISION gate.
