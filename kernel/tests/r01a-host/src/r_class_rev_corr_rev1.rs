//! Lane `rev/class-rev-corr` (r_class_rev_corr_rev1): the adversarial
//! REVIEW of the merged `a-class-rev-corr` corrective (`66ce378d` on
//! `corr/class-rev-1`, merged into `hoplite/parion-f1e092d0` by
//! `4914feb9` + `ef139f7c`) against `docs/rev-class-1.md`'s two
//! residuals. Verdict `findings-filed` — **0c/0M/2m/4n**: both closures
//! land at the mechanism level (swap-clear + epoch-sealed
//! Phase-2/Phase-3 gate), but the bounded retry does not converge under
//! unrelated cap churn (R-CLASS-REV-CORR-1-1), non-revoke reachability
//! shrinks never trigger the sweep (R-CLASS-REV-CORR-1-2), the
//! cross-root enable arm mints ranges the sweep wipes (…-3),
//! `free_slots` retires slots off-epoch (…-4), two test-gated direct
//! `cspace_root` writes bypass the funnel (…-5), and merge commit
//! `4914feb9` leaves the tree red (…-6). Review lanes touch nothing in
//! kernel/src — the pins freeze the verified mechanism shapes AND the
//! residual shapes as they stand at review HEAD.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/class-rev-corr-rev-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class-rev-corr-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CORR_MD: &str = "docs/a-class-rev-corr.md";

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    /// (i) Report shape: verdict, tally, and all six finding IDs.
    #[test]
    fn report_shape() {
        let d = read_anchor(REPORT_MD);
        for n in [
            "class-rev-corr-rev-1",
            "rev/class-rev-corr",
            "findings-filed",
            "0c/0M/2m/4n",
            "R-CLASS-REV-CORR-1-1",
            "R-CLASS-REV-CORR-1-2",
            "R-CLASS-REV-CORR-1-3",
            "R-CLASS-REV-CORR-1-4",
            "R-CLASS-REV-CORR-1-5",
            "R-CLASS-REV-CORR-1-6",
        ] {
            assert!(d.contains(n), "report missing `{n}`");
        }
    }

    /// (ii) Closures stand — the corrective's mechanism is present as
    /// claimed: the handle-gated swap-clear, the epoch static, the
    /// Phase-3 triple gate, and the in-hold Phase-2 epoch read.
    #[test]
    fn closures_stand() {
        let tcb = read_anchor(TCB);
        let body = fn_body(&tcb, "pub fn set_cspace(");
        assert!(
            body.contains("object_handle()") && body.contains("allowed_io_ranges"),
            "set_cspace lacks the handle-gated clear"
        );
        let space = read_anchor(SPACE);
        for n in ["CAP_MUTATION_EPOCH", "cap_mutation_epoch()", "bump_cap_mutation_epoch()"] {
            assert!(space.contains(n), "space.rs missing `{n}`");
        }
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        for n in [
            "tcb.generation == generation",
            "tcb.cspace_root.as_ref().map(|cap| cap.object_handle()) == root",
            "cap_mutation_epoch() == epoch",
        ] {
            assert!(body.contains(n), "Phase-3 gate missing `{n}`");
        }
        // Lock order: Phase 2's epoch read is inside the CAP_SPACE hold.
        assert!(
            body.contains("let space = crate::cap::space::CAP_SPACE.lock();")
                && body.contains("epoch = crate::cap::space::cap_mutation_epoch();"),
            "Phase-2 epoch read not inside the CAP_SPACE hold"
        );
    }

    /// (iii) R-CLASS-REV-CORR-1-1 — the retry is bounded and the last
    /// attempt is still gated: no unconditional final stamp exists, and
    /// the only door trigger is the revoke arm's `removed_ioport` leg.
    #[test]
    fn attempt_bound_and_trigger_census() {
        let sc = read_anchor(SYSCALL);
        assert!(sc.contains("const IOPORT_RECOMPUTE_ATTEMPTS: usize = 4;"), "attempt bound moved");
        assert!(sc.contains("for _attempt in 0..IOPORT_RECOMPUTE_ATTEMPTS"), "retry loop shape moved");
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        // Exactly two epoch reads inside the sweep: the per-thread stamp
        // gate and the loop-end early-return. No unconditional stamp.
        assert_eq!(body.matches("cap_mutation_epoch() == epoch").count(), 2,
            "epoch gate count drifted — an unconditional stamp appeared or a gate vanished");
        // Callers of the sweep, tree-wide: the revoke arm + the two
        // bringup self-tests. No mint/copy/move door invokes it.
        let n = count_in(&["kernel/src"], "recompute_ioport_ranges();");
        assert_eq!(n, 3, "recompute_ioport_ranges caller census drifted: {n}");
        // The MOVE arm sits between SYS_CNODE_MOVE and SYS_CNODE_REVOKE
        // and must not grow a sweep call unnoticed — pin the arm's span.
        let mv = sc.find("SYS_CNODE_MOVE").expect("MOVE arm gone");
        let rv = sc.find("SYS_CNODE_REVOKE").expect("REVOKE arm gone");
        assert!(mv < rv, "door order drifted");
        assert!(
            !sc[mv..rv].contains("recompute_ioport_ranges"),
            "MOVE arm grew a sweep call — re-file R-CLASS-REV-CORR-1-2 as closed"
        );
    }

    /// (iv) R-CLASS-REV-CORR-1-2 — `removed_ioport` on the destroy report
    /// is write-only: set once, never consumed; the destroy callers all
    /// discard the report.
    #[test]
    fn removed_ioport_write_only() {
        let space = read_anchor(SPACE);
        assert!(space.contains("report.removed_ioport = true;"), "destroy sweep flag write gone");
        assert_eq!(
            space.matches("report.removed_ioport").count(),
            1,
            "DestroyCspaceReport.removed_ioport gained a read — re-aim the finding"
        );
        for n in [
            "let _ = crate::cap::space::destroy_cspace_handle(",
            "if let Err(err) = crate::cap::space::destroy_cspace(",
        ] {
            let n_all = count_in(&["kernel/src"], n);
            assert!(n_all >= 1, "destroy-report discard pattern `{n}` gone");
        }
    }

    /// (v) R-CLASS-REV-CORR-1-3 — the cross-root enable arm: the
    /// isolation check's REVOKE-right alternative and the door's direct
    /// `allowed_io_ranges` write.
    #[test]
    fn cross_root_enable_arm() {
        let h = read_anchor(HELPERS);
        let body = fn_body(&h, "fn ensure_tcb_target_isolation(");
        assert!(
            body.contains("CapRights::REVOKE") && body.contains("caller_root") && body.contains("target_root"),
            "cross-root REVOKE arm gone — re-file R-CLASS-REV-CORR-1-3 as closed"
        );
        let sc = read_anchor(SYSCALL);
        // The door writes the target's ranges directly; it must not
        // silently grow a sweep call that would change the finding.
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 12000.min(sc.len() - en)];
        assert!(arm.contains("allowed_io_ranges"), "enable arm lost its ranges write");
        assert!(
            !arm.contains("recompute_ioport_ranges"),
            "enable arm grew a sweep call — re-aim the finding"
        );
    }

    /// (vi) R-CLASS-REV-CORR-1-4 — `free_slots` retires slots with no
    /// epoch bump; the only bump call sites remain insert + remove.
    #[test]
    fn free_slots_off_epoch() {
        let cn = read_anchor(CNODE);
        let body = fn_body(&cn, "fn free_slots(");
        assert!(
            !body.contains("cap_mutation_epoch") && !body.contains("bump_cap"),
            "free_slots grew an epoch bump — re-file R-CLASS-REV-CORR-1-4 as closed"
        );
        assert_eq!(
            cn.matches("bump_cap_mutation_epoch();").count(),
            2,
            "bump census in cnode.rs drifted — a new seal site or a removed one"
        );
        assert_eq!(
            count_in(&["kernel/src"], "bump_cap_mutation_epoch();"),
            2,
            "bump call census drifted — a path beyond insert/remove seals now"
        );
    }

    /// (vii) R-CLASS-REV-CORR-1-5 — exactly three `cspace_root` field
    /// writes exist: the funnel inside `set_cspace` and the two
    /// bringup-self-tests-gated bypasses.
    #[test]
    fn cspace_root_write_census() {
        assert_eq!(
            count_in(&["kernel/src"], ".cspace_root = "),
            3,
            "cspace_root write census drifted — a new bypass or a re-funneled site"
        );
        let sm = read_anchor(SCHED_MOD);
        assert!(sm.contains("tcb.cspace_root = Some(own_root);"), "sched/mod.rs self-test write gone");
        let sc = read_anchor(SYSCALL);
        assert!(sc.contains("tcb.cspace_root = previous_root;"), "mod.rs self-test restore gone");
    }

    /// (viii) Corrective doc overclaims pinned at the verbatim text —
    /// both sentences stand in `docs/a-class-rev-corr.md` at review HEAD.
    #[test]
    fn corrective_overclaim_needles() {
        // The doc wraps mid-phrase — match on a whitespace-stripped flat.
        let d = read_anchor(CORR_MD)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        for n in [
            "thefinalonestillstamps",
            "convergencefollowsthelastwriter",
            "theonlypathsthatinstallorretireacapability",
            "mintedonlyfromthecurrentroot",
        ] {
            assert!(d.contains(n), "corrective doc claim `{n}` reworded — re-derive the findings");
        }
    }

    /// (ix) Re-aim census — this lane's markers meet the floor and the
    /// prior lanes' markers are untouched.
    #[test]
    fn re_aim_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let (mut mine, mut prior) = (0usize, 0usize);
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    mine += t.matches("Re-aim (class-rev-corr-rev-1)").count();
                    prior += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        assert!(mine >= 130, "class-rev-corr-rev-1 re-aim census under-counted: {mine}");
        assert!(prior >= 150, "a-class-rev-corr markers regressed: {prior}");
        // The reviewed file's own END admits stand.
        let ca = read_anchor("kernel/tests/r01a-host/src/r_class_rev1.rs");
        assert!(ca.contains("class-rev-corr-rev-1"), "r_class_rev1 END pins not re-aimed");
    }

    /// (x) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class-rev-corr-rev-1 |"),
            "class-rev-corr-rev-1 row not last: {last}"
        );
        assert_eq!(
            led.lines().filter(|l| l.starts_with("| class-rev-corr-rev-1 |")).count(),
            1
        );
        // Prior END rows preserved.
        for r in ["| rev-class-1 |", "| a-class-rev-corr |"] {
            assert!(
                led.lines().any(|l| l.starts_with(r)),
                "prior ledger row `{r}` vanished"
            );
        }
        let sc = read_anchor(SIDECAR);
        for n in ["test result: ok.", "PASS: frozen surface identical", "Finished `dev` profile"] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib.lines().filter(|l| l.starts_with("pub mod ")).last().unwrap();
        assert_eq!(last_mod, "pub mod r_class_rev_corr_rev1;");
    }

    /// (xi) kernel/src recount — this lane adds no kernel/src bytes; the
    /// cells stay at the corrective's re-derived truth.
    #[test]
    fn recount_cells_unchanged() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let b = std::fs::read(&p).unwrap();
                    loc += b.iter().filter(|&&c| c == b'\n').count();
                    let t = String::from_utf8_lossy(&b);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!((files, loc, unsafe_n, asm_n), (246, 148_238, 571, 135),
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}");
    }
}
