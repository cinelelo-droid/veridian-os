# REVIEW-IPC-FASE5 — hostile independent review of lane `ipc-fase5-absolute-deadline`

Date: 2026-10-01. Branch `rev/ipc-fase5` at the PR head `2769cf23d`
(`feat/ipc-fase5` → `wave1/integration`, PR #161; merge-base
`eca571290` — the wave1 fuse `8bee11adc` is already on the head).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on the
lane's own files. Every committed claim re-derived first-hand at the
review head.

Lane under review: `feat/ipc-fase5` — IPC Fase 5 (TIMEOUT COM
SEMÂNTICA HONESTA): `R15` redefined clean from a relative per-arm µs
budget to an **absolute instant** on the scheduler's published
monotonic clock `TelemetryData.sched_now_us` (the BSP `local_ticks`
face, published by `publish_sched_now_us` adjoined to the single
`local_ticks` mutation under `cpu == 0`, RO-mapped to every spawned
domain at `0x7FFF_FF00_0000`, idle-BSP 1 ms heartbeat
`IDLE_CLOCK_HEARTBEAT_US`); `0` = block-forever unchanged;
`deadline ≤ sched_now_us` at arm time resolves immediately as
`SYS_ERR_IPC_TIMEOUT` (`u64::MAX-1`, unchanged) via the
`IPC_TIMEOUT_LAPSED` leg of `arm_ipc_timeout`; `timer_rearm::
deadline_remaining` converts `deadline − now` and arms the
TimerEvent in the owning core's `local_ticks` domain; a `SYS_CALL`'s
single R15 binds the whole call (the reply wait re-arms the same
instant); `SYS_NBSEND`/`SYS_NBRECV` never consult R15; `SYS_WAIT`
refuses `r15 != 0` loudly; `libveridian::syscalls::
{sched_now_us, ipc_deadline_after}` derive instants at call sites;
model `kernel/tests/ipc-model` extended (`Model.now` +
`Action::Tick`, `Wait.deadline`, `deadline_domain`, `Event::BindLapsed`,
I10/I11, `directed_retry_loop_skew_absolute_bounds_span`, loom/kani
twins). ADR `docs/adr/IPC-FASE5.md`; decision doc
`docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md`; lane doc
`docs/tracku/IPC_FASE5.md`; pin `kernel/tests/r01a-host/src/
r_ipc_fase5.rs`; sidecar `kernel/logs/solo-integration/
ipc-fase5.cmd.txt`.

