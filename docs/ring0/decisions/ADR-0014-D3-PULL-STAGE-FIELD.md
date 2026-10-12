# ADR-0014: D3Session pull_stage field (ABI amendment marker)

ABI-FREEZE-1.0 section 8 amendment record -- names the frozen rows
baked by `tools/freeze_manifest.py --amend` under the e2e-vfs-storage
lane.

## Surface touched

- `[structs shared/src/d3_session.rs]` -- the `D3Session` arm row
  gained the `pull_stage` member (the D3 bulk-pull stage bound the
  w25-shared lane landed upstream without a manifest rebake):
  - removed: `D3Session {tid: u64; fds: [u64; D3_VFS_MAX_FDS]; pull_len: u64; pull_off: u64}`
  - added:   `D3Session {tid: u64; fds: [u64; D3_VFS_MAX_FDS]; pull_stage: u64; pull_len: u64; pull_off: u64}`

## Rationale

The field is already committed on wave1-integration (upstream
merge). The e2e-vfs-storage lane's host gate surfaced the stale
committed manifest; this marker names the drift so the gated regen
can bake it.
