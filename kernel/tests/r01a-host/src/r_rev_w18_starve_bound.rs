//! Pins for lane `rev-w18-starve-bound` -- the hostile independent
//! review of `feat/w18-starve-bound` (PR #240, merged at
//! `9efd6aeb0e59bceeb9151789a37687dc519f747b`; report
//! `kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md`,
//! verdict **REVISE** -- 0c/0M/4m/0n). Every claim re-derived from
//! source and the committed artifacts independently of the impl
//! lane's own `r_w18_starve_bound` table.
//!
//!   * artifact-drift re-derived BOTH ways -- ancestry
//!     (`merge-base --is-ancestor 794f28019 e23461e68` fails) AND the
//!     w17-clean-reboot canonical's census void (zero w16-defer /
//!     w17 machinery prints in 39,719 lines) with the 512-deep
//!     occupied storm verbatim at :33476..:39693. The fix is one
//!     commit adding `inject_demotable` + `inject_pending_demotable`
//!     together -- a "partial machinery" build is an uncommitted
//!     hybrid of a single-commit fix; excluded.
//!   * merged-truth never-starve re-derived -- `inject_demotable`
//!     admits exactly `vector < 32 && staged >= 32` (ModelOnly+Vmx,
//!     Svm refuses), `inject_pending_demotable` mirrors it on the
//!     Vm latch, the door pre-pass refuses `occupied && !demotable`
//!     on both levels, both commit arms carry the identical
//!     demote/dedupe/drop + supersede block, `W17_STAGED_INJECT_
//!     MAX_PARK = 32` bounds every same-vector re-park, the consume
//!     takes `staged.or(pending)` and promotes `<32` tail elements
//!     ahead of `>=32` heads, and `ty == 3` heads inject
//!     unconditionally.
//!   * F-DA-1 adjudication -- the deep-audit's proven trace starves
//!     a TAIL element; exceptions never enter the tail (door demote
//!     pushes `staged>=32` only, requeue/promote producers carry
//!     `ty=0` vectors or NMI), the door never inspects the tail, and
//!     the priority swap only ever moves `<32` elements ahead. The
//!     lane's invariant holds for its exception scope.
//!   * canonical + probe logs re-derived -- sha256 + line counts +
//!     full censuses (x32 `w16 inj v=0xe`, x0 `w16 ref`/starve-bound,
//!     x1 occupied at :26931, demote pairs verbatim, `w18 occ` x0 in
//!     canonical / x2 in probe).
//!   * F-W18SB-REV-1 (m) -- stale verbatim census literals: the doc
//!     (and the lib.rs END comment it seeded) says the census void
//!     spans "84k+ lines" (the artifact is 39,719 lines; `84,141`
//!     is the sibling w17-inject-starvation log's size) and the
//!     doc/sidecar/TRACK-U row cite the pre-fix `exits` at the stale
//!     figure the sibling review already corrected (the committed
//!     log reads `exits=5090` at :39696).
//!   * F-W18SB-REV-2 (m) -- "the only refuse class left is
//!     >=32-over->=32" is false: the occupied pre-pass still refuses
//!     `<32`-over-`<32`, `>=32`-over-`<32` and every pending-latch
//!     shape; vm.rs's own `inject_demotable` comment names them.
//!   * F-W18SB-REV-3 (m) -- the residual boundary never discloses
//!     F-DA-1: an admitted `>=32` commit can starve INDEFINITELY in
//!     `staged_inject_tail` behind fresh commits (door never
//!     inspects T; promotion only fires on `head=None`). "asyncs
//!     must wait" understates a proven permanent case; the defect
//!     pin `defect_da1_older_tail_cannot_starve_behind_new_commits`
//!     is still expected-red on this tree.
//!   * F-W18SB-REV-4 (m) -- the doc's closing narrative misreads
//!     `w17 demote vec=0xec exc=0xe`: the `exc=` field is the
//!     committing vector (print args `(staged, vector)`), and the
//!     tail element carries the demoted head's
//!     `staged_inject_code` (None), not "the exception code" -- the
//!     commit's code rides the NEW staged head.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const W18_LOG: &str = "kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log";
    const W18_PROBE: &str = "kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.probe.log";
    const W17CR_LOG: &str = "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const IMPL_DOC: &str = "docs/tracku/W18_STARVE_BOUND.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w18-starve-bound.cmd.txt";
    const AUDIT_DOC: &str = "kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w18-starve-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn line_at<'a>(text: &'a str, needle: &str) -> usize {
        text.match_indices(needle)
            .map(|(i, _)| text[..i].matches('\n').count() + 1)
            .next()
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// C-1a: the w17-clean-reboot canonical -- 39,719 lines, sha256
    /// df5d6bec..., the 512-refuse storm verbatim, and the census
    /// void that proves the binary carried no w17 machinery.
    #[test]
    fn w17cr_log_provenance_rederived() {
        let log = read_anchor(W17CR_LOG);
        assert_eq!(
            log.lines().count(),
            39719,
            "w17-clean-reboot canonical line count"
        );
        let out = Command::new("sha256sum")
            .arg(anchor_path(W17CR_LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("df5d6becf414c2b4"),
            "w17-cr canonical sha256 drifted: {sum}"
        );
        // The storm, verbatim and contiguous.
        assert_eq!(
            log.matches("interrupt inject slot occupied").count(),
            512,
            "storm refuse census"
        );
        let storm_line = "w17r starve bound: 512 refused injects \
                          rip=0xffffffff822ac270 vec=14";
        assert_eq!(line_at(&log, storm_line), 39694, "bound summary");
        assert_eq!(
            line_at(&log, "w4 run done: exits=5090"),
            39696,
            "pre-fix run done"
        );
        assert_eq!(
            line_at(&log, "w16 done: pf_exits=517"),
            39712,
            "pre-fix pf census"
        );
        // The census void: zero w17/w16-defer machinery prints; the
        // only [HYP] census traffic is the older w16-delivery print.
        for needle in [
            "w16 inject defer",
            "w16 defer",
            "w17 demote",
            "w17 tail",
            "W17_PEND",
            "w17 starve drop",
            "age=3",
        ] {
            assert_eq!(
                log.matches(needle).count(),
                0,
                "pre-fix log carries {needle} -- binary had the fix"
            );
        }
        assert_eq!(
            log.matches("[HYP] w16 del").count(),
            64,
            "pre-fix w16 delivery prints"
        );
        // A build with the demote arm would have admitted vec=14 and
        // printed `w17 demote`, never `interrupt inject slot
        // occupied` -- 512 refuses + 0 demotes = arm absent.
    }

    /// C-1b: the fix is one commit carrying both demotable arms, and
    /// the old tip does not contain it.
    #[test]
    fn artifact_drift_ancestry_verified() {
        let root = repo_root();
        let anc = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "merge-base",
                "--is-ancestor",
                "794f2801922de47380743374f45b978e901fa943",
                "e23461e68a62783791328a59b23f1847fe45d459",
            ])
            .output()
            .expect("git merge-base runs");
        assert!(
            !anc.status.success(),
            "e23461e68 contains 794f28019 -- artifact drift fails"
        );
        let show = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["show", "794f2801922de47380743374f45b978e901fa943"])
            .output()
            .expect("git show runs");
        let diff = String::from_utf8_lossy(&show.stdout);
        for needle in ["inject_demotable", "inject_pending_demotable"] {
            assert!(
                diff.contains(needle),
                "fix commit missing {needle} -- not atomic"
            );
        }
    }

    /// C-2: the merged-truth admit/bound/pending/priority pieces,
    /// verbatim at tip.
    #[test]
    fn merged_truth_never_starve_rederived() {
        let vm = read_anchor(VM_RS);
        let run = read_anchor(VMXRUN_RS);
        let sp = read_anchor(SPACE_RS);
        // Admit rule: staged head, both backends.
        assert!(vm.contains("pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool"));
        assert!(vm.contains("if vector >= 32 {\n            return false;"));
        assert_eq!(
            vm.matches("matches!(vcpu.staged_inject, Some(v) if v >= 32)")
                .count(),
            2,
            "demotable on ModelOnly + Vmx only"
        );
        // Vm-level pending latch admit.
        assert!(vm.contains(
            "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)"
        ));
        // Door pre-pass applies !demotable on both levels.
        for needle in [
            "inject_pending_demotable(vector)",
            "&& !pending_demotable",
            "&& !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)",
            "return Err(VmmError::InjectOccupied);",
        ] {
            assert!(sp.contains(needle), "door pre-pass missing {needle}");
        }
        // Both commit arms carry the identical demote block.
        assert_eq!(
            vm.matches("if vector < 32 && staged >= 32 {").count(),
            2,
            "demote gate on both inject_interrupt_vcpu arms"
        );
        assert_eq!(
            vm.matches("(staged, vcpu.staged_inject_code.take());")
                .count(),
            2,
            "demote pushes head's code slot both arms"
        );
        assert_eq!(
            vm.matches("[HYP] w17 demote vec={:#x} exc={:#x}").count(),
            2,
            "demote print both arms"
        );
        // Park bound: 32, verbatim re-park, three exit arms reset.
        assert!(run.contains("const W17_STAGED_INJECT_MAX_PARK: u32 = 32;"));
        assert!(run.contains("age <= W17_STAGED_INJECT_MAX_PARK"));
        assert!(run.contains("(*vcpu).staged_inject = deferred_vector;"));
        assert!(run.contains("(*vcpu).staged_inject_age = age;"));
        assert!(
            run.matches("staged_inject_age = 0").count() >= 3,
            "bound exits reset age"
        );
        // Pending take + <32-over->=32 priority swap + ty=3 arm.
        assert!(run.contains("let mut head = staged.or(pending);"));
        assert!(run.contains("staged_inject_tail.iter().position(|(v, _)| *v < 32)"));
        assert!(run.contains("insert(0, (h, None))"));
        assert!(run.contains(
            "} else if vector < 32 {\n                3\n            } else {\n                0"
        ));
        // Deliverable gate + both relatch surfaces survive.
        assert!(run.contains("intst & 0b0111 == 0"));
        assert!(
            run.matches("intr_info & (1u64 << 31) != 0").count() >= 2,
            "relatch armed-bit guard on both fail surfaces"
        );
    }

    /// C-3: F-DA-1 scoping -- exceptions never enter the tail the
    /// proven trace starves; the lane's invariant holds for its
    /// scope. The counterexample itself is still live.
    #[test]
    fn fda1_scoped_invariant_survives() {
        let vm = read_anchor(VM_RS);
        let run = read_anchor(VMXRUN_RS);
        let audit = read_anchor(AUDIT_DOC);
        let pins = read_anchor(AUDIT_PINS);
        // The deep-audit's counterexample is still open on this tree.
        assert!(audit.contains("F-DA-1"), "audit doc lost F-DA-1");
        assert!(
            pins.contains("defect_da1_older_tail_cannot_starve_behind_new_commits"),
            "F-DA-1 defect pin missing"
        );
        // Tail producers carry no exception: the door demote pushes
        // only `staged >= 32` heads (gate verified in C-2's pin);
        // the repark demote pushes the `>=32` deferred head; requeue
        // and promote push `(vector, None)`/`(h, None)` of `ty=0`
        // (>=32) vectors; the only <32 tail shape is vector 2 via
        // the dedicated NMI defer channel -- never an exception.
        assert_eq!(
            vm.matches("staged_inject_tail").count() + run.matches("staged_inject_tail").count()
                > 0,
            true,
            "tail mechanism still present"
        );
        assert!(
            run.contains("if vector == 2 {\n                2u64"),
            "NMI keeps its own ty=2 channel"
        );
        // The door's occupancy read never inspects the tail (the
        // supersede scan only REMOVES a queued copy of the
        // committing vector).
        assert!(vm.contains("the door's occupancy read never") && vm.contains("inspects the tail"));
        assert!(vm.contains(".position(|(v, _)| *v == vector)"));
    }

    /// C-4a: the canonical carrier -- sha256, line count, and the
    /// full storm-gone census, verbatim positions.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(W18_LOG);
        assert_eq!(log.lines().count(), 71260, "canonical line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(W18_LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("71311ec6fffb3b7ada83ca6829b222b51c82b65426c1e8752e5ceeef7d39943a"),
            "canonical sha256 drifted: {sum}"
        );
        assert_eq!(log.matches("[vmm_smoke] w16 inj v=0xe").count(), 32);
        assert_eq!(log.matches("w16 ref v=0xe").count(), 0);
        assert_eq!(log.matches("w17r starve bound").count(), 0);
        assert_eq!(log.matches("w18 occ").count(), 0, "probe leaked");
        assert_eq!(log.matches("w17 demote vec=0xec exc=0xe").count(), 2);
        assert_eq!(log.matches("w17 demote vec=0xec age=33").count(), 4);
        assert_eq!(log.matches("w17 tail dup vec=0xec").count(), 2);
        assert_eq!(
            log.matches("w16 inject defer vec=0xec window=true").count(),
            8
        );
        assert_eq!(log.matches("interrupt inject slot occupied").count(), 1);
        assert_eq!(
            line_at(&log, "interrupt inject slot occupied"),
            26931,
            "single async refuse position"
        );
        assert!(log.contains("w4 run done: exits=12291 guest_bytes=1577"));
        assert!(log.contains("user_exits=68 init_exits=68"));
        assert!(log.contains("w16 done: pf_exits=32"));
        assert!(log.contains("w16intx done:") && log.contains("defer=1"));
    }

    /// C-4b: the probe log's occupancy image, verbatim.
    #[test]
    fn probe_log_rederived() {
        let log = read_anchor(W18_PROBE);
        assert_eq!(log.lines().count(), 34576, "probe line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(W18_PROBE))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("362b6f2d3f778544"),
            "probe sha256 drifted: {sum}"
        );
        assert_eq!(line_at(&log, "w18 occ vec=0x30 pend=None"), 26930);
        assert_eq!(
            line_at(
                &log,
                "w18 occ vcpu staged=Some(236) age=6 code=None taillen=0 tail0=None rexc=None"
            ),
            26931
        );
    }

    /// C-5: the lane committed zero production bytes -- diff the
    /// recorded merge pair (first parent -> merge), not
    /// IMPL_HEAD..HEAD which would sweep up other lanes' bytes.
    #[test]
    fn zero_production_bytes_rederived() {
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "11f4f700c71dc898f638db442cd7908fa586b4e8",
                "9efd6aeb0e59bceeb9151789a37687dc519f747b",
            ])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
        // The probe instrumentation is fully reverted: no `w18 occ`
        // print in any production source.
        for f in [VM_RS, VMXRUN_RS, SPACE_RS] {
            assert!(
                !read_anchor(f).contains("w18 occ"),
                "probe instrumentation left in {f}"
            );
        }
    }

    // === B2. Expected-red defect pins (assert the CORRECT state) ===

    /// F-W18SB-REV-1 (m): stale verbatim census literals. The doc +
    /// lib.rs comment claim the census void spans "84k+ lines" (the
    /// artifact is 39,719 lines -- `84,141` is the sibling w17
    /// -inject-starvation log); doc/sidecar/TRACK-U row cite the
    /// pre-fix run at `exits=5095` where the committed log reads
    /// `exits=5090` (:39696) -- the figure the sibling review's
    /// defect_m_w17cr_rev2 already corrected.
    #[test]
    fn defect_m_w18sb_rev1_stale_verbatim_figures() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let lib = read_anchor(LIB);
        let tracker = read_anchor(TRACKER);
        let mut bad: Vec<String> = Vec::new();
        if doc.contains("84k+") || !doc.contains("39,719") {
            bad.push("doc carries the 84k line-count figure".to_string());
        }
        if lib.contains("84k+ lines") {
            bad.push("lib.rs END comment carries the 84k figure".to_string());
        }
        for (name, text) in [("doc", &doc), ("sidecar", &sidecar), ("tracker", &tracker)] {
            let stale = if name == "tracker" {
                let pos = text.find("| w18-starve-bound |").expect("row");
                text[pos..(pos + 8000).min(text.len())].contains("exits=5095")
            } else {
                text.contains("exits=5095")
            };
            if stale {
                bad.push(format!("{name} still cites the stale exits figure"));
            }
        }
        assert!(
            bad.is_empty(),
            "F-W18SB-REV-1: stale verbatim census literals: {bad:?}"
        );
    }

    /// F-W18SB-REV-2 (m): "the only refuse class left is
    /// >=32-over->=32" is false -- the occupied pre-pass still
    /// refuses `<32`-over-`<32` (the doc's own NMI case), `>=32`-over
    /// -`<32`, and every non-demotable pending-latch shape.
    #[test]
    fn defect_m_w18sb_rev2_refuse_enumeration_incomplete() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let mut bad = Vec::new();
        if doc.contains("only refuse class") {
            bad.push("doc keeps the single-class residual claim");
        }
        if !(doc.contains("<32 over <32")
            || doc.contains("vector<32 over staged<32")
            || doc.contains("<32-over-<32"))
        {
            bad.push("doc never names the <32-over-<32 refuse class");
        }
        if !(doc.contains(">=32 over <32") || doc.contains(">=32-over-<32")) {
            bad.push("doc never names the >=32-over-<32 refuse class");
        }
        if sidecar.contains("only refuse class") {
            bad.push("sidecar repeats the single-class claim");
        }
        assert!(
            bad.is_empty(),
            "F-W18SB-REV-2: residual refuse enumeration undercounts: {bad:?}"
        );
    }

    /// F-W18SB-REV-3 (m): the residual boundary omits the deep-audit's
    /// proven F-DA-1 -- an admitted `>=32` commit can starve
    /// indefinitely in `staged_inject_tail` behind fresh commits;
    /// "asyncs must wait" understates a proven permanent case.
    #[test]
    fn defect_m_w18sb_rev3_tail_starve_residual_unscoped() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let mut bad = Vec::new();
        if !doc.contains("F-DA-1") {
            bad.push("doc never cites the proven F-DA-1 trace");
        }
        if !doc.contains("staged_inject_tail") {
            bad.push("doc never bounds the tail channel");
        }
        if !sidecar.contains("F-DA-1") {
            bad.push("sidecar never cites F-DA-1");
        }
        assert!(
            bad.is_empty(),
            "F-W18SB-REV-3: residual boundary omits F-DA-1 tail starvation: {bad:?}"
        );
    }

    /// F-W18SB-REV-4 (m): the demote print's `exc=` field is the
    /// committing vector (args `(staged, vector)`), and the tail
    /// element carries the DEMOTED head's `staged_inject_code` (None
    /// for 0xec) -- the exception's code rides the NEW staged head.
    /// The doc's "carrying the exception code into the tail" misreads
    /// all three.
    #[test]
    fn defect_m_w18sb_rev4_demote_exc_field_misread() {
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("carrying the exception code into the tail"),
            "F-W18SB-REV-4: doc still reads `exc=` as the exception \
             code carried into the tail -- exc= is the committing \
             vector and the tail element carries the demoted head's \
             staged_inject_code (None)"
        );
        assert!(
            doc.contains("new staged head") || doc.contains("newly staged head"),
            "F-W18SB-REV-4: corrected destination (the new staged \
             head's staged_inject_code) not stated"
        );
    }

    /// Review-lane bookkeeping: doc US-ASCII + verdict + finding ids,
    /// TRACK-U row, lib.rs x3 admits, .gitignore negation, sidecar,
    /// successor-admit hatches, and this lane's own read-only scope.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W18SB-REV-1",
            "F-W18SB-REV-2",
            "F-W18SB-REV-3",
            "F-W18SB-REV-4",
            "794f2801922de47380743374f45b978e901fa943",
            "9efd6aeb0e59bceeb9151789a37687dc519f747b",
            "71311ec6fffb3b7ada83ca6829b222b51c82b65426c1e8752e5ceeef7d39943a",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w18-starve-bound-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w18_starve_bound\"",
            "\"| w18-starve-bound-rev |\"",
            "pub mod r_rev_w18_starve_bound;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w18-starve-bound", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w18-starve-bound/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w18_starve_bound;"));
        assert!(successor_admits("| w18-starve-bound-rev |"));
        // Read-only scope: this lane branches off the merge tip --
        // forbid production bytes both in the committed delta and
        // in the working tree.
        let root = repo_root();
        let mut names = String::new();
        // Re-aim (merge rev-w18-starve-bound): the recorded merge pair
        // f4cf74778^1..f4cf74778 contains exactly the review leg's bytes
        // (doc + pin + lib.rs/gitignore/TRACK-U/sidecar admits). The
        // original `9efd6aeb0..HEAD` span collapsed post-merge -- later
        // merges' production bytes (w17-userspace-bind's acpi.rs DSDT)
        // enter the delta. Re-aim 2: direction (a) diffs the working
        // tree against HEAD only -- pinning an old commit dies on every
        // later merge that adds tools/ files (ext-reset-correctness).
        for args in [
            vec!["diff", "--name-only", "HEAD"],
            vec![
                "diff",
                "--name-only",
                "f4cf74778^1",
                "f4cf74778",
            ],
        ] {
            let diff = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(&args)
                .output()
                .expect("git diff runs");
            assert!(diff.status.success(), "diff runs");
            names.push_str(&String::from_utf8_lossy(&diff.stdout));
        }
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
    }
}