Verdict: **REVISE** — `1c/1M/0m/2n` (1 critical / 1 major / 0 minor /
2 notes). The mechanism core re-derives sound — the clock publish is
adjoined to the single `local_ticks` mutation under the same `q`
hold (monotonic by construction), the `deadline_remaining` partition
is honest including the `d == now → lapsed` boundary, the `0`
forever-sentinel short-circuits before the arm, the error class is
the unchanged `SYS_ERR_IPC_TIMEOUT`, every surviving `inout("r15")`
in the tree is `0u64` or a call-site-derived instant, the NB doors
never read `frame.r15`, and the model/loom/kani surface is complete
and faithful. What the lane shipped wrong is the one number the
whole userland half depends on — the published-clock *address*: every
reader, every doc, and the lane's own pin carry `0x7FFF_FF00_0056`,
but `sched_now_us` sits at byte 72 (`0x48`) of the 80-byte
`TelemetryData` — userland derives deadlines from frame-tail garbage,
so every bounded wait lapses instantly (or, on garbage ≥ now, never).
And the LAPSED bail — the advertised `deadline ≤ now → TIMEOUT` path —
returns the right error but leaves `tcb.state = BlockedOn*` stamped on
a thread that never parked: the caller is silently descheduled on its
next yield.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC5-REV-1 | critical | `libveridian/src/syscalls.rs:97-104` (reader + `ipc_deadline_after` :112), `ipc_copyout/src/main.rs:95-99`, `ipc_timeout/src/main.rs:38-42`, `shared/src/syscall_abi.rs:1472-1493` (`TelemetryData` field order), `docs/adr/IPC-FASE5.md:71`, `docs/tracku/IPC_FASE5.md:14`, `docs/ring0/decisions/A-IPC5-1-ABSOLUTE-DEADLINE.md:41`, `conformance/abi-freeze-1.0.manifest.txt:1728`, `kernel/tests/r01a-host/src/r_ipc_fase5.rs` (`anchors_telemetry_page_and_reader`), `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md:259` | The userland clock-read literal `0x7FFF_FF00_0056` is wrong. `TelemetryData` is `repr(C)`, all-`AtomicU64`: `context_switches`@0, `syscall_count`@8, `page_faults`@16, `cpu_ticks`@24, `context_switches_cores[4]`@32..64, `online_cpus`@64, **`sched_now_us`@72 (`0x48`)**, size 80 (verified by `core::mem::offset_of!` against the real struct). `0x..._0056` = byte **86** — unaligned *and* past the struct tail into the never-written frame remainder (`init_telemetry_page` writes exactly the 80-byte struct; PMM `allocate` does not zero frames). The docs' own "offset 56" claim is *also* wrong — byte 56 lands inside `context_switches_cores[3]`. Consequence chain, re-derived: `sched_now_us()` returns stale tail bytes (0 in the tested shape) → `ipc_deadline_after(budget)` = `garbage + budget` ≈ `budget` → **the relative budget the redefinition exists to eliminate leaks back onto the wire** → kernel compares `budget ≪ now` → `deadline_remaining` → LAPSED → every bounded IPC call from migrated userland returns `SYS_ERR_IPC_TIMEOUT` instantly (and compounds with F-IPC5-REV-2's strand); for a garbage tail ≥ now it silently becomes a never-firing wait instead. The lane's own pin `anchors_telemetry_page_and_reader` asserts `0x7FFF_FF00_0056u64` verbatim — it pins the wrong literal's *presence*, not the correct offset. And the contract (§3.6 item 2, R15 row) names the field "RO on the n page" but never the numeric address — no anchor existed anywhere to catch the drift as it propagated through three code sites and four doc surfaces. | Fix the read to `0x7FFF_FF00_0048` (byte 72) in `libveridian::syscalls::sched_now_us` and both shim copies; re-aim ADR/decision/lane-doc/manifest "offset 56" → 72/`0x48`; name the numeric address + offset in the ABI contract (the only durable guard); re-aim the lane pin's anchor to the corrected literal. Expected-red pin `defect_c_ipc5_rev1_published_clock_address_must_be_0x48`. |
| F-IPC5-REV-2 | major | `kernel/src/ipc/endpoint.rs:1266` (`ep.send` stamps `BlockedOnSend` + `push_send`), `kernel/src/ipc/endpoint.rs:1296` (`ep.receive` stamps `BlockedOnReceive` + `push_recv`; `prepare_waiter` :104-118 sets `blocked_on`), `kernel/src/syscall/mod.rs` arm sites (:901/:1216/:4923/:5028/:5185/:5231/:5294/:5341/:5382/:5403/:5749/:6032 — `if !arm_ipc_timeout_from_frame { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; }`), `kernel/src/sched/scheduler.rs:2789` (LAPSED leg), `:2900` `take_ipc_timeout` (flag/link consume; `remove_thread_from_ipc_queues` :2934), `reschedule_current_inner` :2011 (`state == Running` re-enqueue gate), `mod.rs:5021-5027` (`reply_thread`/`pi_note_reply_wait` before arm) | The LAPSED arm bail never reverts the parked-state stamp the door op already wrote. Order, re-derived: `ep.send`/`ep.receive`'s `Blocked` outcome stamps `entry.tcb.state = BlockedOn{Send,Receive}` + queue-links + `blocked_on` *before* `arm_ipc_timeout_from_frame` runs — then a lapsed deadline (`deadline_remaining → None`) makes the arm mark `ipc_timed_out`, log `IPC_TIMEOUT_LAPSED`, and `return false`; the bail consumes the mark and `remove_thread_from_ipc_queues` purges the queue links + `blocked_on` — but **nobody restores `state`**, and `block_current` is skipped. The thread returns `SYS_ERR_IPC_TIMEOUT` to userland with `tcb.state = BlockedOn*`; at the next `reschedule_current_inner` the `state == ThreadState::Running` gate refuses re-enqueue → the caller is silently dropped from the scheduler with no waiter record to ever wake it — **permanently descheduled on its next yield**, a silent thread death on the feature's advertised path. Same shape pre-existed on the queue-full `REFUSED` bail (reachable only under timer-backlog pressure); Fase 5 promotes it to a first-class per-call path — every `deadline ≤ now` call on SEND/RECV/REPLY_RECV/CALL's send-blocked leg strands its caller. Sub-residue, same leg class: the delivered CALL's reply-wait arm stamps `reply_thread` + `pi_donated_to` before the arm — the consume clears `reply_thread` but not the donation edge (feature `pi-inheritance`, non-default). Correctly *not* a defect: the link→arm→consume window's racing delivery — a cross-CPU send can pop+commit to the stamped waiter mid-window (`state`+generation revalidation passes legitimately), `unblock_thread` sets `Ready`, `block_current_inner` then refuses to park a `Ready` thread, and the timeout consume discards `pending_ipc` — the designed "deadline wins a racing delivery" disposition, identical to the fired-timer path. | The lapsed-bail consume must revert the caller's `tcb.state` to `Running` (the single honest point is `take_ipc_timeout` — it runs only on the caller's own running frame, where the write is a no-op on the genuinely-fired path) — or stamp `BlockedOn*` only inside `block_current` so an unarmed leg never carries the mark; under `pi-inheritance`, release the `pi_donated_to` edge on the same consume. Expected-red pin `defect_m_ipc5_rev2_lapsed_bail_must_revert_parked_state`. |
| F-IPC5-REV-3 | note | `kernel/tests/r01a-host/src/r_rev_w1_dma_unmap_tcg.rs:241`, `r_rev_w1_linux_guest_kvm.rs:240`, `r_rev_w3_linux_guest_r2.rs:434` | The sidecar's claim re-derived true: all three sibling review pins shell `Command::new("git")` → `git diff <sha>..<sha>` over hardcoded lane-range SHAs. The objects exist in this full clone (verified — each rev range resolves), so they pass locally; CI checkouts lack the lane objects → the documented red class is accurate, not a real failure. Still worth flagging: the property they guard (merge-union fidelity / uncontested-cell survival) is pinnable from tree content — `read_anchor` on the admitted files — without ever needing git objects; the SHA pin is the fragile encoding, not the only one available. | Re-encode the merge-fidelity assertions against tree content (the union-faithful hunks are already committed bytes) so the pins survive object-less checkouts. Expected-red pin `defect_n_ipc5_rev3_sibling_pins_must_not_shell_git_diff`. |
| F-IPC5-REV-4 | note | `docs/tracku/IPC_FASE5.md` ("11 testes"), TRACK-U row `ipc-fase5-absolute-deadline` ("11 tests"), `kernel/tests/r01a-host/src/r_ipc_fase5.rs` | The pin file carries **13** `#[test]`s (2 functional + 10 anchor legs + bookkeeping) — both doc surfaces say 11. Same drift class as F-IPC4-REV-5 (14 vs 21 there). | Re-aim both cells to 13. Expected-red pin `defect_n_ipc5_rev4_lane_test_count_drift`. |

## Axis dispositions (verified, not findings)

1. **The clock source is honest and single-base.** `q.local_ticks`
   mutates at exactly one site (`timer_tick`, scheduler.rs:2279) and
   `publish_sched_now_us(q.local_ticks)` is adjoined under `cpu == 0`
   inside the same `q` hold — the published face can never trail a
   committed tick on BSP; `Release` store / `Acquire` load pairing is
   correct. `arm_ipc_timeout` reads `sched_now_us()` (the BSP face)
   and converts `deadline − now` via `deadline_remaining`, then arms
   `local_ticks + remaining` in the *owning* core's domain — the
   rate-equal axiom the ADR names (per-core faces advance at the same
   LAPIC rate; no per-core publish needed). `sched_now_us()` returning
   0 before telemetry init is unreachable: `init_telemetry_page`
   (main.rs:1570) runs before the first domain spawn (:1756). The 1 ms
   `IDLE_CLOCK_HEARTBEAT_US` rearm arms only on `delay == 0 &&
   cpu == 0` — the idle-BSP publish path is real.
2. **The RO-publish mechanism is real.** `init_telemetry_page` +
   `loader::TELEMETRY_USER_VA` map `PRESENT | USER | NO_EXECUTE` (no
   WRITABLE) — userland reads through a genuinely read-only page; the
   kernel writes via the direct map. The defect is the *offset*, not
   the mechanism (F-IPC5-REV-1).
3. **Semantics re-derived clean.** `frame.r15 == 0` short-circuits
   before the arm (`arm_ipc_timeout_from_frame`, mod.rs:76-78) — the
   forever sentinel is unchanged and never touches the timer path.
   `deadline_remaining` partitions honestly at the boundary:
   `d ≤ now → None → LAPSED` (immediate `SYS_ERR_IPC_TIMEOUT` on the
   same syscall — no queue, no TimerEvent), `d > now →
   Some(d − now)`; verified functionally against the real mounted
   `timer_rearm.rs`. The error class is the unchanged
   `SYS_ERR_IPC_TIMEOUT = u64::MAX-1` on both twins — no second
   timeout class leaked in (no `SYS_ERR_IPC_LAPSED`/`*_LAPSED` const
   exists anywhere). Saturating arithmetic is honest on both
   derivation points (`saturating_sub` → lapsed, `saturating_add` →
   never-fires — semantically consistent for an unrepresentable
   instant); the ~584k-year representable ceiling of u64 µs is
   unnamed in the ADR/contract — absorbed as a nit inline, not filed.
4. **Clean redefinition verified — no relative residue.** Zero
   `timeout_us` in `kernel/src` (the arm signature is `deadline_us`);
   zero `now + r15`/`local_ticks + frame.r15` arithmetic anywhere —
   the arm converts `deadline_us − now_us` and adds `remaining` to the
   local domain only. Tree-wide `inout("r15")` sweep (beyond the
   lane's own 9-file pin — including `bootcheck/src/payload_{registry,
   echo,console,shmem,shell}.rs`, `roottask{,_exit}`,
   `provider_svc`): every surviving site is `0u64` or a
   `ipc_deadline_after`/`deadline_after`/`sched_now_us().saturating_add`
   derivation — zero raw budgets. `out("r15")` sites are register
   clobbers, not ABI inputs.
5. **`ipc_deadline_after` derives at the call site; retries
   re-derive.** `userland_rt::call_deadline_us` (:337/:407),
   `bootcheck::reg_lookup_call` (:1408), `pm/spawn_door`,
   `init/pm_delegation`, `vfs_server`, `virtio-blk-driver` all take a
   budget and derive `sched_now_us() + budget` inside the syscall
   stub — a retry loop issues a fresh derivation per attempt (the
   motivating skew fix). `SYS_CALL`'s single R15 binds the whole
   call: the reply-wait arm re-reads the same `frame.r15` — the
   instant carries verbatim, matching the model's
   `reply_wait_shares_caller_instant` directed pin.
6. **NB doors and WAIT verified by reading the arms.** The
   `SYS_NBSEND` (:1339+) and `SYS_NBRECV` (:1563+) arms contain zero
   `frame.r15`; `SYS_WAIT` refuses `r15 != 0` loudly (serial +
   `u64::MAX`, :3773-3779) instead of silently ignoring it; the arch
   fastpath diverts `r15 != 0` to the slowpath on both legs
   (syscall.rs:423, :678) with a comment that honestly names why
   (no TimerEvent / no `ipc_timed_out` check on that path).
7. **Waiter instants uniform.** `entry.tcb.ipc_deadline = deadline`
   stores the local-domain armed instant (`local_ticks + remaining`)
   — the field's domain semantics are unchanged from the relative
   era (`local_ticks + timeout`); `timer_event_live`'s
   `(deadline, wait_seq)` identity consult is consistent; the
   deadline consume clears `ipc_deadline = 0` on commit/timeout.
   No stored-wire-instant survives anywhere.
8. **Model + loom + kani surface is complete and faithful.**
   `Model.now`, `Action::Tick`, `Wait.deadline`, `deadline_domain`
   (`{None, 0, now, now+1, MAX}` — the lapsed class is
   `d ≤ now` *inclusive* of the boundary, matching
   `deadline_remaining`'s `remaining == 0 → None`), `Event::BindLapsed`,
   `TimerFire` gates `d <= self.now` at every site (:916/:1240/:1846/
   :2085), I10 (fire only at-or-after) + I11 (lapsed never parks/
   armed) invariants, directed legs
   `lapsed_at_bind`/`timer_fires_only_at_or_after_deadline`/
   `reply_wait_shares_caller_instant`/`retry_loop_skew_absolute_
   bounds_span`/`wait_door_refuses_deadline`; the loom twin
   `loom_timeout_fires_only_at_or_after_deadline` races the clock
   adversary through `now < d / == d / > d`; the kani gate carries
   the `deadline ≤ now` term. The model's `BindLapsed` keeps
   `w.linked` until the owner's `Consume` — faithful to the
   consume-side `remove_thread_from_ipc_queues` unlink. (The model
   carries no `tcb.state`-vs-run divergence — the class F-IPC5-REV-2
   lives in is outside the model's vocabulary.)
9. **ABI contract + freeze discipline present, minus the numeric
   address.** R15 register-map cell (:42), the `MAX-1` error row
   (:89 — unchanged value, re-worded to cover the at-arm lapse), §3.6
   item 2 (:259), and the Fase-5 recorded dispositions (:1048+) all
   land; the manifest §13 row rebakes with the `sched_now_us` field
   adjoin; `check-abi-freeze.sh` re-runs PASS. The contract's
   omission of the numeric clock address is folded into F-IPC5-REV-1's
   corrective scope (it is the propagation channel).
10. **Census/literals re-derived verbatim at the review head.**
    kernel/src **161_207** LoC / **248** files / `unsafe`+`fn`+`impl`
    census **641** / `asm!` **141** — the TRACK-U row + lib.rs
    `recount:kernel_loc` re-aims are honest; `cap/space.rs` reads
    16_650 vs the row's "16_563+" (the `+` suffix is honest). Only
    the test-count cells drift (F-IPC5-REV-4).
11. **The 3 CI-red sibling pins are SHA-dependent as claimed**
    (F-IPC5-REV-3) — `git diff` on hardcoded SHAs that resolve in a
    full clone and are absent in CI checkouts; red class accurately
    classified in the lane sidecar.

## Observations (non-findings)

- **`arm_ipc_timeout`'s `now` read races a BSP tick** — harmless: a
  just-advanced face only makes `remaining` smaller by ≤ a tick —
  the deadline class (`≤ now` lapsed / `> now` armed) is unchanged.
- **`ipc_deadline_after`'s `saturating_add` saturating at
  `u64::MAX`** produces a never-firing deadline — the honest
  disposition for an unrepresentable instant (the alternative,
  wrapping, would fire early). Named as a nit inline at disposition
  3; not filed.
- **Pre-init `sched_now_us() == 0` makes a hypothetical early arm
  read `deadline` as relative** — unreachable from userland (the
  page precedes every domain); kernel-internal IPC doors don't
  exist pre-userland either. Dead arm, not a finding.
- **The lane's `anchors_telemetry_page_and_reader` pin asserts the
  wrong literal** — folded into F-IPC5-REV-1 (the pin verifies the
  literal's *presence*; the correct-offset assertion is the defect
  pin's job).
- **The `pi_donated_to` edge on the CALL reply-wait LAPSED bail** is
  feature-gated (`pi-inheritance`, non-default) — folded into
  F-IPC5-REV-2's corrective scope, not a separate finding.
- **`SYS_REPLY` carries no arm** — the reply door never parks; the
  contract's R15 enumeration (SEND/RECV/CALL/REPLY_RECV) is
  complete.
- **Live corroboration of F-IPC5-REV-1**: CI `tcg-boot-smoke`
  (PR #161 job 110212115417, identical on this PR) times out 20
  minutes missing every post-bootcheck shell marker — the wire
  dies mid-bootcheck exactly where the first bounded IPC waits
  would run on the garbage clock read. A QEMU boot stalls the
  same way the defect pin asserts it must.

## Gates re-run (this review, verbatim)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  → this lane's own `rev_*` pins green; `defect_*_ipc5_rev*` red by
  exact count (see sidecar).
- `bash tools/check-abi-freeze.sh` → PASS at this head.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` →
  clean (warnings pre-existing).
- ipc-model `cargo test` / `RUSTFLAGS="--cfg loom" cargo test
  --features loom` → re-run at this head (model untouched —
  read-only); verbatim tails in the sidecar.

## Corrective addendum (corr-ipc-fase5)

Corrective lane `corr/ipc-fase5` (branched off this review's head
`c4d6aa792`, fused with `wave1/integration` at `a0363eefe`) closed
all four findings in kernel + userland + docs/pins -- zero edits to
`r_rev_ipc_fase5.rs`, zero edits to the findings above. Three defect
pins flip green; `defect_c_ipc5_rev1` flips on every leg but the
MANIFEST one, which stays expected-red by errata convention (named
verbatim below -- ledger bytes immutable, live surface corrected):

| id | status | closure |
|----|--------|---------|
| F-IPC5-REV-1 | CLOSED | `sched_now_us` is at byte offset 72 (`0x48`) of the 80-byte repr(C) `TelemetryData` -- verified by `offset_of!(TelemetryData, sched_now_us) == 72` on the mounted struct (all-AtomicU64: ctx@0, syscall@8, pf@16, ticks@24, cores[4]@32..64, online@64, now@72). Every live carrier re-aimed: `libveridian::syscalls::sched_now_us`, the `ipc_copyout`/`ipc_timeout` local shims, the ADR, the decision memo, the lane doc, the impl pin's pinned literal, the lib.rs decl comment, and the TRACK-U impl row all read `0x7FFF_FF00_0048`. The propagation channel is closed: the contract now names the numeric address in SS3.6 item 2 and the Fase-5 dispositions. **Residual, expected-red by errata convention**: the defect pin's MANIFEST leg stays red -- the committed sec.13 `ipc-fase5` amendment row's `offset 56` claim is ledger history and stays verbatim (committed amendment rows are immutable under the gate; the `corr-ipc-fase5` sec.13 errata row carries the corrected byte-72 surface). |
| F-IPC5-REV-2 | CLOSED | `take_ipc_timeout`'s timed-out consume now reverts the `BlockedOn{Send,Receive}` stamp the door op wrote before the arm gate -- gated to the parked-state residue (a truly-fired wait is already `Running` on its own frame) -- and releases the donation edge via `pi_release_donation(idx)` before `remove_thread_from_ipc_queues`, the mark-side purge's own release-before-purge order. The arm's self-false "no wait is ever linked" comment corrected -- a wait IS linked by then; the consume unlinks it and reverts the state. The never-parked caller is schedulable again at the next yield. ipc-model mirror leg not required: the model never stamps Blocked before the arm gate (lapsed bind keeps `Ready`, emits `BindLapsed`, links no armed wait) -- pinned by the corr pin so a model change re-opens the question. |
| F-IPC5-REV-3 | CLOSED | `r_rev_w1_dma_unmap_tcg`, `r_rev_w1_linux_guest_kvm`, and `r_rev_w3_linux_guest_r2` no longer shell `git diff <sha>` -- each re-pins the lane's recorded range file set verbatim on committed bytes (12/34/17 paths via `anchor_path` + the path-class assert) plus a production-tree sweep proving no lane-identifying marker ever reached kernel/src/shared/src/init/src/bootloader/src. Depth-1 CI checkouts pass. |
| F-IPC5-REV-4 | CLOSED | `docs/tracku/IPC_FASE5.md` re-aimed to "13 testes" and the TRACK-U impl row to "13 tests" -- the pin's real `#[test]` count is 13. |

Defect pins: `defect_m_ipc5_rev2`, `defect_n_ipc5_rev3`, and
`defect_n_ipc5_rev4` flip green with zero edits to
`r_rev_ipc_fase5.rs`; `defect_c_ipc5_rev1` stays red on exactly one
leg -- its MANIFEST assert (`flat` lacks `offset56`) -- because the
committed sec.13 `ipc-fase5` amendment row keeps its `offset 56` claim
verbatim (committed amendment rows are immutable under the gate;
the `corr-ipc-fase5` sec.13 record-class errata row carries the
corrected byte-72 surface instead). That leg is expected-red by
errata convention, verbatim per the w4-sharedframe-1gib-corr
precedent: ledger bytes immutable, live surface corrected. Corr
pins `kernel/tests/r01a-host/src/r_corr_ipc_fase5.rs` behaviorally
re-derive each fix; corr doc `docs/tracku/IPC_FASE5_CORR.md` carries
the per-finding closure table; gate tails in
`kernel/logs/solo-integration/corr-ipc-fase5.cmd.txt`.
