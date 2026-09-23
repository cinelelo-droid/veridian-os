# REVIEW-INTERNAL-I2-S1 — 2026-09-23

Lane: **i-rev-2** — internal adversarial + fidelity review of merged
**i1-corr2** (`corr/i1-corr2` — the i-rev-1 corrective discharging
M-I1-1/m-I1-1 of `docs/audits/REVIEW-INTERNAL-I1-2026-09-23.md`, merge
`2cc660d5` = `6fe3d763` + `0ff249a8`) and **a-s1-corr** (`corr/a-s1` —
the audit-shell-1 corrective discharging A-S1-1..A-S1-5 of
`docs/audits/AUDIT-REPORT-SHELL-TRACK-1.md`, merge `83b3a269` =
`4345e681`). Review lane: findings are reported, never fixed — the only
edits are this lane's own `r_i_rev2` pins, this report, one
`## U-ledger` row, and the sidecar. Branch `i/rev-2`; base
`hoplite/parion-f1e092d0` @ `fb2932bc` (both correctives merged).

Verdict: REVISE — 0 critical / 1 major / 1 minor / 3 notes (compact `0c/1M/1m/3n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| M-I2-1 | Major | `kernel/src/syscall/mod.rs:1252` (`record_pending_exit(self_idx, own_vspace)`) → `:1261` `destroy_cspace(&own_cspace)` → `:1264` `release_pending_exit(self_idx)` + `return` (mark never lands; `tcb.dying = true` sits at `:1271`, post-destroy); restore sites `kernel/src/sched/scheduler.rs:3499/:3509/:3519`; reader premise `scheduler.rs:3818-3830` (`"a record exists" ⇔ "an exit committed"`); destroy-fail arm `kernel/src/cap/space.rs:8228` (`"cspace still owns a TCB object (A3 ordering)"` + sibling refuse arms); consequence readers `kernel/src/ipc/endpoint.rs:81-88` (`push_send` treats a dying thread as absent), `:149`,`:275` (waiter scans skip dying), `kernel/src/ipc/notification.rs:35`, `kernel/src/syscall/mod.rs:~1500` (BIND_THREAD in-hold `dying` re-verify — the probe-death arm) | **The conditional restore reads a SPECULATIVE record — a deleter refusing inside the record→destroy-fail→release window installs `dying` on a live thread (the inverse bug: over-marking).** Choreography, all anchors verified in-tree: T (Running — `q.current == Some(T)` on its CPU for the whole window) runs `SYS_PROCESS_EXIT`: sibling gate passes → `record_pending_exit` lands the (idx, VSpace) record → `destroy_cspace` runs the reclaim preflights and FAILS (the TCB-bearing arm is the realistic one: a process whose CSpace still owns a TCB object — the same condition that refuses a concurrent delete) → `release_pending_exit` drops the record → syscall returns `u64::MAX`; T is unmarked and live. Inside that window a concurrent deleter (SYS_TCB_DELETE via init's `op_kill`, the sibling gate on a sharer, or the boot-cleanup deleter `component/consumer.rs:686`) enters `delete_thread(T)`: `was_dying = false` (the mark hasn't landed — it sits at :1271, behind the destroy) → T2 marks `dying = true` → hits the `q.current` fail-closed gate — **unconditionally true while T executes the exit** (a Running thread is always its core's current; the gate does not depend on the CSpace condition) → the restore writes `was_dying || pending_exit_recorded(T)` = `false || true` = **true** → `Err`. The record is released, the mark stands: T is `dying=true`, Running, unrecorded — a live-marked thread. Verified consequence chain: every `.dying` reader treats it as gone — `push_send` never re-enqueues it (its blocked links are cleared and the push returns silently), endpoint waiter scans skip it, notification mirrors the refusal, BIND_THREAD's in-hold re-verify refuses the bind (a probe attempt on T fails — probe-death class on the surviving service). T stays schedulable (`pick_next_inner` has no `dying` check) — it runs but is IPC-absent: a service mainloop marked this way livelocks (running, unreachable). The mark self-perpetuates: every later deleter's `was_dying` capture reads `true`, so every refused restore keeps it `true` — heal is only a real re-exit (record→destroy→mark — consistent once destroy succeeds) or a successful delete. This is M-I1-1's exact inverse: that was a dead thread reading live (corpse never reaped); this is a live thread reading dying (IPC-dead but schedulable — `ps`/liveness surfaces lie in the opposite direction). The corrective's own premise is stated verbatim at `scheduler.rs:3822` — *"a record exists" ⇔ "an exit committed"* — and is falsified by the rollback arm's own comment at `syscall/mod.rs:1262`: *"the pending-exit record was speculative — a failed destroy must release it, not leak the slot"* (R-19-3 §3.10 — the rollback predates the corrective; the restore consumed a signal whose commit-guarantee the rollback arm revokes). Observability: needs ≥2 CPUs (a concurrent deleter while T is current) — TCG single-CPU cannot express it; mechanism-pinned at source, the same evidence class as M-I1-1's kill×exit chain. | the conditional-restore premise (corrective owner `i1-corr3` or architect ruling): the record must not stand as exit-committed proof until the mark lands — options the architect weighs: (i) the exit marks `dying` BEFORE `destroy_cspace` with the rollback restoring a captured flag (symmetric conditional — the exit becomes a deleter of its own mark and needs its own `was_dying`); (ii) the record gains a committed/speculative flag and `pending_exit_recorded` reads only committed rows, the commit point moving post-destroy pre-mark (a 2-instruction window remains — reduce, not eliminate); (iii) the destroy-failure arm clears the deleter-installed mark with its release (re-opens a narrow clobber arm). The reproducer's `process_exit` must grow the rollback arm first (n-I2-2). |
| m-I2-1 | minor | `shell/src/main.rs:1814-1825` (`while scanned < flen { ... let n = match vfs_read_bulk(...); if n == 0 { break; } if n < want { read_err = D3_VFS_ERR_IO; break; } ...`) | **`cmd_grep`'s `n == 0 → break` pre-empts the `n < want → io` refusal — a got==0 fold still lands `no-match`.** Inside the loop `want = min(D3_BULK_MAX, flen − scanned)` is ≥ 1, so `n == 0` is never an armed legit EOF — it is only ever `vfs_read_bulk`'s folded `Ok(0)` (`Ambiguous{got:0}` — a first-word sentinel-alias, content-craftable on tmpfs, the rw provider: a window whose first staged word encodes `0x35`/`0x37`-class low bits — or `Lapsed{got:0}` — a transport lapse on the window's first word) or a genuine early provider-EOF under a concurrent truncate (`CREATE` truncates in place — the one legit member of the class). The classes are wire-identical, but the corrective already ruled the ambiguous-fold class `io` for every `0 < n < want` — the zero arm keeps A-S1-1's silent misclassification alive in a narrowed costume: `grep: no-match` where the pull may have folded on a matching byte. The bound it added is correct; the ordering defeats its zero half. | corrective owner: hoist `n < want → io` above `n == 0` (the concurrent-truncate early-EOF then reads `io` — honest either way since a shranken file under an active scan is a race verdict, not a clean negative), or rule the zero arm legit and record the asymmetry in the docstring. |
| n-I2-1 | note | `shell/src/main.rs:742-748` (`fn fs_arm_err` — `r == u64::MAX \|\| r == u64::MAX - 1 → u13_err(io)`; `else if fs_is_err(r) → fs_err_show`; **no else**) — callers `fs_ls` :763, `vfs_cat_body` :964, `cmd_tail` :2020 request arms | **A request reply outside {`D3_OP_CHUNK`, typed-ERR, `MAX`/`MAX-1`} prints nothing** — the replaced `fs_err_show` emitted `<cmd>: err err` for the same class (a bare DONE/ACK/garbage word where the pull was expected to arm). Adversary-class only (off-alphabet replies carry no payload to lie about), so the regression is a missing marker, not a wrong verdict — but it is a new silent arm on a lane whose whole letter is refusal totality. | corrective owner (optional): a catch-all emit for the off-alphabet class (`err err` or an unnamed wire-anomaly marker) restores totality. |
| n-I2-2 | note | `kernel/tests/r01a-host/src/r_i1_corr2.rs` (`Machine::process_exit` — `self.pending.push((idx, 0x1000));` + `dying = true` fused in one step; `pending.retain` exists only inside `delete_rest`'s erase arm) | **The host reproducer models the fix's premise, not the kernel's choreography** — record and mark land atomically in the model, so the interleaving that defeats the conditional restore (a deleter's refused restore inside record-standing-but-unmarked) cannot be expressed or falsified. The modeled arms (A refused-kill, B erase+release, C straddler) are faithful to what they model — the model isn't wrong, it is incomplete exactly where M-I2-1 lives. Same missing-actor class the sibling filed as n-I1-4. | corrective owner: `process_exit` grows a destroy-failure arm (record → release → no mark) and arm D asserts the live thread is unmarked post-refuse. |
| n-I2-3 | note | `kernel/src/sched/scheduler.rs:3792` (empty marker `slot.0 == 0`), `:3827` (`*idx == thread_idx` match), erase→release `:3565`→`:3577` | **Two idx-domain seams, both in-tree unreachable.** (a) The empty marker is `0` — `pending_exit_recorded(0)` ≡ `true` whenever any free slot exists (every empty slot matches idx 0), so a refused delete on thread 0 would install `dying` unconditionally; symmetrically a genuine idx-0 record writes a slot that still reads empty — the reaper's find-scan reads `ZERO` and early-returns, leaking the VSpace record. Idx 0 is boot/idle territory — never deletable in-tree today; latent only. (b) The erase precedes the release: inside `*thread = None` → `release_pending_exit` the freed idx still carries a record — a recycled occupant (`alloc_slot` lowest-first) would inherit a spurious restore if a refused delete landed inside the window — nanoseconds wide and needs the fresh-alloc + refuse interleave; unreachable. | none required now — recorded so a lane touching idx 0, `alloc_slot` ordering, or the release ordering sees it; the architect may rule a nonzero sentinel. |

## Dispositions (recorded, not findings)

- **Lock-order honesty — VERIFIED.** `PENDING_EXIT_VSPACES` is a bare
  scoped `Mutex` take at every site — `record_pending_exit` :3797,
  `release_pending_exit` :3811, `pending_exit_recorded` :3827, both
  reaper scans :3847/:3876 + the bringup drain :3907. The only nest is
  the three restores calling `pending_exit_recorded` inside the gates'
  CORE_QUEUES+THREADS hold — scheduler→pending, one-way. No
  THREADS→PENDING or PENDING→scheduler inverse exists anywhere
  (grep-clean across kernel/). A missed inverse would be a deadlock —
  none exists.
- **`.dying`-write totality — VERIFIED.** Kernel-wide sweep: the only
  `entry.tcb.dying =` writes are the T2 mark :3440, the three
  conditional restores :3499/:3509/:3519, and the exit mark
  `syscall/mod.rs:1271` (`vcpu.latch.dying` is a different field;
  `SYS_TCB_DELETE` epilogue, `SYS_TCB_CREATE` failure arms :1202/:1207,
  the sibling-gate callers, the T8b test delete :5816, and the reaper's
  post-consume delete all share `delete_thread` — one function owns
  every clear path). Zero `entry.tcb.dying = false` survivors.
- **Release totality — VERIFIED.** The record drains on every exit
  shape: the destroy-failure rollback :1264, the erase-path release
  :3577, the reaper's inline consume + post-consume `delete_thread`
  (:3876-3891) with a still-active-VSpace retry arm. A pure exit
  (record → mark → block → reap) drains at reap — 8-slot exhaustion
  via pure exits is impossible; the stranded-record arm of M-I1-1 is
  closed.
- **In-hold re-verify — VERIFIED (m-I1-1 discharged).** BIND_THREAD
  re-checks `with_tcb_mut(target_idx, |tcb| (tcb.tid, tcb.dying))`
  gated on `tid == frame.rsi` before `bind_thread` inside the
  CAP_SPACE hold — the flag, the identity, and the write are atomic.
- **Conversion fidelity vs `toolcall.rs:841` — VERIFIED per leg.**
  `fs_ls` rides `pull_bounded(usize::MAX, d3_pull_word)` — bare
  `D3_OP_CHUNK` carries no count, so every sentinel lands `Ambiguous`:
  row-boundary → `+? more`, mid-row → `refused wire-ambiguity`,
  lapse → `io` — verbatim the canonical `ls_rows` shape. `vfs_cat_body`
  arms `want` per window from `SEEK_END`+rewind (`req.div_ceil(8)`),
  ERR-tail lands `fs_err_show`, can't-know arm prints `+? more` and
  stops — the canonical `exec_cat` runs the same single-window
  can't-know shape. `cmd_tail` arms from `fs_stat_typed` (`flen − off`
  window). `pm_ps`/`cmd_status`/`pm_budget` arm from ACK payloads
  (`count*6`, `6`, `rows*6`) — a sentinel inside a declared window is
  the proven-collision class. `pm_next` is a NEXT-only delegate —
  lapse typing inherits `spawn_pull_word`, window-independence
  preserved (any non-NEXT op lapses the window door-side).
- **A-S1-3 coverage — VERIFIED.** `path.len() > VFS_NAME_CAP ||
  path.is_empty()` on all five named arms (rm/append/stat/tail new —
  the `exceeds the 32-byte wire bound` shared shape, empty-path folded
  into the same marker verbatim as the audit prescribed) plus `run`'s
  `name.len() > sc::SPAWN_MAX_NAME_BYTES` — 28 is the pm door's own
  member bound (`init/src/spawn_door.rs:259` enforces the same), the
  tighter of the two caps and the correct one. No sixth ungated
  name-into-wire-words arm exists (`cp`/`mv` carry their pair gates;
  `kill`/`status` ride `parse_pid` ≤ 20 digits; `tool` is bounded by
  `TOOL_TAG_INNER_MAX`; the toolcall layer gates its own `exec_*`).
- **Deletions clean — VERIFIED.** `pm_pull_words` and the lossy
  `fs_stat` are gone with zero stranded callers (`fs_stat_typed` +
  `pull_bounded` cover every consumer).
- **Ledger fidelity — VERIFIED with the one premise caveat.**
  `a-s1-corr`'s row resolves verbatim against `git show 4345e681` —
  six legs, the armed/can't-know split, the grep bound, the gates,
  the typed empty arms, the deletions: all true as claimed.
  `i1-corr2`'s row is accurate about what it landed (capture, ×3
  conditionals, erase release, re-verify, ×3 reproducer) — its quoted
  premise ("once `record_pending_exit` ran the exit committed and
  `dying` is irrevocable by any deleter's undo") is the architect's
  option-1 ruling restated, and M-I2-1 is exactly that premise's
  falsification — an honest omission of the rollback arm, not an
  evasion. Zero failed-to-reproduce on either row.

## Axis-by-axis verdicts

1. **Lock-order honesty — SOUND.** `PENDING_EXIT_VSPACES` is a bare
   scoped take at every site; the sole nest is scheduler→pending via
   `pending_exit_recorded` inside the CORE_QUEUES+THREADS hold — one-
   way, no inverse anywhere. The `.lock()` calls are IRQ-atomicity-
   neutral (spin::Mutex, pre-existing posture unchanged).
2. **Conditional-restore totality — FINDINGS-FILED (M-I2-1).** Every
   `.dying` clear path does route through the conditional — the writers
   are swept clean; the hole is the restore's premise: the record it
   reads can be speculative, and the destroy-failure arm makes the
   window real (see finding). The post-release direction is safe —
   `was_dying` covers the mark after release on the success path.
3. **`record`/`pending` idx fidelity — FINDINGS-FILED (n-I2-3).** Same
   idx domain (both keyed on `thread_idx`), but two domain seams:
   empty-marker `0` collides with idx 0 (`pending_exit_recorded(0)` ≡
   true with a free slot — an unconditional over-mark arm, latent), and
   the erase→release window leaves a standing record on a freed idx
   (recycled-occupant spurious restore — unreachable in-tree).
4. **Reproducer model fidelity — FINDINGS-FILED (n-I2-2).** The
   `Machine` asserts the loaded flag under the lock choreography it
   models — faithful as far as it goes — but `process_exit` fuses
   record+mark with no rollback arm, so it structurally cannot express
   M-I2-1 (the n-I1-4 missing-actor class).
5. **`release_pending_exit` placement — SOUND.** Three drain sites
   cover every shape: destroy-fail rollback, delete-path erase, reaper
   inline-consume + post-consume delete with an active-VSpace retry.
   Pure exits drain at reap — exhaustion via pure exits impossible.
6. **Conversion fidelity vs `toolcall.rs:841` — FINDINGS-FILED
   (m-I2-1).** Every leg's armed-`want` justification verifies (ACK
   payloads / SEEK_END / STAT vs honest `usize::MAX` can't-know arms);
   the per-leg verdict classes match the canonical. The grep `n == 0`
   arm pre-empting `n < want` is the one classification residual.
7. **`pm_next` leg — SOUND.** NEXT-only delegate, lapse typed through
   `spawn_pull_word` (`MAX`/`MAX-1` → `Lapsed` → `pull lapsed`), the
   door's window-independence preserved.
8. **A-S1-3 gate coverage — SOUND.** All five named arms gated at
   `VFS_NAME_CAP` plus `run` at the member bound (`SPAWN_MAX_NAME_BYTES`
   = 28, the door's own enforcement bound); no sixth ungated arm.
9. **Refusal totality regression — FINDINGS-FILED (n-I2-1).** The new
   `pull lapsed` / `err io` / `+? more` / `refused wire-ambiguity` /
   typed-tail arms compose correctly (a lapsed pull is the transport
   class, never a `not-found` — ERR tails still type out); no stranded
   callers of the deleted helpers; the one regression is
   `fs_arm_err`'s missing catch-all on off-alphabet request replies.
10. **Evasion hunt + fidelity — SOUND.** Both ledger rows resolve
    verbatim against `git show` except the one restated premise the
    major refutes (recorded in the row honestly); zero
    failed-to-reproduce.

## Coverage matrix

| surface | rows/arms reviewed | findings | conformant | evidence class |
|---------|--------------------|----------|------------|----------------|
| `delete_thread` gates + restore (axis 1-2) | T2 mark, ×3 fail-closed restores, erase, sweep | M-I2-1 | capture ordering, zero unconditional-false, nest one-way | source-pinned + host-model review |
| `PENDING_EXIT_VSPACES` lifecycle (axis 3, 5) | record/release/recorded/reaper | n-I2-3 | 3 drain sites, no inverse nest | source-pinned |
| BIND_THREAD re-verify | in-hold `tid == frame.rsi` + `dying` | — | m-I1-1 discharged | source-pinned |
| reproducer `r_i1_corr2` | Machine model arms A/B/C | n-I2-2 | arms faithful to modeled orderings | model-vs-source review |
| 6 converted pull legs (axis 6-7) | fs_ls, cat, tail, ps, status, budget + pm_next | m-I2-1, (n-I2-1) | armed wants exact, verdict classes verbatim | canonical comparison `toolcall.rs:841` |
| name-cap + gates (axis 8) | rm/append/stat/tail/run + pre-existing ls/cat/write/grep | — | all named arms + tighter member bound | grep + bound arithmetic |
| refusal lattice (axis 9) | every verdict arm on converted legs + request arms | n-I2-1 | typed tails, lapse classes, no stranded callers | arm-by-arm sweep |
| ledger claims (axis 10) | `i1-corr2` + `a-s1-corr` rows | — (fidelity note inside M-I2-1) | verbatim vs git show, zero failed-to-reproduce | diff-vs-claim |

## Evidence reproduction

- **M-I2-1**: in-tree constructible, both actors designed callers
  (`SYS_PROCESS_EXIT` × `SYS_TCB_DELETE`/sibling-gate/boot-cleanup),
  every anchor verified at `fb2932bc`; needs ≥2 CPUs (deleter
  concurrent while T is `q.current`) — TCG single-CPU cannot express
  it; mechanism-pinned at source, the same observability class as
  M-I1-1. The host model would reproduce it once `process_exit` grows
  the rollback arm (n-I2-2's discharge).
- **m-I2-1**: host-side arithmetic — `vfs_read_bulk`'s folded `Ok(0)`
  from `Ambiguous{got:0}`/`Lapsed{got:0}` enters the `n == 0` arm
  before `n < want`; reachable via a first-word sentinel-alias on
  tmpfs content or a first-word transport lapse, vs the legit
  concurrent-truncate EOF — wire-identical classes.
- **n-I2-1**: grep-verified — `fs_arm_err` has two emit arms and no
  else; the three callers are the ls/cat/tail request arms.
- **n-I2-3**: both arms grep-verified (empty-marker `0`, idx match,
  erase-before-release ordering); both need conditions in-tree
  unreachable (idx 0 deletable / fresh-alloc + refuse inside the
  window).
- **n-I2-2**: `Machine::process_exit` has no rollback arm — the model
  can't interpose a refused restore between record and mark.

## Refusal-path audit (Surface B)

| leg | request arm | pull arms |
|-----|-------------|-----------|
| `fs_ls` | non-CHUNK → `fs_arm_err` (io/typed/**else silent**) | boundary sentinel → `+? more`; mid-row/Overrun → `refused wire-ambiguity`; Lapsed → `err io` |
| `vfs_cat_body` | non-CHUNK → `fs_arm_err` (io/typed/**else silent**) | Done+DONE → next window; Done+ERR → `fs_err_show`; armed Ambiguous/Overrun → `refused wire-ambiguity`; can't-know Ambiguous → `+? more` + stop; Lapsed → `err io` |
| `cmd_tail` | SEEK/OPEN fails → `fs_err_show`; request non-CHUNK → `fs_arm_err` | armed sentinel → `refused wire-ambiguity`; can't-know → `+? more`; Lapsed → `err io`; Done+ERR tail → `fs_err_show` |
| `pm_ps` | non-ACK → `pm_close` (typed by reply class at the door) | Done+ERR → `ps: <tag>`; Ambiguous/Overrun → `ps: refused wire-ambiguity`; Lapsed → `ps: pull lapsed` |
| `cmd_status` | non-ACK → `status <pid>: <tag>` | Done+DONE → row; Done+ERR → `status <pid>: <tag>`; Ambiguous/Overrun → `refused wire-ambiguity`; Lapsed → `pull lapsed` |
| `pm_budget` | non-ACK → `budget: <tag|err>` | Done+ERR → `budget: <tag>`; Ambiguous/Overrun → `refused wire-ambiguity`; Lapsed → `pull lapsed`; short table → `budget: empty` |
| `cmd_grep` | STAT fail → `grep: <tag>`; pull `Err` → `read_err` typed | folded `0<n<want` → `err io`; **`n==0` → clean `no-match` (m-I2-1)**; pad never scanned (`buf[..want]`) |

## Suite honesty

- r01a-host at base `fb2932bc`: **3111 lib + 19 doctests, 0 failed**
  pre-pins (the suite floor held through both correctives); post-lane
  **3125/0/19** — the +14 `r_i_rev2` pins all pass.
- `tools/check-abi-freeze.sh`: **PASS** — the lane touches no ABI
  surface (review-lane diff is pins + report + ledger + sidecar).
- Review lane: host-side evidence only — the M-I2-1 interleavings need
  ≥2 CPUs (concurrent deleter while T is current) and TCG single-CPU
  cannot express them, the same observability class as M-I1-1's chain
  and the audit's own A-I1-1 host-model pin.
- `r_i1_corr2`'s reproducer faithfully asserts its modeled orderings
  (arms A/B/C pass on the fix, fail on the recorded pre-fix shapes) —
  it is incomplete, not wrong (n-I2-2).

## Diff hygiene

- Review lane — zero functional edits to reviewed code; the lane's
  diff is this report, `r_i_rev2` + `lib.rs` registration, one
  appended `## U-ledger` row, the sidecar.
- Never touched: reviewed lanes' code, `docs/ring0/`, the manifest,
  the parallel lanes (U14 `shell/` new verbs, G14 `user/ask/`,
  audit-vfs-1 read-only); no `cargo fmt --all`.
- Reviewed diffs: `i1-corr2` = `6fe3d763` + `0ff249a8` (sched/syscall
  fix + pins + re-aims at equal strength + recount rows + ledger +
  sidecar — in-scope); `a-s1-corr` = `4345e681` (shell conversions +
  pins + re-aims + ledger + sidecar — in-scope). `fb2932bc` re-anchored
  the r_s1_corr END pin — housekeeping, in-scope.

## Exit recommendation

1. **M-I2-1** → the corrective owner (`i1-corr3` territory, or the
   architect's ruling): the standing record must not be read as
   exit-committed before the mark lands. Option space, not a
   prescription: (i) exit marks `dying` before `destroy_cspace` and the
   rollback restores a captured flag (the exit becomes a deleter of its
   own mark — symmetric conditional, needs its own `was_dying`);
   (ii) the record gains a committed/speculative bit and
   `pending_exit_recorded` reads only committed rows, with the commit
   moved post-destroy pre-mark (narrows the window to the commit arm);
   (iii) the destroy-failure arm clears a deleter-installed mark with
   its release (re-opens a narrow clobber on a live deleter mark —
   least preferred). The reproducer grows the rollback arm + arm D
   (refused deleter inside the window leaves the live thread unmarked)
   first — n-I2-2 is the enabling note.
2. **m-I2-1** → a shell corrective: hoist `n < want → io` above
   `n == 0`, or rule the zero arm legit and record the asymmetry — the
   concurrent-truncate early-EOF is the legit member of the class;
   decide which verdict a mid-scan shrink earns.
3. **n-I2-1** → same corrective (optional): `fs_arm_err` catch-all for
   off-alphabet request replies (`err err` or an unnamed wire-anomaly
   marker).
4. **n-I2-3** → recorded only; a future lane touching idx 0 or the
   release ordering inherits the note.
5. Verdict stays **REVISE** on M-I2-1 alone — the same class as
   M-I1-1 by inversion (a lying process-table state installed by the
   fix's own premise), mechanism-pinned, TCG-inexpressible; everything
   else is dispositionable in the same corrective sweep.

## Carries

- **TCG-single-CPU bound** — the ≥2-CPU interleavings (this lane's
  M-I2-1, M-I1-1's kill×exit) are mechanism-pinned at source; no TCG
  leg can express them — the standing observability caveat, unchanged.
- **`exec_cat` can't-know asymmetry** — the canonical toolcall arm
  pulls `usize::MAX` then claims completeness (`more = 0` when the
  post-pull SEEK fails), where the shell's new can't-know arm prints
  `+? more`; the shell is the honest sibling here — a toolcall-layer
  carry for a future corrective, not a defect in this one.
- **`fs_stat_typed` raw-N pulls** — the typed STAT helper drains its
  3-word reply with raw `NEXT` calls (len word `fs_is_err`-checked
  only — a `DONE`-aliased len would pass as a size; armed length is
  known (3 words) so a sentinel inside is the proven-collision class
  the conversion machinery was built for) — pre-existing, outside this
  corrective's diff; named for the same future sweep as n-I2-1.
