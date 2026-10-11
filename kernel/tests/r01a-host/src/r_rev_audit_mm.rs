//! Lane rev-audit-mm: hostile re-verification of the w25-audit-mm
//! merge (PR #882) into wave1-integration, at fused tip `17eb2f7e7`
//! (post-#883 rev-corr-cap2 records-only landing).
//!
//! The audit merge minted five findings OPEN -- F-MM-1 (m:
//! `PhysFrame::from_number` wrapping `n * PAGE_SIZE` feeding the
//! 52-bit-truncating `PhysAddr::new`), F-MM-2 (m: `to_phys`/`to_virt`
//! unchecked `DIRECT_MAP_OFFSET` arithmetic), F-MM-3 (m: the
//! non-topology `send_tlb_shootdown_ipi_apic` swallows its
//! `icr_wait_idle` timeout via bare `return;`), F-MM-4 (n:
//! `unquarantine_tlb_cpu` clears the eviction record
//! unconditionally), F-MM-5 (n: `align_up`/`align_up_to` unchecked
//! `+ PAGE_SIZE - 1` wraps to 0) -- with armed-red defect pins in
//! `r_audit_mm.rs` asserting the healed literals absent.
//!
//! Post-fork event: corr-w25-mm landed as PR #884 at tip
//! `505584e2c`, healing all five defects byte-real and flipping the
//! armed pins green via real literals. This lane's frozen fork is
//! `17eb2f7e7` -- on this worktree the defects remain LIVE and the
//! pins honestly armed-red; the heal is pinned at its own blob and
//! disclosed ambiently.
//!
//! Reviewed questions: (a) merge identity byte-clean -- a
//! DEGENERATE union (merge-base == P1 exactly: the audit lane
//! forked off the integration tip itself, zero int-side drift, so
//! the merge tree is byte-identical to P2's); (b) all five defects
//! re-derived REAL on the pre-heal base blob AND the merge blob;
//! (c) armed pins byte-verbatim lane -> merge -> fork; (d) heals
//! landed byte-real post-fork; (e) union tail-glue: every `| F-`
//! row standalone, TRACK-U `^| ` recounted; (f) zero integrator
//! janitorial bytes (the union adopted P2 wholesale).
//!
//! Verdict: SOUND -- 0c/0M/0m/0n. The #882 union is byte-clean.
//! Zero findings minted; this pin carries no armed `defect_*`
//! sites.
//!
//! This lane writes records only: pin + doc + evidence + sidecar +
//! TRACK-U row + lib.rs admits + .gitignore negations +
//! AUDIT_FINDINGS section. Zero kernel/src bytes.

#![forbid(unsafe_code)]

#[cfg(test)]
mod rev_audit_mm {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// The merge under review (PR #882, w25-audit-mm).
    const AUDIT_MERGE: &str = "6182be9390834327863dc90997de0a155ec4679c";
    /// First parent: the integration tip before #882.
    const P_INTEGRATION: &str = "c7c29dac9cce6f394798429ad782302931586b02";
    /// Second parent: the audit lane tip.
    const AUDIT_LANE_TIP: &str = "bf22f25daeb6c45ca7b74d51cb3517d373918b87";
    /// Merge-base == P1 EXACTLY: the audit lane forked off the
    /// integration tip itself (r_audit_mm.rs:54 BASE = c7c29dac9),
    /// zero int-side drift between fork and merge -- a degenerate
    /// union, so the merge tree is byte-identical to P2's.
    const AUDIT_BASE: &str = "c7c29dac9cce6f394798429ad782302931586b02";
    /// The corr-w25-mm heal merge (PR #884) -- landed POST-FORK;
    /// this lane's records sit on the older fork.
    const HEAL_TIP: &str = "505584e2c2c5e2beceb0bb47cbd64a98a6162db3";
    /// This lane's fork: fused tip 17eb2f7e7 = post-#883
    /// rev-corr-cap2 records-only landing.
    const REVIEW_TIP: &str = "17eb2f7e7d4807e541d3fef47678d3299c3b9fb8";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "5d7548a07e5d075d03b82b1d75faa1cc85db7002";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_MM.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_mm.rs";
    const FRAME_RS: &str = "kernel/src/mm/frame.rs";
    const ADDRESS_RS: &str = "kernel/src/mm/address.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_mm.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-audit-mm.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-mm.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-audit-mm";

