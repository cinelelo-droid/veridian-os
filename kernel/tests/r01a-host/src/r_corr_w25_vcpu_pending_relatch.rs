// SPDX-License-Identifier: MIT
//
//! Lane corr-w25-vcpu-pending-relatch: the corrective pass for the
//! w25-audit-vm-runloop consumed-pending/not-relatched family. The
//! record-only audit (merge `b33bba018`, PR #812) opened seven
//! findings F-VR-1..7; this lane heals the three in its dispatch:
//!
//! - F-VR-2 (n): the SVM `VINTR` bookkeeping swallowed both `Vmcb`
//!   write results through `let _ =` -- a refused
//!   `set_int_vector(0)`/`set_int_control(0)` left a delivered V_IRQ
//!   armed so the next entry re-injected the already-consumed
//!   vector. The clears now map through `svm_err_to_vmm` like every
//!   neighboring VMCB write.
//! - F-VR-3 (n): the SVM arm consumed `init_pending`/`pause_pending`
//!   before entry and never relatched them on a refused entry -- any
//!   post-consume `?` Err or `VM_SVM_EXIT_INVALID` dropped the
//!   door-committed INIT delivery and the pause fold silently; the
//!   VMX arm relatches both (F-VWS-8 heal, vmxrun.rs:1179-1191). The
//!   arm now carries `SvmEntryRelatch`, a Drop guard armed at the
//!   first consume that relatches both pendings on every
//!   post-consume Err leg and on `VM_SVM_EXIT_INVALID`; a real
//!   entry (any other exit code) disarms it, so the consume stays
//!   honest exactly when the entry ran.
//! - F-VR-4 (n): the ModelOnly arm consumed `staged_inject`/
//!   `staged_msr`/`staged_io` + the shared pending latch via
//!   `ptr::read`/`ptr::write` then discarded them through
//!   `let _ = (...)` -- a door-committed vector vanished uncounted,
//!   and `staged_inject_tail` was never consumed at all. The arm
//!   now drains the tail plus the head's `staged_inject_code`/
//!   `staged_inject_age` alongside and lands every occupied slot in
//!   the new `W17_MODEL_DROP` census -- the same W17 contract the
//!   hardware arms write through their defer/age paths.
//!
//! This module is the lane's declaration of record: it re-derives
//! every healed literal from `kernel/src/vm.rs`, verifies the audit
//! pin's `defect_vr*` asserts still stand verbatim (they flip green
//! on REAL literals, never edited asserts), verifies the audit
//! doc's Corrective addendum is append-only over the LANE_FORK
//! blob, checks the lane's frozen window (the audit pin untouched;
//! the ledger's only delta is the three F-VR assignee cells),
//! re-derives the LIVE census cells (TRACK-U `| ` rows /
//! `pub mod ` decls / `defect_` sites base+mine / kernel/src
//! dir_loc), and pins the lane's bookkeeping admits (END tracker
//! row, sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
//! evidence dir, .gitignore negations).
//!
//! LANE_FORK is the dispatch tip (`48e7b79ac`, the wave1-integration
//! merge of corr-w25-pmm-freedoc PR #813); LANE_HEAD is the frozen
//! commit asserting it, so the verified zero-edit surface stays
//! recoverable.

#[cfg(test)]
mod r_corr_w25_vcpu_pending_relatch {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_pending_relatch.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VCPU_PENDING_RELATCH.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-vcpu-pending-relatch.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-vcpu-pending-relatch";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const LANE_HEAD: &str = "eb79735e2";
    const LANE_FORK: &str = "48e7b79ac";
    const MARK: &str = "corr-w25-vcpu-pending-relatch";
    const ROW: &str = "corr-w25-vcpu-pending-relatch";
    const FINDINGS: [&str; 3] = ["F-VR-2", "F-VR-3", "F-VR-4"];
    const DEFECT_PINS: [&str; 3] = [
        "defect_vr2_svm_vintr_bookkeeping_checked",
        "defect_vr3_svm_relatches_entry_pendings",
        "defect_vr4_model_arm_accounts_consumed_inject",
    ];
    const FROZEN_PINS: [&str; 1] = [AUDIT_PIN];

