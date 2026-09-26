//! Lane `rev/class-rrc` (r_class_rrc_rev1): the adversarial REVIEW of
//! corrective `8ecd871c` on `corr/class-rrc` (`a-class-rrc-corr`,
//! closing R-CLASS-REV-CORR-1-1..5 from `docs/class-rev-corr-rev-1.md`).
//! Verdict at review HEAD: `findings-filed` — **0c/1M/1m/3n**. All five
//! closures land at the mechanism level; five findings are filed
//! (R-CLASS-RRC-REV-1-1..5): the epoch still starves under unprivileged
//! cnode churn (`free_slots` bumps unconditionally), the fail-closed
//! tail mass-clears every captured thread's ranges with no restamp, the
//! `moved_ioport` probe/move pair runs under two `CAP_SPACE` holds, the
//! cross-root enable coverage check is TOCTOU against its later write,
//! and `removed_ioport` misses the destroyed tree's own slots (latent).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/class-rrc-rev-1.md";
    const CORR_MD: &str = "docs/a-class-rrc-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class-rrc-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";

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

    /// (i) Report shapes: the review report stands at its HEAD verdict
    /// and the corrective report it reviews names the five closures.
    #[test]
    fn report_shape() {
        let d = read_anchor(REPORT_MD);
        for n in [
            "class-rrc-rev-1",
            "rev/class-rrc",
            "findings-filed",
            "0c/1M/1m/3n",
            "R-CLASS-RRC-REV-1-1",
            "R-CLASS-RRC-REV-1-2",
            "R-CLASS-RRC-REV-1-3",
            "R-CLASS-RRC-REV-1-4",
            "R-CLASS-RRC-REV-1-5",
        ] {
            assert!(d.contains(n), "review report missing `{n}`");
        }
        let c = read_anchor(CORR_MD);
        for n in [
            "a-class-rrc-corr",
            "corr/class-rrc",
            "R-CLASS-REV-CORR-1-1",
            "R-CLASS-REV-CORR-1-5",
        ] {
            assert!(c.contains(n), "corrective report missing `{n}`");
        }
    }

    /// (ii) Closures stand — the corrective's mechanism is present as
    /// claimed: the IoPort epoch static and its kind-gated seals, the
    /// Phase-2 in-hold read, the Phase-3 triple gate, the fail-closed
    /// tail, the caller census (7), the destroy-report consumers (3),
    /// the cross-root gate, and the `.cspace_root =` census (2).
    #[test]
    fn closures_stand() {
        let space = read_anchor(SPACE);
        for n in ["IOPORT_MUTATION_EPOCH", "ioport_mutation_epoch()", "bump_ioport_mutation_epoch()"] {
            assert!(space.contains(n), "space.rs missing `{n}`");
        }
        let cn = read_anchor(CNODE);
        let ins = fn_body(&cn, "pub fn insert(");
        assert!(ins.contains("cap.cap_type == CapType::IoPort"), "insert lost its IoPort gate");
        let rem = fn_body(&cn, "pub fn remove(");
        assert!(rem.contains("old_cap.cap_type == CapType::IoPort"), "remove lost its IoPort gate");
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        for n in [
            "tcb.generation == generation",
            "tcb.cspace_root.as_ref().map(|cap| cap.object_handle()) == root",
            "ioport_mutation_epoch() == epoch",
        ] {
            assert!(body.contains(n), "Phase-3 gate missing `{n}`");
        }
        assert!(
            body.contains("let space = crate::cap::space::CAP_SPACE.lock();")
                && body.contains("epoch = crate::cap::space::ioport_mutation_epoch();"),
            "Phase-2 epoch read not inside the CAP_SPACE hold"
        );
        assert_eq!(
            body.matches("ioport_mutation_epoch() == epoch").count(),
            2,
            "epoch gate count drifted — an unconditional stamp appeared or a gate vanished"
        );
        assert_eq!(
            count_in(&["kernel/src"], "recompute_ioport_ranges();"),
            7,
            "recompute_ioport_ranges caller census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], "report.removed_ioport {"),
            3,
            "removed_ioport consumer census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], ".cspace_root = "),
            2,
            "cspace_root write census drifted — a new bypass appeared"
        );
    }

    /// (iii) R-CLASS-RRC-REV-1-1 — defective shape pinned: `free_slots`
    /// seals the IoPort epoch UNCONDITIONALLY, and the aborting-retype /
    /// reclaim / destroy paths reach it through `clear_registry_object`
    /// → `CNode::drop` with no IoPort involvement — so the claimed
    /// IoPort scoping does not stop unprivileged starvation.
    #[test]
    fn epoch_starvable_via_free_slots() {
        let cn = read_anchor(CNODE);
        let body = fn_body(&cn, "fn free_slots(");
        // The bump pair fires after the pool zeroing with no kind gate —
        // a non-IoPort cnode retirement retires an in-flight sweep.
        assert!(
            body.contains("bump_cap_mutation_epoch();\n    crate::cap::space::bump_ioport_mutation_epoch();"),
            "free_slots bump pair not unconditional"
        );
        let drop_body = fn_body(&cn, "fn drop(&mut self)");
        assert!(drop_body.contains("free_slots(self.pool_index)"), "CNode::drop no longer funnels free_slots");
        // The unprivileged bump source: a FAILED retype clears a freshly
        // allocated cnode object, dropping it through `free_slots`.
        let space = read_anchor(SPACE);
        let cr = fn_body(&space, "fn clear_registry_object(");
        assert!(
            cr.contains("CapType::CNode => clear!(self.cnodes)") && cr.contains("slot.object = None"),
            "abort_retype's cnode drop path moved"
        );
        let ab = fn_body(&space, "fn abort_retype(");
        assert!(ab.contains("clear_registry_object(cap_type, handle)"), "abort_retype lost its cnode clear");
        // The overclaimed sentence stands verbatim in the corrective doc.
        let d = read_anchor(CORR_MD)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        assert!(
            d.contains("threadspammingcapopscannolongerstarvetheretrywindow"),
            "corrective doc no longer carries the overclaim"
        );
    }

    /// (iv) R-CLASS-RRC-REV-1-2 — defective shape pinned: the exhaustion
    /// tail clears EVERY captured thread's ranges (all of
    /// `thread_roots`, not a scoped subset) and no door re-stamps them —
    /// the sweep-caller census is the remove-side set only.
    #[test]
    fn exhaustion_tail_mass_clears_no_restamp() {
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        assert!(body.contains("if attempt + 1 == IOPORT_RECOMPUTE_ATTEMPTS"), "tail gate moved");
        let tail = &body[body.find("if attempt + 1 == IOPORT_RECOMPUTE_ATTEMPTS").unwrap()..];
        // The clear iterates every captured thread — not the ones the
        // mutation actually raced — and revalidates only generation+root
        // (no epoch check in the tail closure).
        assert!(
            tail.contains("for i in 0..thread_count")
                && tail.contains("[None; crate::sched::tcb::MAX_IO_RANGES];")
                && !tail.contains("ioport_mutation_epoch()"),
            "exhaustion tail is not the unscoped mass-clear"
        );
        // No restamp: the seven callers are the remove-side doors plus
        // self-tests; install-side doors (mint/copy/retype/move-IN) and
        // cnode-lifecycle churn never re-run the sweep.
        assert_eq!(count_in(&["kernel/src"], "recompute_ioport_ranges();"), 7, "caller census moved");
        let d = read_anchor(CORR_MD)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        assert!(
            d.contains("theracingmutation'sowndoorre-runsthesweeptorestorelegitimategrants"),
            "corrective doc no longer carries the restamp claim"
        );
    }

    /// (v) R-CLASS-RRC-REV-1-3 — defective shape pinned: the MOVE arm
    /// probes `moved_ioport` via `lookup_cap` BEFORE the separate-hold
    /// `move_cap_between_slots` — the flag and the mutation are not
    /// serialized under one `CAP_SPACE` hold.
    #[test]
    fn move_probe_move_two_hold_toctou() {
        let sc = read_anchor(SYSCALL);
        let mv = sc.find("SYS_CNODE_MOVE").expect("MOVE arm gone");
        let rv = sc.find("SYS_CNODE_REVOKE").expect("REVOKE arm gone");
        assert!(mv < rv, "door order drifted");
        let arm = &sc[mv..rv];
        let probe = arm.find("lookup_cap(&root, frame.rdi)").expect("pre-move probe gone");
        let mv_call = arm.find("move_cap_between_slots(").expect("move call gone");
        assert!(probe < mv_call, "probe/move order drifted");
        // The flag is read from the probe's resolution, not returned by
        // the in-hold move — the TOCTOU the finding files.
        assert!(
            arm.contains("let moved_ioport = crate::cap::space::lookup_cap(&root, frame.rdi)"),
            "moved_ioport no longer a pre-move probe"
        );
    }

    /// (vi) R-CLASS-RRC-REV-1-4 — defective shape pinned: the cross-root
    /// coverage check computes `covered` under a `CAP_SPACE` hold that
    /// ends before the `with_tcb_mut` stamp.
    #[test]
    fn cross_root_coverage_toctou() {
        let sc = read_anchor(SYSCALL);
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 12000.min(sc.len() - en)];
        let covered = arm.find("let covered = {").expect("coverage block gone");
        let write = arm.find("with_tcb_mut(target_idx").expect("ranges write gone");
        assert!(
            covered < write,
            "coverage check no longer precedes the separate-hold write"
        );
        assert!(
            arm.contains("ioport_ranges_for_root(target_root.id)")
                && arm.contains("s <= start && end <= e"),
            "coverage predicate moved"
        );
    }

    /// (vii) R-CLASS-RRC-REV-1-5 — defective shape pinned: the flag is
    /// written exactly once, inside the foreign-cspace total sweep; the
    /// Phase-2b tree-clear loop (`cnode.remove(i)` on the destroyed
    /// tree's own slots) carries no `removed_ioport` write.
    #[test]
    fn removed_ioport_flag_misses_tree_slots() {
        let space = read_anchor(SPACE);
        assert_eq!(
            space.matches("report.removed_ioport = true;").count(),
            1,
            "a second flag site appeared — the tree-clear gap closed or drifted"
        );
        // The flag write sits inside the total sweep over `space.cnodes`
        // (foreign corpses), after the tree's own slots were cleared.
        let sweep = space.find("for cnode_slot in space.cnodes.iter_mut()").expect("total sweep gone");
        let flag = space.find("report.removed_ioport = true;").expect("flag write gone");
        assert!(sweep < flag, "flag write moved out of the total sweep");
    }

    /// (viii) Re-aim census — this lane's markers meet the floor and the
    /// prior lanes' markers are untouched.
    #[test]
    fn re_aim_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let (mut mine, mut rrc, mut crcr, mut prior) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    mine += t.matches("Re-aim (class-rrc-rev-1)").count();
                    rrc += t.matches("Re-aim (a-class-rrc-corr)").count();
                    crcr += t.matches("Re-aim (class-rev-corr-rev-1)").count();
                    prior += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        assert!(mine >= 1, "class-rrc-rev-1 re-aim census under-counted: {mine}");
        assert!(rrc >= 1, "a-class-rrc-corr markers regressed: {rrc}");
        assert!(crcr >= 130, "class-rev-corr-rev-1 markers regressed: {crcr}");
        assert!(prior >= 150, "a-class-rev-corr markers regressed: {prior}");
    }

    /// (ix) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class-rrc-rev-1 |"),
            "class-rrc-rev-1 row not last: {last}"
        );
        assert_eq!(
            led.lines().filter(|l| l.starts_with("| class-rrc-rev-1 |")).count(),
            1
        );
        for r in ["| rev-class-1 |", "| a-class-rev-corr |", "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |"] {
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
        assert_eq!(last_mod, "pub mod r_class_rrc_rev1;");
    }

    /// (x) kernel/src recount — this lane edits no kernel/src; the cells
    /// must equal the corrective's HEAD values (re-derived there).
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
        assert_eq!((files, loc, unsafe_n, asm_n), (246, 148_366, 571, 135),
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}");
    }
}
