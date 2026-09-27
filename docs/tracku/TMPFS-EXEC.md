# TMPFS-EXEC — the exec permission on tmpfs files

Lane `feat/tmpfs-exec` · commits `tmpfs-exec: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start.

Track-U Wave B ruling 5 (`docs/plans/PLAN-TRACKU-NEXT.md` §4 ruling
5): tmpfs execution only for files that carry an explicit execute
permission granted by an authorized principal — never
write-implies-exec.

## The gate site (traced, not assumed)

No ELF/program-image loader touches tmpfs today: the pm's `op_run`
(`init/src/spawn_door.rs`) resolves `user-<name>.elf` out of the
still-mapped initramfs tar under the M-U-1a bound — B2's
spawn-from-tmpfs is planned, not landed. The live exec-from-tmpfs
surface the ruling gates is therefore the shell's script runner,
`u26_run_file` (`source`/`.` verbs and the boot `tmp:rc` leg), which
reads a tmpfs file's lines and dispatches them as commands.

## Wire amendment (§8 additive contract-internal)

`shared/src/d3_contract.rs` gains, contiguous under the D3_VFS
band's own conventions:

- `D3_VFS_ATTR` `0x4B` — `[op, name0..name3, set_mask, attrs]`.
  `set_mask` selects the attr bits written from `attrs`;
  `set_mask == 0` is a pure query. The reply is
  `D3_OP_ACK | attrs << 32` — the file's post-op attr word.
- `D3_VFS_ATTR_EXEC` `1` + `D3_VFS_ATTR_KNOWN` — the fail-closed
  attr alphabet; a bit outside KNOWN in `set_mask` or `attrs` is
  `malformed`.
- `D3_VFS_ERR_PERMISSION` `13` — the caller-class refusal.

The §7 D3_VFS row re-aims to `ops 0x40–0x4B` / `errs 1..=13`; the
§13 amendment row names the drift; `conformance/abi-freeze-1.0.
manifest.txt` was rebaked through `tools/freeze_manifest.py --amend`
and `tools/check-abi-freeze.sh` passes.

## Provider discipline (tmpfs)

`TFile` gains `attrs: u64`. Mint rules — the **refuse-unknown
default**:

- `EMPTY_FILE` and every CREATE mint `attrs == 0`, **including the
  truncate-recreate arm**: rewriting `rc` clears its grant, so a
  writer can never swap new content under an already-granted exec
  bit — the grant must be re-asserted per content.
- WRITE never touches attrs (write ≠ exec).
- The ATTR serve arm's refusal lattice, in order: `short-args` /
  malformed wire name / unknown attr bits → `malformed`; a
  `set_mask != 0` write from a kernel-badged caller → `permission`
  (checked before the name lookup — a badged caller gets no
  existence oracle through the grant door); name miss →
  `not-found`. The ACK carries the post-op attrs.

## Who may set the bit — the principal policy

The wire carries the caller's class already: the kernel stamps the
sender's badge on delivery (`RecvOutput.badge`, `out[3]`); a spawned
program is badged (1) and cannot remint it away, while boot-image
domains — shell, init, assistant — ride badge-0. The ATTR **write**
leg is therefore gated to badge-0 (boot-class) callers: the
authorized principal is the boot-image class, and a spawned program
can never self-grant exec however many tmpfs writes it makes. The
query leg (`set_mask == 0`) is class-neutral — the exec bit is not
privileged to read. tmpfs has no per-file owner concept; the badge
class is the standing principal model every door already uses.

## The gate (shell)

`u26_run_file` on `svc == "tmpfs"` queries ATTR between STAT and
OPEN:

- `attrs & D3_VFS_ATTR_EXEC != 0` → the run proceeds.
- Otherwise → typed refusal `source: not executable` (the boot leg
  prints `rc: not executable`) — a defined refusal, never a panic.
- An ERR answer → `verb: err <tag>` through the ordinary `u17_err`
  tail.

`blk:`/`bare` sourcing is ungated: the ruling scopes the
write-capable provider, and the read-only boot image carries no
attr surface (an ATTR leg on it answers `unknown-op` — the wire's
honest answer).

## The grant verb

`chmod +x|-x tmp:<name>` writes `D3_VFS_ATTR_EXEC` through the ATTR
door (`fs_attr`); `blk:` names refuse client-side (`chmod: vfs has
no attr surface`) rather than pay a round trip for `unknown-op`.
Usage errors refuse `usage: chmod +x|-x tmp:<name>`.

Operator contract going forward: depositing a runnable script is a
two-step act — write the content, then `chmod +x tmp:<name>` to
assert it is a program. Rewriting the file re-clears the bit.

## Boot/migration

No tmpfs file survives a reboot (tmpfs is a fresh RAM arena), so
there is no persisted pre-change population to migrate. Within a
running boot, any file minted before it is `chmod +x`'d —
boot-seeded `tmp:rc` included — refuses `not executable` until a
boot-class caller grants the bit. That is the refuse-unknown
default the ruling asks for, documented here as the decision.

## B2 consumption note

When the planned B2 spawn-from-tmpfs lands, the pm's image-load arm
consumes the same bit: ATTR-query `D3_VFS_ATTR_EXEC` on the program
name before building the process, the same `permission`/
`malformed`/`not-found` lattice, the same refusal class. The
permission machinery this lane ships is the ruling's single gate;
the B2 arm re-uses it rather than minting a second permission.

## Pins

`kernel/tests/r01a-host/src/r_tmpfs_exec.rs` binds: the contract
surface (op `0x4B`, attr alphabet, err `13`); the tmpfs record mint
rules (attrs=0 at EMPTY_FILE and both CREATE arms; WRITE never
touches attrs); the ATTR arm's ordered refusal lattice
(malformed → permission-before-lookup → not-found → ACK attrs);
the shell gate (tmpfs-scoped, STAT → gate → OPEN order, typed
refusal, no panic); the `chmod` verb and `fs_attr` leg shapes; the
§7/§13 amendment record + manifest rows; and the lane bookkeeping
(ledger END row, sidecar, MODS/ROWS).

## Re-aims

| file | what re-derived |
|------|-----------------|
| `shared/src/d3_contract.rs` | §7 D3_VFS row text `0x40–0x49`/`1..=12` → `0x40–0x4B`/`1..=13` (in `ABI-FREEZE-1.0.md`) |
| `shell/src/main.rs` | two stale "no `0x4B` minted" comments re-dated |
| `kernel/tests/r01a-host/src/r_u14.rs`, `r_u15.rs`, `r_u17.rs`, `r_u20.rs`, `r_u29.rs`, `r_u32.rs`, `r_u33.rs` | "no `0x4B` minted" pin claims re-derived at the minted truth (ATTR is the band's top op; each pin's own invariant kept) |
| `kernel/tests/r01a-host/src/r_audit_door1.rs`, `r_lo_audit1.rs`, `r_urt_audit1.rs` | tmpfs LoC census cells +`N` (attrs field + ATTR arm) |
| `kernel/tests/r01a-host/src/lib.rs` | `successor_admits` MODS/ROWS sorted admits; census cells re-derived where shell/tmpfs/contract sizes moved |
| `docs/ring0/ABI-FREEZE-1.0.md` | §7 row + §13 amendment row (this lane's own record) |

## Gates

Verbatim tails in `kernel/logs/solo-integration/tmpfs-exec.cmd.txt`:

- host suite: `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (neutral cwd, `RUST_MIN_STACK=16777216`, `R01A_HOST_REPO_ROOT`)
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none` ×4 (plain + `virtio` + `bringup-self-tests` + `iommu-program`)
- `cargo check` for veridian-shared, shell, userland_rt, assistant, init, registry, bootcheck, tmpfs
- crate tests: veridian-vfs-core, microtensor-core, microtensor-kv-cache
