# Original-Shell Clippy Conflict (VFS-1B.R1 exact reproduction)

VFS-1B.R1 reproduces, byte-exact and without touching any functional source,
the conflict that forced the user-approved VFS-1B generated-shell exception.

## Reproduction

A fresh DISPOSABLE clean-room was created outside the repository
(`/mnt/c/Users/leo1l/veridian-vfs-v1b-r1-original-shell`) from the actual
final VFS-1B target crate:

- `Cargo.toml` + the ten canonical source files copied from
  `crates/veridian-vfs-core/` — all 11 proven byte-identical to the target
  crate (capture `v1b-r1-conflict-setup`, exit 0; hashes in
  ORIGINAL-SHELL-MANIFEST.tsv);
- ONLY the disposable `src/lib.rs` replaced with the ORIGINAL frozen shell
  bytes — SHA256 `ac8cefc046d5e903de62e912238fbd9a47eaef11f82f7b46f9d91628f0783750`,
  515 bytes, 17 LF lines (module-scoped `#[allow(dead_code)]` on `security`
  only).

The disposable tree never replaced the actual target crate; the committed
target shell remains `23006a9d403a05b6cb02466f2ccd86fa8e99d5a90a66b631674d97a56d2da9d1`.

## Captured conflict (capture `v1b-r1-conflict-clippy`, fresh target dir)

Command: `cargo clippy --all-targets -- -D warnings` — **exit 101**.

Findings — all failures originate from `fd_table.rs` items that are
`pub(crate)`-consumed by `server.rs`, which is not imported until VFS-1C:

| dead-code group | fd_table.rs location | lib errors | lib-test errors |
|---|---|---|---|
| `FdSlot` variants `CopyOfferUncertain`, `MoveOfferUncertain`, `MovePending`, `MoveResolving`, `ClaimResolving` | @60 | 1 (all five) | 1 (`MoveOfferUncertain`, `MoveResolving` — the others are test-constructed) |
| `struct PreparedFdMove` | @95 | 1 | — |
| `struct PreparedFdOfferRecovery` | @103 | 1 | — |
| `FileDescriptorTable` methods `prepare_move_pending` (@157), `commit_move_offer_uncertain` (@190), `commit_copy_offer_uncertain` (@206), `lookup_copy_offer_uncertain` (@222), `restore_copy_uncertain_open` (@245), `lookup_move_offer_uncertain` (@253), `commit_uncertain_pending` (@276), `restore_uncertain_open` (@291), `lookup_move_pending` (@299) | @157+ | 1 ("multiple methods") | 1 (subset) |

Totals: `could not compile veridian-vfs-proto (lib) due to 4 previous errors`
and `(lib test) due to 2 previous errors`. No error references any other
module. No source edit was made to reproduce the failure.

## User-approved resolution (VFS-1B, carried forward)

The constraints (byte-frozen original shell; no source edits; no
source-level lint attributes; no crate-level `#![allow(dead_code)]`; all
gates exit 0) were mutually unsatisfiable. The user chose to extend the same
MODULE-SCOPED `#[allow(dead_code)]` to `pub mod fd_table;` — the shell's own
stated rationale (items unused until server.rs arrives) applies identically
to fd_table.

- final shell SHA256 = `23006a9d403a05b6cb02466f2ccd86fa8e99d5a90a66b631674d97a56d2da9d1`
  (649 bytes), committed in VFS-1B-A (`3418406…`) and UNCHANGED since;
- corrected-shell Clippy exits remain 0 — verified from the committed logs,
  not rerun: `logs/v1b-cr-clippy.exit` = 0 (clean-room, `--all-targets
  -- -D warnings`) and `logs/v1b-tg-clippy.exit` = 0 (target,
  `x86_64-unknown-none -- -D warnings`) — capture `v1b-r1-corrected-verify`;
- BOTH module-scoped allowances (`security` and `fd_table`) retire in
  VFS-1C when server.rs/client.rs join the same crate;
- canonical source bytes remain untouched throughout.

Machine-readable: ORIGINAL-SHELL-MANIFEST.tsv.
