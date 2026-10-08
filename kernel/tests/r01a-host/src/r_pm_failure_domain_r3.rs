//! Lane `pm-failure-domain-r3` (r_pm_failure_domain_r3): the
//! corrective for `rev/pm-failure-domain-r2-1`'s REVISE findings
//! R-PFD-R2-1/2/3 (`docs/audits/REV-PM-FAILURE-DOMAIN-R2.md`, merged
//! at `hoplite/parion-f1e092d0`). Branch `corr/pm-failure-domain-r3`;
//! commit style `pm-failure-domain-r3: ×N`; sidecar
//! `kernel/logs/solo-integration/pm-failure-domain-r3.cmd.txt`.
//!
//! The defects (all in `init/src/pm_delegation.rs`'s `watch_pm` +
//! `shared/src/pm_pack.rs`'s survey comment):
//!
//!   * R-PFD-R2-1 (m): the permanent class confirmed on two probe
//!     refusals one yield apart — a heuristic. A foreign deleter's
//!     `dying` mark spans its lock-free mark→IPC-purge→capture→gate
//!     stretch, which no yield count can bound, so two refusals
//!     inside one mark→fail-restore window false-latched PERMANENT
//!     on a live pm (PM_DELETED set, the handled marker lying, the
//!     delete never retried, the `pm` lease left live).
//!     Fix: permanence is PRESENCE-PROVEN, not yield-confirmed. A
//!     refused probe is split on `SYS_TCB_FAULT_GET_SNAPSHOT` against
//!     pm's own bound cap at slot 1060 — `bound_tcb_thread_idx`
//!     resolves the recorded (idx, gen) only while pm's incarnation
//!     still occupies its slot, under the same holds the mark is
//!     written through. A resolve means the mark is in flight →
//!     TRANSIENT-MARK, bounded re-poll; a refuse means the erase's
//!     binding sweep dead-bound the cap (erased — terminal) or pm is
//!     present only as the snapshot-less committed EXITED record
//!     (the reaper's own irrevocable lifecycle) → PERMANENT. The
//!     window's own bound closes the classification — a restored
//!     mark rebinds the probe, a committed erase dead-binds the cap —
//!     so the verdict is convergent without any yield heuristic, and
//!     a live marked pm can never reach the permanent leg.
//!   * R-PFD-R2-2 (n): the first-refusal "confirming next yield"
//!     print escaped PM_REFUSAL_PRINT_BUDGET and carried no count.
//!     Fixed by construction — the leg is gone; all three retry
//!     classes (unarmed, transient-gate, transient-mark) print
//!     counted under the shared budget with one suppression marker
//!     each.
//!   * R-PFD-R2-3 (n): `pm_pack.rs`'s survey claimed "1062..1129
//!     empty at pack-build time" — stale at 1063, which `spawn_pm`
//!     mints as the probe before `build_delegation_pack` runs.
//!     Corrected to name the probe and bound the empty band at
//!     1064..1129.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const ABI: &str = "shared/src/syscall_abi.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN-R2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-failure-domain-r3.cmd.txt";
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

    /// R-PFD-R2-1 mechanism: a refused probe is split on PRESENCE via
    /// `SYS_TCB_FAULT_GET_SNAPSHOT` against pm's own bound cap — a
    /// resolve means the mark window is still open (transient-mark
    /// retry), a refuse is the only path to PERMANENT. No yield-count
    /// confirm state exists anywhere in the watch.
    #[test]
    fn permanent_verdict_is_presence_proven() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        // No heuristic confirm state of any shape survives.
        for k in ["probe_refused", "confirm_passes", "confirming next yield"] {
            assert!(
                !watch.contains(k),
                "the heuristic confirm `{k}` survived — R-PFD-R2-1 regressed"
            );
        }
        // Leg order: delete-ok → unarmed → probe-bind → presence →
        // permanent (the snapshot-refuse else).
        let del_ok = watch
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .unwrap();
        let unarmed = watch.find("!*core::ptr::addr_of!(PM_PROBE_ARMED)").unwrap();
        let probe = watch
            .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)")
            .unwrap();
        let snap = watch
            .find("tcb_fault_get_snapshot(PM_TCB_SLOT, &mut snap) != u64::MAX")
            .expect("the presence oracle is missing");
        let perm = watch.rfind("pm delete refused permanently").unwrap();
        assert!(
            del_ok < unarmed && unarmed < probe && probe < snap && snap < perm,
            "leg order must be success → unarmed → probe → presence → permanent"
        );
        // The snapshot-resolve arm is the transient-mark retry, not
        // the latch — a present faulted pm can never reach permanent.
        let leg = &watch[snap..];
        let marked = leg
            .find("transient mark (probe: pm thread present, dying-marked)")
            .expect("no transient-mark retry leg");
        assert!(
            marked < leg.find("pm delete refused permanently").unwrap(),
            "the presence resolve must take the transient-mark retry"
        );
        // The permanent leg keeps the already-deleted path: latch →
        // print → notify → handled.
        let pl = &leg[marked..];
        let mark = pl.find("PM_DELETED) = true").expect("no terminal latch");
        let print = pl.find("pm delete refused permanently").unwrap();
        let notif = pl.find("notify_pm_exit(tid)").expect("no terminal notify");
        let handled = pl.find("pm failure handled").expect("no handled marker");
        assert!(
            mark < print && print < notif && notif < handled,
            "permanent leg order must be latch → print → notify → handled"
        );
        // init-side plumbing exists: the import and the syscall
        // wrapper the leg calls through.
        assert!(
            src.contains("FaultSnapshotAbi"),
            "the FaultSnapshotAbi import moved"
        );
        let rt = read_anchor(RUNTIME);
        assert!(
            rt.contains("fn tcb_fault_get_snapshot"),
            "the snapshot syscall wrapper moved"
        );
        let abi = read_anchor(ABI);
        assert!(
            abi.contains("pub struct FaultSnapshotAbi"),
            "the snapshot ABI struct moved"
        );
    }

    /// R-PFD-R2-1 convergence: the presence oracle rests on kernel
    /// facts that must keep holding — the bound-cap resolver reads
    /// `bound_thread()` only (a dead-bound breadcrumb never resolves)
    /// and revalidates the generation against the live slot; the
    /// erase's binding sweep dead-binds every cap bound to pm's
    /// (idx, gen); and the fault snapshot is present for pm's only
    /// reachable pre-erase class (FAULTED), absent for EXITED — the
    /// committed exit resolves to permanent by its irrevocability.
    #[test]
    fn presence_oracle_semantics_hold_in_kernel() {
        let h = read_anchor(HELPERS);
        let resolve = section(&h, "fn bound_tcb_thread_idx", "\n}\n");
        assert!(
            flat(&resolve).contains(&flat("tcb_obj.bound_thread()")),
            "the bound-cap resolver must read bound_thread() only — a dead-bound cap must fail"
        );
        assert!(
            !resolve.contains("dead_thread"),
            "the resolver must never consult the dead-thread breadcrumb"
        );
        assert!(
            flat(&resolve).contains(&flat("tcb.generation == generation")),
            "the generation revalidation moved — a stale record could resolve"
        );
        // The erase's sweep is the commit that closes the window —
        // every cap bound to pm's (idx, gen) dead-binds, slot 1060
        // included.
        let cap = read_anchor(CAPSPACE);
        let sweep = section(&cap, "fn unbind_tcb_object_if_bound_to", "\n}\n");
        assert!(
            flat(&sweep).contains(&flat(
                "tcb.bound_thread() == Some((expected_idx, expected_generation))"
            )),
            "the binding sweep must stay incarnation-exact"
        );
        let s = read_anchor(SCHED);
        let del = section(&s, "fn delete_thread_impl", "fn ");
        let erase = del.find("*thread = None").unwrap();
        let sweep_call = del.find("unbind_all_tcb_objects_bound_to").unwrap();
        assert!(
            erase < sweep_call,
            "the binding sweep must follow the erase commit"
        );
        // The snapshot arm exists and reads `tcb.fault_snapshot` under
        // the resolved incarnation.
        let sys = read_anchor(SYS);
        let arm = section(
            &sys,
            "SYS_TCB_FAULT_GET_SNAPSHOT =>",
            "SYS_TCB_FAULT_REPLY =>",
        );
        assert!(
            arm.contains("bound_tcb_thread_idx") && arm.contains("fault_snapshot"),
            "the snapshot arm must resolve the bound cap and read fault_snapshot"
        );
        // FAULTED is pm's only reachable record class pre-erase and it
        // always carries a stamped snapshot — a present marked pm
        // always resolves on the presence read.
        let isr = read_anchor("kernel/src/arch/x86_64/interrupts.rs");
        let park = section(&isr, "fn handle_user_fault", "\n}\n");
        assert!(
            park.contains("fault_snapshot"),
            "the fault path must stamp the snapshot — the presence read needs it"
        );
    }

    /// R-PFD-R2-2: every retry-class refusal print is class-carrying,
    /// counted, and budget-gated — three classes sharing
    /// `delete_refusals`, each with one suppression marker. The
    /// unbudgeted confirm print is gone.
    #[test]
    fn every_refusal_print_is_counted_and_budgeted() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert_eq!(
            watch
                .matches("delete_refusals <= PM_REFUSAL_PRINT_BUDGET")
                .count(),
            3,
            "each printing retry class must be budget-gated"
        );
        assert_eq!(
            watch
                .matches("delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1")
                .count(),
            3,
            "each class needs its one-shot suppression marker"
        );
        assert_eq!(
            watch.matches("print_hex32(delete_refusals)").count(),
            3,
            "each retry print must carry the monotonic count"
        );
        assert_eq!(
            watch.matches("delete_refusals += 1").count(),
            3,
            "every retry class must increment the shared counter"
        );
        assert!(
            !watch.contains("confirming next yield"),
            "the unbudgeted confirm print returned — R-PFD-R2-2 regressed"
        );
        // The permanent leg prints once, then latches — never counted,
        // never repeated.
        let perm = &watch[watch.rfind("pm delete refused permanently").unwrap()..];
        assert!(
            !perm.contains("delete_refusals"),
            "the permanent print must stay out of the retry counter"
        );
    }

    /// R-PFD-R2-3: the pack-scratch survey names the probe mint at
    /// 1063 and bounds the empty band at 1064..1129; the mint still
    /// precedes `build_delegation_pack` in spawn_pm, so the corrected
    /// bound is the true one.
    #[test]
    fn pack_survey_names_probe_and_true_band() {
        let pack = read_anchor(PM_PACK);
        assert!(
            !pack.contains("1062..1129 empty"),
            "the stale survey claim returned — R-PFD-R2-3 regressed"
        );
        assert!(
            pack.contains("1063") && pack.contains("1064..1129 empty"),
            "the corrected survey (probe at 1063, empty band 1064..1129) is missing"
        );
        let src = read_anchor(INIT_PM);
        let spawn = section(&src, "pub(crate) fn spawn_pm", "\n}\n");
        let mint = spawn.find("retype_tcb(PM_PROBE_TCB_SLOT)").unwrap();
        let build = spawn.find("build_delegation_pack(archive)").unwrap();
        assert!(
            mint < build,
            "probe mint must precede the pack build — the survey depends on it"
        );
    }

    /// The doc carries the presence-proven census rows and the
    /// mark-window rationale; the stale yield-confirm wording is gone.
    #[test]
    fn doc_census_follows_presence_proof() {
        let doc = read_anchor(DOC);
        for k in [
            "presence-proven already-deleted path",
            "SYS_TCB_FAULT_GET_SNAPSHOT",
            "TRANSIENT-MARK",
            "R-PFD-R2-1",
        ] {
            assert!(doc.contains(k), "PM-FAILURE-DOMAIN.md missing {k}");
        }
        for k in ["probe-confirmed", "confirms across one yield"] {
            assert!(
                !doc.contains(k),
                "stale yield-confirm wording `{k}` returned"
            );
        }
        // The audit report this lane answers still stands.
        let report = read_anchor(REPORT);
        for k in ["R-PFD-R2-1", "R-PFD-R2-2", "R-PFD-R2-3"] {
            assert!(report.contains(k), "audit report missing {k}");
        }
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r3 |") || successor_admits(last),
            "pm-failure-domain-r3 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_pm_failure_domain_r3;").count(),
            1,
            "r_pm_failure_domain_r3 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_pm_failure_domain_r3;"
                || successor_admits(last_mod.trim()),
            "r_pm_failure_domain_r3 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_pm_failure_domain_r3"),
            "MODS missing r_pm_failure_domain_r3"
        );
        assert!(
            successor_admits("| pm-failure-domain-r3 |"),
            "ROWS missing | pm-failure-domain-r3 |"
        );
    }
}
