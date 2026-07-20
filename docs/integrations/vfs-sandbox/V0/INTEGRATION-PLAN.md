# Integration Plan (V0.R3 — rebuilt on FINAL Stage 7G.R1 source, ONE crate)

## VFS-1A (AUTHORIZED) — staged first exact slice into ONE crate

- crate: `crates/veridian-vfs-core` (directory), package name `veridian-vfs-proto`
  (package name is byte-exact-mandated: the lib.rs doctest hardcodes
  `veridian_vfs_proto`; renaming breaks the doctest — see Candidate A evidence).
- selected layout: Candidate B (staged same-crate).
- first-slice final-source paths (dependency-closed): `src/error.rs`,
  `src/types.rs`, `src/security.rs`, `src/ipc.rs` (4 files).
- dependencies: none (zero-dependency crate).
- lint device: MODULE-scoped `#[allow(dead_code)] pub mod security;` for the
  forward-declared handle-delivery items (NOT a blanket `#![allow(dead_code)]`);
  removed the instant `server.rs` joins the SAME crate.
- tests: 326 unit tests pass in the first slice; 1169 in the full crate.
- rollback: drop the crate directory + the one workspace member line.
- hardening status: no kernel/hardening touch.
- validation-hook status: none baked in.
- forbidden: no kernel change, no validation-model IDs, no visibility edits.

## Later phases (SEPARATELY GATED, not authorized) — SAME crate

2. delivery state core + bounded state (fd_table, memory, path, namespace,
   mount, fs_mock) added to the SAME crate.
3. server lifecycle (server.rs) added to the SAME crate; the module-scoped
   dead_code allowance is REMOVED here (server.rs consumes the crate-private
   security items). NOTE: `security.rs` is in the FIRST slice, NOT a later slice.
4. client + transport (client.rs, inprocess/mock transports) — transport
   binding gated behind HARDENING-BOUNDARY-DECISION.
5. main-repository integration tests.
6. evidence / clean-room.

Each later phase: exact final-source paths, target paths, dependencies, tests,
rollback point, hardening status, validation-hook status, forbidden changes.
The transport phase requires the HARDENING-BOUNDARY-DECISION gate.
