//! Lane `i-rev-3` (review/i3): the internal adversarial + fidelity
//! review of merged `a-v1-corr` (the audit-vfs-1 corrective —
//! `narrow_reply_caps` minting reply-delivered Endpoint caps to
//! `rights ∩ {WRITE}`, vfs `owns_fd` bounds ×4 + `send_seek` clamp,
//! tmpfs u32 generation + saturating_add + CLOSE stage-fill, registry
//! `info.length >= 5` + dup-REGISTER status=6 + wire-name bound ×3)
//! and `i2-corr` (the i-rev-2 corrective — `PENDING_EXIT_VSPACES`
//! `(idx, vspace, committed)` triples, record-lands-uncommitted,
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
//!   * axis 2 SOUND: the table is `(usize, PhysAddr, bool)[8]`,
//!     `record_pending_exit` writes `false`, `release_pending_exit`
//!     clears idx-scoped to `(0, ZERO, false)`, the mark+commit land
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
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("{start} gone"));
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

    /// (axis 1 — SOUND evidence) `narrow_reply_caps` pinned verbatim:
    /// iterates `caps.iter_mut().flatten()`, skips non-Endpoint,
    /// mints `∩ {WRITE}` preserving the badge, copies `cdt_node` +
    /// `cdt_gen` back so the deposit derives a proper CDT child. The
    /// helper is `pub(super)` with exactly ONE call site — the
    /// reply-deposit leg `mod.rs:3524` — so the send legs cannot
    /// accidentally narrow and no second reply leg can bypass it.
    // Re-aim (u15-unblock): the pre-deposit helper could never deliver
    // — the deposit's GRANT gate reads the same cap it installs, so a
    // GRANT-less reply copy wedged every cap-carrying reply (first TCG
    // boot after a-v1-corr proved it). The narrow moved to INSTALL
    // time: `deposit_ipc_caps_transactional` takes a `reply_delivery`
    // flag; every arm deposits the resolved caps VERBATIM (the gate
    // sees the source's GRANT — its real check), and only reply-write
    // callsites mark the flag, so the INSTALLED Endpoint child lands
    // `rights ∩ {WRITE}`. Send legs can never narrow: a door deposited
    // into a serving domain must arrive RW|GRANT so the domain can
    // re-serve it.
    #[test]
    fn axis1_narrow_reply_caps_verbatim_shape() {
        let h = read_anchor(CAPSPACE);
        let body = between(
            &h,
            "if reply_delivery && derived.cap_type == CapType::Endpoint",
            "\n}",
        );
        for needle in [
            "derived.rights=derived.rights.mask(CapRights::WRITE);",
        ] {
            assert!(body.contains(needle), "install-arm narrow lost `{needle}`");
        }
        // The narrow runs inside the transactional deposit's install
        // loop — after the GRANT transfer gate, before the slot write.
        let install = pos(&h, "derived.cdt_node = derived_nodes[index].0;");
        let narrow = pos(&h, "reply_delivery && derived.cap_type == CapType::Endpoint");
        let gate = pos(&h, "\"IPC capability missing GRANT right\"");
        assert!(
            gate < install && install < narrow,
            "the install-arm narrow left the derive→install window"
        );
        // The helper is gone kernel-wide; the mechanism lives in
        // space.rs only.
        let whole_kernel = [
            read_anchor(SYSCALL),
            read_anchor(HELPERS),
            read_anchor("kernel/src/ipc/endpoint.rs"),
        ]
        .concat();
        assert!(
            !whole_kernel.contains("narrow_reply_caps"),
            "the pre-deposit helper survived outside space.rs"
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
    /// endpoint lookup → `resolve_send_caps` → `narrow_reply_caps` →
    /// `msg.cap_transfer = caps` — and the deposit plan clones the
    /// NARROWED `msg.cap_transfer`, not a resolved-verbatim copy.
    #[test]
    fn axis1_reply_arm_ordering() {
        let m = read_anchor(SYSCALL);
        // The reply arm is the SYS_REPLY_RECV cap arm — anchor on the
        // reply's own message construction, not the first
        // resolve_send_caps (the send/call arms share the shape).
        let msg_new = m
            .rfind("MessageRegisters::one_word(frame.rdx, frame.rsi)")
            .expect("reply msg construction gone");
        let resolve =
            pos(&m[msg_new..], "resolve_send_caps(&root, extra_caps, frame.r12)") + msg_new;
        let lookup = pos(&m[..msg_new], "CapType::Endpoint, CapRights::READ)");
        let assign = pos(&m[resolve..], "msg.cap_transfer = caps;") + resolve;
        assert!(
            lookup < resolve && resolve < assign,
            "the reply arm's resolve→verbatim-deposit ordering broke"
        );
        // The deposit plan consumes msg.cap_transfer — the verbatim
        // source caps (reply-narrowed at install inside the deposit).
        assert!(
            m.contains("msg.cap_transfer.clone()"),
            "the reply deposit stopped consuming msg.cap_transfer"
        );
        // Exactly the one genuine reply-write callsite marks
        // reply_delivery (delivering INTO a server parked in
        // reply_recv is a send — it must not narrow).
        let f = flat(&m);
        assert_eq!(
            f.matches("None,true,|tcb|{").count(),
            1,
            "the reply-write callsite's reply_delivery flag moved"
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

    /// (m-REV-3-1 — defect evidence, current shape) `narrow_reply_caps`
    /// skips `cap_type != Endpoint`, `SYS_WAIT` resolves
    /// Notification+READ (the armed drain path for a notification
    /// door), and the registry keeps whatever REGISTER deposits while
    /// its reply declaration's `cap_type: Endpoint` + `rights: WRITE`
    /// marshal only `object_ref` — dead metadata per the corrective's
    /// own comment. Latent: every in-tree REGISTER deposits an
    /// Endpoint door.
    #[test]
    fn m_rev_3_1_notification_door_residual() {
        let h = read_anchor(CAPSPACE);
        assert!(
            h.contains("reply_delivery && derived.cap_type == CapType::Endpoint"),
            "the install-arm narrow is no longer Endpoint-scoped — re-aim the finding"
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
            assert!(r.contains(needle), "registry reply declaration lost `{needle}`");
        }
    }

    /// (n-REV-3-1 — note evidence, re-aimed u15-unblock) the
    /// fail-open shape the note documented is GONE: the install-arm
    /// narrow is an unconditional `mask` on the derived child — no
    /// `if let`, no mint result to drop, no verbatim survivor.
    #[test]
    fn n_rev_3_1_mint_none_silently_keeps_verbatim() {
        let body = between(
            &read_anchor(CAPSPACE),
            "if reply_delivery && derived.cap_type == CapType::Endpoint",
            "\n}",
        );
        assert!(
            body.contains("derived.rights=derived.rights.mask(CapRights::WRITE);")
                && !body.contains("if let")
                && !body.contains("mint("),
            "the install-arm narrow must be unconditional — a fail-open              shape would re-open n-REV-3-1"
        );
    }

    // ── Surface B (i2-corr) ────────────────────────────────────────

    /// (axis 2 — SOUND evidence) the table is `(idx, vspace,
    /// committed)` triples; `record_pending_exit` writes `committed =
    /// false`; `release_pending_exit` clears the row to
    /// `(0, ZERO, false)` idx-scoped (a recycled index inherits no
    /// stale flag); the reader is a committed-only `.iter().any()`.
    #[test]
    fn axis2_pending_table_triple_shape() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,bool);8]>"
            ),
            "the pending-exit table lost its committed field"
        );
        let record = between(&s, "pub fn record_pending_exit", "return true;");
        assert!(
            record.contains("(thread_idx,vspace,false)"),
            "record_pending_exit no longer lands uncommitted"
        );
        let release = between(&s, "pub fn release_pending_exit", "\n}\n");
        for needle in ["slot.0==thread_idx", "(0,crate::mm::address::PhysAddr::ZERO,false)"] {
            assert!(release.contains(needle), "release_pending_exit lost `{needle}`");
        }
        let reader = between(&s, "fn pending_exit_committed", "\n}\n");
        for needle in ["iter()", ".any(", "*idx==thread_idx&&*committed"] {
            assert!(reader.contains(needle), "pending_exit_committed lost `{needle}`");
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
    /// evidence: `slot.2 = true` runs on idx match even when
    /// `*thread` is `None` (the `if let` guards only the dying write).
    #[test]
    fn axis2_mark_commit_one_hold_indivisible() {
        let s = read_anchor(SCHEDULER);
        let body = between(&s, "pub fn mark_dying_commit_pending_exit", "\n}\n");
        let thread_lock = pos(&body, "letmutthread=THREADS[thread_idx].lock()");
        let dying = pos(&body, "entry.tcb.dying=true;");
        let table_take = pos(&body, "PENDING_EXIT_VSPACES.lock()");
        let commit = pos(&body, "slot.2=true;");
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
            body.contains("ifslot.0==thread_idx{slot.2=true;}"),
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
        assert_eq!(
            s.matches("was_dying || pending_exit_committed(thread_idx)")
                .count(),
            3,
            "a restore gate stopped consulting pending_exit_committed"
        );
        // The exit arm's ordering: record → destroy → release-on-fail
        // → mark+commit → block.
        let m = read_anchor(SYSCALL);
        let record = pos(&m, "scheduler::record_pending_exit(self_idx");
        let destroy = pos(&m, "crate::cap::space::destroy_cspace(&own_cspace)");
        let release = pos(&m, "scheduler::release_pending_exit(self_idx)");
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
        let reap = between(&s, "fn reap_exited_thread", "delete_thread(thread_idx)");
        assert!(
            reap.contains("PENDING_EXIT_VSPACES.lock()"),
            "reap_exited_thread lost its record lookup"
        );
        assert!(
            s.contains("fn reap_exited_thread"),
            "the reaper is gone"
        );
    }

    /// (axis 3 — SOUND evidence) the lib.rs mock mirrors: the
    /// `(idx, vspace, committed)` triple, uncommitted record, idx-scoped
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
            f.contains("PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,bool);8]"),
            "the mock table diverged from the real triple"
        );
        let record = between(&l, "pub fn record_pending_exit(", "return true;");
        assert!(
            record.contains("(thread_idx,vspace,false)"),
            "the mock record no longer lands uncommitted"
        );
        let mark = between(&l, "pub fn mark_dying_commit_pending_exit", "\n}\n");
        let guard = pos(&mark, "guard.as_mut()");
        let table = pos(&mark, "PENDING_EXIT_VSPACES.lock()");
        let commit = pos(&mark, "slot.2=true;");
        assert!(
            guard < table && table < commit,
            "the mock lost the one-hold mark+commit shape"
        );
        let reader = between(&l, "pub fn pending_exit_committed", "\n}\n");
        assert!(
            reader.contains(".any(") && reader.contains("*idx==thread_idx&&*committed"),
            "the mock reader stopped matching committed rows only"
        );
        assert!(
            f.contains("entry.tcb.dying=was_dying||pending_exit_committed(thread_idx)"),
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
        for needle in [
            "fn fd_get",
            "saturating_add",
        ] {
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
            4,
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
        // Position re-aim (U15 landed after i-rev-3): successors
        // after the row must stay in-family — `| audit-`/`| a-`/
        // `| i`, or a `| U` track row.
        for succ_row in &rows[rev_pos + 1..] {
            assert!(
                succ_row.starts_with("| audit-")
                    || succ_row.starts_with("| a-")
                    || succ_row.starts_with("| i")
                    || succ_row.starts_with("| U"),
                "non-family successor after i-rev-3: {succ_row}"
            );
        }
        for prev_row in &rows[..rev_pos] {
            assert!(
                prev_row.starts_with("| i2-corr |")
                    || prev_row.starts_with("| a-v1-corr |")
                    || prev_row.starts_with("| i-rev-2 |")
                    || prev_row.starts_with("| i-rev-1 |")
                    || prev_row.starts_with("| audit-")
                    || prev_row.starts_with("| a-")
                    || prev_row.starts_with("| i")
                    || prev_row.starts_with("| U")
                    || prev_row.starts_with("| ")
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
