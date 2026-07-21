# Target Source-Reference Verification (V0.R4)

Every row of `TARGET-VFS-SOURCE-REFERENCES.tsv` was re-verified against a fresh
detached worktree at phase base `84d3340e1a4100eba31a16f28410c54aba06bc02`
(`/home/leo1l/v0r4-work/sim-baseline`). Evidence: self-describing capture
`logs/r4-src-ref-verify.*` (command/cwd/environment/raw/exit, exit 0).

## Method

For each referenced path:

1. path exists at `84d3340e` (worktree checkout of the base commit);
2. `git hash-object <path>` computed from the working file;
3. `git rev-parse 84d3340e:<path>` read from the committed tree;
4. both compared against the `git_blob` recorded in `TARGET-VFS-SOURCE-REFERENCES.tsv`;
5. cited symbols re-located at their cited line numbers (or by exact grep),
   visibility (`pub` / `pub const`) confirmed from the source line.

## Results

| check | count |
|---|---|
| distinct paths verified | 9 |
| BLOB-OK (hash_object == rev_parse@base == TSV blob) | 9 |
| BLOB-MISMATCH | 0 |
| symbols verified (SYMBOL-OK) | 16 |
| SYMBOL-MISS | 0 |

Verified symbols (file:line): `CapRights(u32)` capability.rs:18; `CapType`
capability.rs:113; `Capability` capability.rs:171; `CapabilitySpace`
space.rs:156; `revoke_cap_in_slot` space.rs:1272; `spawn_agent` loader.rs:38;
`MAX_CDT_NODES=2048` cdt.rs:21; `[CdtEntry; MAX_CDT_NODES]` cdt.rs:52;
`Endpoint::recv_head` endpoint.rs:240; `Endpoint::send` endpoint.rs:271;
`MessageInfo` message.rs:14; `MessageRegisters` message.rs:52; `syscall`
syscalls.rs:8; `ipc_send` syscalls.rs:62; `ipc_receive` syscalls.rs:90;
`ServiceName` ipc.rs:10.

## Concept coverage

All required V0.R4 concepts are present and verified: root workspace manifest,
kernel endpoint, kernel message/register API, libveridian IPC, libveridian
syscalls, capability rights, security context / capability type, process /
capability-space identity, component startup, bounded storage, cleanup / revoke
hook.

`R4-TARGET-SOURCE-REFERENCES.tsv` restates each row with both blob checks and
the verified symbol excerpt. Every final compatibility row in
`SOURCE-TARGET-COMPATIBILITY.tsv` cites one of these verified target
source-reference rows; kernel/transport coupling stays gated behind these
verified surfaces (no kernel or transport code is imported by VFS-1A).
