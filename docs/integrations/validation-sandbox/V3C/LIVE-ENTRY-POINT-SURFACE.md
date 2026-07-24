# Live Entry-Point Surface (normative companion to LIVE-ENTRY-POINT-SURFACE.tsv)

Governing rule: RAC-LIVE-01. Machine-readable twin:
`LIVE-ENTRY-POINT-SURFACE.tsv` (exactly one authoritative row per model
operation — 12 rows). All facts are extracted and marker-validated at the
pinned commit by `tools/extract-sources.py` + `tools/entry-points-data.py`
and committed in `SOURCE-SURFACE.json` (`entry_points`: symbol, path,
start/end line, visibility, cfg, exact parameters, return type,
`production_available`, success forms, error exits, state reads, ordered
writes, replay branches, source blob).

## Production-available vs blocked

- **11 of 12 operations map to production-available live entry points**
  (no `#[cfg]` gating): `bind_process` (server.rs:110-128),
  `cleanup_process` (server.rs:3671-3779), `create_context`
  (security.rs:506-526), `remove_security_context` (server.rs:2408-2438),
  `handle_offer_handle` → `offer_delegated_handle_with_request`
  (server.rs:4915-4956 / 2660-2823) and `offer_moved_handle_with_request`
  (2848-2959), `handle_claim_handle` → `claim_handle_delivery`
  (4958-4982 / 3266-3366 incl. `replay_claimed_handle`,
  `claim_copied_handle` 3368-3490, `claim_moved_handle` 3492-3610),
  `handle_cancel_handle` → `cancel_handle_delivery`/`cancel_moved_handle`
  (4984-5005 / 3062-3157 / 3198-3264), `bind_process_context`
  (security.rs:694-715), `update_process_credentials` (server.rs:2240-2246),
  `revoke_security_context` → `bump_epoch` (server.rs:2386-2393 /
  security.rs:623-639).
- **1 operation is blocked**: InsertHandle → `implementation_dependency
  = BLOCKED-ON-LIVE-SURFACE`.

## Test-only methods are NOT production surfaces

Verifier C18 enforces, from the committed SOURCE-SURFACE:

- `VfsClient::register_handle_as_fd` (client.rs:940-951) is
  `#[cfg(test)]`, `production_available = false`. It takes
  `(handle, flags, mode)` — NO pid, rights or object parameter — creates
  ONLY a client-side FD (`fd_table.allocate`), establishes NO server
  OpenFileEntry, driver state, delegation or ownership, and returns
  `InvalidFd`/`AlreadyExists` only. It MUST NOT be used as the complete
  live InsertHandle operation.
- `VfsClient::set_next_request_id` (client.rs:925-927) is `#[cfg(test)]`,
  `production_available = false`. It is NOT the production request-ID
  interface; D4-IF-007 freezes the production-visible future interface.

## InsertHandle — frozen future production fixture transaction (Option A)

The contract freezes exactly one future surface (not implemented; no
authorization to implement):

```text
(pub) fn install_validation_fixture(
    &mut self,
    pid: ProcessId,
    object_ref: u64,
    rights: VfsRights,
    flags: OpenFlags,
    mode: FileMode,
) -> VfsResult<ValidationFixtureInstall { handle: VfsHandle, client_fd: FileDescriptor }>
```

- ownership: `VfsServer`; production-compiled, harness-callable, NOT
  `#[cfg(test)]`;
- preconditions: pid bound with a resolvable context (current epoch
  captured), rights valid bits, `object_ref` resolvable in the fixture
  driver namespace (D4-IF-010);
- success: atomically establishes server-side `OpenFileEntry` (Active,
  pid-owned, context/epoch captured, `granted_rights = rights`),
  driver/FS state (fixture driver handle on the object's node),
  process/security ownership, client-side `FileDescriptor` entry, and the
  D4 registrations (D4-IF-004/006/010);
- errors: `NotFound` (unknown pid / unbound context / unresolvable
  object_ref), `AlreadyExists` (object already installed for pid —
  replay-sensitive, matches the model arm), `TooManyOpenFilesGlobal`
  (capacity), `InternalError` (fixture driver failure);
- ordered writes: driver open → open_files commit → client fd install →
  D4 registrations;
- rollback: REQUIRES-INSTRUMENTATION (close driver handle, release
  prepared slots pre-commit; no partial state post-commit);
- replay: same `(pid, object_ref)` again → `AlreadyExists`;
- snapshot effects: `process_handles` entry (D3-IF-004);
- forbidden: using `register_handle_as_fd` or any `#[cfg(test)]` item as
  this operation.

## Verification obligations

LE-01..LE-12 per TSV row (rebind idempotence; cleanup complete-success
precondition; context id recording; Busy/NotFound behavior; the
test-only-surface prohibition; offer replay identity + mismatch;
pending-move AlreadyExists; claim terminal replay; cancel NotFound-class;
bind/update/epoch behavior).
