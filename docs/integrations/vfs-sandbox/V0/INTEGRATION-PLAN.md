# Integration Commit Plan (dependency-ordered)

Number of commits is NOT pre-assumed; each phase below is one or more commits
as needed. Each phase lists source paths, target paths, dependencies,
tests/gates, rollback point, and forbidden cross-phase changes.

## Phase 1 — shared wire/identity types (smallest independently testable slice)

- source: src/types.rs, src/error.rs, src/ipc.rs
- target: crates/veridian-vfs-protocol/ (new no_std crate)
- depends on: nothing
- tests/gates: port the type/error/ipc unit tests; host `cargo test`
- rollback: drop the crate
- forbidden: no server/client logic, no kernel changes

## Phase 2 — bounded state core

- source: src/fd_table.rs, src/memory.rs, src/path.rs, src/namespace.rs,
  src/mount.rs, src/fs_mock.rs
- target: crates/veridian-vfs-server/ (new no_std crate, state layer)
- depends on: Phase 1
- tests/gates: port bounded-table and mock-fs tests
- rollback: drop the crate
- forbidden: no transport, no kernel changes

## Phase 3 — server lifecycle

- source: src/server.rs, src/security.rs
- target: crates/veridian-vfs-server/ (server + security)
- depends on: Phase 2
- tests/gates: port server/security tests (epoch, rights, delegation)
- rollback: revert to Phase 2 state
- forbidden: no client, no kernel changes

## Phase 4 — client/transport

- source: src/client.rs, src/inprocess_transport.rs, src/mock_transport.rs
- target: libveridian (client) + kernel/src/ipc transport adapter
- depends on: Phase 3
- tests/gates: port client tests; integration test over in-process transport
- rollback: revert to Phase 3 state
- forbidden: no validation-model IDs in production APIs

## Phase 5 — main-repository integration tests

- target: main-repo host/integration tests for the assembled VFS
- depends on: Phase 4
- tests/gates: end-to-end open/read/write/close over the transport adapter
- rollback: revert to Phase 4 state

## Phase 6 — evidence / clean-room

- target: docs/integrations/vfs-sandbox evidence + clean-room gates
- depends on: Phase 5
- tests/gates: clean-room rebuild + LOG_HASHES
- rollback: revert to Phase 5 state

The first functional slice (Phase 1) is the smallest independently testable
unit, as required.
