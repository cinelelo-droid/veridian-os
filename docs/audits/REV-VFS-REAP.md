# REV-VFS-REAP — hostile review of merged `corr/vfs-reap`

Reviewed object: merge `11231abe` on `hoplite/parion-f1e092d0` (lane
squash `f9dc9ef9` — corrective closing AUDIT-VFS-SERVER's F-AVS-1/2/3
on `vfs_server/src/main.rs`; re-aimed pins `r_audit_vfssrv` + 9 sibling
files, central-table cell `vfs_server/src/main.rs` 1241 -> 1215).
Read-only on production files. Merge fidelity verified:
`git diff f9dc9ef9 11231abe` on every lane-touched file is empty —
the lane's diff survived the merge byte-for-byte.

**Verdict: SOUND — 0c/0M/1m/4n.**

All three defect pins hold at mechanism level on the merged tip.
**F-AVS-1 stays closed**: the probe-is-death sweep is retired with no
oracle surface left, and its conflation premise re-verifies — a
cross-root `tcb_bind_thread` needs REVOKE that the bootstrap R|W|G
ceiling can never mint, and no confirmed-dead oracle exists on the
wire. **F-AVS-2 stays closed**: the `>= D3_VFS_MAX_FDS` refuse runs
after the global mint and before the session table, reclaims the
minted slot, and answers a pre-existing wire constant — no ABI drift.
**F-AVS-3 stays closed**: both write legs bound the tail copy at
`min(8, remaining)` into a zeroed word; the receiver's stage bounds
and commit window make the pad harmless.

## Claim-by-claim disposition

* **F-AVS-1 (M): retired sweep cannot leave a live-session reap** —
  VERIFIED. `vfs_server/src/main.rs` carries zero probe-is-death
  surface: no `tcb_bind_thread`, no `DOMAIN_SERVICE_PROBE_TCB_SLOT`,
  no `probe_armed`, no bootstrap `retype`, and no substitute oracle
  (`tcb_exit_status`, `SYS_DEBUG` absent). HELLO is now a single
  `sess.bind(tid)` — `Ok` ACKs, `Err` answers `sessions-full` +
  `d3_vfs_err(code)`; there is no sweep-and-rebind. `sess.release(idx)`
  appears exactly once file-wide, inside the tid-matched
  `D3_OP_CLOSE` arm (`sess.find(tid)` ahead of it), with the one
  surviving `SESS_STAGE))[idx].fill(0)` — a dead holder's slot is
  reclaimed only by its own CLOSE, as the corrective claims.
* **The conflation premise itself** — VERIFIED, independently.
  `ensure_tcb_target_isolation` (kernel/src/syscall/helpers.rs)
  admits a bind only when `caller_root == target_root` or the TCB
  cap carries `CapRights::REVOKE`; the domain bootstrap Untyped's
  R|W|G bits are the `created_cap_rights` inheritance ceiling for
  everything retyped from it (init/src/loader.rs:3199), so a
  domain-minted scratch can never carry REVOKE and every foreign-tid
  probe fails on AUTHORITY regardless of liveness. The rebind arm
  needs REVOKE too (`TCB object already bound; REVOKE right required
  to rebind`). The caller sees one `u64::MAX` for both tid-not-found
  and authority refusal — indistinguishable by construction.
* **No confirmed-dead oracle exists on the wire** — VERIFIED. The
  only death read is `SYS_TCB_EXIT_STATUS(tcb_cptr)`, which requires
  a TCB cap already bound to the target — i.e. the same cross-root
  bind that fails. No tid-existence/snapshot syscall exists.
  `tcb_exit_status` also answers `None` for live, reaped, AND
  unbound — even where reachable it cannot separate live from dead.
  "No sweep at all" is the audit pin's own sanctioned fix shape
  ("a liveness oracle that isn't a bind ... or no sweep at all").
* **F-AVS-2 (m): refuse-and-close ordering** — VERIFIED. The check
  `Ok(fd) if fd.0 as u64 >= D3_VFS_MAX_FDS as u64` precedes
  `sess.add_fd(idx, fd.0 as u64 + 1)` in the OPEN arm and closes the
  just-minted global slot on the refuse path. The mint must precede
  the check by construction — `fd.0` is the value under test — and
  the reclaim happens on the same arm, so no session-table token is
  ever recorded for an unreachable handle. `fd.0 == 8` cannot slip:
  `>=` is the exact bound, the wire names fds 0..8 (four op gates
  refuse `>= D3_VFS_MAX_FDS` before the `owns_fd` lookup), and the
  reply-bound `serve` loop is single-threaded — no double-open race.
* **`D3_VFS_ERR_TOO_MANY_FDS` is not wire-new** — VERIFIED. The
  constant is `u64 = 10` in `shared/src/d3_contract.rs`, already
  returned by `D3SessionTable::add_fd` and emitted by tmpfs — the
  refuse surfaces an existing member of the error alphabet. No
  §13/ABI change.
