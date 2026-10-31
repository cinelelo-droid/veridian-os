# REVIEW-INTERNAL-I1 — 2026-09-23

Lane: **i-rev-1** — internal adversarial + fidelity review of merged
**a-i1-corr** (`corr/a-i1` — the audit-init-1 corrective claiming to close
A-I1-1..A-I1-6 of `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md`). Review lane:
findings are reported, never fixed — the only edits are this lane's own
`r_i_rev1` pins, this report, one `## U-ledger` row, and the sidecar.
Branch `i/rev-1`; base `hoplite/parion-f1e092d0` @ `6b045a41` (the merge:
`e24a9795` + `072829d8`).

Verdict: REVISE — 0 critical / 1 major / 2 minor / 4 notes (compact `0c/1M/2m/4n`).

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| M-I1-1 | Major | `kernel/src/sched/scheduler.rs:3486` (`entry.tcb.dying = false` on the `switch_out_pending.is_some() \|\| q.current == Some(thread_idx)` fail-closed arm), `:3496` (`active_vcpu != 0` arm), `:3506` (state==Running belt arm); vs the exit path's mark `kernel/src/syscall/mod.rs:1271` (`with_tcb_mut(self_idx, \|tcb\| tcb.dying = true)` → `block_current(Inactive)` :1273); reaper `ready` predicate `scheduler.rs:3982` (`entry.tcb.dying && entry.tcb.state == ThreadState::Inactive`); record table `PENDING_EXIT_VSPACES[8]` :3769 consumed only by `reap_exited_thread` (no `release_pending_exit` call site in `delete_thread` — grep-clean) | **`dying` is not monotonic — `delete_thread`'s fail-closed gates clear a mark they did not set, and a kill×exit interleaving strands a never-reaped corpse plus a permanent pending-exit record.** The corrective's ordering proof ("check+write atomic against mark→capture→clear") models ONE deleter: the mark step sets `dying = true` unconditionally and the undo writes `dying = false` unconditionally. Against a mark authored by `SYS_PROCESS_EXIT` the undo clobbers state it never owned. In-tree constructible choreography, no fabricated callers: T calls `SYS_PROCESS_EXIT` — sibling gate, `record_pending_exit`, CSpace destroy — then marks `dying` at :1271 while it is still `q.current` on its CPU, and calls `block_current` at :1273. In the :1271→switch-commit window a concurrent `SYS_TCB_DELETE` (init's `op_kill` on the same pid — T is RUNNING, its band probe resolves live) runs `delete_thread(T)`: preflight passes (T Running), mark is a no-op (already true), the capture sweeps `{band_tcb, probe_tcb(s)}`, then the `q.current == Some(T)` gate fails → `entry.tcb.dying = false` → `Err`. T's `block_current` completes: T sits `Inactive` with `dying = false` forever. Consequences, all verified against the code: **(a)** the post-switch reaper's `ready` is `dying && Inactive` — it never fires → permanent corpse: THREADS entry, every still-bound TCB object (the sweep ran but the corpse survives), the pending-exit record, and the recorded-VSpace `destroy_vspace` all stranded. Bound objects still resolve the corpse → probes verdict "live" (`tcb_set_priority` Ok) → `reap_dead_bands` never reaps → the proc row stays `live` — the A-I1-1 "dead band reads live / `ps` lies" consequence class reproduced by a second mechanism — until a second `kill` (which then deletes cleanly: T Inactive + not-current → gates pass → erase+sweep heals band/entry — but the record and the VSpace-destroy stay stranded permanently regardless: `ready` can never refire once the entry is gone, and `delete_thread` has no `release_pending_exit` arm). **(b)** Exhaustion: 8 wedged exits fill `PENDING_EXIT_VSPACES` → `record_pending_exit` returns false → `SYS_PROCESS_EXIT` refused (`u64::MAX`) for every process — the exit machinery itself denied. **(c)** The same undo reopens a post-capture/pre-erase bind window for a third actor: deleter D2 marks+captures T, a fail-closed deleter D1 clears `dying`, binder C lands between them (sees `dying=false`) and escapes D2's sweep — a survivable stale binding (probe-class objects only: band TCBs bind at `SYS_TCB_CREATE` and are never rebound, so the wrong-victim `tcb_delete` arm of A-I1-1 cannot resurrect through this hole; the survivable consequence is a probe bound to a recycled index — confused liveness verdicts + stray priority writes). Arm (c) needs the triple-actor choreography (surviving-marker deleter + undoer + binder + a current→blocked transition) — mechanism-pinned, thin in-tree. Arm (a) needs only kill×exit — two designed callers, no race beyond the one the corrective claims to have closed. **(d)** The wider record-leak arm needs no clobber at all: a `kill` landing while T is `Inactive`+`dying` but not yet reaped (between T's `block_current` and the next scheduled thread's `clear_last_switched_out`) deletes T cleanly — gates pass — and the pending record is stranded anyway (reaper never sees `ready`), taking the recorded VSpace destroy with it. `delete_thread` holds no pending-exit awareness — grep-clean. Observability: mechanism-pinned at source level; the interleavings need ≥2 CPUs (concurrent deleter while T is current) — TCG single-CPU cannot express them, and the host reproducer models a single deleter. | `a-i2-corr` (or the corrective owner): make the undo restore rather than force — capture `was_dying` at the mark (`let was_dying = entry.tcb.dying; entry.tcb.dying = true;`) and write `entry.tcb.dying = was_dying` on every fail-closed gate — a deleter only ever revokes its own mark. Second arm: `delete_thread` (or the erase path) must consume/release the idx's pending-exit record (`release_pending_exit` — matching `record_pending_exit`'s idx) so a kill on an unreaped exited thread cannot strand slot + VSpace-destroy; or the reaper gains a bounded drain for records whose thread no longer exists. The host reproducer grows a second-deleter arm: mark by D2, undo by D1, `ready`-predicate check → currently fails. |
| m-I1-1 | minor | `kernel/src/syscall/mod.rs:1427-1503` — `thread_idx_by_tid(frame.rsi)` resolves tid→idx BEFORE `with_tcb_object_mut` takes the CAP_SPACE hold; the `dying` check + `bind_thread` write run inside the hold on the pre-resolved idx | **The BIND_THREAD resolution is outside the hold the lane claims makes check+write atomic.** Between `thread_idx_by_tid` and the CAP_SPACE section, the resolved idx can erase and recycle: the in-hold `dying` check then reads the NEW occupant's flag — a live fresh thread → `bind_thread` binds the probe object to an innocent thread (stored binding = recycled idx). Consequence is bounded and self-correcting: probes never call `tcb_delete`, so no wrong-victim kill; the stray binding yields a transient false-live verdict and one priority-128 write on the innocent (the A-I1-4 write class on an uninvolved thread), and the next sweep re-resolution by fresh tid heals it. But the claimed invariant — "the check and the write are atomic against mark→capture→clear" — holds for the flag, not for the resolution the flag describes: the thread the check inspected and the object the write bound can be different. | corrective owner: re-resolve inside the hold (read `t.tid` for the idx under the nested THREADS lock and refuse on `tid != frame.rsi` — a one-field consistency check closes the recycle seam), or document the resolution-before-hold seam as sanctioned. |
| m-I1-2 | minor | `init/src/loader.rs:743` (`agent_staged_pages`: `let end_page = (phdr.p_vaddr + phdr.p_memsz + 0xFFF) & !0xFFF;` — unchecked adds feeding `pages += (end_page - start_page) / 4096`) | **A second unchecked PT_LOAD arithmetic path the validator never touches.** `agent_staged_pages` pre-counts the agent frame-band demand with raw `p_vaddr + p_memsz + 0xFFF`: a wrapping sum yields `end_page` small → `(end_page - start_page)` underflows → `pages` explodes (over-refusal — the demand check refuses a sane image) or lands `end_page` between → understated count → the band arm proceeds under-provisioned and the staging loop's claimed-region guard refuses downstream. Both directions are fail-closed (no OOB, no silently-wrong load — every fault becomes a refused spawn), but the site is exactly the class the corrective's own letter outlaws — unchecked phdr arithmetic in a PT_LOAD path — left standing one function family over. | corrective owner: same `checked_add` chain as the two validated sites; or document why the agent path is exempt (agent images are initsfs-trusted — still worth the four-line uniformity). |
| n-I1-1 | note | `init/src/loader.rs:2788` (`let file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr);` inside the staging copy) | **The staging copy keeps one unchecked add** — reachable only as `p_offset + (page_vaddr - p_vaddr)`; pages that actually copy satisfy `page_vaddr - p_vaddr < p_filesz` so `file_off_base < p_offset + p_filesz ≤ elf_data.len()` (the validator's own bound) and the sum cannot wrap within any reachable iteration — the stage-span `stage_span.limit` gate bounds total iterations far below the wrap arithmetic. Unchecked-but-unreachable: the uniformity hole the axis names, filed at note class because the fault is provably out of reach, not because the site was checked. | corrective owner (optional): `checked_add` for uniformity — the validator's letter says "checked arithmetic" and the site contradicts it cosmetically. |
| n-I1-2 | note | `init/src/spawn_door.rs:522-527` (`tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT, pool.band_tid(band_index)) == u64::MAX` → `kill: stale-binding`); `kernel/src/sched/scheduler.rs:1806` (`thread_idx_by_tid` refuses `PLACEHOLDER_TID`); `spawn_pool.rs:272` (`band_tid` → `self.tids[index]` or 0) | **The `stale-binding` verdict covers three semantically different refuses** — stale recorded tid (dead band under a live cap: the designed case), a recorded tid whose thread is `dying`-not-erased (bind refuses on the dying check → same verdict, though the honest class is already-exited), and a never-bound band (record_tid ran or not — `band_tid` returns 0 = `PLACEHOLDER_TID` → `thread_idx_by_tid` refuses → same verdict on a mid-spawn kill). All three are typed, retry-legal, and the band still reaps — outcome correct, label coarse (the HELLO epoch probe at :612 shares the same fold — `tcb_bind_thread` fails for dying OR stale → reclaim). A distinct `spawn-in-flight`/`not-yet-bound` class would be more honest but adds an amendment-class code for a note-class gain. | contract/convention lane (optional): document the three-way fold in the stale-binding class, or split the label when the next amendment lands. |
| n-I1-3 | note | `registry/src/main.rs:155-160` (LOOKUP reply mint `rights: CapRights::WRITE`); kernel gates `SYS_SEND`/`SYS_CALL` need WRITE, `SYS_RECV` needs READ | **WRITE-only mint verified faithful — the ambient-WRITE surface is the sanctioned residual.** No in-tree caller does `ipc_receive` on a resolved EP (grep-clean across `user/`, `init/`, service domains): every resolver's need is SEND — pm door requests, spawn door ops, the probe binds never touch EPs. GET_EVENT is a notification-object right, unreachable through this mint. Residual by design: LOOKUP+WRITE still hands every resolver ambient send-authority on every registered EP — a spawned program can fire `kill`/spawn/status ops at the doors its class-gate admits (the caller-class gate at :671-676 is the real fence, not the mint). A-I1-5's theft arm (READ on the receive queue) is closed; the WRITE arm was always the door's intended surface. | none — recorded residual (matches the corrective's own "resolver need = SEND" line). |
| n-I1-4 | note | `kernel/tests/r01a-host/src/r_i_audit1.rs:248-352` (the re-aimed reproducer) | **The host reproducer proves the fix in a single-deleter model only.** The fixture models capture-all→sweep→no-stale-resolution plus the stale-identity verdict — exactly the single-deleter choreography — and asserts it honestly. It cannot express M-I1-1's arms (a concurrent deleter's undo, a kill inside the unreaped window): the model has no second deleter and no `ready`-predicate. Named so the corrective lane's reproducer grows the missing actor rather than reading the current fixture as total coverage. | corrective owner: reproducer gains a deleter-B arm (mark→undo→ready check; erase-on-exited→record-stranded check). |