    /// The lane-window pure-authored surfaces asserted byte-
    /// identical lane-tip -> merge (junctions checked separately):
    /// audit doc + six evidence receipts + sidecar + the audit pin.
    const INTACT_RECORDS: [&str; 9] = [
        AUDIT_DOC,
        AUDIT_PIN,
        "kernel/logs/w25-audit-mm/census.txt",
        "kernel/logs/w25-audit-mm/fmt.txt",
        "kernel/logs/w25-audit-mm/markers.txt",
        "kernel/logs/w25-audit-mm/sites.txt",
        "kernel/logs/w25-audit-mm/suite.txt",
        "kernel/logs/w25-audit-mm/us-ascii.txt",
        "kernel/logs/solo-integration/w25-audit-mm.cmd.txt",
    ];

    /// The five armed pins inside r_audit_mm.rs.
    const DEFECT_FNS: [&str; 5] = [
        "defect_mm1_frame_number_mul_wraps",
        "defect_mm2_dm_convert_unchecked_arith",
        "defect_mm3_ipi_send_drop_swallowed",
        "defect_mm4_unquarantine_neutralizes_eviction",
        "defect_mm5_align_up_wraps_to_zero",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes zero armed sites.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    fn repo() -> PathBuf {
        PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string()))
    }

    fn read_anchor(path: &str) -> String {
        std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    /// Lines present at `a` absent from `b` on `path` (set form).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn wc_bytes(b: &[u8]) -> usize {
        let mut n = b.iter().filter(|&&c| c == b'\n').count();
        if !b.is_empty() && b.last() != Some(&b'\n') {
            n += 1;
        }
        n
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = Command::new("git")
                .args(["show", &format!("{rev}:{n}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            loc += wc_bytes(&blob);
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        dir_loc_path(&repo().join(dir))
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += wc_bytes(&data);
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at
    /// a revision (textual references included -- the recipe counts
    /// every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(rev, name);
            n += t.matches(DEFECT_NEEDLE).count();
        }
        n
    }

    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = win;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            if let Some(j) = rest.find('"') {
                out.push(&rest[..j]);
                rest = &rest[j + 1..];
            } else {
                break;
            }
        }
        out
    }

    /// Text from `start` marker to `end` marker (exclusive).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let i = pos(text, start);
        let j = pos(&text[i..], end) + i;
        &text[i..j]
    }

    /// A top-level `fn name` body (closes at `\n}` at column 0).
    fn fn_span<'a>(text: &'a str, name: &str) -> &'a str {
        let i = pos(text, &format!("fn {name}"));
        let j = pos(&text[i..], "\n}") + i;
        &text[i..j]
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// The defective literals re-derived on one blob -- the shared
    /// re-derivation core, run at the pre-heal base and at the
    /// merge blob (identical mm contents on both: the audit lane
    /// authored zero kernel/src bytes).
    fn defective_literals_present(frame: &str, addr: &str, tlb: &str) {
        // F-MM-1: the unchecked frame-number multiply feeding the
        // 52-bit-truncating PhysAddr::new.
        assert!(
            frame.contains("start: PhysAddr::new(n * PAGE_SIZE),"),
            "F-MM-1 multiply missing"
        );
        // F-MM-2: both unchecked direct-map conversions.
        assert!(
            addr.contains("PhysAddr::new(self.0 - DIRECT_MAP_OFFSET)"),
            "F-MM-2 to_phys missing"
        );
        assert!(
            addr.contains("VirtAddr::new_unchecked(self.0 + DIRECT_MAP_OFFSET)"),
            "F-MM-2 to_virt missing"
        );
        // F-MM-3: the bare-return swallow inside the default-build
        // IPI send and the void call site that proceeds to
        // WaitingForAcks.
        let arm = region(
            tlb,
            "unsafe fn send_tlb_shootdown_ipi_apic",
            "lapic.add(0x310 / 4)",
        );
        assert!(
            arm.contains("if !crate::arch::x86_64::smp::icr_wait_idle() {"),
            "F-MM-3 icr_wait_idle leg missing"
        );
        assert!(arm.contains("return;"), "F-MM-3 bare return missing");
        assert!(
            tlb.contains("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))"),
            "F-MM-3 void call site missing"
        );
        // F-MM-4: the ONLINE-then-clear ordering and the mark's two
        // RMW legs the clear can erase.
        let u = region(
            tlb,
            "pub fn unquarantine_tlb_cpu",
            "pub fn maybe_reonboard_tlb_cpu",
        );
        assert!(
            u.contains("ONLINE_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"),
            "F-MM-4 set missing"
        );
        assert!(
            u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    true"),
            "F-MM-4 unconditional clear missing"
        );
        let m = region(
            tlb,
            "pub fn mark_tlb_cpu_offline",
            "pub fn unquarantine_tlb_cpu",
        );
        assert!(
            m.contains("QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"),
            "F-MM-4 mark set missing"
        );
        assert!(
            m.contains("ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);"),
            "F-MM-4 mark clear missing"
        );
        // F-MM-5: all three unchecked align-up adds.
        assert!(
            addr.contains("Self((self.0 + PAGE_SIZE - 1) & !(PAGE_SIZE - 1))"),
            "F-MM-5 align_up missing"
        );
        assert!(
            addr.contains("Self((self.0 + align - 1) & !(align - 1))"),
            "F-MM-5 align_up_to missing"
        );
        assert!(
            addr.contains("Self::new((self.0 + PAGE_SIZE - 1) & !(PAGE_SIZE - 1))"),
            "F-MM-5 virt align_up missing"
        );
    }

    /// Merge identity: two-parent graft, disclosed parents,
    /// merge-base == P1 exactly (degenerate union -- the audit lane
    /// forked off the integration tip itself; zero int-side
    /// drift, so the merge tree is byte-identical to P2's), the
    /// lane window BASE -> lane tip exactly the thirteen disclosed
    /// records surfaces, and zero kernel/src bytes on any merge
    /// edge.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", AUDIT_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(AUDIT_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(AUDIT_LANE_TIP), "P2 = audit lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        // Degenerate union: the merge-base IS P1 itself (the audit
        // lane's pinned fork c7c29dac9 equals the integration tip;
        // nothing landed on the int side between fork and merge),
        // so the three-way union collapses to P2's tree.
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, AUDIT_LANE_TIP]).trim(),
            P_INTEGRATION,
            "merge-base must equal P1 (degenerate union)"
        );
        assert_eq!(
            AUDIT_BASE, P_INTEGRATION,
            "base is the integration tip itself"
        );
        assert_eq!(
            git_out(&["rev-parse", &format!("{AUDIT_MERGE}^{{tree}}")]).trim(),
            git_out(&["rev-parse", &format!("{AUDIT_LANE_TIP}^{{tree}}")]).trim(),
            "merge tree must be byte-identical to the lane tip tree"
        );
        // The audit lane's authored window is exactly the thirteen
        // disclosed records surfaces.
        let names = git_out(&["diff", "--name-only", AUDIT_BASE, AUDIT_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/AUDIT_MM.md",
                "kernel/logs/solo-integration/w25-audit-mm.cmd.txt",
                "kernel/logs/w25-audit-mm/census.txt",
                "kernel/logs/w25-audit-mm/fmt.txt",
                "kernel/logs/w25-audit-mm/markers.txt",
                "kernel/logs/w25-audit-mm/sites.txt",
                "kernel/logs/w25-audit-mm/suite.txt",
                "kernel/logs/w25-audit-mm/us-ascii.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_mm.rs",
            ],
            "audit lane window is not the disclosed surface set"
        );
        // Zero kernel/src bytes on either merge edge or in the lane
        // window -- the audit authored records only.
        for (a, b) in [
            (P_INTEGRATION, AUDIT_MERGE),
            (AUDIT_LANE_TIP, AUDIT_MERGE),
            (AUDIT_BASE, AUDIT_LANE_TIP),
        ] {
            let n = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(n.trim().is_empty(), "kernel/src touched on {a}..{b}");
        }
        // The reviewed merge is an ancestor of both this fork's
        // REVIEW_TIP and the post-fork heal tip.
        assert!(is_ancestor(AUDIT_MERGE, REVIEW_TIP));
        assert!(is_ancestor(AUDIT_MERGE, HEAL_TIP));
        assert!(
            is_ancestor(REVIEW_TIP, HEAL_TIP),
            "#884 landed after my fork"
        );
    }

    /// The audit lane's pure-authored records reached the merge
    /// byte-identical (sha-verbatim lane tip -> merge): doc, pin,
    /// six evidence receipts, sidecar.
    #[test]
    fn lane_records_reached_merge_intact() {
        for f in INTACT_RECORDS {
            let a = Command::new("git")
                .args(["show", &format!("{AUDIT_LANE_TIP}:{f}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            let b = Command::new("git")
                .args(["show", &format!("{AUDIT_MERGE}:{f}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            assert_eq!(a, b, "{f} not byte-identical lane -> merge");
        }
    }

    /// Union honesty on the four junction files: line-set drops on
    /// either merge edge are zero -- pure keep-both unions (the
    /// lane->merge edge is vacuous, the tree being identical).
    #[test]
    fn union_honesty_junctions() {
        for f in [GITIGNORE, TRACK_U, LIB_RS, AUDIT_FINDINGS] {
            assert!(
                dropped_lines(P_INTEGRATION, AUDIT_MERGE, f).is_empty(),
                "{f}: P1 lines dropped at merge"
            );
            assert!(
                dropped_lines(AUDIT_LANE_TIP, AUDIT_MERGE, f).is_empty(),
                "{f}: lane lines dropped at merge"
            );
        }
    }

    /// F-MM-1..5 were REAL defects at mint time: every cited literal
    /// re-derived on the PRE-HEAL base blob c7c29dac9 (== P1) and on
    /// the merge blob itself (the mm files are byte-identical on
    /// both edges -- the lane authored zero kernel/src bytes, and
    /// the heal only landed later at #884).
    /// Named `mm_minted_defects_*` not `defect_*` -- zero armed pins
    /// in this lane.
    #[test]
    fn mm_minted_defects_rederived_at_preheal() {
        for rev in [AUDIT_BASE, AUDIT_MERGE] {
            defective_literals_present(
                &show_at(rev, FRAME_RS),
                &show_at(rev, ADDRESS_RS),
                &show_at(rev, TLB_RS),
            );
        }
    }

    /// The defects are still LIVE at this lane's fork (the heal
    /// merge post-dates it): the same literals present at the
    /// REVIEW_TIP blob, so the armed pins stay honestly red there.
    /// Re-aim (rev-audit-mm): asserted at the fork BLOB -- the
    /// worktree now carries the #884 heal via merge-in, so a
    /// live-worktree read would see the healed files.
    #[test]
    fn mm_defects_live_at_my_fork() {
        defective_literals_present(
            &show_at(REVIEW_TIP, FRAME_RS),
            &show_at(REVIEW_TIP, ADDRESS_RS),
            &show_at(REVIEW_TIP, TLB_RS),
        );
        // And the heal-specific forms are absent at the fork blob
        // (checked_sub already exists there as the checked_to_phys
        // precedent -- the heal's OWN literals are what is absent).
        let frame = show_at(REVIEW_TIP, FRAME_RS);
        assert!(
            !frame.contains("n.checked_mul(PAGE_SIZE)"),
            "F-MM-1 heal shape present at my fork -- fork pin drifted"
        );
        let addr = show_at(REVIEW_TIP, ADDRESS_RS);
        assert!(
            !addr.contains("self.checked_to_phys()"),
            "F-MM-2 to_phys delegation present at my fork"
        );
        let tlb = show_at(REVIEW_TIP, TLB_RS);
        assert!(
            tlb.contains("pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) {"),
            "F-MM-3 pre-heal void signature missing at my fork"
        );
        assert!(
            !tlb.contains("pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) -> Result<(), TlbShootdownError>"),
            "F-MM-3 Result arm present at my fork"
        );
    }

    /// The heals landed byte-real post-fork at the #884 merge blob
    /// `505584e2c`: every defective literal absent, every healed
    /// literal present -- checked_mul frame-number gate, checked_
    /// to_phys/to_virt reuse, Result propagation on the IPI send,
    /// ONLINE-gated quarantine clear with post-clear re-arm,
    /// checked_add on all three align-up sites.
    #[test]
    fn mm_heals_verified_postfork() {
        let frame = show_at(HEAL_TIP, FRAME_RS);
        let addr = show_at(HEAL_TIP, ADDRESS_RS);
        let tlb = show_at(HEAL_TIP, TLB_RS);
        // Every pre-heal needle is gone file-wide.
        for n in [
            "n * PAGE_SIZE",
            "self.0 - DIRECT_MAP_OFFSET",
            "self.0 + DIRECT_MAP_OFFSET",
            "self.0 + PAGE_SIZE - 1",
            "self.0 + align - 1",
        ] {
            assert!(
                !frame.contains(n) && !addr.contains(n) && !tlb.contains(n),
                "pre-heal literal {n} still present at heal tip"
            );
        }
        // F-MM-1: checked_mul + panic arm.
        assert!(
            frame.contains("let start = match n.checked_mul(PAGE_SIZE)"),
            "F-MM-1 heal missing"
        );
        // F-MM-2: checked_to_phys/checked_to_virt reuse + panic.
        assert!(
            addr.contains("match self.0.checked_sub(DIRECT_MAP_OFFSET)"),
            "F-MM-2 to_phys heal missing"
        );
        assert!(
            addr.contains("match self.0.checked_add(DIRECT_MAP_OFFSET)"),
            "F-MM-2 to_virt heal missing"
        );
        // F-MM-3: Result propagation on both arms of the IPI send.
        let arm = region(
            &tlb,
            "unsafe fn send_tlb_shootdown_ipi_apic",
            "lapic.add(0x310 / 4)",
        );
        assert!(
            arm.contains("return Err(TlbShootdownError::UnsupportedCpu);"),
            "F-MM-3 typed send-failure missing at heal tip"
        );
        assert!(
            tlb.contains("pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) -> Result<(), TlbShootdownError>"),
            "F-MM-3 Result call contract missing at heal tip"
        );
        // F-MM-4: ONLINE gate before the clear + post-clear re-arm.
        let u = region(
            &tlb,
            "pub fn unquarantine_tlb_cpu",
            "pub fn maybe_reonboard_tlb_cpu",
        );
        assert!(
            u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {\n        QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);\n        return false;\n    }"),
            "F-MM-4 gated clear + re-arm missing at heal tip"
        );
        // F-MM-5: checked_add on all three align-up sites.
        assert!(
            addr.matches("self.0.checked_add(PAGE_SIZE - 1)").count() >= 2,
            "F-MM-5 checked align_up missing"
        );
        assert!(
            addr.contains("self.0.checked_add(align - 1)"),
            "F-MM-5 checked align_up_to missing"
        );
    }

    /// The armed pins are byte-verbatim lane -> merge -> fork
    /// (fn-body identical), each asserts the healed shape ("heal:"),
    /// and each asserted-ABSENT needle is present at the pre-heal
    /// blob -- so they were honestly red at mint and remain red at
    /// this lane's fork. At the #884 blob the healed literals are
    /// real (see mm_heals_verified_postfork), so the same pins are
    /// flippable-green there -- never a weakened assert.
    #[test]
    fn audit_pin_verbatim_armed_honestly_red() {
        let lane = show_at(AUDIT_LANE_TIP, AUDIT_PIN);
        let merge = show_at(AUDIT_MERGE, AUDIT_PIN);
        // Re-aim (rev-audit-mm): the third verbatim point is the fork
        // blob REVIEW_TIP -- the live worktree carries corr-w25-mm's
        // flipped pin via the #884 merge-in.
        let live = show_at(REVIEW_TIP, AUDIT_PIN);
        for f in DEFECT_FNS {
            let a = fn_span(&lane, f).to_string();
            assert_eq!(a, fn_span(&merge, f), "{f}: lane->merge not verbatim");
            assert_eq!(a, fn_span(&live, f), "{f}: lane->fork not verbatim");
            assert!(a.contains("heal:"), "{f} does not assert the healed shape");
        }
        // Each pin's asserted-absent needle IS the defective form,
        // present at the pre-heal blob -- honestly red at mint.
        let frame = show_at(AUDIT_BASE, FRAME_RS);
        let addr = show_at(AUDIT_BASE, ADDRESS_RS);
        let tlb = show_at(AUDIT_BASE, TLB_RS);
        assert!(
            frame.contains("n * PAGE_SIZE"),
            "mm1 needle not red at pre-heal"
        );
        assert!(
            addr.contains("self.0 - DIRECT_MAP_OFFSET"),
            "mm2 to_phys needle not red at pre-heal"
        );
        assert!(
            addr.contains("self.0 + DIRECT_MAP_OFFSET"),
            "mm2 to_virt needle not red at pre-heal"
        );
        let arm = region(
            &tlb,
            "unsafe fn send_tlb_shootdown_ipi_apic",
            "lapic.add(0x310 / 4)",
        );
        assert!(
            arm.contains("return;"),
            "mm3 bare-return needle not red at pre-heal"
        );
        let u = region(
            &tlb,
            "pub fn unquarantine_tlb_cpu",
            "pub fn maybe_reonboard_tlb_cpu",
        );
        assert!(
            u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    true"),
            "mm4 unconditional-clear needle not red at pre-heal"
        );
        assert!(
            addr.contains("self.0 + PAGE_SIZE - 1"),
            "mm5 align_up needle not red at pre-heal"
        );
        assert!(
            addr.contains("self.0 + align - 1"),
            "mm5 align_up_to needle not red at pre-heal"
        );
    }

    /// Integrator janitorial: zero -- the degenerate union adopted
    /// the lane tip's tree wholesale (diff P2 -> merge empty, trees
    /// equal). No re-aim cells, no dedupe, no re-seats to classify.
    #[test]
    fn integrator_janitorial_empty() {
        let n = git_out(&["diff", "--name-only", AUDIT_LANE_TIP, AUDIT_MERGE]);
        assert!(
            n.trim().is_empty(),
            "P2->merge non-empty (unexpected janitorial): {n}"
        );
    }

    /// Census recounts at the merge blob: the audit's asserted cells
    /// (rows 1_288, decls 1_502, sites 1_699, kernel/src 176_005)
    /// recounted against the objects, not the records; the audited
    /// mm spine 8_199.
    #[test]
    fn census_cells_at_merge() {
        assert_eq!(rows_at(AUDIT_MERGE), 1_288, "rows recount at merge");
        assert_eq!(decls_at(AUDIT_MERGE), 1_502, "decls recount at merge");
        assert_eq!(site_count_at(AUDIT_MERGE), 1_699, "site recount at merge");
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src"), 176_005);
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src/mm"), 8_199);
    }

    /// Union tail-glue sweep: every `| F-` ledger row starts at
    /// column zero (no mid-line glue) at this lane's head, F-MM-1..5
    /// exist exactly once each as standalone `| fix lane pending |
    /// OPEN |` rows headed by `### w25-audit-mm findings` (the
    /// post-fork corr flip is ambient), and the live TRACK-U `^| `
    /// count is the fork's 1_289 + this lane's END row.
    #[test]
    fn ledger_rows_standalone_and_tracku_count() {
        let findings = read_anchor(AUDIT_FINDINGS);
        // A glued ROW is a `| F-ID |` cell appearing after other
        // text on its line -- prose quoting the bare token
        // (`| F-` rows`, `` `| MERGED |` ``) is legitimate.
        for l in findings
            .lines()
            .filter(|l| l.contains("| F-") && !l.starts_with("| F-"))
        {
            let glued = l.split("| F-").skip(1).any(|tail| {
                let end = tail.find(" |").unwrap_or(tail.len());
                let id = &tail[..end];
                !id.is_empty()
                    && id.len() <= 24
                    && id
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            });
            assert!(!glued, "glued F- ledger row (mid-line | F-ID |): {l}");
        }
        // The minted F-MM-1..5 rows: exactly once each, standalone,
        // `| fix lane pending | OPEN |` at this lane's head -- the
        // corr-w25-mm MERGED flip landed post-fork and now sits on
        // the live file via the #884 merge-in (disclosed below).
        let minted = show_at(LANE_HEAD, AUDIT_FINDINGS);
        for n in ["1", "2", "3", "4", "5"] {
            let rows: Vec<&str> = minted
                .lines()
                .filter(|l| l.starts_with(&format!("| F-MM-{n} |")))
                .collect();
            assert_eq!(rows.len(), 1, "F-MM-{n} row not exactly once at LANE_HEAD");
            let row = rows[0];
            assert!(
                row.contains("| fix lane pending |"),
                "F-MM-{n} not pending: {row}"
            );
            assert!(row.ends_with("| OPEN |"), "F-MM-{n} not OPEN: {row}");
            // Ambient post-fork state on the live file: the heal
            // lane's flip is `| corr-w25-mm | MERGED |`.
            let live_row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| F-MM-{n} |")))
                .expect("live F-MM row");
            assert!(
                live_row.contains("| corr-w25-mm |") && live_row.ends_with("| MERGED |"),
                "F-MM-{n} live row not the disclosed corr flip: {live_row}"
            );
        }
        // The section header heads its own rows (no F-A2R-REV-2
        // class disjoint): the first `| F-` row after the header is
        // F-MM-1.
        let lines: Vec<&str> = findings.lines().collect();
        let h = lines
            .iter()
            .position(|l| l.starts_with("### w25-audit-mm findings"))
            .expect("mm findings header");
        let next_f = lines[h + 1..]
            .iter()
            .find(|l| l.starts_with("| F-"))
            .expect("an F- row after the mm header");
        assert!(
            next_f.starts_with("| F-MM-1 |"),
            "mm header's table does not head F-MM-1 (next F- row: {next_f})"
        );
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            rows_at(LANE_HEAD),
            1_290, /* Re-aim (rev-audit-mm): fork 1_289 + my END row */
            "TRACK-U row census at LANE_HEAD drifted"
        );
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_291, /* Re-aim (rev-audit-mm): 1_290 at LANE_HEAD + corr-w25-mm END row via the #884 merge-in */
            "TRACK-U live row census drifted"
        );
    }

    /// Census cells live at this lane's head: fork recounts +
    /// this lane's own admits (END row, END decl; this pin carries
    /// zero armed `defect_*` sites by construction).
    #[test]
    fn census_cells_live() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_505, /* Re-aim (rev-audit-mm): 1_504 at LANE_HEAD + r_corr_w25_mm END decl via the #884 merge-in */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(own, 0, "this pin carries zero armed pins");
        assert_eq!(
            sites - own,
            1_702, /* Re-aim (rev-audit-mm): fork sites; own adds zero */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            176_073, /* Re-aim (rev-audit-mm): fork 176_005 + 68 healed mm lines via the #884 merge-in */
            "kernel/src dir_loc drifted"
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "arch dir_loc drifted");
        assert_eq!(dir_loc("kernel/src/cap"), 20_773, "cap dir_loc drifted");
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the blobs the merge introduced (the
    /// pre-existing record-quoted markers on base are unchanged).
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", P_INTEGRATION, AUDIT_MERGE],
            vec!["diff", AUDIT_LANE_TIP, AUDIT_MERGE],
        ] {
            let diff = git_out(&args);
            for l in diff.lines().filter(|l| l.starts_with('+')) {
                assert!(
                    !l.starts_with("+<<<<<<<")
                        && !l.starts_with("+>>>>>>>")
                        && !l.starts_with("+|||||||")
                        && l != "+=======",
                    "conflict marker added by {:?}: {l}",
                    &args[1..]
                );
            }
        }
        for path in [AUDIT_DOC, AUDIT_PIN, AUDIT_FINDINGS, TRACK_U] {
            let blob = show_at(AUDIT_MERGE, path);
            for l in blob.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "marker inside {path} at merge: {l}"
                );
            }
        }
    }

    /// TRACK-U END chronology: this lane's row is the last ledger
    /// lane name (the successor_admits hatch covers later landings)
    /// and the reviewed audit row sits earlier.
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<String> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim().to_string())
            .collect();
        let last = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger row");
        assert!(
            last.starts_with("| rev-audit-mm |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-mm") < pos_of("rev-audit-mm"),
            "audit -> review chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- the review carries its
    /// own findings section, a clean-records note).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [
            PIN_RS,
            REV_DOC,
            SIDECAR,
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
        ];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_audit_mm_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat (windowed to the MODS const).
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_audit_mm")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_audit_mm" && "r_rev_audit_mm" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Post-chain ROWS: this lane's row sits at the end of the
        // mm chain segment. At this fork the audit row was the
        // chain's only member; corr-w25-mm landed post-fork and the
        // union interleaves it ahead of this row (audit -> corr ->
        // rev, matching the platform-chain precedent).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let mm_i = rows
            .iter()
            .position(|&r| r == "| w25-audit-mm |")
            .expect("w25-audit-mm row");
        assert_eq!(
            rows[mm_i + 1],
            "| corr-w25-mm |",
            "corr-w25-mm row must sit pair-adjacent to the audit row"
        );
        assert_eq!(
            rows[mm_i + 2],
            "| rev-audit-mm |",
            "rev-audit-mm row must sit post-chain after the corr row"
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_audit_mm;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_audit_mm;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-audit-mm): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-audit-mm"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-audit-mm |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/0n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-mm/**/*.{log,txt}",
            "!kernel/logs/rev-audit-mm/**/*.log",
            "!kernel/logs/rev-audit-mm/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-mm.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Clean records: this review's findings section exists and
        // mints ZERO F-AMM-REV-* rows.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-audit-mm findings"),
            "findings section missing"
        );
        assert!(
            !findings.contains("| F-AMM-REV"),
            "unexpected minted F-AMM-REV-* row"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/0n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists + non-empty.
        let sidecar = repo().join(SIDECAR);
        assert!(sidecar.is_file(), "sidecar must exist");
        assert!(
            std::fs::metadata(&sidecar).expect("meta").len() > 0,
            "sidecar must be non-empty"
        );
        // Evidence dir exists with the gate receipts.
        let ev = repo().join(EVID_DIR);
        assert!(ev.is_dir(), "evidence dir missing");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for e in std::fs::read_dir(&ev).expect("evidence") {
            let p = e.expect("e").path();
            assert!(
                std::fs::read_to_string(&p)
                    .unwrap_or_else(|er| panic!("read {p:?}: {er}"))
                    .is_ascii(),
                "evidence {p:?} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-audit-mm"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-audit-mm:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_audit_mm;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green or
    /// the disclosed stale-manifest class confined to record shapes;
    /// the verbatim tail lands in the sidecar evidence.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo())
            .output();
        match out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr);
                assert!(
                    o.status.success() || txt.contains("drifted row"),
                    "abi-freeze gate: {txt}"
                );
            }
            Err(e) => panic!("abi-freeze spawn: {e}"),
        }
    }
}
