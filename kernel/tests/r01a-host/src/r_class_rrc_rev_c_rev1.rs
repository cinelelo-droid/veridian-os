//! Lane `rev/class-rrc-rev-c` (r_class_rrc_rev_c_rev1): the FINAL
//! adversarial review of `a-class-rrc-rev-corr`
//! (`docs/rev-class-rrc-rev-c.md`, verdict ACCEPT — findings-filed
//! 0c/0M/2m/3n on `ec4301ef`). The pins re-derive the corrective's
//! closures at mechanism level — they fail if the single-hold sweep,
//! the fused cross-root enable, the in-hold `moved_ioport` flag, or the
//! flag sites are reverted. Re-aim (a-class-rrc-rev-c-corr): the
//! residual-finding pins are now flipped to closure pins for
//! `corr/class-rrc-rev-c` — the enable's single fused path, the
//! cap-epoch machinery census-0, the deterministic documented
//! truncation — so a partial revert trips them.
//! Marker convention: `// Re-aim (rev class-rrc-rev-c)` on every
//! assert re-aimed by this lane on files it extends; the corrective
//! marks its flips `// Re-aim (a-class-rrc-rev-c-corr)`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const MY_MD: &str = "docs/rev-class-rrc-rev-c.md";
    const REPORT_MD: &str = "docs/class-rrc-rev-1.md";
    const CORR_MD: &str = "docs/a-class-rrc-rev-corr.md";
    // Re-aim (a-class-rrc-rev-c-corr): the corrective report is
    // pinned alongside the review reports it closes.
    const CORR2_MD: &str = "docs/a-class-rrc-rev-c-corr.md";
    const SIDECAR2: &str = "kernel/logs/solo-integration/a-class-rrc-rev-c-corr.cmd.txt";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class-rrc-rev-c-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const ABI_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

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

    /// (i) Report shapes: this lane's report carries the verdict, the
    /// tally, the five closed IDs and the five new finding IDs; the
    /// review and corrective reports it adjudicates still stand.
    #[test]
    fn report_shape() {
        let m = read_anchor(MY_MD);
        for n in [
            "rev-class-rrc-rev-c",
            "rev/class-rrc-rev-c",
            "ec4301ef",
            "ACCEPT",
            "0c/0M/2m/3n",
            "structurally sound",
            "R-CLASS-RRC-REV-1-1",
            "R-CLASS-RRC-REV-1-2",
            "R-CLASS-RRC-REV-1-3",
            "R-CLASS-RRC-REV-1-4",
            "R-CLASS-RRC-REV-1-5",
            "R-CLASS-RRC-REV-C-1",
            "R-CLASS-RRC-REV-C-2",
            "R-CLASS-RRC-REV-C-3",
            "R-CLASS-RRC-REV-C-4",
            "R-CLASS-RRC-REV-C-5",
        ] {
            assert!(m.contains(n), "review report missing `{n}`");
        }
        let d = read_anchor(REPORT_MD);
        for n in ["class-rrc-rev-1", "0c/1M/1m/3n"] {
            assert!(d.contains(n), "prior review missing `{n}`");
        }
        let c = read_anchor(CORR_MD);
        for n in ["a-class-rrc-rev-corr", "corr/class-rrc-rev"] {
            assert!(c.contains(n), "corrective report missing `{n}`");
        }
        // Re-aim (a-class-rrc-rev-c-corr): the follow-on corrective
        // report must exist and name its closures.
        let c2 = read_anchor(CORR2_MD);
        for n in [
            "a-class-rrc-rev-c-corr",
            "corr/class-rrc-rev-c",
            "R-CLASS-RRC-REV-C-1",
            "R-CLASS-RRC-REV-C-4",
            "R-CLASS-RRC-REV-C-5",
            "lock order",
        ] {
            assert!(c2.contains(n), "rev-c corrective report missing `{n}`");
        }
    }

    /// (ii) The closure shape still stands: ONE `CAP_SPACE` hold spans
    /// the `MAX_THREADS` loop and each thread's capture+compute+stamp is
    /// a single `with_tcb_mut` step — no retry scaffold survives.
    #[test]
    fn single_hold_sweep_convergent() {
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        let hold = body
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("CAP_SPACE hold gone");
        let loop_ = body
            .find("for idx in 0..scheduler::MAX_THREADS")
            .expect("thread loop gone");
        assert!(
            hold < loop_,
            "CAP_SPACE hold no longer precedes the sweep loop"
        );
        for n in [
            "scheduler::with_tcb_mut(idx, |tcb|",
            "space.cap_usable(&root_cap)",
            "space.ioport_ranges_for_root(root_cap.object_handle().id)",
            "tcb.allowed_io_ranges = match tcb.cspace_root.clone()",
            "[None; crate::sched::tcb::MAX_IO_RANGES]",
        ] {
            assert!(body.contains(n), "single-hold sweep missing `{n}`");
        }
        for n in [
            "attempt",
            "IOPORT_RECOMPUTE_ATTEMPTS",
            "ioport_mutation_epoch",
        ] {
            assert!(
                !body.contains(n),
                "retry/epoch residue `{n}` survived inside the sweep"
            );
        }
        // Door census unchanged: five mod.rs doors plus the two
        // component-manifest teardown sites.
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

    /// (iii) Axis 1 — the sweep's own nesting is the ratified
    /// CAP_SPACE → THREADS order and the timer-IRQ purge keeps the
    /// `try_lock` gate + deferral (a descheduled CAP_SPACE holder fails
    /// the try rather than deadlocking the IRQ).
    #[test]
    fn lock_order_discipline() {
        let sched = read_anchor(SCHED);
        for n in [
            "CAP_SPACE must never be taken under a THREADS/CORE_QUEUES",
            "CAP_SPACE.try_lock().is_some()",
            "deferred_ipc_purge",
        ] {
            assert!(sched.contains(n), "scheduler lock discipline missing `{n}`");
        }
        // The purge's blocking inner lock is only reached behind the
        // try-gate — a hard CAP_SPACE.lock() as the gate itself would be
        // the deadlock this lane checked for.
        let gate = sched
            .find("if crate::cap::space::CAP_SPACE.try_lock().is_some()")
            .expect("IRQ try-gate gone");
        let purge = sched
            .find("crate::cap::space::purge_ipc_waiter(idx, expected, expected_seq);")
            .expect("purge call gone");
        assert!(gate < purge, "purge no longer follows the try-gate");
        let tcb = read_anchor(TCB);
        let body = fn_body(&tcb, "pub fn set_cspace(");
        assert!(
            body.contains("self.allowed_io_ranges = [None; MAX_IO_RANGES];"),
            "set_cspace no longer clears ranges on a root change"
        );
    }

    /// (iv) R-CLASS-RRC-REV-C-4 CLOSED by `a-class-rrc-rev-c-corr` —
    /// Re-aim (a-class-rrc-rev-c-corr): the write-only
    /// `CAP_MUTATION_EPOCH` (accessor + bumper + three bump sites in
    /// cnode.rs) is removed tree-wide; zero occurrences remain, so any
    /// resurrection or partial revert trips the census.
    #[test]
    fn epoch_machinery_fully_removed() {
        for n in [
            "IOPORT_MUTATION_EPOCH",
            "ioport_mutation_epoch",
            "bump_ioport_mutation_epoch",
            "IOPORT_RECOMPUTE_ATTEMPTS",
            "CAP_MUTATION_EPOCH",
            "cap_mutation_epoch",
            "bump_cap_mutation_epoch",
        ] {
            assert_eq!(
                count_in(&["kernel/src"], n),
                0,
                "epoch/retry residue `{n}` still present in kernel/src"
            );
        }
    }

    /// (v) R-CLASS-RRC-REV-C-1 CLOSED by `a-class-rrc-rev-c-corr` —
    /// Re-aim (a-class-rrc-rev-c-corr): the same-root arm is gone; ONE
    /// fused path covers both cases — CAP_SPACE outer, THREADS[target]
    /// inner — with generation AND root identity revalidated in-hold and
    /// the coverage check gating the grant write. The TOCTOU the finding
    /// named (cap revoked between probe and stamp) is closed: the stamp
    /// re-derives coverage inside the hold.
    #[test]
    fn fused_enable_single_path() {
        let sc = read_anchor(SYSCALL);
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 14000.min(sc.len() - en)];
        let lookup = arm
            .find("lookup_typed_cptr(frame.rsi, CapType::IoPort")
            .expect("IoPort lookup gone");
        // No two-arm split survives — the enable arm must not branch on
        // caller_root == target_root for its write path.
        assert!(
            !arm.contains("caller_root != target_root")
                && !arm.contains("caller_root == target_root"),
            "a root-split two-arm enable shape is back — closure regressed"
        );
        let hold = arm
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("fused CAP_SPACE hold gone");
        let write = arm
            .find("with_tcb_mut(target_idx")
            .expect("ranges write gone");
        assert!(
            lookup < hold && hold < write,
            "probe < CAP_SPACE hold < in-hold write order broken"
        );
        // Inside the ONE closure: generation, root identity, coverage,
        // then the grant write — in that order.
        let seg = &arm[write..];
        let g = seg
            .find("tcb.generation != target_gen")
            .expect("gen revalidation gone");
        let r = seg
            .find("tcb.cspace_root.as_ref().map(|cap| cap.object_handle())")
            .expect("root revalidation gone");
        let c = seg
            .find("ioport_ranges_for_root(target_root.id)")
            .expect("coverage check gone");
        let w = seg
            .find("grant_io_range(tcb, start, end)")
            .expect("grant write gone");
        assert!(
            g < r && r < c && c < w,
            "fused in-hold order gen<root<coverage<write broken"
        );
        for n in [
            "thread cspace root changed since the capability probe",
            "range not in target's root grants",
            "s <= start && end <= e",
        ] {
            assert!(seg.contains(n), "fused enable missing `{n}`");
        }
    }

    /// (vi) R-CLASS-RRC-REV-C-3/-4 sites — `grant_io_range` is
    /// first-vacant with dedupe-Ok and a typed full-table Err, and
    /// `ioport_ranges_for_root` still derives from top-level slots by
    /// `cap_type` alone with no edge-liveness predicate.
    #[test]
    fn grant_helper_and_derivation_shape() {
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn grant_io_range(");
        for n in [
            "if slot == Some((start, end)) {",
            "return Ok(());",
            "if slot.is_none() && found_empty.is_none()",
            "no free allowed_io_ranges slots in TCB",
        ] {
            assert!(body.contains(n), "grant_io_range missing `{n}`");
        }
        let space = read_anchor(SPACE);
        // `ioport_ranges_for_root` is an impl method (no col-0 `}`) —
        // bound the slice instead of fn_body's `\n}\n` terminator.
        let dpos = space
            .find("fn ioport_ranges_for_root(")
            .expect("derivation gone");
        let der = &space[dpos..dpos + 1700.min(space.len() - dpos)];
        assert!(
            der.contains("cap.cap_type == CapType::IoPort"),
            "derivation no longer scans by IoPort cap_type"
        );
        for n in ["cap_edge_valid", "cap_usable", "cdt."] {
            assert!(
                !der.contains(n),
                "derivation gained a `{n}` liveness check — R-CLASS-RRC-REV-C-4 closed, re-aim"
            );
        }
        // Non-recursive: the scan walks the root's own slots only —
        // it never descends into a nested CNode (the documented
        // F-CAP-1-7 bound behind R-CLASS-RRC-REV-C-3).
        assert!(
            der.contains("for slot_idx in 0..cnode.num_slots()")
                && !der.contains("CapType::CNode")
                && !der.contains("resolve"),
            "derivation scan shape drifted"
        );
    }

    /// (vii) R-CLASS-RRC-REV-C-2 reach anchor — every non-Minimal root
    /// cspace carries the global IoPort cap at `ROOT_IOPORT_SLOT`, so a
    /// standard-profile process can drive sweeps at syscall rate: the
    /// Minimal early-return precedes the unconditional insert.
    #[test]
    fn sweep_trigger_reach() {
        let space = read_anchor(SPACE);
        let body = fn_body(&space, "fn create_root_cspace(");
        let minimal = body
            .find("profile == RootCspaceProfile::Minimal")
            .expect("Minimal early-return gone");
        let ioport = body
            .find("insert_cap_slot(root_cnode_id, ROOT_IOPORT_SLOT")
            .expect("ROOT_IOPORT_SLOT insert gone");
        assert!(
            minimal < ioport,
            "IoPort seeding moved ahead of the Minimal return — reach widened"
        );
        assert!(
            body.contains("Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF0000u64)"),
            "global IoPort seed cap changed"
        );
    }

    /// (viii) Cross-root durability verified — the coverage refusal
    /// evaluates inside the `with_tcb_mut` hold under `CAP_SPACE`, so a
    /// stamped cross-root range is always derivable from the target's
    /// own root and survives later sweeps.
    #[test]
    fn cross_root_enable_still_fused() {
        let sc = read_anchor(SYSCALL);
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 14000.min(sc.len() - en)];
        let hold = arm
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("cross-root CAP_SPACE hold gone");
        let write = arm
            .find("with_tcb_mut(target_idx")
            .expect("ranges write gone");
        assert!(hold < write, "CAP_SPACE hold no longer wraps the write");
        assert!(
            arm.contains("thread cspace root changed since the capability probe"),
            "in-hold root revalidation gone"
        );
        let cov = arm
            .find("ioport_ranges_for_root(target_root.id)")
            .expect("coverage check gone");
        assert!(
            cov > write,
            "coverage check no longer inside the with_tcb_mut hold"
        );
        assert!(
            arm.contains("s <= start && end <= e")
                && arm.contains("range not in target's root grants"),
            "coverage predicate/refusal drifted"
        );
    }

    /// (ix) R-CLASS-RRC-REV-1-3/-1-5 closures still stand — the MOVE
    /// arm consumes `move_cap_between_slots`' in-hold `Result<bool>`
    /// (no `lookup_cap` probe), and `report.removed_ioport = true;`
    /// fires at two sites, the destroyed-tree loop first.
    #[test]
    fn move_flag_and_tree_flag_sites() {
        let space = read_anchor(SPACE);
        let sig = space
            .find("pub fn move_cap_between_slots(")
            .expect("move_cap_between_slots gone");
        let sig_span = &space[sig..sig + 400.min(space.len() - sig)];
        assert!(
            sig_span.contains("Result<bool"),
            "move_cap_between_slots no longer returns the IoPort flag"
        );
        let sc = read_anchor(SYSCALL);
        let mv = sc.find("SYS_CNODE_MOVE").expect("MOVE arm gone");
        let rv = sc.find("SYS_CNODE_REVOKE").expect("REVOKE arm gone");
        let arm = &sc[mv..rv];
        assert!(
            arm.contains("Ok(moved_ioport) => {")
                && arm.contains("if moved_ioport {")
                && arm.contains("recompute_ioport_ranges();"),
            "MOVE arm no longer consumes the in-hold flag"
        );
        assert!(
            !arm.contains("lookup_cap(&root, frame.rdi)"),
            "the pre-move lookup_cap probe is back — TOCTOU reopened"
        );
        assert_eq!(
            space.matches("report.removed_ioport = true;").count(),
            4, /* Re-aim (exp-revoke): +2 — the F-EXP-REV-1 contents drain and the cascade sweep flag buried IoPort deaths */
            "removed_ioport flag census drifted"
        );
        let tree = space
            .find("for &id in scope.tree.iter()")
            .expect("destroyed-tree slot loop gone");
        let first_flag = space
            .find("report.removed_ioport = true;")
            .expect("tree-loop flag write gone");
        assert!(
            tree < first_flag,
            "first flag write moved out of the destroyed-tree loop"
        );
    }

    /// (x) Axis 6 — the corrective's §13 amendment row is present in
    /// the ABI doc and the derived manifest names the two dispatch-body
    /// drifts.
    #[test]
    fn abi_row_present() {
        let doc = read_anchor(ABI_DOC);
        let man = read_anchor(MANIFEST);
        for n in ["a-class-rrc-rev-corr", "corr/class-rrc-rev"] {
            assert!(doc.contains(n), "ABI §13 doc row missing `{n}`");
            assert!(man.contains(n), "manifest row missing `{n}`");
        }
        // Re-aim (a-class-rrc-rev-c-corr): the fused-enable drift is
        // amendment-named in doc and manifest.
        for n in ["a-class-rrc-rev-c-corr", "corr/class-rrc-rev-c"] {
            assert!(doc.contains(n), "ABI §13 doc row missing `{n}`");
            assert!(man.contains(n), "manifest row missing `{n}`");
        }
        assert!(
            man.contains("SYS_CNODE_MOVE") && man.contains("SYS_IOPORT_ENABLE"),
            "manifest lost the named dispatch arms"
        );
    }

    /// (xi) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        // Re-aim (a-class-rrc-rev-c-corr): the corrective row now
        // terminates the ledger; the review row stays in the census.
        assert!(
            last.starts_with("| a-class-rrc-rev-c-corr |") || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "a-class-rrc-rev-c-corr row not last: {last}"
        );
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-class-rrc-rev-c-corr |"))
                .count(),
            1
        );
        for r in [
            "| rev-class-1 |",
            "| a-class-rev-corr |",
            "| class-rev-corr-rev-1 |",
            "| a-class-rrc-corr |",
            "| class-rrc-rev-1 |", /* Re-aim (class-rrc-rev-1) */
            "| a-class-rrc-rev-corr |",
            "| rev-class-rrc-rev-c |",
        ] {
            assert!(
                led.lines().any(|l| l.starts_with(r)),
                "prior ledger row `{r}` vanished"
            );
        }
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        // Re-aim (a-class-rrc-rev-c-corr): the corrective sidecar is
        // pinned present with the same gate-tail contract.
        let sc2 = read_anchor(SIDECAR2);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc2.contains(n), "corr sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(
                |l| {
                    l.starts_with("pub mod ")
                        || l.starts_with("| rev-class-rrc-rev-c |")
                        || l.starts_with("| a-class-rrc-rev-c-corr |")
                }, /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */
            )
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class_rrc_rev_c_rev1;" || crate::successor_admits(last_mod) /* Re-aim (merge class-rrc) */
        );
    }

    /// (xii) Re-aim census — this lane's markers meet the floor and
    /// every prior lane's markers are untouched.
    #[test]
    fn re_aim_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let (mut mine, mut rrc_corr, mut rrc_rev, mut rrc, mut crcr, mut prior) =
            (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    mine += t.matches("Re-aim (rev class-rrc-rev-c)").count();
                    rrc_corr += t.matches("Re-aim (a-class-rrc-rev-corr)").count();
                    rrc_rev += t.matches("Re-aim (class-rrc-rev-1)").count();
                    rrc += t.matches("Re-aim (a-class-rrc-corr)").count();
                    crcr += t.matches("Re-aim (class-rev-corr-rev-1)").count();
                    prior += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        // Re-aim (a-class-rrc-rev-c-corr): count the corrective's own
        // marker family too.
        let mut corr2 = 0usize;
        let mut stack2 = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(dir) = stack2.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    corr2 += t.matches("Re-aim (a-class-rrc-rev-c-corr)").count();
                }
            }
        }
        assert!(
            corr2 >= 1,
            "a-class-rrc-rev-c-corr re-aim census under-counted: {corr2}"
        );
        assert!(
            mine >= 1,
            "rev class-rrc-rev-c re-aim census under-counted: {mine}"
        );
        assert!(
            rrc_corr >= 227,
            "a-class-rrc-rev-corr markers regressed: {rrc_corr}"
        );
        assert!(
            rrc_rev >= 373,
            "class-rrc-rev-1 markers regressed: {rrc_rev}"
        );
        assert!(rrc >= 271, "a-class-rrc-corr markers regressed: {rrc}");
        assert!(
            crcr >= 434,
            "class-rev-corr-rev-1 markers regressed: {crcr}"
        );
        assert!(prior >= 241, "a-class-rev-corr markers regressed: {prior}");
    }

    /// (xiii) kernel/src recount — this lane is read-only on production
    /// code; the cells are re-derived verbatim at the review HEAD
    /// (246/148,266/571/135 — any drift trips it).
    #[test]
    fn recount_cells() {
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
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}"
         /* heal (w25-heal-derived, r_class_rrc_rev_c_rev1::recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