    /// Byte offset of `needle` inside `hay`, asserted present.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A single TRACK-U ledger row by its `| lane |` stem.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("no TRACK-U row for lane {lane}"))
    }

    /// A single AUDIT_FINDINGS row by its `| F-.. |` id, scoped to
    /// the `### audit-vm-runloop` section (F-VR-* prefixes collide
    /// across lanes).
    fn ledger_row<'a>(ledger: &'a str, id: &str) -> &'a str {
        let section = &ledger[pos(ledger, "### audit-vm-runloop")..];
        section
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("no ledger row for {id}"))
    }

    /// Run `git <args>` in the pinned repo root and return stdout.
    /// Panics on non-zero so a missing blob/ref fails the pin.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).expect("utf8")
    }

    /// `git merge-base` short sha of two revs (proves the frozen tip
    /// IS this lane's fork point, not merely an ancestor chain).
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only LANE_FORK..LANE_HEAD -- <paths>` as a
    /// sorted vec. The pin diffs committed bytes, so the heals must
    /// be committed before the gate runs this pin.
    fn diff_names(a: &str, b: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{a}..{b}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = git(&args);
        let mut names: Vec<String> = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        names.sort();
        names
    }

    /// US-ASCII is the authored-file convention; the pin proves it
    /// instead of trusting it.
    fn assert_ascii(rel: &str) {
        let bytes = std::fs::read(anchor_path(rel)).expect("read authored file");
        assert!(bytes.is_ascii(), "{rel} is not US-ASCII");
    }

    /// The body of a col-0 free function (e.g. `fn svm_vcpu_run`),
    /// sliced to the next col-0 `fn` boundary.
    fn free_fn_body<'a>(text: &'a str, marker: &str) -> &'a str {
        let start = pos(text, marker);
        let rest = &text[start..];
        let end = rest[1..].find("\nfn ").map(|i| i + 1).unwrap_or(rest.len());
        &rest[..end]
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// Recursive wc-l over a directory's `.rs` files (the
    /// `kernel/src` census cell; non-UTF-8 files decode lossy).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// F-VR-2 heal: the VINTR bookkeeping's V_IRQ clears map through
    /// `svm_err_to_vmm` like every neighboring VMCB write -- the
    /// `let _ =` swallow is gone from the whole file, and the checked
    /// pair sits inside the `VM_SVM_EXIT_VINTR` leg ahead of the
    /// kick consume (F-VXD-3 ordering preserved).
    #[test]
    fn corr_vr2_vintr_clears_checked() {
        let vm = read_anchor(VM_RS);
        let body = free_fn_body(&vm, "fn svm_vcpu_run");
        for bad in [
            "let _ = vmcb.set_int_vector(0);",
            "let _ = vmcb.set_int_control(0);",
        ] {
            assert!(!vm.contains(bad), "swallowed Err still present: {bad}");
        }
        for good in [
            "vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;",
            "vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;",
        ] {
            assert!(body.contains(good), "healed literal missing: {good}");
        }
        // The clears still run inside the VINTR leg ahead of the
        // mid-flight kick consume.
        let vintr = pos(body, "if raw_exitcode == VM_SVM_EXIT_VINTR");
        let clear = pos(body, "vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;");
        let kick = pos(body, "kick_pending.swap(false");
        assert!(
            vintr < clear && clear < kick,
            "VINTR clears must stay inside the VINTR leg before the kick consume"
        );
    }

    /// F-VR-3 heal: the SVM arm relatches `init_pending`/
    /// `pause_pending` on a refused entry -- the `SvmEntryRelatch`
    /// Drop guard armed at the first consume covers every
    /// post-consume `?` Err leg and `VM_SVM_EXIT_INVALID`, and a real
    /// entry disarms it (the F-VWS-8 shape the VMX arm writes
    /// verbatim on its entry-fail leg).
    #[test]
    fn corr_vr3_svm_entry_relatch() {
        let vm = read_anchor(VM_RS);
        let body = free_fn_body(&vm, "fn svm_vcpu_run");
        for needle in [
            "struct SvmEntryRelatch",
            "impl Drop for SvmEntryRelatch",
            "init_pending = true",
            "pause_pending = true",
            "relatch.init = true",
            "relatch.pause = pause_consumed",
            "if raw_exitcode != VM_SVM_EXIT_INVALID {\n        relatch.armed = false;",
        ] {
            assert!(body.contains(needle), "relatch heal missing: {needle}");
        }
        // The consume sites still stand -- the guard restores the
        // fields, it does not replace the consume.
        assert!(body.contains("(*vcpu).init_pending = false;"));
        assert!(body.contains("(*vcpu).pause_pending = false;"));
        // The guard is armed from before the first consume until the
        // exit code is known.
        let decl = pos(body, "let mut relatch = SvmEntryRelatch");
        let init_consume = pos(body, "(*vcpu).init_pending = false;");
        let disarm = pos(body, "relatch.armed = false;");
        let exitcode = pos(body, "let raw_exitcode = vmcb.read_exitcode()");
        assert!(
            decl < init_consume && exitcode < disarm,
            "relatch guard must arm before the init consume and disarm after the exitcode read"
        );
        // The VMX reference shape this mirrors still stands.
        let run = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        for needle in [
            "(*vcpu).init_pending = true;",
            "(*vcpu).pause_pending = true;",
            "vmx entry failed",
        ] {
            assert!(run.contains(needle), "F-VWS-8 reference moved: {needle}");
        }
    }

    /// F-VR-4 heal: the ModelOnly arm's consume of the staged
    /// machinery is now counted, not discarded -- every occupied
    /// slot lands in `W17_MODEL_DROP`, and `staged_inject_tail` plus
    /// the head's `staged_inject_code`/`staged_inject_age` drain
    /// alongside so a demoted ext-int cannot park forever.
    #[test]
    fn corr_vr4_model_drop_counted() {
        let vm = read_anchor(VM_RS);
        assert!(
            !vm.contains("let _ = (staged_inject, staged_msr, staged_io, pending_vector);"),
            "the uncounted discard is still present"
        );
        assert!(vm.contains("static W17_MODEL_DROP: AtomicU64"));
        let run = free_fn_body(&vm, "pub unsafe fn run(");
        for needle in [
            "(*vcpu).staged_inject_tail",
            "(*vcpu).staged_inject_code",
            "(*vcpu).staged_inject_age",
            "W17_MODEL_DROP.fetch_add(dropped, Ordering::Relaxed)",
            "w17 model drop",
        ] {
            assert!(run.contains(needle), "model-arm census missing: {needle}");
        }
        // The arm still reports `Halt` and the census precedes the
        // arm's report (searched inside the arm tail, not the first
        // `Halt` anywhere in `run`).
        let drop_site = pos(run, "W17_MODEL_DROP.fetch_add");
        assert!(
            run[drop_site..].contains("Ok(VmExit::Halt)"),
            "the census must precede the ModelOnly arm's Halt report"
        );
    }

    /// The audit pin surface stays byte-verbatim inside the frozen
    /// lane window; its three defect asserts still stand on REAL
    /// literals (they flip green on the heal, never edited); the
    /// ledger attributes all three findings to this lane and keeps
    /// them OPEN for the integrator flip.
    #[test]
    fn corr_defect_pins_verbatim() {
        let frozen = diff_names(LANE_FORK, LANE_HEAD, &FROZEN_PINS);
        assert!(
            frozen.is_empty(),
            "pinned surfaces drifted inside the window: {frozen:?}"
        );
        let audit = read_anchor(AUDIT_PIN);
        for pin in DEFECT_PINS {
            assert!(
                audit.contains(&format!("fn {pin}")),
                "audit pin lost its {pin} assert"
            );
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = ledger_row(&ledger, f);
            assert!(
                row.contains(MARK),
                "{f} ledger row not attributed to {MARK}: {row}"
            );
            assert!(
                row.ends_with("| MERGED |"), /* Re-aim (merge-corr-w25-vcpu-pending-relatch): integrator flip landed */
                "{f} row must stay OPEN for the integrator: {row}"
            );
        }
        // The family members outside this lane's dispatch stay
        // `fix lane pending`.
        // Re-aim (merge-corr-w25-vmx-rip-order): F-VR-1 healed+flipped by corr-w25-vmx-rip-order.
        for f in ["F-VR-5", "F-VR-6", "F-VR-7"] {
            let row = ledger_row(&ledger, f);
            assert!(
                row.contains("fix lane pending"),
                "{f} assignee cell drifted off `fix lane pending`: {row}"
            );
        }
    }

    /// The audit doc carries the lane's `## Corrective addendum
    /// (corr-w25-vcpu-pending-relatch)` appended at END, closing all
    /// three findings and naming the defect pins -- append-only over
    /// the LANE_FORK blob; the findings text itself is untouched.
    #[test]
    fn review_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-vcpu-pending-relatch)";
        assert!(
            doc.contains(mark),
            "audit doc lacks the corrective addendum"
        );
        let add = &doc[pos(&doc, mark)..];
        for f in FINDINGS {
            assert!(
                add.contains(&format!("{f} | CLOSED")),
                "addendum missing {f} | CLOSED"
            );
        }
        for pin in DEFECT_PINS {
            assert!(add.contains(pin), "addendum missing defect pin {pin}");
        }
        let base = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        assert!(
            doc.starts_with(&base),
            "audit doc must be append-only over the LANE_FORK blob"
        );
        assert!(
            doc.len() > base.len(),
            "audit doc must have grown (addendum appended)"
        );
    }

    /// The lane's own window is tight: LANE_FORK is the merge-base
    /// (the window starts exactly at the fork point), the kernel/src
    /// delta is exactly `kernel/src/vm.rs`, the audit pin surface is
    /// untouched, the ledger's only delta is the three F-VR assignee
    /// cells, and the full diff is confined to the declared surface
    /// set.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD must be frozen to the commit asserting it"
        );
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            git(&["rev-parse", LANE_FORK]).trim(),
            "LANE_FORK is not the lane's fork point"
        );
        let ksrc = diff_names(LANE_FORK, LANE_HEAD, &["kernel/src"]);
        assert_eq!(
            ksrc,
            vec![VM_RS.to_string()],
            "kernel/src delta must be exactly vm.rs: {ksrc:?}"
        );
        let ledger_diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert_eq!(
            (removed.len(), added.len()),
            (3, 3),
            "ledger delta must only be the F-VR-2/3/4 rows"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(l.contains("F-VR-"), "ledger delta outside F-VR rows: {l}");
        }
        assert!(
            added.iter().all(|l| l.contains(MARK)),
            "ledger rows must attribute {MARK}"
        );
        let declared = [
            VM_RS, AUDIT_DOC, CORR_DOC, SELF_RS, LIB_RS, TRACKER, GITIGNORE, LEDGER, SIDECAR,
        ];
        let mut all = git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")]);
        all.push_str(&git(&["ls-files", "--others", "--exclude-standard"]));
        for name in all.lines().filter(|l| !l.trim().is_empty()) {
            let n = name.trim();
            assert!(
                declared.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "undeclared surface in lane window: {n}"
            );
        }
    }

    /// The lane's bookkeeping admits: TRACK-U END row (or the
    /// successor_admits hatch naming the next lane), the sorted
    /// MODS seat + sorted ROWS seat + END decl in lib.rs, the CORR
    /// doc, the sidecar and its evidence dir, the .gitignore
    /// negations, and the gate evidence files.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("tracker rows");
        assert!(
            last_row == format!("| {ROW} |") || successor_admits(last_row),
            "TRACK-U END row must admit {ROW} or a successor, got {last_row}"
        );
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        assert!(row.contains(MARK), "TRACK-U row lacks the lane's corr stem");
        // The corr row lands END-appended after the audit row it
        // closes.
        let my_pos = tracker
            .lines()
            .position(|l| l.starts_with(&format!("| {ROW} |")))
            .expect("corr row");
        let audit_pos = tracker
            .lines()
            .position(|l| l.starts_with("| audit-vm-runloop |"))
            .expect("audit row");
        assert!(my_pos > audit_pos, "corr row must sit after the audit row");
        let lib = read_anchor(LIB_RS);
        let mods_at = pos(&lib, "const MODS");
        let rows_at = pos(&lib, "const ROWS");
        let mods_end = pos(&lib[mods_at..], "];") + mods_at;
        let rows_end = pos(&lib[rows_at..], "];") + rows_at;
        let mods: Vec<&str> = lib[mods_at..mods_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let rows: Vec<&str> = lib[rows_at..rows_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let mine = format!("r_{MARK}").replace('-', "_");
        let mi = mods
            .iter()
            .position(|m| *m == mine.as_str())
            .expect("MODS missing lane pin");
        // Sorted seat: the admit convention is a locally-sorted
        // seat (pre-existing unsorted pairs elsewhere are ambient).
        assert!(
            mods.get(mi.wrapping_sub(1))
                .map(|p| *p < mine.as_str())
                .unwrap_or(true)
                && mods.get(mi + 1).map(|n| mine.as_str() < *n).unwrap_or(true),
            "MODS seat must be locally sorted"
        );
        let my_row = format!("| {ROW} |");
        let ri = rows
            .iter()
            .position(|r| *r == my_row.as_str())
            .expect("ROWS missing lane row");
        assert!(
            rows.get(ri.wrapping_sub(1))
                .map(|p| *p < my_row.as_str())
                .unwrap_or(true)
                && rows
                    .get(ri + 1)
                    .map(|n| my_row.as_str() < *n)
                    .unwrap_or(true),
            "ROWS seat must be locally sorted"
        );
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("last decl");
        assert!(
            last_decl.trim() == format!("pub mod {mine};") || successor_admits(last_decl),
            "END decl must be {mine} or a successor, got {last_decl}"
        );
        assert!(
            lib.contains(&format!("/* Re-aim ({MARK}): this lane's END decl */")),
            "missing the lane's END decl Re-aim comment"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc not ASCII");
        for f in FINDINGS {
            assert!(corr.contains(f), "corr doc missing {f}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        for rel in [
            format!("{EVID_DIR}/suite.txt"),
            format!("{EVID_DIR}/defect-flip.txt"),
            format!("{EVID_DIR}/cargo-check.txt"),
            format!("{EVID_DIR}/abi-freeze.txt"),
            format!("{EVID_DIR}/fmt.txt"),
        ] {
            assert!(anchor_path(&rel).exists(), "gate evidence missing: {rel}");
        }
        let ig = read_anchor(GITIGNORE);
        for needle in [
            format!("!{EVID_DIR}/**/*.{{log,txt}}"),
            format!("!{EVID_DIR}/**/*.log"),
            format!("!{EVID_DIR}/**/*.txt"),
            format!("!{SIDECAR}"),
        ] {
            assert!(ig.contains(&needle), ".gitignore missing {needle}");
        }
    }

    /// The audit's census pins projected the LIVE cells at merge;
    /// this lane re-derives them at its own head: TRACK-U `| ` rows
    /// grew by exactly the lane's END row, `pub mod ` decls grew by
    /// exactly the lane's END decl, `defect_` fn sites are the fork
    /// total plus this module's own count (which stays zero -- the
    /// names appear only as bare strings, never as `fn` text), and
    /// kernel/src dir_loc grew only by the heal delta.
    /// Values are re-aimed at this lane's head.
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (corr-w25-vcpu-pending-relatch): 1_227 at fork + 1 row.
        assert_eq!(rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ "TRACK-U `| ` row census drifted");
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (corr-w25-vcpu-pending-relatch): 1_441 at fork + 1 decl.
        assert_eq!(decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ "pub mod decl census drifted");
        let src_dir = anchor_path("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for entry in fs::read_dir(&src_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                sites += String::from_utf8_lossy(&body)
                    .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat())
            .count();
        // Re-aim (corr-w25-vcpu-pending-relatch): fork total 1_462,
        // plus this module's own count which must stay zero.
        assert_eq!(mine, 0, "own pin must carry no defect_ fn sites");
        assert_eq!(sites, 1_497 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_492 -> 1_497 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_487 -> 1_492 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_479 -> 1_487 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_468 -> 1_473 */ /* Re-aim (merge-corr-w25-space-doors): base 1_466 -> 1_468 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_462 -> 1_466 */, "defect_ site census drifted");
        let loc = dir_loc(&anchor_path("kernel/src"));
        // Re-aim (corr-w25-vcpu-pending-relatch): 173_903 at fork +
        // 104 net lines of heals across vm.rs.
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src dir_loc drifted"); /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    }

    /// Every authored file on this lane is US-ASCII, and each line
    /// the lane adds to a shared surface is ASCII too (the pin
    /// checks the full file where the lane owns it, per-line where
    /// it shares).
    #[test]
    fn added_files_ascii() {
        for rel in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        let lib = read_anchor(LIB_RS);
        for needle in [
            format!(
                "pub mod {mine}",
                mine = format!("r_{MARK}").replace('-', "_")
            ),
            format!("| {ROW} |"),
            format!("/* Re-aim ({MARK}): this lane's END decl */"),
        ] {
            let line = lib
                .lines()
                .find(|l| l.contains(&needle))
                .unwrap_or_else(|| panic!("lib.rs missing {needle}"));
            assert!(line.is_ascii(), "lib.rs line not ASCII: {line}");
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = ledger_row(&ledger, f);
            assert!(row.is_ascii(), "ledger {f} row not ASCII");
        }
    }
}
