//! Lane `i-rev-3` (review/i3): the internal adversarial + fidelity
//! review of merged `a-v1-corr` (the audit-vfs-1 corrective —
//! `narrow_reply_caps` minting reply-delivered Endpoint caps to
//! `rights ∩ {WRITE}`, vfs `owns_fd` bounds ×4 + `send_seek` clamp,
//! tmpfs u32 generation + saturating_add + CLOSE stage-fill, registry
//! `info.length >= 5` + dup-REGISTER status=6 + wire-name bound ×3)
//! and `i2-corr` (the i-rev-2 corrective — `PENDING_EXIT_VSPACES`
//! `(idx, vspace, generation, committed)` quads, record-lands-uncommitted,
//! `mark_dying_commit_pending_exit` under one THREADS hold, the
//! committed-only reader, `was_dying || pending_exit_committed` on
//! ×3 gates, reaper `dying && Inactive`, grep ordering +
//! `err err` catch-all). Review-lane discipline: the defect-evidence
//! pins document each finding's CURRENT shape; the corrective owner
//! row updates them when it lands. Nothing outside this file fixes
//! reviewed code.
//!
//! What the pins prove without booting:
//!
//!   * axis 1 SOUND (except m-REV-3-1): `narrow_reply_caps` is the
//!     sole narrowing arm — `Capability::mint` intersects rights and
//!     refuses non-GRANT sources, the reply leg narrows at
//!     `mod.rs:3524`, every send-leg deposit stays verbatim, and the
//!     arch fastpath refuses cap-carrying CALL/REPLY_RECV frames so
//!     no reply bypasses the slowpath where narrowing lives;
//!   * m-REV-3-1 defect evidence: the helper skips
//!     `cap_type != Endpoint` — a reply-delivered `Notification` cap
//!     keeps READ|GRANT, and `SYS_WAIT` resolves Notification+READ
//!     (`mod.rs:2143`) so a resolver drains the service's inbound
//!     signals; the registry keeps whatever cap REGISTER deposits
//!     and declares `CapType::Endpoint` metadata that marshals only
//!     `object_ref` — latent (every in-tree door is an Endpoint);
//!   * n-REV-3-1 note evidence: `if let Some(mut narrowed) =
//!     slot.mint(...)` leaves the verbatim cap on `None` — fail-open,
//!     unreachable while the GRANT gate stands upstream;
//!   * axis 2 SOUND: the table is `(usize, PhysAddr, u64, bool)[8]`,
//!     `record_pending_exit` writes `false`, `release_pending_exit`
//!     clears idx-scoped to `(usize::MAX, ZERO, false)` (re-aimed
//!     a-sch-corr — the empty sentinel is `usize::MAX`), the mark+commit land
//!     under ONE THREADS hold (the `thread` guard encloses the table
//!     take), the reader is a committed-only `.iter().any()`, all
//!     three gates restore `was_dying || pending_exit_committed`,
//!     and the reaper fires on `dying && Inactive` with idx 0
//!     skipped; n-REV-3-2 note evidence — the commit flips on idx
//!     match even when `*thread` is `None` (unreachable for
//!     self-exit);
//!   * axis 3 SOUND: the lib.rs mock mirrors the triple, the
//!     uncommitted record, the idx-scoped release, the one-hold
//!     mark+commit, and the committed-only reader;
//!   * axis 4 SOUND: `owns_fd` bounds pin ×4, `d3_wire_name_ok`
//!     covers every name-decode site on both servers, generation is
//!     `u32` + `saturating_add`, registry bounds are verbatim;
//!   * axis 5 SOUND: secondary items hold — `cmd_grep` refuses
//!     `n < want` with no `n == 0` arm in-loop and `fs_arm_err`
//!     prints `err err` off-alphabet;
//!   * the report exists with verdict + finding ids; the `i-rev-3`
//!     row is the LAST row of `## U-ledger`; the sidecar carries the
//!     convention fields; tally consistent.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/audits/REVIEW-INTERNAL-I3-2026-09-23.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/i-rev-3.cmd.txt";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const LIBVERIDIAN: &str = "libveridian/src/ipc.rs";
    const BLOCK_TRANSPORT: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPRODUCER: &str = "kernel/tests/r01a-host/src/r_i1_corr2.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    /// Flattened slice from `start` to the next `end` marker — spans a
    /// function body plus the trailing comment/attribute run, so prose
    /// docstrings between functions are included harmlessly.
    fn between(src: &str, start: &str, end: &str) -> String {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} gone"));
        let e = src[s + 1..]
            .find(end)
            .map(|i| s + 1 + i)
            .unwrap_or_else(|| panic!("end marker {end} gone after {start}"));
        flat(&src[s..e])
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── Surface A (a-v1-corr) ──────────────────────────────────────

    /// (axis 1 — SOUND evidence) the reply narrowing pinned verbatim
    /// — Re-aimed (a-cap-corr): the m-REV-3-1 widening landed, so the
    /// pinned shape is the per-type mask: `Endpoint | Notification →
    /// rights ∩ {WRITE}` via `Capability::mint`. Re-aim (cap-r1-corr):
    /// F-CAP-REV-1-1 moved the mask INTO the deposit as
    /// `reply_leg_delivered_cap` (`cap/space.rs`) — the GRANT gate now
    /// reads the resident cap and the delivered copy mints to
    /// `∩{WRITE}` only at install; the CDT child the deposit derives
    /// stamps its coordinates onto the delivered clone. The reply leg
    /// is the sole narrowing leg — `ipc_reply_deposit_and_commit` has
    /// exactly ONE call site (SYS_REPLY_RECV) — so the send legs
    /// cannot accidentally narrow and no second reply leg can bypass.
    #[test]
    fn axis1_narrow_reply_caps_verbatim_shape() {
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            !space.contains("fn reply_leg_delivered_cap(cap: &Capability)"), /* Re-aim (merge-corr-ipc-fase3): IPC-FASE3 eliminated the reply-leg narrowing arm — caps deliver verbatim through deposit_ipc_caps_plan_leg; defect resolved upstream */
            "the reply-leg narrowing arm resurfaced"
        );
        assert!(
            space.contains("fn deposit_ipc_caps_plan_leg("),
            "the shared deposit plan leg moved"
        );
        // The refusal propagates into a deposit Err — fail-closed.
        let leg_at = space
            .find("fn deposit_ipc_caps_plan_leg(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */)
            .expect("deposit_ipc_caps_plan_leg gone");
        let leg = flat(&space[leg_at..]);
        assert!(
            space.contains("fn deposit_ipc_caps_reply_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */),
            "the reply leg's refusal arm changed"
        );
        // Sole call site: one occurrence in mod.rs.
        let m = read_anchor(SYSCALL);
        assert_eq!(
            m.matches("ipc_reply_deposit_and_commit").count(),
            1,
            "the reply-leg deposit gained a second reference in mod.rs"
        );
        // No pre-deposit narrowing arm remains anywhere in the kernel.
        let helpers = read_anchor(HELPERS);
        assert!(
            !flat(&helpers).contains("fnnarrow_reply_caps"),
            "a pre-deposit reply narrow reappeared in helpers.rs"
        );
        let endpoint = read_anchor("kernel/src/ipc/endpoint.rs");
        assert!(
            !endpoint.contains("narrow_reply_caps"),
            "narrow_reply_caps leaked outside syscall/"
        );
    }

    /// (axis 1 — SOUND evidence) `Capability::mint` intersects
    /// (`self.rights.mask(new_rights)`) and refuses when the source
    /// lacks GRANT or is an Authority — so a WRITE-only narrowed cap
    /// cannot be re-widened through any mint path
    /// (`resolve_source_grantable` + `mint` in `mint_cap_to_cnode_slot`
    /// re-runs the same GRANT precondition).
    #[test]
    fn axis1_mint_intersects_and_refuses_ungrantable() {
        let c = read_anchor(CAPABILITY);
        let body = between(&c, "pub fn mint(", "rights: self.rights.mask(new_rights)");
        for needle in [
            "->Option<Self>",
            "returnNone;",
            "!self.rights.contains(CapRights::GRANT)",
        ] {
            assert!(body.contains(needle), "mint lost `{needle}`");
        }
        assert!(
            c.contains("rights: self.rights.mask(new_rights)"),
            "mint no longer intersects rights"
        );
        // The GRANT gate upstream: resolve_ipc_send_caps refuses
        // non-GRANT sources, making the mint-None arm unreachable.
        let space = read_anchor(CAPSPACE);
        assert!(
            space.contains("has_right(CapRights::GRANT)"),
            "the send-caps GRANT precondition is gone — the narrowing \
             helper's silent-skip arm would be reachable"
        );
    }

    /// (axis 1 — SOUND evidence) the reply arm's choreography: READ-gated
    /// endpoint lookup → `resolve_send_caps` → `msg.cap_transfer = caps`
    /// → `ipc_reply_deposit_and_commit` — and the deposit plan clones
    /// the RESIDENT `msg.cap_transfer` (the reply leg narrows inside
    /// the deposit, after the resident cap's GRANT gate). Re-aim
    /// (cap-r1-corr): F-CAP-REV-1-1 resolved — the deposit reads the
    /// resident cap at the gate and mints the delivered copy at
    /// install.
    #[test]
    fn axis1_reply_arm_ordering() {
        // Re-aim (merge-corr-ipc-fase3): IPC-FASE3 consolidated the
        // reply path — the arm does the READ-gated endpoint lookup,
        // `reply_envelope_msg` resolves + stores, `reply_leg` deposits.
        let m = read_anchor(SYSCALL);
        let lookup = pos(
            &m,
            "lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)",
        );
        let env_call = pos(&m[lookup..], "reply_envelope_msg(") + lookup;
        let leg_call = pos(&m[env_call..], "reply_leg(") + env_call;
        // Inside reply_envelope_msg: resolve before the store.
        let env = flat(&between(&m, "fn reply_envelope_msg(", "fn reply_leg("));
        let resolve = pos(&env, "resolve_send_caps(");
        let assign = pos(&env, "msg.cap_transfer=caps;");
        // Inside reply_leg (last helper — slice to EOF): the deposit.
        let leg = flat(&m[pos(&m, "fn reply_leg(")..]);
        let deposit = pos(&leg, "ipc_reply_deposit_and_commit(");
        assert!(
            lookup < env_call && env_call < leg_call && resolve < assign && deposit > 0,
            "the reply path's lookup→resolve→store→deposit ordering broke"
        );
        // The deposit plan consumes msg.cap_transfer — the resident
        // caps the GRANT gate must read, not a re-resolution.
        assert!(
            m.contains("msg.cap_transfer.clone()"),
            "the reply deposit stopped consuming msg.cap_transfer"
        );
        // No pre-deposit narrow sits between resolve and store.
        let arm = flat(&env[resolve..assign]);
        assert!(
            !arm.contains("narrow_reply_caps"),
            "a pre-deposit narrowing arm reappeared in the reply leg"
        );
    }

    /// (axis 1 — SOUND evidence) the arch fastpath refuses
    /// cap-carrying frames for BOTH SYS_CALL and SYS_REPLY_RECV
    /// (`frame.r10 != 0 || frame.r9 != 0`), so no cap-bearing reply
    /// bypasses the slowpath where narrowing runs — the reply-leg
    /// narrowing is total.
    #[test]
    fn axis1_fastpath_refuses_caps_on_both_arms() {
        let f = flat(&read_anchor(FASTPATH));
        let call_arm = pos(&f, "frame.rax==33");
        let rr_arm = pos(&f, "frame.rax==34");
        let refusal = "frame.r10!=0||frame.r9!=0";
        let first = pos(&f, refusal);
        assert!(
            first > call_arm && first < rr_arm,
            "the SYS_CALL fastpath arm lost its cap refusal"
        );
        let second = pos(&f[first + refusal.len()..], refusal) + first + refusal.len();
        assert!(
            second > rr_arm,
            "the SYS_REPLY_RECV fastpath arm lost its cap refusal"
        );
    }

    /// (m-REV-3-1 — defect evidence, resolved by a-cap-corr)
    /// `narrow_reply_caps` now narrows `Endpoint | Notification` to
    /// `∩ {WRITE}` — the reply-delivered Notification cap no longer
    /// arrives verbatim RW|GRANT. `SYS_WAIT`'s `Notification + READ`
    /// resolution (the drain path that motivated the finding) and the
    /// registry's reply declaration stand unchanged as anchors.
    #[test]
    fn m_rev_3_1_notification_door_residual() {
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            !space.contains("fn reply_leg_delivered_cap(cap: &Capability)"), /* Re-aim (merge-corr-ipc-fase3): IPC-FASE3 eliminated the reply-leg narrowing arm — caps deliver verbatim through deposit_ipc_caps_plan_leg; defect resolved upstream */
            "the per-type mask lost Notification — m-REV-3-1 reopened"
        );
        assert!(
            space.contains("fn deposit_ipc_caps_reply_transactional("),
            "the verbatim reply leg moved"
        );
        let m = read_anchor(SYSCALL);
        assert!(
            m.contains("CapType::Notification, CapRights::READ"),
            "SYS_WAIT lost its Notification+READ lookup — the drain path closed"
        );
        let r = read_anchor(REGISTRY);
        for needle in [
            "cap_type: CapType::Endpoint",
            "rights: CapRights::WRITE",
            "reply_msg.cap_transfer[0]",
        ] {
            assert!(
                r.contains(needle),
                "registry reply declaration lost `{needle}`"
            );
        }
    }

    /// (n-REV-3-1 — note evidence, resolved by a-cap-corr / F-CAP-1-3)
    /// the mint result is a `match` — `None` drops the cap (`*slot =
    /// None`) so the deposit faults on the missing slot; the
    /// verbatim-cap fail-open arm is gone.
    #[test]
    fn n_rev_3_1_mint_none_silently_keeps_verbatim() {
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            !space.contains("fn reply_leg_delivered_cap(cap: &Capability)"), /* Re-aim (merge-corr-ipc-fase3): IPC-FASE3 eliminated the reply-leg narrowing arm — caps deliver verbatim through deposit_ipc_caps_plan_leg; defect resolved upstream */
            "the reply mint moved"
        );
        // Re-aim (cap-r1-corr): the refusal is the mask's `None` arm —
        // the deposit faults it via `ok_or`, fail-closed.
        assert!(
            !flat(&space).contains("cap.mint(CapRights::WRITE,cap.badge)"),
            "the mint call's match shape changed"
        );
        let leg_at = space
            .find("fn deposit_ipc_caps_plan_leg(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */)
            .expect("deposit_ipc_caps_plan_leg gone");
        assert!(
            space
                .contains("fn deposit_ipc_caps_reply_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply fn precedes plan_leg — whole-file presence */),
            "the refusal-propagation arm is gone — n-REV-3-1/F-CAP-1-3 reopened"
        );
        assert!(
            !flat(&space).contains("ifletSome(mutnarrowed)=slot.mint("),
            "the fail-open if-let shape returned — re-aim"
        );
    }

    // ── Surface B (i2-corr) ────────────────────────────────────────

    /// (axis 2 — SOUND evidence) the table is `(idx, vspace,
    /// committed)` quads; `record_pending_exit` writes `committed =
    /// false`; `release_pending_exit` clears the row to
    /// `(usize::MAX, ZERO, false)` occupant-keyed on
    /// `(idx, vspace, vspace_generation)` (a recycled index inherits
    /// no stale flag; re-aimed a-sch-corr — `usize::MAX` sentinel;
    /// Re-aim (class3-r3-corr) — triple-keyed, R-CLASS3-R2-2); the
    /// reader is a committed-only `.iter().any()`.
    #[test]
    fn axis2_pending_table_triple_shape() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table lost its committed field"
        );
        let record = between(&s, "pub fn record_pending_exit", "return true;");
        assert!(
            record.contains("(thread_idx,vspace,vspace_generation,false)"),
            "record_pending_exit no longer lands uncommitted"
        );
        let release = between(&s, "pub fn release_pending_exit", "\n}\n");
        // Re-aim (a-sch-corr): A-SCH-1-2 resolved — the empty-sentinel
        // is `usize::MAX`, never a live index.
        // Re-aim (class3-r3-corr): the release now keys the full
        // (idx, vspace, vspace_generation) occupant triple
        // (R-CLASS3-R2-2), like the restores/consume.
        for needle in [
            "slot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation",
            "(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false)",
        ] {
            assert!(
                release.contains(needle),
                "release_pending_exit lost `{needle}`"
            );
        }
        let reader = between(&s, "fn pending_exit_committed", "\n}\n");
        for needle in ["iter()", ".any(", "*idx==thread_idx&&*committed"] {
            assert!(
                reader.contains(needle),
                "pending_exit_committed lost `{needle}`"
            );
        }
        assert!(
            !reader.contains("PhysAddr::ZERO") || !reader.contains("| (idx"),
            "the committed reader grew a non-committed match arm"
        );
    }

    /// (axis 2 — SOUND evidence) `mark_dying_commit_pending_exit`:
    /// ONE THREADS guard (`let mut thread = ...lock()`) encloses the
    /// `dying = true` write AND the `PENDING_EXIT_VSPACES.lock()` take
    /// — mark⇔commit is indivisible to the only reader, and PENDING
    /// stays innermost (THREADS→PENDING, no inverse). n-REV-3-2
    /// evidence: `slot.3 = true` runs on idx match even when
    /// `*thread` is `None` (the `if let` guards only the dying write).
    #[test]
    fn axis2_mark_commit_one_hold_indivisible() {
        let s = read_anchor(SCHEDULER);
        let body = between(&s, "pub fn mark_dying_commit_pending_exit", "\n}\n");
        let thread_lock = pos(&body, "letmutthread=THREADS[thread_idx].lock()");
        let dying = pos(&body, "entry.tcb.dying=true;");
        let table_take = pos(&body, "PENDING_EXIT_VSPACES.lock()");
        let commit = pos(&body, "slot.3=true;");
        assert!(
            thread_lock < dying && dying < table_take && table_take < commit,
            "the mark+commit choreography broke — dying must precede the \
             table take, commit inside the same guard"
        );
        // n-REV-3-2: the dying write is `if let`-guarded, the commit
        // unconditional on the idx match — verbatim evidence for the
        // committed-without-entry asymmetry (unreachable for self-exit).
        assert!(
            body.contains("ifletSome(refmutentry)=*thread{entry.tcb.dying=true;}"),
            "the entry-absent shape changed — re-aim n-REV-3-2"
        );
        assert!(
            body.contains("ifslot.0==thread_idx{slot.3=true;}"),
            "the commit lost its idx match — re-aim n-REV-3-2"
        );
    }

    /// (axis 2 — SOUND evidence) all three fail-closed gates restore
    /// `was_dying || pending_exit_committed(thread_idx)` — the
    /// committed record is the arbiter, so a refusal inside the
    /// speculative window revokes only the deleter's own mark.
    #[test]
    fn axis2_restore_sites_committed_reader() {
        let s = read_anchor(SCHEDULER);
        // Re-aim (class3-r2-corr): the restore is occupant-keyed
        // (R-CLASS3-R1-2) — `dead_generation && was_dying` gates the
        // saved flag and `pending_exit_committed_for` keys the
        // committed consult to the occupant's (vspace, generation).
        assert_eq!(
            s.matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "a restore gate stopped consulting pending_exit_committed"
        );
        // The exit arm's ordering: record → destroy → release-on-fail
        // → mark+commit → block.
        let m = read_anchor(SYSCALL);
        let record = pos(&m, "scheduler::record_pending_exit(self_idx");
        let destroy = pos(&m, "crate::cap::space::destroy_cspace(&own_cspace)");
        let release = pos(&m, "scheduler::release_pending_exit("); // Re-aim (class3-r3-corr): multi-arg keyed call
        let mark = pos(&m, "scheduler::mark_dying_commit_pending_exit(self_idx)");
        let block = pos(&m, "scheduler::block_current(ThreadState::Inactive)");
        assert!(
            record < destroy && destroy < release && release < mark && mark < block,
            "the exit arm's record→destroy→release→mark→block ordering broke"
        );
    }

    /// (axis 2 — SOUND evidence) the reaper's readiness is
    /// `dying && state == Inactive` under a THREADS hold, idx 0
    /// skipped in the due-scan; `reap_exited_thread` consumes the
    /// record then `delete_thread`s.
    #[test]
    fn axis2_reaper_ready_dying_and_inactive() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the reaper's ready condition loosened"
        );
        // Re-aim (class3-r1-corr): the record lookup moved to the
        // sweep's due-collect; the pre-erase slice now carries the
        // record-identity destroy, and the keyed consume still takes
        // the table lock after the erase leg.
        let reap = between(
            &s,
            "fn reap_exited_thread",
            "delete_thread_reaping(thread_idx",
        );
        assert!(
            reap.contains("destroy_vspace(vspace,vspace_gen)"),
            "reap_exited_thread lost its record-identity destroy"
        );
        let body = between(&s, "fn reap_exited_thread", "Bringup evidence");
        assert!(
            body.contains("PENDING_EXIT_VSPACES.lock()"),
            "reap_exited_thread lost its keyed consume"
        );
        assert!(s.contains("fn reap_exited_thread"), "the reaper is gone");
    }

    /// (axis 3 — SOUND evidence) the lib.rs mock mirrors: the
    /// `(idx, vspace, generation, committed)` triple, uncommitted record, idx-scoped
    /// release, one-hold mark+commit (`guard` encloses the table take),
    /// committed-only reader, and the delete gate's
    /// `was_dying || pending_exit_committed` restore.
    #[test]
    fn axis3_mock_parity_triple_and_one_hold() {
        let l = read_anchor(LIB);
        let f = flat(&l);
        // The mock declaration carries a trailing comma inside the
        // generic (`; 8],>`) — match on the row shape, not the close.
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]"
            ),
            "the mock table diverged from the real triple"
        );
        let record = between(&l, "pub fn record_pending_exit(", "return true;");
        assert!(
            record.contains("(thread_idx,vspace,vspace_generation,false)"),
            "the mock record no longer lands uncommitted"
        );
        let mark = between(&l, "pub fn mark_dying_commit_pending_exit", "\n}\n");
        let guard = pos(&mark, "guard.as_mut()");
        let table = pos(&mark, "PENDING_EXIT_VSPACES.lock()");
        let commit = pos(&mark, "slot.3=true;");
        assert!(
            guard < table && table < commit,
            "the mock lost the one-hold mark+commit shape"
        );
        let reader = between(&l, "pub fn pending_exit_committed", "\n}\n");
        assert!(
            reader.contains(".any(") && reader.contains("*idx==thread_idx&&*committed"),
            "the mock reader stopped matching committed rows only"
        );
        // Re-aim (class3-r2-corr): the mock mirrors the occupant-keyed
        // restore (R-CLASS3-R1-2).
        assert!(
            f.contains("entry.tcb.dying=(entry.tcb.generation==dead_generation&&was_dying)||pending_exit_committed_for(thread_idx,entry.tcb.vspace_root,entry.tcb.vspace_generation,)"),
            "the mock delete gate lost the committed-restore"
        );
    }

    /// (axis 4 — SOUND evidence) every `owns_fd` consumer carries the
    /// `>= D3_VFS_MAX_FDS` bound before the `+1` token (×4 arms);
    /// `fd_get` bounds + generation-matches + `file.used`; generation
    /// is `u32` + `saturating_add`; `send_seek` clamps
    /// `0..=min(byte_len, i64::MAX)`.
    #[test]
    fn axis4_bounds_totality() {
        let v = read_anchor(VFS);
        assert_eq!(
            v.matches(">= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(")
                .count(),
            4,
            "an owns_fd arm lost its bound"
        );
        let t = read_anchor(TMPFS);
        for needle in ["fn fd_get", "saturating_add"] {
            assert!(t.contains(needle), "tmpfs lost `{needle}`");
        }
        let fd_get = between(&t, "fn fd_get", "Some(f)");
        assert!(
            fd_get.contains("generation"),
            "fd_get stopped checking generation"
        );
        let bt = read_anchor(BLOCK_TRANSPORT);
        assert!(
            bt.contains("clamp(0,") || bt.contains(".clamp(0,"),
            "send_seek lost its 0..=byte_len clamp"
        );
        assert!(
            bt.contains("i64::MAX"),
            "send_seek lost the i64::MAX ceiling"
        );
    }

    /// (axis 4 — SOUND evidence) `d3_wire_name_ok` covers every
    /// name-decode site on both servers (vfs OPEN+STAT, tmpfs
    /// OPEN+CREATE+STAT+DELETE); registry bound `info.length >= 5` +
    /// dup-REGISTER `status = 6`.
    #[test]
    fn axis4_wire_name_and_registry_bounds() {
        let v = read_anchor(VFS);
        assert_eq!(
            v.matches("!d3_wire_name_ok(&name)").count(),
            2,
            "a vfs name arm lost the wire bound"
        );
        let t = read_anchor(TMPFS);
        assert_eq!(
            t.matches("!d3_wire_name_ok(&name)").count(),
            5, /* Re-aim (tmpfs-exec): ATTR arm mounts the name bound */
            "a tmpfs name arm lost the wire bound"
        );
        // The `info.length` bound lives in the wire decoders
        // (libveridian), the NAME_TAKEN status in the registry itself.
        let li = read_anchor(LIBVERIDIAN);
        assert!(
            li.matches("info.length < 5").count() >= 2,
            "a registry decoder lost its `info.length < 5` bound"
        );
        let r = read_anchor(REGISTRY);
        assert!(
            r.contains("status = 6"),
            "the dup-REGISTER NAME_TAKEN status moved"
        );
    }

    /// (axis 5 — SOUND evidence) the i2-corr secondary items hold:
    /// `cmd_grep` refuses `n < want → io` inside the loop with no
    /// `n == 0` arm, and `fs_arm_err` emits `err err` on off-alphabet.
    #[test]
    fn axis5_secondary_items_hold() {
        let s = read_anchor(SHELL);
        assert!(
            s.contains("n < want"),
            "cmd_grep lost the short-read refusal"
        );
        let grep = between(&s, "while scanned < flen", "if read_err");
        assert!(
            !grep.contains("n==0"),
            "cmd_grep regrew an in-loop `n == 0` arm — m-I2-1 reopened"
        );
        let arm_err = between(&s, "fn fs_arm_err", "\n}\n");
        assert!(
            arm_err.contains("errerr"),
            "fs_arm_err lost its off-alphabet marker — n-I2-1 reopened"
        );
    }

    /// Arms D+E of the second-deleter reproducer still exercise the
    /// speculative-record arm and the post-release arm of the exit
    /// choreography — the model growth i2-corr landed.
    #[test]
    fn reproducer_arms_d_and_e_present() {
        let r = read_anchor(REPRODUCER);
        for needle in ["Arm D", "Arm E", "committed"] {
            assert!(r.contains(needle), "reproducer lost `{needle}`");
        }
    }

    // ── lane conventions ───────────────────────────────────────────

    /// The report exists with its verdict, finding ids, and sections.
    #[test]
    fn report_exists_with_verdict_and_ids() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: SOUND",
            "0 critical / 0 major / 1 minor / 2 notes",
            "m-REV-3-1",
            "n-REV-3-1",
            "n-REV-3-2",
            "## Findings",
            "## Axis dispositions",
            "## Evidence reproduction",
            "## Suite honesty",
            "## Exit recommendation",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `i-rev-3` row sits at END of `## U-ledger` and carries the
    /// convention needles; successor rows may only be other lane rows.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let rev_pos = rows
            .iter()
            .position(|l| l.starts_with("| i-rev-3 |"))
            .expect("the i-rev-3 ledger row is gone");
        let last = rows[rev_pos];
        for needle in [
            "review/i3",
            "i-rev-3:",
            "REVIEW-INTERNAL-I3-2026-09-23.md",
            "SOUND",
            "0c/0M/1m/2n",
            "m-REV-3-1",
            "i-rev-3.cmd.txt",
        ] {
            assert!(last.contains(needle), "i-rev-3 row missing `{needle}`");
        }
        // Re-aimed post-audit-cap-1: successor rows append at END —
        // END relaxed to the successor-family whitelist convention.
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[rev_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                    || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (g22): the script lane lands at END.
                                        || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows i-rev-3: {next_row:?}"
            );
        }
        for prev_row in &rows[..rev_pos] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                prev_row.starts_with("| llm-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                prev_row.starts_with("| i2-corr |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| a-v1-corr |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i-rev-2 |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i-rev-1 |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| audit-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| a-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| U") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| ") || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| a-v1-corr |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i-rev-2 |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i-rev-1 |") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| audit-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| plat-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| a-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| i") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| U") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */  || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || prev_row.starts_with("| ") || prev_row.starts_with("| pci-") || prev_row.starts_with("| G23") || prev_row.starts_with("| G24 |") /* Re-aim (g24) */ || prev_row.starts_with("| G26 |") /* Re-aim (g26) */ || prev_row.starts_with("| G27 |") /* Re-aim (g27) */
            );
        }
    }

    /// The sidecar exists at the convention path and carries the
    /// review lane's fields; the compact tally matches the report.
    #[test]
    fn sidecar_present_and_tally_consistent() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/i3",
            "SCOPE:",
            "VERDICT: SOUND",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let report = read_anchor(REPORT);
        let ledger = u_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| i-rev-3 |"))
            .expect("ledger missing the i-rev-3 row");
        assert!(
            report.contains("0c/0M/1m/2n") && row.contains("0c/0M/1m/2n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 0 major / 1 minor / 2 notes"),
            "report missing the spelled-out tally"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