* **F-AVS-3 (m): bounded tail on BOTH legs** — VERIFIED.
  `domain_write_range` and `provider_write_range` each compute
  `take = data.len().saturating_sub(base).min(8)` and copy
  `data[base..base + take]` into a `[0u8; 8]` word — `take == 0`
  past the end, short copies zero-pad. `data[base..base + 8]` is
  gone file-wide; the `data.len() % 512` gate and the 48-byte
  (`D3_CHUNK_DATA_WORDS * 8`) stride are unchanged on both legs, and
  `off += D3_CHUNK_BYTES` cannot emit a trailing empty chunk
  (loop runs while `off < len`). First iteration with `remaining <
  8` is unreachable under the %512 gate but safe anyway via
  `saturating_sub`.
* **The padded tail cannot overrun the receiver** — VERIFIED.
  virtio-blk stages chunks into `PROVIDER_STAGE: [u8; 2048]` with a
  checked `off + D3_CHUNK_BYTES <= 2048` bound on both STORE_CHUNK
  arms, and STORE_RANGE commits `PROVIDER_STAGE[..count*512]` — the
  zero-pad beyond `byte_len` never reaches the device (a 512-byte
  write streams 11 chunks staging 528 bytes; the 16 pad bytes stay
  inside the uncommitted tail). `D3_MAX_SECTORS = 4` caps the range
  at exactly the stage size.
* **Defect pins discriminate** — VERIFIED on the `a2d89e40` pre-merge
  prefix: that tree carries `tcb_bind_thread` x2,
  `data[base..base + 8]` x2, no `>= D3_VFS_MAX_FDS` guard, at 1241
  LoC — all three re-aimed pins FAIL there and pass here.
* **Censuses not weakened** — VERIFIED. `users` central-table census
  stays 94 in every asserting file (this lane reads no central
  table); TRACK-U `| `-rows walk 421 -> 422 with exactly this lane's
  END row; the corr re-aims (probe calls 2->0, `D3_VFS_ERR_`
  31->33, LoC 1241->1215, stage-clears 2->1, `let _ =` 6) each
  carry a `Re-aim (corr-vfs-reap)` mark and match a live recount.

## Findings

| id | sev | finding |
|----|-----|---------|
| m-VFSREAP-1 | minor | A-AVS-14 conflation class still ARMED on deferred siblings — tmpfs keeps the verbatim probe-is-death sweep (R|W|G scratch, `is_err()` reap of `bound_tid`s, `[TMPFS] d3 session reaped`) and pm/spawn_door probes `SPAWN_DOOR_PROBE_TCB_SLOT` at 3 call sites. The deferral is honest — declared in the corrective's commit and tracked by the audit's own A-AVS-14 — and the re-aimed pins keep asserting tmpfs's armed shape, so the class cannot silently heal or regress. registry is NOT the class: its scratch is init-minted WRITE|REVOKE, so the cross-root bind authority exists. Each sibling needs its own corrective lane. |
| n-VFSREAP-1 | nit | Sanctioned permanent-lease residual: with no oracle on the wire, a dead holder's slot/stage/fds are never reclaimed — four dead clients leave the door permanently sessions-full. This is the audit pin's own sanctioned trade ("or no sweep at all") and A-AVS-7 already documents no-lease-expiry starvation; the "fix" it replaces reaped live sessions, so the trade is correct — but it is a real, permanent unavailability mode worth naming. |
| n-VFSREAP-2 | nit | `let _ = client.close(fd)` on the refuse arm (and the pre-existing add_fd-Err arm) drops a failed transport close: vfs-core `close` early-`?`s on a bad reply before `fd_table.close`, so a failed close orphans the global slot AND the transport handle, silently shrinking the shared 8-fd budget. The A-AVS-6 close-failure class on one new site; drop-silently census moved 5 -> 6, marked. |
| n-VFSREAP-3 | nit | The audit's F-AVS-2 defect pin is presence-only (`contains` disjuncts): a guard moved AFTER `sess.add_fd` would satisfy it while still leaking the unreachable token into the session table. This lane's `sound_open_refuse_closes_mint_before_session_table` binds guard-before-add_fd ordering. |
| n-VFSREAP-4 | nit | Bookkeeping: `corr/vfs-reap` landed with no TRACK-U END row and no report doc (the `corr/ts2-r3` small-corrective precedent — though this corrective touched production code, not just pins); `d3_session::bound_tid`'s doc still narrates "the sweep's read surface" for vfs's retired sweep (still literally true of tmpfs). Informational. |

## Verified-good (unchanged invariants the review relied on)

Deposit-revoke <=3 before dispatch; declared-length gates ahead of
every arm; fd word bounded before the +1 token at 4 sites; interior-
NUL + sentinel name/len refusals; badge word never read; ATTR stays
typed-unknown-op; `SESS_STAGE` cleared on CLOSE; pull cursor cannot
underflow; write ops typed read-only.

## Pins

`kernel/tests/r01a-host/src/r_rev_vfs_reap.rs` (10 tests) +
`pub mod r_rev_vfs_reap;` at lib.rs END. Re-aims
`Re-aim (rev-vfs-reap)`: lib.rs x3 (MODS + ROWS sorted inserts + END
decl block); TRACK-U rows census 421 -> 422 marked in
r_audit_merge10/11/12 + needle bumps in r_ts2_r2_corr + r_rev_ts2_r2.
Zero production bytes changed. Gates + verbatim tails:
`kernel/logs/solo-integration/rev-vfs-reap.cmd.txt`.