## Dispositions (recorded, not findings)

- **The single-deleter choreography is airtight — VERIFIED.** Mark at
  `delete_thread` T2 → `remove_thread_from_ipc_queues` → capture-ALL-ids
  under CAP_SPACE (`tcb_objects_bound_to_thread`, `[u64; MAX_REGISTRY_TCBS]`
  filled with `(i+1) as u64` per `space.tcbs[i]` — 1-based slot ids, the
  sweep's identity-scoped clear keys on them) → per-object gates →
  `*thread = None` erase → post-erase `unbind_all_tcb_objects_bound_to`
  (`bound_thread_idx == thread_idx` check per object — a re-bound object
  is not touched). A bind ordered before the capture is swept; ordered
  after, the in-hold `dying` check refuses; post-erase the entry is `None`
  → refused. For ONE deleter the claimed ordering holds — M-I1-1 is the
  multi-deleter defeat, not a flaw in the serialized path.
- **Lock-discipline claim verified.** `with_tcb_mut` inside
  `with_tcb_object_mut`'s CAP_SPACE hold nests THREADS under CAP_SPACE —
  the first such pair; the law bans CAP_SPACE under THREADS/CORE_QUEUES
  (the inverse). `tcb_objects_bound_to_thread` takes CAP_SPACE with no
  scheduler locks — consistent with the IPC-purge discipline above it.
- **`SYS_TCB_BIND_CURRENT` needs no dying check** — it binds the caller's
  own idx; a running caller marked `dying` by a concurrent deleter is the
  M-I1-1 undo class, not a separate hole.
- **tid monotonicity verified** — `NEXT_TID.fetch_add` (`tcb.rs:432`):
  tids are never reused, so the recorded-tid probe-bind can only resolve
  the original victim or no one; the "innocent bound via recycled tid"
  case is unreachable by construction. `thread_idx_by_tid` refuses
  `PLACEHOLDER_TID` → the never-bound band arm folds into `stale-binding`
  (n-I1-2).
- **Band caps can't stale-resolve a kill**: nothing ever rebinds a band
  TCB (bound at `SYS_TCB_CREATE`); a dead band's cap is swept by the
  ALL-ids clear → `tcb_delete` resolves `bound_tcb_thread_idx` → `None` →
  "cap no longer resolves" → the typed `kill-failed`, never a wrong
  victim. The stale-identity check is the belt; the sweep is the suspenders.
- **`probe_tcb_armed=false` arm is the designed bypass** — the stale check
  is skipped by construction when the door's scratch TCB never minted
  (HELLO's epoch probe reclaims it); the pre-fix path stands there and
  the lane records that arm verbatim. Post-fix the stale state that would
  need it is unreachable anyway (the sweep runs unconditionally).
- **Sibling-deleter source named**: `process_exit_shared_sibling_gate`
  (`space.rs:9290-9304`) also calls `delete_thread` (on threads sharing
  the exiting CSpace/VSpace) — a second designed deleter; its gate-fail
  undoes carry the same M-I1-1 clobber on a marked sibling.
- **`elf_load_pages`' `None` → the typed `malformed`/`Invalid program
  header offset` → `SPAWN_ERR_SPAWN_FAILED`** — refusal lattice intact,
  no silent arm added.

## Axis-by-axis verdicts

1. **Ordering proof under adversarial timing — FINDINGS-FILED (M-I1-1,
   m-I1-1).** The serialized mark→capture→gates→erase→sweep ordering is
   sound — a bind before capture is swept, after capture the in-hold
   `dying` check refuses, post-erase `None` refuses. Two seams defeat the
   claim under the audit's own adversarial grammar: the unconditional
   `dying = false` undo makes the mark non-monotonic across deleters
   (M-I1-1: kill×exit strands a permanent corpse — reaper `ready` never
   fires — plus a stranded pending record + recorded VSpace; ×8 → exit
   machinery exhausted; a third-actor choreography reopens a
   post-capture/pre-erase bind window), and the tid→idx resolution sits
   outside the hold the atomicity claim rests on (m-I1-1: check reads one
   occupant's flag, write binds a recycled idx's new occupant).
2. **Stale-identity refusal completeness — SOUND with n-I1-2.** `op_kill`
   binds the probe to the band's RECORDED tid (`band_tid`) — never an
   innocent (monotonic tids). Never-bound band → `PLACEHOLDER_TID` refusal
   → typed `stale-binding` (kill still works or refuses typed; retry-legal).
   Stale cap on a dead band → `bound_tcb_thread_idx` resolves `None` →
   `kill-failed` typed, never a wrong victim — the delete resolves the
   object's OWN stored binding, which the sweep cleared. The check ordering
   is correct (already-exited → band gate → dead-probe → stale-check →
   delete). The verdict folds three refuses into one label (n-I1-2,
   the HELLO epoch probe sharing the same fold).
   `SPAWN_ERR_STALE_BINDING=16` sits inside the door-typed alphabet
   (`SPAWN_ERR_CODES_V2` contiguous 11..=16) — see axis 5.
3. **Phdr validator totality — FINDINGS-FILED (m-I1-2, n-I1-1).** All
   three listed arithmetic classes are checked at BOTH anchors
   (`elf_load_pages` :1550ff and the staging loop :2746-2767):
   `filesz ≤ memsz`, `offset + filesz ≤ member_len` (checked_add),
   `vaddr + memsz + 0xFFF` (double checked_add). Zero-fill covers EVERY
   staged page — `write_bytes(SCRATCH, 0, 4096)` runs per-page before the
   bounded copy, so file pages, alignment padding, and BSS pages all
   start zeroed; the 4 stack pages and the DDENV page zero through the
   same idiom (the Ddenv struct write lands at SCRATCH+0, tail stays
   zero). ~20 KB residual dead — A-I1-3 closed. Two unchecked sites
   remain: `agent_staged_pages`' demand count (m-I1-2 — a real second
   unchecked arithmetic path, fail-closed consequence) and `file_off_base`
   (n-I1-1 — unreachable-to-wrap, uniformity hole).
4. **WRITE-only LOOKUP mint fidelity — SOUND with n-I1-3.** The mint is
   `rights: CapRights::WRITE` at :155-160 with the
   granted-rights-as-registration-field comment; no `CapRights::ALL`
   survives in the LOOKUP reply. No legitimate caller needed READ/GET_EVENT
   — pm door clients send, spawn_door's own resolution is send-side, no
   in-tree `ipc_receive` on a resolved EP. The residual ambient-WRITE
   surface is the sanctioned door model (n-I1-3).
5. **Amendment correctness — SOUND.** `SPAWN_ERR_STALE_BINDING: u64 = 16`
   adjoined contiguously, `SPAWN_ERR_CODES_V2` `[u64; 5] → [u64; 6]` (the
   contiguous door-typed alphabet — inside the band, not outside); the
   freeze doc §13 records the row verbatim (`a-i1-corr (A-I1-1)` row:
   code 16 adjoined + V2 5→6, `§8 additive contract-internal wire`); the
   manifest regenerated (`tools/check-abi-freeze.sh` PASS — byte-identical).
   A new code is the right shape: `stale-binding` is a distinct verdict
   class — bind-refused is neither band-dead nor delete-refused, and an
   additive tail code preserves the wire for old clients.
6. **Pins/suite honesty — SOUND with n-I1-4.** `r_i1_corr` pins assert
   shapes and behavior, not prose: needle counts on the validator arms,
   ordering anchors (capture before erase, stale-check before delete),
   verbatim refusal strings, the 1-based `(i+1)` capture idiom, the
   ALL-gone WRITE-mint assertion. The re-aimed `r_i_audit1` reproducer
   proves the fix in the single-deleter model (capture-all → sweep →
   no stale resolution; recorded-tid verdict) — honest, but it cannot
   express M-I1-1's second-deleter arms (n-I1-4). `u_corr2`/`track_u8`
   alphabet pins updated 5→6 contiguous. This lane's suite: **3068
   passed / 0 failed / 19 ignored + 19 doctests** (baseline ≥3034 — the
   corr lane's count; +34 from lanes landed since); freeze guard PASS.

## Evidence reproduction

| claimed artifact | grep | result |
|---|---|---|
| capture-ALL-ids shape | `kernel/src/cap/space.rs` | `tcb_objects_bound_to_thread` :7691-7709 fills `out[count] = (i+1) as u64` under CAP_SPACE, no scheduler locks; `MAX_REGISTRY_TCBS` pub(crate) :204 ✓ |
| post-erase identity-scoped sweep | same | `unbind_all_tcb_objects_bound_to` :7734-7739 → `unbind_tcb_object_if_bound_to` per id; `*thread = None` :3556 precedes it ✓ |
| dying refusal inside the hold | `kernel/src/syscall/mod.rs` | BIND_THREAD :1427+: resolution outside; `with_tcb_mut(target_idx, \|tcb\| tcb.dying)` → `Some(false)` required inside `with_tcb_object_mut` ✓ (m-I1-1 seam named) |
| unconditional undo ×3 | `kernel/src/sched/scheduler.rs` | `entry.tcb.dying = false` at :3486/:3496/:3506, no `was_dying` capture — the M-I1-1 defect anchors ✓ |
| mark vs undo ordering | `kernel/src/syscall/mod.rs` | `dying = true` :1271 → `block_current` :1273 — the kill×exit window ✓ |
| reaper `ready` + record leak | `kernel/src/sched/scheduler.rs` | `dying && Inactive` :3982; `release_pending_exit` call sites: only `:1264` (exit-failure path) — `delete_thread` never releases ✓ |
| stale-identity check verbatim | `init/src/spawn_door.rs` | `tcb_bind_thread(PROBE, band_tid) == u64::MAX` → `kill: stale-binding` + `SPAWN_ERR_STALE_BINDING` :522-527, ordered after already-exited/band gates and before `tcb_delete` :532 ✓ |
| phdr validator ×2 anchors | `init/src/loader.rs` | `p_filesz > p_memsz`, `p_offset.checked_add(p_filesz)`, `p_vaddr.checked_add(memsz).checked_add(0xFFF)` at :1550ff and :2746-2767; byte copy double-bounded :2792-2797 ✓ |
| unchecked survivors | `init/src/loader.rs` | `file_off_base` add :2788; `agent_staged_pages` `(p_vaddr + p_memsz + 0xFFF)` :743 ✓ (m-I1-2/n-I1-1) |
| zero-fill arms | `init/src/loader.rs` | `write_bytes(SCRATCH,0,4096)` per staged page :2787, stack loop :2830ff, DDENV :2979 before the `Ddenv` write ✓ |
| WRITE-only mint | `registry/src/main.rs` | `rights: CapRights::WRITE` :155-160, no `ALL` in the LOOKUP reply ✓ |
| amendment verbatim | `docs/ring0/ABI-FREEZE-1.0.md` + manifest | §13 `a-i1-corr (A-I1-1)` row; `SPAWN_ERR_STALE_BINDING: u64 = 16`, `[u64; 6]` in `conformance/abi-freeze-1.0.manifest.txt`; guard PASS exit 0 ✓ |
| suite lineage | this lane's run | 3068/0/19 + 19 doctests — ≥3034 (a-i1-corr) ✓ |

## Refusal-path audit

- `SYS_TCB_BIND_THREAD`: erased/gone target → `Err` inside the hold;
  dying → `Err("target thread is dying or gone")` inside the hold; no
  silent bind path (m-I1-1 names the resolution seam, not a bypass).
- `SYS_TCB_DELETE`: `lookup_typed_cptr(WRITE)` → `bound_tcb_thread_idx`
  → `None` → `"cap no longer resolves"` typed — a stale cap can only
  refuse, never kill.
- `op_kill` lattice verbatim: sweep → `no-such-pid` → `already-exited`
  → `not-spawned` → `is_used` → dead-probe → `stale-binding` →
  `tcb_delete` → `kill-failed` — every refusal typed, ordering
  already-exited < stale-check < delete verified at :484-540.
- `SYS_PROCESS_EXIT`: sibling gate, table-full, cspace-destroy refusals
  all typed `u64::MAX` with the pending record released on the destroy
  failure (:1264) — the arm the kill-side never got (M-I1-1).
- Phdr malformed → `malformed`-typed / `Invalid program header offset` →
  `SPAWN_ERR_SPAWN_FAILED`; never a staged OOB page.

## Suite honesty

- r01a-host: **3068 lib + 19 doctests, 0 failed** this lane (pre-pins run
  at the merge head; the corr lane's 3034 floor held, +34 from parallel
  lanes landed since — 42-rev phase-42 docs family on the same branch).
- `tools/check-abi-freeze.sh`: **PASS (exit 0)** — manifest byte-identical,
  the §13 amendment row recorded verbatim.
- `cargo check` gates: the corr lane's six green crates verified standing
  (kernel ±iommu-program, shared, init, libveridian, registry, vmm_smoke;
  `pi-inheritance` fails at base identically — pre-existing, recorded).
- This lane adds `r_i_rev1` pins — expected 3068+N post-lane. Review lane:
  host-side evidence only (no new TCG legs — the M-I1-1 interleavings need
  ≥2 CPUs and are mechanism-pinned at source, same observability class as
  the audit's own A-I1-1 chain pin).
- The `r_i_audit1` re-aimed reproducer is single-deleter-honest (n-I1-4):
  it proves capture-all→sweep→no-stale + the verdict; it does not model
  the undo clobber or the unreaped-window kill.

## Diff hygiene

- Review lane — zero functional edits to reviewed code; diffs are this
  report, the `r_i_rev1` pin file + `lib.rs` registration, one appended
  `## U-ledger` row, and the sidecar.
- Never touched: reviewed lanes' code, `docs/ring0/`, the manifest, the
  parallel lanes (G13 `user/ask/`, U14 `shell/`, audit-shell-1
  report-only); no `cargo fmt --all`.
- One prompt-vs-tree drift recorded: the prompt names
  `kernel/src/cap/tcb.rs` for the BIND_THREAD refusal — the file does not
  exist; the refusal landed in `kernel/src/syscall/mod.rs` (`TcbObject`
  lives in `cap/space.rs`). Axis evidence evaluated at the real sites.

## Exit recommendation

1. **M-I1-1** → the corrective owner (call it `a-i2-corr`): two
   independent arms, both required — (i) the `dying` undo becomes
   restore-was: `let was_dying = entry.tcb.dying;` captured at the mark,
   `entry.tcb.dying = was_dying` on every fail-closed gate (:3486/:3496/
   :3506) — a deleter revokes only its own mark, so the exit path's mark
   survives a failed kill and `ready` still fires; (ii) the erase path
   releases the idx's pending-exit record (`release_pending_exit` on the
   erase/delete path, or a reaper drain for records whose thread is gone)
   so a kill inside the unreaped window cannot strand slot + VSpace —
   the second arm is needed even with (i): the unreaped-window delete
   succeeds cleanly and strands the record today regardless of the undo.
   The host reproducer grows the second-deleter arm (n-I1-4).
2. **m-I1-1** → same corrective: re-verify `t.tid == frame.rsi` inside
   the hold (the nested THREADS read is already taken for `dying` — one
   more field), or sanction the resolution-before-hold seam in-file.
3. **m-I1-2** → same corrective or the loader lane: `checked_add` chain
   on `agent_staged_pages`' end-page arithmetic to match the validated
   sites; n-I1-1's `file_off_base` is the same one-line uniformity.
4. **n-I1-2** → contract/convention lane: document the three-way
   `stale-binding` fold (stale tid / dying-not-erased / never-bound) or
   split labels at the next amendment.
5. Verdict stays **REVISE** on M-I1-1 alone (permanent corpse + stranded
   record/VSpace + exit-machinery exhaustion is the named major class —
   the corrective's central ordering claim defeated by its own undo);
   everything else is dispositionable in the same corrective sweep.
   REVISE stands until a corrective lane closes every major.
