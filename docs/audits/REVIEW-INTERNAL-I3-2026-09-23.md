# REVIEW-INTERNAL-I3 — 2026-09-23

Lane: **i-rev-3** — internal adversarial + fidelity review of merged
**a-v1-corr** (`corr/a-v1` — the audit-vfs-1 corrective discharging
A-V1-1/A-V1-2 of `docs/audits/AUDIT-REPORT-VFS-TRACK-1.md`, merge
`c56d8153`) and **i2-corr** (`corr/i2` — the i-rev-2 corrective
discharging M-I2-1/m-I2-1/n-I2-1 of
`docs/audits/REVIEW-INTERNAL-I2-S1-2026-09-23.md`, merge `6df933e8` +
pin fix). Review lane: findings are reported, never fixed — the only
edits are this lane's own `r_i_rev3` pins, this report, one
`## U-ledger` row, and the sidecar. Branch `review/i3`; base
`hoplite/parion-f1e092d0` @ `12849bf4` (both correctives merged).

Verdict: SOUND — 0 critical / 0 major / 1 minor / 2 notes (compact `0c/0M/1m/2n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| m-REV-3-1 | minor | skip arm `kernel/src/syscall/helpers.rs:451-462` (`narrow_reply_caps`: `if slot.cap_type != CapType::Endpoint { continue; }`); wait-gate `kernel/src/syscall/mod.rs:2143` (`SYS_WAIT` resolves `CapType::Notification` + `CapRights::READ`); registry door mint-out `registry/src/main.rs:150-175` (keeps deposited `cap_slots[0]` of ANY transferable type, replies with its cptr — the declared `CapType::Endpoint`/`CapRights::WRITE` at :160-173 marshals only `object_ref`, verified dead-metadata by the a-v1-corr comment itself at :163-165) | **Reply narrowing is Endpoint-scoped: a reply-delivered `Notification` cap arrives verbatim RW\|GRANT, reproducing A-V1-1's door-drain class on the second IPC-object type.** Trigger: a service registers a `Notification` cap as its door (the registry stores whatever cap the REGISTER deposits — no type check at `registry/src/main.rs:~93` beyond the wire-name checks) → resolver `LOOKUP` → the reply path at `syscall/mod.rs:3524` narrows only Endpoints → the deposited cap keeps `READ` (and `GRANT` insofar as the stored source cap carries it through the `:1694` transfer gate) → resolver `SYS_WAIT`s on the service's own signal source, draining its inbound signals (the same class the corrective closed for endpoints — recv-gates refuse `Endpoint+READ`; `Notification+READ` is the armed wait path at :2143) — and `GRANT` retention lets the resolver re-deposit the service cap onward, reopening the onward-transfer arm. Reachability caveat: every in-tree REGISTER (`vfs_server:387`, `spawn_door:560`, `userland_rt:626`) deposits an Endpoint door, so the arm needs a notification-door service that does not exist yet — latent same-class residual, not a live wire. | corrective owner or architect ruling: either widen `narrow_reply_caps` to every IPC-object type on the reply leg (a `Notification` resolver legitimately needs `READ`-on-wait — the seL4 door semantic differs, so the right trim may be `∩ {READ}` for Notification rather than `∩ {WRITE}`, i.e. a per-type mask table) or rule the registry's door class Endpoint-only at OP_REGISTER (a deposit type check — one line, matches the existing `cap_type: Endpoint` declaration). |
| n-REV-3-1 | note | `kernel/src/syscall/helpers.rs:451-462` (`if let Some(narrowed) = slot.mint(CapRights::WRITE, slot.badge) { *slot = narrowed; }` — the `None` arm leaves `*slot` verbatim) | **A `mint` refusal is fail-open: the verbatim cap is deposited un-narrowed.** `mint` returns `None` only when the source is an Authority cap or lacks `GRANT` (`kernel/src/cap/capability.rs:449-503`) — both refused upstream by `resolve_ipc_send_caps`'s GRANT gate (`kernel/src/cap/space.rs:1694`), so the `None` arm is unreachable on this path today. Noted because the skip is silent: if a future arm reaches `narrow_reply_caps` without the GRANT precondition, an un-narrowed cap deposits with no marker — a fail-closed shape (drop the cap or fault the arm) would make the precondition's absence loud. | none required now — recorded for the next lane touching the reply leg. |
| n-REV-3-2 | note | `kernel/src/sched/scheduler.rs:3843-3854` (`mark_dying_commit_pending_exit` — `dying = true` guarded by `if let Some(ref mut entry) = *thread`, but the `slot.2 = true` commit at :3851 is unconditional on idx match) | **The commit flips even when the TCB entry is absent — a `committed=1 ∧ dying=0` row.** Reachable only if `THREADS[thread_idx]` is `None` at mark time; the sole caller is `SYS_PROCESS_EXIT` at `kernel/src/syscall/mod.rs:1278` with `current_thread_idx()` — a running thread's entry is always `Some`, so the arm is unreachable in-tree. Inert but asymmetric with the committed⇔dying invariant the reader relies on; an entry-absent mark would leave a committed record on a never-marked slot (the reaper's `dying && Inactive` at :4058 never fires for it — the row wedges until idx reuse). | none required now — recorded so a future caller passing a non-self idx sees the asymmetry. |

## Axis dispositions (verified, not findings)

- **Axis 1 — `narrow_reply_caps` fidelity: VERIFIED.** `Capability::mint`
  intersects (`self.rights.mask(new_rights)`) and refuses non-GRANT
  sources (`kernel/src/cap/capability.rs:449-503`); called verbatim at
  `kernel/src/syscall/helpers.rs:451-462` on the sole reply-deposit leg
  `syscall/mod.rs:3524`; `msg.cap_transfer = caps` :3525 carries the
  narrowed clones to the deposit plan :3597/:3611 — the CDT child
  derives under `cdt_node`/`cdt_gen` copied back by the helper, so the
  deposit is generation-exact. No caller receives the verbatim RW|GRANT
  copy on the reply leg, and no path re-widens a WRITE-only cap
  (`mint_cap_to_cnode_slot` :2441 re-mints through
  `resolve_source_grantable` + `mint` — WRITE-only source caps fail the
  GRANT precondition there too, so re-widening is closed).
- **Axis 1 send-leg totality: VERIFIED.** Every other `cap_transfer`
  deposit — SYS_SEND :337/:344, SYS_RECV consume :546/:553, SYS_CALL→
  recv/reply-recv :3155/:3162/:3227/:3249, the chained client→server
  leg :3738-:3764, `ep.receive` :3905/:3912/:4084/:4091 — passes the
  resolved caps verbatim with no narrowing (grep-verified:
  `narrow_reply_caps` has exactly one call site). The arch fastpath
  (`kernel/src/arch/x86_64/syscall.rs:330`, `:535`) refuses
  cap-carrying frames (`frame.r10 != 0 || frame.r9 != 0`) for both CALL
  and REPLY_RECV, so no cap-bearing reply bypasses the slowpath where
  narrowing lives — narrowing is total on the reply leg.
- **Axis 2 — committed-flag totality: VERIFIED.** Every `.dying` write
  swept (mark :3846, ×3 restores :3503/:3513/:3523, reproducer arms);
  the only `committed` writer is `mark_dying_commit_pending_exit`
  :3851, under the same THREADS hold as `dying = true` :3846 — the
  `thread` guard lives to fn end, so mark⇔commit is indivisible to the
  only reader (`pending_exit_committed` :3866, called under the
  deleter's THREADS hold). committed=1 ∧ dying=0 is possible only when
  `*thread` is `None` — unreachable for self-exit (n-REV-3-2).
  Uncommitted-forever wedge: closed — the uncommitted window is bounded
  by `destroy_cspace` (:1252 record → :1261 destroy → :1264 release on
  fail → :1278 commit on success), and `release_pending_exit` is
  idx-scoped to `(0, ZERO, false)` so a recycled slot can't inherit a
  stale committed bit.
- **Axis 2 lock-order: VERIFIED.** `PENDING_EXIT_VSPACES` is a bare
  scoped `Mutex` taken innermost everywhere: THREADS→PENDING at
  :3844→:3848 and in the deleter's CQ→THREADS→PENDING read; bare
  alone at :3809 (record), :3825 (release), :3867 (reader), and the
  reaper scans. No PENDING→anything inverse exists (grep-clean) — no
  deadlock cycle.
- **Axis 2 reaper choreography: VERIFIED.** `ready = dying && Inactive`
  :4058 (drifted from the :3982 the corrective cited — pin re-anchored);
  the due-scan skips idx 0 :4052; `reap_exited_thread` :3890 looks the
  record up, destroys the VSpace, retries while still-active, consumes
  :3917-3924, then `delete_thread` :3932. A thread's own record exists
  only inside its exit syscall, and in the record→mark window it is
  still `Running` (never `Inactive`), so `ready` can never fire on an
  uncommitted row — the committed gate isn't needed for readiness
  correctness and its absence is not a hole.
- **Axis 3 — mock parity: VERIFIED.** lib.rs :1301-1417 mirrors the
  triple shape, lands records uncommitted, releases idx-scoped, flips
  `dying`+`committed` under one `THREADS.get(idx).map(lock)` guard, and
  reads committed-only `.any()`. Documented simplifications that don't
  touch the reviewed invariant: the mock gates on `active_vcpu` before
  the mark (real gates sit after it — the transient-mark window isn't
  observable single-threaded), and the mock's success path restores
  `dying` instead of erasing (host harness has no IPC-queue machinery).
- **Axis 4 — bounds: VERIFIED.** `owns_fd` bound ×4 — READ :658,
  READ_BULK :692, CLOSE :716, SEEK :781 — every fd consumer bounded
  before the `+1` (the u64::MAX→token-0 wrap is closed; `fd==MAX`
  refuses, no negative space). `send_seek` clamps
  `0..=min(byte_len, i64::MAX)` in i128 (`block_transport.rs:574-613`)
  — under/overflow both land on the clamp bound. tmpfs `fd_get`
  :338-353 bounds + generation-matches + `file.used`; generation is
  `u32` + `saturating_add` :419 (the saturate-at-`u32::MAX` residual is
  the ledgered unreachable ceiling — at saturation the stale-binding
  protection for that slot silently stops evolving, inert in-tree).
  `d3_wire_name_ok` covers every decode site (vfs OPEN :622, STAT :758;
  tmpfs OPEN :375, CREATE :393, STAT :582, DELETE :630) — embedded NUL
  refuses (first-NUL + pad check), and vfs CREATE/WRITE/DELETE are the
  read-only refuse arm so they never decode a name to check. Registry:
  `info.length >= 5` bound, dup-REGISTER `status = 6` NAME_TAKEN,
  wire-name bound at all three authorities.
- **Axis 5 — evasion sweep: VERIFIED except m-REV-3-1.** Deposit-site
  enumeration (10 sites) found exactly one narrowing arm — the reply
  leg — and exactly one same-class residual — the non-Endpoint reply
  cap. No other pull leg, reply arm, or dying-adjacent mark was
  skipped. The stale comment at `scheduler.rs:3430` still cites the
  old `syscall/mod.rs` dying-write site — docstring rot only.

## Evidence reproduction

Mechanical sweeps (all run on `review/i3` @ `12849bf4`):

- `grep -n "narrow_reply_caps" kernel/src/syscall/` → definition
  `helpers.rs:451`, sole call `mod.rs:3524`.
- `grep -n "\.dying =" kernel/src/` → mark `scheduler.rs:3846`,
  restores `scheduler.rs:3503/:3513/:3523`, exit-adjacent none outside
  the committed path; reproducer arms in
  `kernel/tests/r01a-host/src/r_i1_corr2.rs` (Arms D :371-428).
- `grep -n "PENDING_EXIT_VSPACES.lock" kernel/src/` → bare takes at
  :3809/:3825/:3867/reaper; the only nest is :3844→:3848 (THREADS→
  PENDING, one-way).
- `grep -n "owns_fd\|fd >= D3_VFS_MAX_FDS\|fdv >=" vfs_server/src/` →
  bounds :658/:692/:716/:781; `grep -n "d3_wire_name_ok"` → vfs
  :622/:758, tmpfs :375/:393/:582/:630 — total coverage.
- `grep -n "frame.r10\|frame.r9" kernel/src/arch/x86_64/syscall.rs` →
  fastpath cap-refusals :330 (CALL) + :535 (REPLY_RECV).
- `grep -rn "OP_REGISTER" vfs_server init userland_rt` → :387/:560/:626
  — every in-tree door registration deposits an Endpoint.

## Suite honesty

Host suite run from the neutral cwd per convention:
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml`.
Baseline entered at 3151/0/19 post-i2-corr (ledgered); this lane adds
`r_i_rev3` pins — the final tally is in the `i-rev-3` U-ledger row and
sidecar. `failures:` section checked explicitly — empty.

## Exit recommendation

Both correctives hold under the adversarial sweep. a-v1-corr's
narrowing is total for its ordered scope (Endpoint reply caps — send
legs verbatim, no re-widening path, fastpath can't bypass); the
non-Endpoint residual is latent (no in-tree notification door) and
filed minor with two disposition options for the architect. i2-corr's
committed-flag discipline closes the M-I1-1 inverse cleanly — every
interleaving enumerated (record→destroy-fail→release→refuse straddles,
erase/reaper drains, post-consume restores) lands consistent, and the
mock is faithful on the reviewed invariant. Lane exits SOUND.
