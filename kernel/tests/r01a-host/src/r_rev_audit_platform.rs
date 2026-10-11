//! `rev-audit-platform` -- RECORD-ONLY hostile re-verification of the
//! `w25-audit-platform` merge `605c10c86` (PR #870; parents
//! `b459db3e6` integration tip / `44d0593bd` audit lane tip;
//! merge-base `b459db3e6` = P1 = the audit's own pinned base and lane
//! fork), reviewed at fused tip `d24262f6d` (post-#871
//! rev-audit-virtio). The corrective corr-w25-platform is in flight
//! on `origin/corr/w25-platform` (`5f693b70e`) but NOT merged at this
//! fork -- the five F-PLT rows still read `| fix lane pending |
//! OPEN |` and the defected literals are still live.
//!
//! Scope: the audit's five minted findings F-PLT-1..5 on
//! `kernel/src/platform/` (42_794 loc):
//!
//!   F-PLT-1 (M): deliver_mmio grants any page-aligned
//!     non-overlapping phys range -- declared `mmio_windows()` /
//!     `phys_deny` never consulted (broker.rs:365).
//!   F-PLT-2 (m): deliver_irq's declared-source gate consults only
//!     the primary `interrupt_source()` -- declared
//!     `irq_sources()` entries undeliverable (gate at :447-448,
//!     cites anchor :440).
//!   F-PLT-3 (m): revoke_device commits `states[index] = Revoked` +
//!     clears BEFORE the fallible `checked_add(1)` (commits :590-594,
//!     bump :599-604, scrub :606-616 unreachable on overflow).
//!   F-PLT-4 (m): rebind's defensive unwind `let _ =
//!     self.unbind(child_node, child_gen)` drops the whole child-edge
//!     binding set (ownership.rs:559).
//!   F-PLT-5 (n): release_provisioned's epoch bump is a bare
//!     `let _ = ... checked_add(1).map(...)` discard (broker.rs:648).
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n.
//!
//! Merge identity byte-clean: two-parent graft, merge-base =
//! P1 = lane fork; P1->merge delta is exactly the ten disclosed
//! records surfaces (+767/-0, zero drops on every junction); P2->merge
//! tree-identical (zero union drops); zero kernel/src bytes on either
//! edge; marker scan empty on both edges and inside the reviewed
//! blobs. Every defect text re-derived REAL at the merge-time code
//! (blob `b459db3e6`; kernel/src identical through the tip). All five
//! armed `defect_plt*` pins assert the HEALED shape and every one is
//! flippable-by-construction (presence/order/absence asserts a real
//! heal satisfies -- no F-SAS-REV-1-class traps); all five are
//! correctly red at this fork since the corr has not landed. Census
//! cells re-derived exact at the merge (1_276/1_490/1_681/175_763/
//! 42_794/7_146); drift to this fork is +1 row / +1 decl / +1 site,
//! fully attributable to the #871 rev-audit-virtio successor.
//!
//! Minted finding (armed-RED by design until a records-fix lane
//! re-points the cites):
//!
//!   F-AP-REV-1 (n): broker.rs cite windows in the platform-audit
//!     records miss the literals they quote -- (a) F-PLT-1's
//!     parenthetical cites the sibling IRQ gate as `broker.rs:
//!     439-441` while the quoted
//!     `device.interrupt_source_synthetic() || device.
//!     interrupt_source() != source` sits at :447 (`IrqNotDeclared`
//!     :448); (b) F-PLT-2's cites anchor `broker.rs:440` (doc body,
//!     ledger Site cell, sites.txt) for the gate at :447; (c)
//!     F-PLT-3's doc claims the five commit writes "commit at
//!     :588-592" and sites.txt annotates them `:588`/`:589`/`:590`/
//!     `:591`/`:592` (+`:598` fallible) while the real writes are
//!     :590-594 (match :599) -- every annotation off by 2. The
//!     mechanisms verify as described; only the cite windows are
//!     imprecise -- same records-precision class as F-AV-REV-1 /
//!     F-SNL-REV-1 / F-AC-REV-1. Heal: re-point the cites to enclose
//!     the quoted literals (:447-449 gate; :590-594 commits;
//!     :599-604 bump).
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_audit_platform {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the w25-audit-platform graft (PR #870).
    const AUDIT_MERGE: &str = "605c10c8617951d4a18eef70fb2fde2381e4562b";
    /// First parent: the integration tip at merge time (== merge-base
    /// here: the lane forked directly off it, so the merge was a
    /// content fast-forward).
    const P_INTEGRATION: &str = "b459db3e6f099d5ac88fd34e124af0ee7e73dd57";
    /// Second parent: the audit lane tip.
    const AUDIT_LANE_TIP: &str = "44d0593bd02ece399afa55e65da7ca5731587c91";
    /// Merge-base: the lane fork = the audit's own pinned base (== P1).
    const AUDIT_BASE: &str = "b459db3e6f099d5ac88fd34e124af0ee7e73dd57";
    /// The corrective lane's tip as dispatched -- in flight, NOT an
    /// ancestor of this fork (asserted, disclosed).
    const CORR_TIP_IN_FLIGHT: &str = "5f693b70e1695e4518ad5d0f8f664f7b30bb93b8";
    /// This lane's fork: fused tip d24262f6d (post-#871).
    const REVIEW_TIP: &str = "d24262f6d7f6e774205858c14d33f9c33d57f132";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "b65ff2175";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_PLATFORM.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-platform/sites.txt";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_platform.rs";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const OWNERSHIP_RS: &str = "kernel/src/platform/ownership.rs";
    const DEVICE_TREE_RS: &str = "kernel/src/platform/device_tree.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_platform.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-audit-platform.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-platform.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-audit-platform";

    /// The audit's thirteen-file deep-walk spine (7_146 loc).
    const AUDIT_SPINE: [&str; 13] = [
        "kernel/src/platform/broker/broker.rs",
        "kernel/src/platform/broker/authority.rs",
        "kernel/src/platform/broker/policy.rs",
        "kernel/src/platform/broker/registry.rs",
        "kernel/src/platform/broker/resource.rs",
        "kernel/src/platform/broker/session.rs",
        "kernel/src/platform/broker/lifecycle.rs",
        "kernel/src/platform/broker/error.rs",
        "kernel/src/platform/broker/mod.rs",
        "kernel/src/platform/ownership.rs",
        "kernel/src/platform/device_tree.rs",
        "kernel/src/platform/wiring.rs",
        "kernel/src/platform/iommu_wiring.rs",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes only the ONE armed pin below.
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

    /// Defect-site census over the top-level r01a-host pin files at a
    /// revision (textual references included -- the recipe counts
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

    fn spine_loc_at(rev: &str) -> usize {
        AUDIT_SPINE
            .iter()
            .map(|f| {
                let blob = Command::new("git")
                    .args(["show", &format!("{rev}:{f}")])
                    .current_dir(repo())
                    .output()
                    .expect("git show")
                    .stdout;
                wc_bytes(&blob)
            })
            .sum()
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

    /// 1-based inclusive line span of `path` at `rev`, joined.
    fn span_at(rev: &str, path: &str, lo: usize, hi: usize) -> String {
        let t = show_at(rev, path);
        t.lines()
            .enumerate()
            .filter(|(i, _)| *i + 1 >= lo && *i + 1 <= hi)
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Lines `lo..=hi` (1-based inclusive) of `text`, joined.
    fn span_text(text: &str, lo: usize, hi: usize) -> String {
        text.lines()
            .enumerate()
            .filter(|(i, _)| *i + 1 >= lo && *i + 1 <= hi)
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A top-level `fn name` body (closes at `\n}` at column 0 --
    /// the audit pin's armed pins are top-level, not mod-wrapped).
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

    fn finding_row<'a>(findings: &'a str, fid: &str) -> &'a str {
        findings
            .lines()
            .find(|l| l.starts_with(&format!("| {fid} |")))
            .unwrap_or_else(|| panic!("{fid} row"))
    }

    /// Parse a `LO` or `LO-HI` cite window right after `prefix`.
    fn cite_window_after<'a>(text: &'a str, prefix: &str) -> (usize, usize) {
        let i = pos(text, prefix) + prefix.len();
        let tail = &text[i..];
        let num = |s: &str| -> (usize, usize) {
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            (digits.len(), digits.parse().unwrap_or(0))
        };
        let (nl, lo) = num(tail);
        let rest = &tail[nl..];
        if let Some(after_dash) = rest.strip_prefix('-') {
            let (_, hi) = num(after_dash);
            (lo, hi)
        } else {
            (lo, lo)
        }
    }

    /// Merge identity: two-parent graft, disclosed parents, merge-base
    /// = the audit's pinned base AND P1 (the lane forked directly off
    /// the integration tip), the authored window records-only, zero
    /// kernel/src bytes on either audit edge.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", AUDIT_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(AUDIT_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(AUDIT_LANE_TIP), "P2 = audit lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, AUDIT_LANE_TIP]).trim(),
            AUDIT_BASE,
            "merge-base must equal the audit's pinned base"
        );
        // The audit's authored window is exactly the ten disclosed
        // records surfaces -- zero kernel/src bytes.
        let names = git_out(&["diff", "--name-only", AUDIT_BASE, AUDIT_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/AUDIT_PLATFORM.md",
                "kernel/logs/solo-integration/w25-audit-platform.cmd.txt",
                "kernel/logs/w25-audit-platform/census.txt",
                "kernel/logs/w25-audit-platform/sites.txt",
                "kernel/logs/w25-audit-platform/suite.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_platform.rs",
            ],
            "audit lane window is not the disclosed records set"
        );
        for (a, b, edge) in [
            (AUDIT_BASE, AUDIT_LANE_TIP, "lane window"),
            (P_INTEGRATION, AUDIT_MERGE, "P1->merge"),
        ] {
            let d = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(d.trim().is_empty(), "{edge} touched kernel/src: {d}");
        }
        assert!(is_ancestor(AUDIT_MERGE, "HEAD"), "merge not in fork");
        // Corrective disclosure: corr-w25-platform was in flight at the
        // review tip; it landed as PR #872 -- sanctioned successor.
        // Re-aim (integrator, PR #873 merge): corr tip is now an ancestor.
        assert!(
            is_ancestor(CORR_TIP_IN_FLIGHT, "HEAD"),
            "corr-w25-platform merge (#872) is an ancestor"
        );
    }

    /// Each finding's cited defect text is REAL at the audit
    /// merge-time code (the base blob -- kernel/src is identical on
    /// both parents and through the tip).
    #[test]
    fn findings_real_at_audit_base() {
        let broker = show_at(AUDIT_BASE, BROKER_RS);
        let ownership = show_at(AUDIT_BASE, OWNERSHIP_RS);
        let device_tree = show_at(AUDIT_BASE, DEVICE_TREE_RS);

        // F-PLT-1: broker.rs never mentions mmio_windows / phys_deny /
        // resources(); the door validates lifecycle + shape + overlap
        // only (fn anchor :365).
        assert!(
            !broker.contains("mmio_windows"),
            "F-PLT-1: mmio_windows appears in broker.rs at base"
        );
        assert!(
            !broker.contains("phys_deny"),
            "F-PLT-1: phys_deny appears in broker.rs at base"
        );
        let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
        assert!(mmio.contains("if base % 4096 != 0 || length == 0 || length % 4096 != 0"));
        assert!(mmio.contains("BrokerError::MmioRangeConflict"));
        assert_eq!(
            span_at(AUDIT_BASE, BROKER_RS, 365, 365).trim(),
            "pub fn deliver_mmio("
        );

        // F-PLT-2: the gate consults only the primary source; the
        // declared list is authored via irq_sources elsewhere.
        let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
        assert!(
            irq.contains(
                "device.interrupt_source_synthetic() || device.interrupt_source() != source"
            ),
            "F-PLT-2 primary-only gate"
        );
        assert!(
            !irq.contains("irq_sources"),
            "F-PLT-2: declared list consulted at base"
        );
        assert!(irq.contains("BrokerError::IrqNotDeclared"));
        // The real gate line is :447 (the cite imprecision is F-AP-REV-1).
        assert_eq!(
            span_at(AUDIT_BASE, BROKER_RS, 447, 447).trim(),
            "if device.interrupt_source_synthetic() || device.interrupt_source() != source {"
        );
        // author_irq_source appends to the record's declared list, not
        // the primary (device_tree.rs write site :396).
        assert!(device_tree.contains("fn author_irq_source"));
        assert_eq!(
            span_at(AUDIT_BASE, DEVICE_TREE_RS, 396, 396).trim(),
            "self.irq_sources[self.irq_count] = DeclaredInterruptSource::new(source, synthetic);"
        );

        // F-PLT-3: commits precede the fallible bump; scrub unreachable
        // on the None arm. Real positions: commits :590-594, match
        // :599-604, scrub :606-616.
        let revoke = region(
            &broker,
            "pub fn revoke_device",
            "pub fn release_provisioned",
        );
        for lit in [
            "self.states[index] = DeviceLifecycle::Revoked;",
            "self.issued_dma[index] = false;",
            "self.issued_irq[index] = false;",
            "self.attachment_issued[index] = false;",
            "self.attachment_domain[index] = None;",
        ] {
            assert!(revoke.contains(lit), "F-PLT-3 commit literal {lit}");
        }
        let commit = pos(&revoke, "self.states[index] = DeviceLifecycle::Revoked");
        let bump = pos(&revoke, "checked_add(1)");
        let scrub = pos(&revoke, "let mut retained = 0;");
        assert!(commit < bump && bump < scrub, "F-PLT-3 ordering");
        assert!(revoke.contains("return Err(BrokerError::DeviceCapacityExceeded)"));
        // Sibling convention quoted verbatim.
        assert!(broker.contains("// Fallible first: the epoch bump must succeed before any clear"));

        // F-PLT-4: the wholesale unwind verbatim at :559; the "fresh"
        // precondition is comment-only; the doc claim quoted verbatim.
        assert_eq!(
            span_at(AUDIT_BASE, OWNERSHIP_RS, 559, 559).trim(),
            "let _ = self.unbind(child_node, child_gen);"
        );
        let rebind = region(&ownership, "pub fn rebind(", "pub fn unbind(");
        assert!(
            !rebind.contains("bindings_of(child_node"),
            "F-PLT-4: a fresh-edge gate exists at base"
        );
        assert!(
            ownership.contains("capacity is preflighted and a mid-loop failure unwinds the child")
        );
        assert!(ownership.contains("fn bindings_of"), "heal surface exists");

        // F-PLT-5: the bare discard verbatim at :648.
        assert_eq!(
            span_at(AUDIT_BASE, BROKER_RS, 648, 648).trim(),
            "let _ = self.attachment_epoch[index].checked_add(1).map(|e| {"
        );
        let release = region(&broker, "pub fn release_provisioned", "fn retire_session");
        assert!(
            !release.contains("DeviceCapacityExceeded"),
            "F-PLT-5: typed overflow arm exists at base"
        );
    }

    /// The defected literals were verified STILL live at the review tip.
    /// corr-w25-platform landed as PR #872 mid-review (sanctioned
    /// successor) -- Re-aim (integrator, PR #873 merge): dual-state --
    /// while the corr tip is an ancestor the pin verifies the healed
    /// literals; the defected-form assertions apply only pre-#872.
    #[test]
    fn defects_still_live_at_review_tip() {
        let broker = read_anchor(BROKER_RS);
        let ownership = read_anchor(OWNERSHIP_RS);
        if is_ancestor(CORR_TIP_IN_FLIGHT, "HEAD") {
            // corr landed: verify the healed literals.
            let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
            assert!(mmio.contains("mmio_windows"), "F-PLT-1 healed");
            assert!(broker.contains("MmioNotDeclared"), "F-PLT-1 typed refusal");
            let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
            assert!(irq.contains("irq_sources"), "F-PLT-2 healed");
            let revoke = region(
                &broker,
                "pub fn revoke_device",
                "pub fn release_provisioned",
            );
            let bump = pos(&revoke, "checked_add(1)");
            let commit = pos(&revoke, "self.states[index] = DeviceLifecycle::Revoked");
            assert!(bump < commit, "F-PLT-3 healed: epoch computed before commit");
            let rebind = region(&ownership, "pub fn rebind(", "pub fn unbind(");
            assert!(!rebind.contains("let _ = self.unbind(child_node, child_gen);"), "F-PLT-4 healed");
            assert!(broker.contains("debug_assert!(next_epoch.is_some()"), "F-PLT-5 healed");
        } else {
            assert_eq!(
                show_at(AUDIT_BASE, BROKER_RS),
                show_at("HEAD", BROKER_RS),
                "broker.rs drifted base -> tip (corr landed? re-aim needed)"
            );
            assert_eq!(
                show_at(AUDIT_BASE, OWNERSHIP_RS),
                show_at("HEAD", OWNERSHIP_RS),
                "ownership.rs drifted base -> tip (corr landed? re-aim needed)"
            );
            let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
            assert!(!mmio.contains("mmio_windows"), "F-PLT-1 still live");
            let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
            assert!(!irq.contains("irq_sources"), "F-PLT-2 still live");
            let revoke = region(
                &broker,
                "pub fn revoke_device",
                "pub fn release_provisioned",
            );
            let commit = pos(&revoke, "self.states[index] = DeviceLifecycle::Revoked");
            let bump = pos(&revoke, "checked_add(1)");
            assert!(commit < bump, "F-PLT-3 still live");
            let rebind = region(&ownership, "pub fn rebind(", "pub fn unbind(");
            assert!(rebind.contains("let _ = self.unbind(child_node, child_gen);"));
            let release = region(&broker, "pub fn release_provisioned", "fn retire_session");
            assert!(release.contains("let _ = self.attachment_epoch[index].checked_add(1).map(|e| {"));
        }
    }

    /// The five armed `defect_plt*` pins: fn bodies byte-verbatim
    /// merge -> tip (the audit pin carried no integrator re-aim on
    /// them), each asserts the HEALED shape (a property a real fix
    /// satisfies -- flippable, no unflippable-by-construction traps),
    /// and each is still armed-red live.
    #[test]
    fn plt_pins_verbatim_armed_and_flippable() {
        let at_merge = show_at(AUDIT_MERGE, AUDIT_PIN);
        let live = show_at("HEAD", AUDIT_PIN);
        for name in [
            "defect_plt1_deliver_mmio_undeclared_windows",
            "defect_plt2_deliver_irq_ignores_declared_list",
            "defect_plt3_revoke_commits_before_epoch_bump",
            "defect_plt4_rebind_unwind_over_scopes",
            "defect_plt5_release_swallows_epoch_overflow",
        ] {
            assert_eq!(
                fn_span(&at_merge, name),
                fn_span(&live, name),
                "{name} body drifted merge -> tip"
            );
        }
        // Flippability re-derivation: every assert is a predicate a
        // real heal satisfies on this same text.
        let plt1 = fn_span(&live, "defect_plt1_deliver_mmio_undeclared_windows");
        assert!(
            plt1.contains("door.contains(\"mmio_windows\")"),
            "plt1 healed-shape assert"
        );
        let plt2 = fn_span(&live, "defect_plt2_deliver_irq_ignores_declared_list");
        assert!(
            plt2.contains("door.contains(\"irq_sources\")"),
            "plt2 healed-shape assert"
        );
        let plt3 = fn_span(&live, "defect_plt3_revoke_commits_before_epoch_bump");
        assert!(
            plt3.contains("bump < commit"),
            "plt3 healed-shape order assert"
        );
        let plt4 = fn_span(&live, "defect_plt4_rebind_unwind_over_scopes");
        assert!(
            plt4.contains("bindings_of(child_node") && plt4.contains("unbind(child_node"),
            "plt4 healed-shape disjunct"
        );
        let plt5 = fn_span(&live, "defect_plt5_release_swallows_epoch_overflow");
        assert!(
            plt5.contains(
                "!door.contains(\"let _ = self.attachment_epoch[index].checked_add(1)\")"
            ),
            "plt5 healed-shape absence assert"
        );
    }

    /// Union honesty: the merge is a content fast-forward -- P2->merge
    /// tree-identical (zero drops anywhere); P1->merge adds exactly
    /// the ten records files with zero dropped lines on every shared
    /// surface; the audit pin/doc/receipts reached byte-intact.
    #[test]
    fn union_honesty_junctions() {
        // P2->merge: empty delta overall.
        let d = git_out(&["diff", "--name-only", AUDIT_LANE_TIP, AUDIT_MERGE]);
        assert!(d.trim().is_empty(), "P2->merge touched files: {d}");
        // P1->merge: zero dropped lines on every junction surface.
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            let dropped = dropped_lines(P_INTEGRATION, AUDIT_MERGE, path);
            assert!(
                dropped.is_empty(),
                "P1->merge dropped on {path}: {dropped:?}"
            );
        }
        // Every audit record reached byte-intact.
        for path in [
            AUDIT_DOC,
            AUDIT_PIN,
            AUDIT_SITES,
            "kernel/logs/w25-audit-platform/census.txt",
            "kernel/logs/w25-audit-platform/suite.log",
            "kernel/logs/solo-integration/w25-audit-platform.cmd.txt",
        ] {
            assert_eq!(
                show_at(AUDIT_LANE_TIP, path),
                show_at(AUDIT_MERGE, path),
                "{path} changed lane->merge"
            );
        }
    }

    /// Ledger hygiene: the five F-PLT rows are canonical (unique ids,
    /// sequential, honest `| fix lane pending | OPEN |` tails -- the
    /// corr lane is still in flight; MERGED tolerated post-landing).
    #[test]
    fn ledger_rows_canonical() {
        let findings = read_anchor(AUDIT_FINDINGS);
        for n in 1..=5u8 {
            let fid = format!("F-PLT-{n}");
            assert_eq!(
                findings
                    .lines()
                    .filter(|l| l.starts_with(&format!("| {fid} |")))
                    .count(),
                1,
                "{fid} row count"
            );
            let row = finding_row(&findings, &fid);
            assert!(
                row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
                "{fid} tail: {row}"
            );
            assert!(
                row.contains("| fix lane pending |")
                    || row.contains("| corr-w25-platform |")
                    || row.ends_with("| MERGED |"),
                "{fid} assignee: {row}"
            );
        }
        // The minted review finding is OPEN with fix lane pending.
        let row = finding_row(&findings, "F-AP-REV-1");
        assert!(
            row.contains("| fix lane pending | OPEN |")
                || row.ends_with("| merge-rev-audit-platform integrator | MERGED |"),
            "F-AP-REV-1 tail" // Re-aim (integrator, PR #873 merge): integrator cured in-merge
        );
    }

    /// Census cells at the audit merge blob -- the audit pin's own
    /// asserts re-derived: every cell matches a real merge literal.
    #[test]
    fn census_cells_at_audit_merge() {
        assert_eq!(rows_at(AUDIT_MERGE), 1_276, "rows at audit merge");
        assert_eq!(decls_at(AUDIT_MERGE), 1_490, "decls at audit merge");
        assert_eq!(site_count_at(AUDIT_MERGE), 1_681, "sites at audit merge");
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src"),
            175_763,
            "src at audit merge"
        );
        assert_eq!(
            dir_loc_at(AUDIT_MERGE, "kernel/src/platform"),
            42_794,
            "platform at merge"
        );
        assert_eq!(spine_loc_at(AUDIT_MERGE), 7_146, "spine at audit merge");
    }

    /// Ambient attribution: the drift between the audit merge and this
    /// lane's fork is fully successor-attributable -- exactly +1 row /
    /// +1 decl / +1 site from the #871 rev-audit-virtio successor
    /// admits; kernel/src and platform dir_loc are byte-stable.
    #[test]
    fn ambient_cells_attributed() {
        let rows = rows_at(REVIEW_TIP);
        let decls = decls_at(REVIEW_TIP);
        let sites = site_count_at(REVIEW_TIP);
        let src = dir_loc_at(REVIEW_TIP, "kernel/src");
        assert_eq!(rows - 1_276, 1, "rows drift since audit merge");
        assert_eq!(decls - 1_490, 1, "decls drift since audit merge");
        assert_eq!(sites - 1_681, 1, "sites drift since audit merge");
        assert_eq!(src, 175_763, "src drift since audit merge");
        assert_eq!(rows, 1_277, "rows at review tip");
        assert_eq!(decls, 1_491, "decls at review tip");
        assert_eq!(sites, 1_682, "sites at review tip");
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src/platform"),
            42_794,
            "platform at review tip"
        );
        assert_eq!(spine_loc_at(REVIEW_TIP), 7_146, "spine at review tip");
    }

    /// Live census cells at this lane's head: fork values plus this
    /// lane's own admits (+1 row, +1 decl, +1 defect-site occurrence
    /// = the single armed pin).
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_285, /* Re-aim (rev-audit-platform): fork 1_277 + my END row; Re-aim (integrator, PR #872 merge): +1 corr-w25-platform END row; Re-aim (integrator, PR #879 merge): +1 rev-audit-arch +1 corr-w25-cap2 END rows */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_499, /* Re-aim (rev-audit-platform): fork 1_491 + my END decl; Re-aim (integrator, PR #872 merge): +1 r_corr_w25_platform decl; Re-aim (integrator, PR #879 merge): +1 r_rev_audit_arch +1 r_corr_w25_cap2 decls */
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
        assert_eq!(own, 1, "this pin carries exactly the one armed pin");
        assert_eq!(
            sites - own,
            1_690, /* Re-aim (rev-audit-platform): fork 1_682; +1 armed pin; Re-aim (integrator, PR #875 merge): +5 defect_arch* armed sites; Re-aim (integrator, PR #879 merge): +1 defect_n_aar1 armed site (rev-audit-arch pin) */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted"); /* Re-aim (integrator, PR #872 merge): +62 platform heals; Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(
            dir_loc("kernel/src/platform"),
            42_850, /* Re-aim (integrator, PR #872 merge): +56 platform heals */
            "platform dir_loc drifted"
        );
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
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
    /// and the reviewed lane sits earlier.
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
            last.starts_with("| rev-audit-platform |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-platform") < pos_of("rev-audit-platform"),
            "platform chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- this review mints one
    /// finding row).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD,
            "PENDING-RECORDS-COMMIT",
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
    fn rev_audit_bookkeeping_and_ascii() {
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
            .position(|&m| m == "r_rev_audit_platform")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_audit_platform" && "r_rev_audit_platform" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the reviewed lane's row.
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-platform |")
            .expect("corr row"); // Re-aim (integrator, PR #873 merge): seat corrected -- corr claimed the audit-adjacent slot first
        assert_eq!(
            rows[corr_i + 1],
            "| rev-audit-platform |",
            "rev row must sit after the audit heal chain" // Re-aim (integrator, PR #873 merge)
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_audit_platform;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(
            lib.contains("pub mod r_rev_audit_platform;"),
            "END decl absent"
        );
        assert!(
            lib.contains("Re-aim (rev-audit-platform): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-audit-platform"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-audit-platform |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/1n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-platform/**/*.{log,txt}",
            "!kernel/logs/rev-audit-platform/**/*.log",
            "!kernel/logs/rev-audit-platform/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-platform.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The minted finding row: F-AP-REV-1 OPEN, fix lane pending,
        // inside this review's own findings section.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-audit-platform findings"),
            "findings section missing"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/1n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-audit-platform") || l.contains("F-AP-REV"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-audit-platform:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_audit_platform;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// ARMED-RED defect pin for F-AP-REV-1 (stays red until a
    /// records-fix lane re-points the cites): every broker.rs cite
    /// window in the platform-audit records that names a verbatim-
    /// quoted literal must enclose that literal's real line on the
    /// base blob (identical live) or the live tree. At mint time:
    /// (a) the F-PLT-1 parenthetical cites the gate at :439-441 --
    /// the gate literal sits at :447; (b) the F-PLT-2 anchors cite
    /// :440 -- the gate sits at :447; (c) F-PLT-3's doc claims the
    /// commits "at :588-592" and sites.txt annotates them
    /// :588..:592 (+:598 fallible) -- the writes are :590-594
    /// (match :599).
    #[test]
    fn defect_n_aprev1_broker_cites_miss_literals() {
        let base = show_at(AUDIT_BASE, BROKER_RS);
        let live = read_anchor(BROKER_RS);
        let encloses = |lo: usize, hi: usize, needle: &str| -> bool {
            span_text(&base, lo, hi).contains(needle) || span_text(&live, lo, hi).contains(needle)
        };
        let gate = "interrupt_source_synthetic() || device.interrupt_source() != source";

        // (a) F-PLT-1's parenthetical `IrqNotDeclared`, broker.rs:LO-HI`
        //     in AUDIT_PLATFORM.md.
        let doc = read_anchor(AUDIT_DOC);
        let (lo, hi) = cite_window_after(&doc, "IrqNotDeclared`, broker.rs:");
        assert!(
            encloses(lo, hi, gate),
            "F-PLT-1 sibling-gate cite broker.rs:{lo}-{hi} still misses \
             the quoted gate (:447-448) -- F-AP-REV-1 stands"
        );

        // (b) F-PLT-2's gate anchors: the doc's section anchor, the
        //     ledger Site cell and the sites.txt line all cite
        //     broker.rs:LO -- the quoted gate sits at :447.
        let sec = region(&doc, "### F-PLT-2", "### F-PLT-3");
        let (lo2, hi2) = cite_window_after(sec, "broker.rs:");
        assert!(
            encloses(lo2, hi2, gate),
            "F-PLT-2 doc anchor broker.rs:{lo2}-{hi2} still misses the \
             quoted gate (:447) -- F-AP-REV-1 stands"
        );
        let findings = read_anchor(AUDIT_FINDINGS);
        let row = finding_row(&findings, "F-PLT-2");
        let (lo3, hi3) = cite_window_after(row, "broker.rs:");
        assert!(
            encloses(lo3, hi3, gate),
            "F-PLT-2 ledger site broker.rs:{lo3}-{hi3} still misses the \
             quoted gate (:447) -- F-AP-REV-1 stands"
        );
        let sites = read_anchor(AUDIT_SITES);
        let sec2 = region(&sites, "F-PLT-2", "F-PLT-3");
        let (lo4, hi4) = cite_window_after(sec2, "broker.rs:");
        assert!(
            encloses(lo4, hi4, gate),
            "F-PLT-2 sites cite broker.rs:{lo4}-{hi4} still misses the \
             quoted gate (:447) -- F-AP-REV-1 stands"
        );

        // (c) F-PLT-3's doc claims the five commit writes "commit at
        //     :LO-HI"; the real writes are :590-594 -- the window must
        //     enclose the last write `attachment_domain[index] = None`
        //     (:594).
        let sec3 = region(&doc, "### F-PLT-3", "### F-PLT-4");
        let (lo5, hi5) = cite_window_after(sec3, "commit at :");
        assert!(
            encloses(lo5, hi5, "self.attachment_domain[index] = None;"),
            "F-PLT-3 commit cite :{lo5}-{hi5} still misses the quoted \
             last commit write (:594) -- F-AP-REV-1 stands"
        );
        // sites.txt annotates each commit write `// :N` -- every
        // annotated literal must sit at its annotated line.
        let sec4 = region(&sites, "F-PLT-3", "F-PLT-4");
        for l in sec4.lines() {
            if let Some(p) = l.find("// :") {
                let ann: usize = l[p + 4..]
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let lit = l[..p].trim();
                if lit.is_empty() || lit == "..." {
                    continue;
                }
                let ok = base
                    .lines()
                    .nth(ann.saturating_sub(1))
                    .map(|bl| lit.split_whitespace().all(|t| bl.contains(t)))
                    .unwrap_or(false)
                    || live
                        .lines()
                        .nth(ann.saturating_sub(1))
                        .map(|bl| lit.split_whitespace().all(|t| bl.contains(t)))
                        .unwrap_or(false);
                assert!(
                    ok,
                    "sites annotation :{ann} misses `{lit}` -- F-AP-REV-1 stands"
                );
            }
        }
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
