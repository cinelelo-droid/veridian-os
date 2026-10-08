//! Lane `pm-failure-domain-r2-rev-1` (r_rev_pm_failure_domain_r2):
//! the independent HOSTILE re-review of the merged corrective
//! `corr/pm-failure-domain-r2` (commit `8181d3db`, merge `9978e328`
//! at `hoplite/parion-f1e092d0` tip — it answered
//! `docs/audits/REV-PM-FAILURE-DOMAIN-R1.md`, verdict REVISE
//! 0c/0M/1m/2n). Report `docs/audits/REV-PM-FAILURE-DOMAIN-R2.md`;
//! verdict REVISE — `0c/0M/1m/2n`; commit style
//! `pm-failure-domain-r2-rev-1: ×N`; sidecar
//! `kernel/logs/solo-integration/rev-pm-failure-domain-r2-1.cmd.txt`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them):
//!   * The probe-bind oracle is honest both directions: a bind
//!     succeeds iff `frame.rsi` resolves to a present non-`dying`
//!     thread — the in-hold `(tid, dying, gen)` re-verify
//!     (`SYS_TCB_BIND_THREAD`, mod.rs) is the only leg that can refuse
//!     a live pm, and `dying` has exactly two TCB authors (the
//!     delete's T2 mark, `mark_dying_commit_pending_exit`); there is
//!     no dead-but-unmarked present state (KILLED stamps inside the
//!     erase hold past every fail point; EXITED's mark is never
//!     restored while its committed record stands).
//!   * The armed rebind is idempotent: a same-idx rebind takes the
//!     `_` arm with no REVOKE requirement, and the
//!     `existing != target_idx` refuse is unreachable (the probe only
//!     ever binds `PM_TID`; an erased pm's tid never resolves).
//!   * The probe is read-only on pm (`configured_priority() == None`
//!     on the retype mint → no `set_thread_priority`) and the retype
//!     mint's REVOKE right makes the cross-root isolation gate pass —
//!     the spawn-time arm verifies the door end-to-end.
//!   * Slot 1063 is collision-free (1059/1060/1061/1062 neighbours
//!     stand; pool band starts 1065; never delegated into pm's root).
//!   * The budget gates the counted legs (mutually exclusive per
//!     boot — now three classes after the r3 presence-oracle fix);
//!     the doc's KILLED/EXITED census rows now match code.
//!
//! Filed (defect pins assert CURRENT truth so a corrective flips
//! them — all three FIXED by `corr/pm-failure-domain-r3`, the pins
//! now bind the post-fix truth):
//! R-PFD-R2-1 (m): the permanent verdict confirms across ONE yield,
//!      but the transient `dying` mark it guards against spans the
//!      foreign deleter's lock-free mark→IPC-purge→capture→gate
//!      stretch — two probe refusals inside one mark→fail-restore
//!      window false-latch PERMANENT on a live pm: PM_DELETED sets,
//!      the notify is refused by the registry's own re-probe, the
//!      handled marker lies, the delete is never retried, and the
//!      bound thread keeps the `pm` lease live forever. Latent: no
//!      in-tree caller foreign-deletes pm (init sole cap; sibling
//!      gate needs a root-sharer; reaper/exempt paths keep `dying`
//!      standing behind the committed record — permanent-true).
//!      FIXED: permanence is presence-proven — a refused probe
//!      re-reads pm's bound (idx, gen) via SYS_TCB_FAULT_GET_SNAPSHOT;
//!      a resolving snapshot read means the mark window is still
//!      open (transient-mark re-poll), so no live pm can latch the
//!      permanent leg, and the window's own bound (restore → probe
//!      binds; commit → cap dead-binds) closes the classification.
//! R-PFD-R2-2 (n): the first-refusal `confirming next yield` print
//!      sits outside `PM_REFUSAL_PRINT_BUDGET` and carries no count —
//!      a live↔dying flap reprints it once per cycle, so the
//!      "every refusal print is class-carrying, counted, and
//!      budgeted" invariant is false for that leg.
//!      FIXED: the leg is gone; all three refusal classes (unarmed,
//!      transient-gate, transient-mark) print counted under the
//!      budget with one suppression marker each.
//! R-PFD-R2-3 (n): `shared/src/pm_pack.rs`'s survey still claims
//!      "1062..1129 empty at pack-build time" — the probe mint at
//!      1063 runs before `build_delegation_pack`, so 1063 is occupied
//!      at pack-build time; doc-only staleness, but the survey reads
//!      as a free-slot census.
//!      FIXED: the survey names the 1063 probe mint and bounds the
//!      empty band at 1064..1129.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_RT: &str = "pm/src/runtime.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_PROC: &str = "pm/src/proc_table.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN-R2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-failure-domain-r2-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("missing marker {start}"));
        let e = src[s + start.len()..]
            .find(end)
            .map(|i| s + start.len() + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    /// SOUND — the bind door's oracle answers exactly "present AND
    /// !dying": the in-hold re-verify refuses a mismatched tid or a
    /// `dying` flag, the pre-hold `thread_idx_by_tid` refuses an
    /// erased tid (tids never reused, so a recycled index can't
    /// alias), and the only live-pm refusal is the transient mark.
    #[test]
    fn bind_door_oracle_is_present_and_not_dying() {
        let sys = read_anchor(SYS);
        let bind = section(&sys, "SYS_TCB_BIND_THREAD =>", "SYS_TCB_SET_PRIORITY");
        // tid resolution precedes the object hold — an erased pm
        // refuses "target tid not found" before the probe's binding
        // state is even consulted.
        let tid_gate = bind.find("target tid not found").unwrap();
        let hold = bind.find("with_tcb_object_mut").unwrap();
        assert!(
            tid_gate < hold,
            "tid resolution must precede the object hold"
        );
        // The in-hold re-verify: (tid, dying, generation) re-read
        // under CAP_SPACE → THREADS so the flag checked and the object
        // bound describe the same incarnation.
        assert!(
            flat(bind).contains(&flat("(tcb.tid, tcb.dying, tcb.generation)")),
            "the in-hold (tid, dying, gen) re-verify moved — re-audit the oracle"
        );
        assert!(
            bind.contains("target thread is dying or gone"),
            "the dying-or-gone refusal leg is missing"
        );
        // The refuse is reached only when tid mismatches OR dying
        // stands — a live unmarked pm always binds.
        assert!(
            bind.contains("if tid == frame.rsi"),
            "the tid re-verify guard moved"
        );
    }

    /// SOUND — the armed probe's rebind is idempotent: a same-idx
    /// rebind takes the unconditional `_` arm, and the REVOKE-gated
    /// refuse only fires on a DIFFERENT bound idx — unreachable for
    /// this probe, which only ever binds `PM_TID`. The retype mint's
    /// REVOKE bit (created_cap_rights ORs the family REVOKE) is what
    /// the cross-root isolation gate and the arm's end-to-end verify
    /// rest on.
    #[test]
    fn armed_probe_rebind_idempotent() {
        let sys = read_anchor(SYS);
        let bind = section(&sys, "SYS_TCB_BIND_THREAD =>", "SYS_TCB_SET_PRIORITY");
        let gate = bind
            .find("existing != target_idx && !tcb_cap.has_right(CapRights::REVOKE)")
            .expect("the different-idx rebind gate moved");
        let rearm = bind
            .find("tcb_obj.bind_thread(target_idx, bind_gen)")
            .unwrap();
        assert!(gate < rearm, "the rebind must follow the gate");
        // Read-only probe: a retype-default TCB reports no configured
        // priority, so the bind applies nothing to pm's thread.
        assert!(
            bind.contains("configured_priority()"),
            "the configured-priority read gate moved — the probe must not mutate pm"
        );
        let cap = read_anchor(CAPSPACE);
        assert!(
            cap.contains("priority_configured.then_some(self.priority)"),
            "retype-default priority must stay unconfigured (read-only bind)"
        );
        let caprights = read_anchor(CAPABILITY);
        assert!(
            flat(&caprights).contains(&flat("family.0 & CapRights::REVOKE.0")),
            "retype mints must carry REVOKE — the cross-root isolation gate needs it"
        );
        // The probe binds only pm's tid — both call sites name PM_TID.
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("tcb_bind_thread(PM_PROBE_TCB_SLOT, pm_tid)")
                && src.contains("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)"),
            "probe binds must name pm's tid only"
        );
        assert!(
            !src.contains("tcb_bind_thread(PM_PROBE_TCB_SLOT, 0"),
            "the probe must never bind a non-pm target"
        );
    }

    /// SOUND — permanence evidence: the KILLED stamp lands inside the
    /// erase hold PAST every fail point (the record exists only when
    /// the erase committed), the EXITED mark stands from commit through
    /// reap, and the post-erase sweep dead-binds every bound TCB object
    /// (init's slot-1060 cap and the probe alike) while the
    /// generation-keyed bound probe keeps refusing.
    #[test]
    fn permanence_evidence_holds() {
        let s = read_anchor(SCHED);
        let del = section(&s, "fn delete_thread_impl", "fn ");
        // Stamp-then-erase in one hold, after the last gate restore.
        let stamp = del.find("record_exit_status(").unwrap();
        let erase = del.find("*thread = None").unwrap();
        let last_restore = del.rfind("entry.tcb.dying =").unwrap();
        assert!(
            last_restore < stamp && stamp < erase,
            "the KILLED stamp must sit inside the erase hold past every fail point"
        );
        // The mark's window really is mark → lock-free purge+capture →
        // gate restores: T2 runs under THREADS, then the IPC purge and
        // the bound-object capture run with no scheduler lock held.
        let mark = del.find("entry.tcb.dying = true").unwrap();
        let purge = del
            .find("remove_thread_from_ipc_queues(thread_idx)")
            .unwrap();
        let capture = del.find("tcb_objects_bound_to_thread").unwrap();
        assert!(
            mark < purge && purge < capture && capture < last_restore,
            "mark → purge → capture → gates ordering changed — re-derive the window"
        );
        // The exit mark is its own author and stands until the reaper.
        assert!(
            s.contains("fn mark_dying_commit_pending_exit"),
            "the committed-exit mark moved"
        );
        // The post-erase sweep is identity-scoped (idx, gen) — a
        // re-bound object is skipped, so a mid-flight probe rebind
        // can't strand the breadcrumb.
        let cap = read_anchor(CAPSPACE);
        let sweep = section(&cap, "fn unbind_tcb_object_if_bound_to", "\n}\n");
        assert!(
            flat(&sweep).contains(&flat(
                "tcb.bound_thread() == Some((expected_idx, expected_generation))"
            )),
            "the binding sweep must stay incarnation-exact"
        );
        let h = read_anchor(HELPERS);
        for k in [
            "TCB object is not bound to any thread",
            "bound thread no longer exists",
            "invalid TCB object",
        ] {
            assert!(h.contains(k), "terminal bound-probe refusal {k} missing");
        }
    }

    /// SOUND — the watch's classify block: leg order is delete-ok →
    /// unarmed → probe-bind (transient-gate) → presence split
    /// (transient-mark | permanent); PM_DELETED gates both terminal
    /// legs' notify + handled marker; the three counted legs share
    /// one counter and each is budget-gated with a one-shot
    /// suppression marker. Re-aim (pm-failure-domain-r3): the
    /// yield-confirmed permanent leg + confirm-arm were replaced by
    /// the presence-proven verdict.
    #[test]
    fn classify_leg_order_and_latch_gating() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        let del_ok = watch
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .unwrap();
        let unarmed = watch.find("!*core::ptr::addr_of!(PM_PROBE_ARMED)").unwrap();
        let probe = watch
            .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)")
            .unwrap();
        let snap = watch
            .find("tcb_fault_get_snapshot(PM_TCB_SLOT, &mut snap) != u64::MAX")
            .expect("no presence read on the probe-refused leg");
        let perm = watch.rfind("pm delete refused permanently").unwrap();
        assert!(
            del_ok < unarmed && unarmed < probe && probe < snap && snap < perm,
            "leg order must be success → unarmed → probe → presence → permanent"
        );
        // Both terminal legs latch PM_DELETED before notify + handled.
        assert_eq!(
            watch.matches("PM_DELETED) = true").count(),
            2,
            "success and permanent legs must both latch PM_DELETED"
        );
        assert_eq!(
            watch.matches("notify_pm_exit(tid)").count(),
            2,
            "notify must ride both terminal legs"
        );
        assert_eq!(
            watch.matches("pm failure handled").count(),
            2,
            "the handled marker must ride both terminal legs"
        );
        // All three retry classes share the one counted counter —
        // unarmed, transient-gate, transient-mark.
        assert_eq!(
            watch.matches("delete_refusals += 1").count(),
            3,
            "every retry class must count under the shared budget"
        );
        // The yield-count confirm latch is gone — permanence is
        // presence-proven fresh each pass.
        assert!(
            !watch.contains("probe_refused"),
            "the heuristic confirm latch survived — re-derive R-PFD-R2-1"
        );
        // The classify block stays gated on lost && !deleted and the
        // loop still yields once per pass.
        assert!(
            flat(&watch).contains(&flat("if tid != 0 && lost && !deleted {")),
            "the classify block's lost && !deleted gate moved"
        );
        assert_eq!(
            watch.matches("yield_now();").count(),
            1,
            "one yield per pass"
        );
    }

    /// SOUND — slot census: 1063 sits between the scratch slot (1062)
    /// and the pool band (1065..1128); the neighbours stand verbatim
    /// and the probe is never delegated into pm's root.
    #[test]
    fn slot_1063_collision_free() {
        let src = read_anchor(INIT_PM);
        for k in [
            "const PM_CNODE_SLOT: u64 = 1059;",
            "const PM_TCB_SLOT: u64 = 1060;",
            "const PM_ANCHOR_BASE: u64 = 1061;",
            "const PM_PROBE_TCB_SLOT: u64 = 1063;",
        ] {
            assert!(src.contains(k), "init-root pm slot decl missing: {k}");
        }
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("pub const PM_PACK_SCRATCH_SLOT: u64 = 1062;"),
            "PM_PACK_SCRATCH_SLOT moved — the door-band census must be redone"
        );
        // No init source names the probe's literal but pm_delegation.
        for f in [
            "init/src/main.rs",
            "init/src/loader.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
            "init/src/loader/claim_span.rs",
        ] {
            assert!(
                !read_anchor(f).contains("1063"),
                "{f} mentions 1063 — the probe slot collides"
            );
        }
        // The delegation pack never carries the probe into pm's root.
        let build = section(&src, "fn build_delegation_pack", "\n}\n");
        assert!(
            !build.contains("PM_PROBE_TCB_SLOT"),
            "the probe cap must never be delegated into pm's root"
        );
    }

    /// DEFECT R-PFD-R2-1 (m) — FIXED (Re-aim
    /// (pm-failure-domain-r3)): the pin now asserts the post-fix
    /// truth. The yield-count confirm is gone: a refused probe is
    /// split on PRESENCE — `SYS_TCB_FAULT_GET_SNAPSHOT` on the
    /// slot-1060 cap resolves pm's recorded (idx, gen) only while
    /// the incarnation still occupies its slot, so a live marked pm
    /// resolves (transient-mark re-poll) and only an
    /// erase-committed (cap dead-bound) or committed-exit
    /// (snapshot-less record, reaper-owned) pm can reach the
    /// permanent leg. The window's own bound closes the
    /// classification: a restored mark rebinds the probe, a
    /// committed erase dead-binds the cap — convergent without any
    /// yield heuristic.
    #[test]
    fn confirm_window_is_heuristic_not_bound() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        // Re-aim (pm-failure-domain-r3): no confirm state exists —
        // the verdict is re-derived fresh each pass from presence.
        assert!(
            !watch.contains("probe_refused")
                && !watch.contains("confirm_passes")
                && !watch.contains("confirming next yield"),
            "the heuristic confirm shape returned — R-PFD-R2-1 regressed"
        );
        // The presence oracle sits on the probe-refused leg and its
        // resolve arm is the transient-mark retry — never the latch.
        let probe = watch
            .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)")
            .unwrap();
        let snap = watch
            .find("tcb_fault_get_snapshot(PM_TCB_SLOT, &mut snap) != u64::MAX")
            .expect("the presence oracle is missing");
        assert!(probe < snap, "the presence read must follow the probe");
        let leg = &watch[snap..];
        let marked = leg
            .find("transient mark (probe: pm thread present, dying-marked)")
            .expect("no transient-mark leg");
        let perm = leg.find("pm delete refused permanently").unwrap();
        assert!(
            marked < perm,
            "the resolving arm must be the transient-mark retry, not the latch"
        );
        // Reach premise: pm has no self-exit call site and init holds
        // the only pm TCB cap — the only `dying` author that could
        // reach pm is an absent foreign deleter.
        for f in [PM_MAIN, PM_RT, PM_DOOR, PM_PROC] {
            let p = read_anchor(f);
            assert!(
                !flat(&p).contains(&flat("process_exit(")),
                "pm gained a self-exit call site in {f} — EXITED/marking reach changed"
            );
        }
        assert!(
            src.contains("PM_TCB_SLOT: u64 = 1060"),
            "init's sole pm TCB cap moved — foreign-delete reach must be re-audited"
        );
        // The mark window evidence stands: T2 mark, then the lock-free
        // CAP_SPACE sweep + capture before any gate can restore.
        let s = read_anchor(SCHED);
        let del = section(&s, "fn delete_thread_impl", "fn ");
        assert!(
            flat(&del).contains(&flat(
                "CAP_SPACE must never be taken under a THREADS/CORE_QUEUES"
            )),
            "the purge's no-scheduler-lock discipline moved — re-derive the window"
        );
        let cap = read_anchor(CAPSPACE);
        assert!(
            cap.contains("fn process_exit_shared_sibling_gate"),
            "the sibling-gate foreign-delete path moved — reach must be re-audited"
        );
    }

    /// DEFECT R-PFD-R2-2 (n) — FIXED (Re-aim
    /// (pm-failure-domain-r3)): the pin now asserts the post-fix
    /// truth. Every retry-class print is budget-gated and counted —
    /// the unbudgeted confirm print is gone; the transient-mark leg
    /// (the mark-window case the old confirm print covered) counts
    /// under the same shared budget.
    #[test]
    fn confirm_print_escapes_budget() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert!(
            !watch.contains("confirming next yield"),
            "the unbudgeted confirm print returned — R-PFD-R2-2 regressed"
        );
        // Every `pm delete refused` retry print carries the shared
        // count and sits inside a budget gate — three classes.
        assert_eq!(
            watch
                .matches("delete_refusals <= PM_REFUSAL_PRINT_BUDGET")
                .count(),
            3,
            "an ungated retry print exists — re-derive R-PFD-R2-2"
        );
        assert_eq!(
            watch.matches("print_hex32(delete_refusals)").count(),
            3,
            "a retry print lost its count"
        );
    }

    /// DEFECT R-PFD-R2-3 (n) — FIXED (Re-aim
    /// (pm-failure-domain-r3)): the pin now asserts the post-fix
    /// truth. The survey names the 1063 probe mint and bounds the
    /// empty band at 1064..1129; the mint still precedes the pack
    /// build, which is why the correction was load-bearing.
    #[test]
    fn pack_survey_stale_past_probe_slot() {
        let pack = read_anchor(PM_PACK);
        assert!(
            !pack.contains("1062..1129 empty"),
            "the stale pack-build survey claim returned — R-PFD-R2-3 regressed"
        );
        assert!(
            pack.contains("1064..1129 empty") && pack.contains("1063"),
            "the corrected survey (probe at 1063, empty band 1064..1129) is missing"
        );
        // The mint really precedes the pack build in spawn_pm.
        let src = read_anchor(INIT_PM);
        let spawn = section(&src, "pub(crate) fn spawn_pm", "\n}\n");
        let mint = spawn.find("retype_tcb(PM_PROBE_TCB_SLOT)").unwrap();
        let build = spawn.find("build_delegation_pack(archive)").unwrap();
        assert!(
            mint < build,
            "probe mint must precede the pack build — survey staleness depends on it"
        );
    }

    /// SOUND — the doc's per-class census now matches code: KILLED's
    /// in-stamp erase and EXITED's reaper-owned lifecycle name the
    /// presence-proven already-deleted path, and FAULTED keeps the
    /// transient re-poll. Re-aim (pm-failure-domain-r3): the census
    /// path label follows the presence-oracle fix.
    #[test]
    fn doc_census_matches_code() {
        let doc = read_anchor(DOC);
        for k in [
            "the erase already ran in-stamp",
            "the foreign eraser owns the death-proof",
            "the committed exit is the reaper's own lifecycle",
            // Re-aim (pm-failure-domain-r3): permanence is presence-
            // proven, not probe-confirm-counted.
            "presence-proven already-deleted path",
            "unreachable today — no pm-side `process_exit` call site",
            "PM_PROBE_TCB_SLOT",
            "PM_REFUSAL_PRINT_BUDGET",
        ] {
            assert!(doc.contains(k), "PM-FAILURE-DOMAIN.md missing {k}");
        }
        assert!(
            !doc.contains("| same |"),
            "the mechanically-false 'same handling' census rows returned"
        );
    }

    /// SOUND — the unarmed fallback is the documented bounded blind
    /// retry (prints capped, re-poll unbounded): a probe that failed
    /// to arm cannot classify, so the posture is honest — it must
    /// stay a distinct leg, never silently treated as permanent.
    #[test]
    fn unarmed_fallback_is_blind_retry_not_permanent() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        let unarmed = watch.find("!*core::ptr::addr_of!(PM_PROBE_ARMED)").unwrap();
        // Re-aim (pm-failure-domain-r3): the permanent leg is the
        // snapshot-refuse arm past the probe; the unarmed leg must
        // still precede it and carry no terminal state.
        let probe = watch
            .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)")
            .unwrap();
        assert!(unarmed < probe, "the unarmed leg must precede the probe");
        let leg = &watch[unarmed..probe];
        assert!(
            leg.contains("unclassified (probe unarmed)"),
            "the unarmed leg's distinct print moved"
        );
        assert!(
            !leg.contains("PM_DELETED"),
            "an unarmed probe must never take the permanent path"
        );
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits, the report's finding IDs.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT);
        for k in ["R-PFD-R2-1", "R-PFD-R2-2", "R-PFD-R2-3", "REVISE"] {
            assert!(report.contains(k), "audit report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r2-rev-1 |") || successor_admits(last),
            "pm-failure-domain-r2-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_failure_domain_r2;").count(),
            1,
            "r_rev_pm_failure_domain_r2 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_failure_domain_r2;"
                || successor_admits(last_mod.trim()),
            "r_rev_pm_failure_domain_r2 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_failure_domain_r2"),
            "MODS missing r_rev_pm_failure_domain_r2"
        );
        assert!(
            successor_admits("| pm-failure-domain-r2-rev-1 |"),
            "ROWS missing | pm-failure-domain-r2-rev-1 |"
        );
    }
}
