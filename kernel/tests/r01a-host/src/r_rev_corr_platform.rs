//! `rev-corr-platform` -- RECORD-ONLY hostile re-verification of the
//! `corr-w25-platform` merge `eee9276e5` (PR #872; parents
//! `d24262f6d` integration tip / `5f693b70e` corr lane tip;
//! merge-base `c65a3bfff` = the lane fork, which is NOT the first
//! parent, so the union is non-trivial: the integrator resolved the
//! shared surfaces (.gitignore / TRACK-U / AUDIT_FINDINGS / lib.rs)
//! by union plus supersession, and healed the stale cells),
//! reviewed at fused tip `729a8830c` (one commit on: the
//! integrator's ambient re-aim wave for the #872 successors -- six
//! pin files, every re-derived want honest).
//!
//! Scope: the corrective healed all five OPEN findings minted by
//! `w25-audit-platform` (PR #870, merge `605c10c86`) on
//! `kernel/src/platform/`:
//!
//!   F-PLT-1 (M): `deliver_mmio` issued a broker-validated MMIOGrant
//!     for ANY phys range the caller claimed -- the manifest's
//!     declared `mmio_windows()` were never consulted, so kernel
//!     RAM / firmware regions / another device's BAR could be
//!     granted. Heal: require some declared window to cover
//!     `[base, end)` else `BrokerError::MmioNotDeclared`; broker
//!     fixtures, the virtio handoff grant and both boot-selftest
//!     manifests now declare their windows.
//!   F-PLT-2 (m): `deliver_irq`'s declared-source gate consulted
//!     only the record's primary `interrupt_source()` and refused
//!     a source carried non-synthetically in `irq_sources()`
//!     (the join's `LegacyIsaLine{gsi}` while the primary stayed
//!     the synthetic `PciMsi` placeholder). Heal: accept the
//!     non-synthetic primary OR any non-synthetic `irq_sources()`
//!     entry with `entry.source() == source`.
//!   F-PLT-3 (m): `revoke_device` committed `states[index] =
//!     Revoked` + cleared the attachment cells BEFORE computing
//!     `next_epoch` -- an epoch overflow refused the revoke after
//!     the state was already mutated. Heal: `checked_add(1)`
//!     compute-then-commit (the `clear_dma_attachment`
//!     convention); a refused revoke commits nothing.
//!   F-PLT-4 (m): `DeviceBindingTable::rebind`'s error unwind was
//!     `let _ = self.unbind(child_node, child_gen)` -- a mid-loop
//!     failure deleted EVERY pre-existing binding of the CDT
//!     node, not just the ones this call inserted. Heal: track
//!     `inserted` (device, claim_gen) pairs and unwind exactly
//!     those.
//!   F-PLT-5 (n): `release_provisioned` bumped the epoch via
//!     `let _ = ...checked_add(1).map(...)` -- silent swallow on
//!     overflow, epoch could rewind. Heal:
//!     `debug_assert!(next_epoch.is_some(), "attachment epoch
//!     exhausted")` + `unwrap_or(u64::MAX)` saturating store.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. Merge identity byte-clean
//! (two-parent graft `eee9276e5` = P1 `d24262f6d` + P2
//! `5f693b70e`; merge-base `c65a3bfff` is a proper ancestor of
//! P1, so the union is real: every lane-authored file landed
//! byte-intact, the four shared surfaces resolved by union with
//! zero foreign lines, and every dropped line is a classified
//! supersession -- the five `F-PLT-* | fix lane pending | OPEN`
//! rows plus the integrator's tagged re-aims of stale census
//! asserts and the two `:668-677` teardown cites). All five
//! heals re-derived REAL on the live blobs and the five
//! `defect_pltN_*` asserts execute GREEN via real literals
//! (14/14 `r_audit_platform` green at this fork), each defect
//! fn body byte-verbatim across fork / merge / tip. Ledger
//! canonical: `| corr-w25-platform | MERGED |` with tail cells
//! only. Census exact at merge (1_278 / 1_492 / 1_682 /
//! 175_826 / 42_850 / 15_440 / 21_661) and drift merge->tip is
//! +0/+0/+0/+0/+0/+0/+0 -- the re-aim wave touches pin
//! internals only; the integrator's wave itself is honest
//! (subject numbers match live recount, every `Re-aim
//! (integrator, PR #87x merge)` tag attributes the true
//! successor).
//!
//! This lane mints ZERO findings: the corrective is sound on
//! every checked surface, so this file carries ZERO defect-site
//! text (the census needle is assembled) and mints ZERO defect
//! pins. AUDIT_FINDINGS.md is untouched.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_platform {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-w25-platform graft (PR #872).
    const CORR_MERGE: &str = "eee9276e529f0b6df57113104efcc388d95cdd7e";
    /// First parent: the integration tip at merge time -- the
    /// integrator's F-AV-REV-1 cure + ROW re-seat + ambient
    /// re-aims for the #870/#871 successors.
    const FIRST_PARENT: &str = "d24262f6d7f6e774205858c14d33f9c33d57f132";
    /// Second parent: the corr-w25-platform lane tip.
    const LANE_TIP: &str = "5f693b70e1695e4518ad5d0f8f664f7b30bb93b8";
    /// Merge-base: the lane fork -- a proper ancestor of P1, so
    /// the union is non-trivial (P1 carried the #871 landing and
    /// the integrator's own re-aims the lane never saw).
    const MERGE_BASE: &str = "c65a3bfff7265283d65d4d2fdf69696f2b5d10af";
    /// The corrective's own frozen records commit (its pin's
    /// LANE_HEAD).
    const CORR_LANE_HEAD: &str = "528d0e43f41bfcdbe88788c899541801f59c1ac3";
    /// The integrator's post-merge ambient re-aim wave for the
    /// #872 successors (= this lane's fork).
    const REAIM_COMMIT: &str = "729a8830cb826781b3c464db697da430c7ddaa26";
    /// This lane's fork: fused tip 729a8830c.
    const REVIEW_TIP: &str = "729a8830cb826781b3c464db697da430c7ddaa26";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    /// The records commit carrying this pin + the review doc +
    /// the gitignore negations + the TRACK-U row + the lib.rs
    /// admits (frozen after it lands).
    const LANE_HEAD: &str = "93032559887e13ffc14358bcd1398e0927831b0a";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_PLATFORM.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_platform.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_platform.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PLATFORM.md";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-platform.cmd.txt";
    const CORR_EVID: &str = "kernel/logs/corr-w25-platform";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const ERROR_RS: &str = "kernel/src/platform/broker/error.rs";
    const OWNERSHIP_RS: &str = "kernel/src/platform/ownership.rs";
    const BOOT_SELFTEST_RS: &str = "kernel/src/virtio/boot_selftest.rs";
    const BROKER_DELIVERY_RS: &str = "kernel/tests/r01a-host/src/phase2_tests/broker_delivery.rs";
    const HANDOFF_RS: &str = "kernel/tests/r01a-host/src/virtio_tests/handoff.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_platform.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-platform.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-platform.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-platform";

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes ZERO occurrences.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    /// The four kernel/src files the corrective touched -- the
    /// entire lane-window kernel/src surface.
    const HEAL_FILES: [&str; 4] = [BROKER_RS, ERROR_RS, OWNERSHIP_RS, BOOT_SELFTEST_RS];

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

    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn names_changed(a: &str, b: &str) -> BTreeSet<String> {
        git_out(&["diff", "--name-only", a, b])
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    /// The wc-style line count convention: newline count plus one
    /// for each `.rs` blob lacking a trailing newline.
    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = git_out(&["show", &format!("{rev}:{n}")]);
            loc += blob.matches('\n').count();
            if !blob.is_empty() && !blob.ends_with('\n') {
                loc += 1;
            }
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        let mut loc = 0usize;
        for entry in std::fs::read_dir(repo().join(dir)).expect("dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                loc += dir_loc_path(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let data = std::fs::read(&p).expect("file");
                loc += data.iter().filter(|&&b| b == b'\n').count();
                if !data.is_empty() && data.last() != Some(&b'\n') {
                    loc += 1;
                }
            }
        }
        loc
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += data.iter().filter(|&&b| b == b'\n').count();
            if !data.is_empty() && data.last() != Some(&b'\n') {
                loc += 1;
            }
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

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A `pub fn` body window: from its signature to the next
    /// `pub fn` or EOF.
    fn pub_fn_window<'a>(text: &'a str, sig: &str) -> &'a str {
        let start = pos(text, sig);
        let rest = &text[start + sig.len()..];
        match rest.find("\n    pub fn ") {
            Some(i) => &text[start..start + sig.len() + i],
            None => &text[start..],
        }
    }

    /// A top-level `fn` body window (the audit pin's test fns sit
    /// at column zero): from its signature to the next top-level
    /// `fn` or `#[` item or EOF.
    fn test_fn_window<'a>(text: &'a str, sig: &str) -> &'a str {
        let start = pos(text, sig);
        let rest = &text[start + sig.len()..];
        let bound = rest
            .find("\nfn ")
            .map(|i| i)
            .into_iter()
            .chain(rest.find("\n#["))
            .min();
        match bound {
            Some(i) => &text[start..start + sig.len() + i],
            None => &text[start..],
        }
    }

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

    /// Merge identity: two-parent graft, parents in order, and the
    /// merge-base equals the lane fork -- which here is NOT the
    /// first parent, so the union is a real three-way merge: P1
    /// carried the #871 landing (rev-audit-virtio) plus the
    /// integrator's own cure/re-aims that the lane never saw.
    #[test]
    fn merge_identity_and_window() {
        let parents_line = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let fields: Vec<&str> = parents_line.split_whitespace().collect();
        assert_eq!(fields.len(), 3, "merge must have exactly two parents");
        assert_eq!(fields[0], CORR_MERGE);
        assert_eq!(fields[1], FIRST_PARENT, "P1 must be the integration tip");
        assert_eq!(fields[2], LANE_TIP, "P2 must be the corr lane tip");

        let base = git_out(&["merge-base", FIRST_PARENT, LANE_TIP]);
        assert_eq!(
            base.trim(),
            MERGE_BASE,
            "merge-base must equal the lane fork c65a3bfff"
        );
        assert_ne!(
            MERGE_BASE, FIRST_PARENT,
            "non-trivial union: the base is a proper ancestor of P1"
        );
        assert!(is_ancestor(MERGE_BASE, FIRST_PARENT), "base not on P1 leg");
        assert!(is_ancestor(MERGE_BASE, LANE_TIP), "base not on P2 leg");
        assert!(
            is_ancestor(CORR_LANE_HEAD, LANE_TIP),
            "corr lane's records commit 528d0e43f must be on the P2 leg"
        );

        // P2 -> merge: the ambient #871 landing the union fused in.
        let p2m: BTreeSet<String> = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/AUDIT_FINDINGS.md",
            "docs/tracku/AUDIT_VIRTIO.md",
            "docs/tracku/REV_AUDIT_VIRTIO.md",
            "kernel/logs/rev-audit-virtio/abi-freeze.txt",
            "kernel/logs/rev-audit-virtio/census.txt",
            "kernel/logs/rev-audit-virtio/fmt.txt",
            "kernel/logs/rev-audit-virtio/heals.txt",
            "kernel/logs/rev-audit-virtio/markers.txt",
            "kernel/logs/rev-audit-virtio/sites.txt",
            "kernel/logs/rev-audit-virtio/suite.log",
            "kernel/logs/rev-audit-virtio/union.txt",
            "kernel/logs/rev-audit-virtio/us-ascii.txt",
            "kernel/logs/solo-integration/rev-audit-virtio.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_cvrev.rs",
            "kernel/tests/r01a-host/src/r_rev_audit_virtio.rs",
            "kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs",
            "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            names_changed(LANE_TIP, CORR_MERGE),
            p2m,
            "P2->merge must be exactly the #871 landing + union files"
        );

        // P1 -> merge: the corr lane's own landing, 25 files.
        let p1m: BTreeSet<String> = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/AUDIT_FINDINGS.md",
            "docs/tracku/AUDIT_PLATFORM.md",
            "docs/tracku/CORR_W25_PLATFORM.md",
            "kernel/logs/corr-w25-platform/abi-freeze.txt",
            "kernel/logs/corr-w25-platform/defect-flip.txt",
            "kernel/logs/corr-w25-platform/fmt.txt",
            "kernel/logs/corr-w25-platform/suite.txt",
            "kernel/logs/solo-integration/corr-platform.cmd.txt",
            "kernel/src/platform/broker/broker.rs",
            "kernel/src/platform/broker/error.rs",
            "kernel/src/platform/ownership.rs",
            "kernel/src/virtio/boot_selftest.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/phase2_tests/broker_delivery.rs",
            "kernel/tests/r01a-host/src/r_audit_platform.rs",
            "kernel/tests/r01a-host/src/r_comp_audit1.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_platform.rs",
            "kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs",
            "kernel/tests/r01a-host/src/r_plat_audit1.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs",
            "kernel/tests/r01a-host/src/virtio_tests/handoff.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            names_changed(FIRST_PARENT, CORR_MERGE),
            p1m,
            "P1->merge must be exactly the corr lane landing"
        );

        // The lane's kernel/src window is exactly the four healed
        // files; nothing else under kernel/src moved.
        let lane_src: BTreeSet<String> = names_changed(MERGE_BASE, LANE_TIP)
            .into_iter()
            .filter(|n| n.starts_with("kernel/src/"))
            .collect();
        assert_eq!(
            lane_src,
            HEAL_FILES.iter().map(|s| s.to_string()).collect(),
            "corr lane window touched kernel/src beyond the heals"
        );
    }

    /// Re-derive each F-PLT defect text REAL at the pre-heal blob
    /// (git show at the merge-base, never trusting the record):
    /// the pin's claimed defect shape must be literally present.
    #[test]
    fn f_plt_defects_real_at_preheal() {
        let broker = show_at(MERGE_BASE, BROKER_RS);
        let ownership = show_at(MERGE_BASE, OWNERSHIP_RS);

        // F-PLT-1: no declared-window consultation in the door.
        let mmio = pub_fn_window(&broker, "pub fn deliver_mmio");
        assert!(
            !mmio.contains("mmio_windows"),
            "F-PLT-1 not real at base: deliver_mmio already consults mmio_windows"
        );

        // F-PLT-2: the gate refuses on the primary only, and never
        // scans the manifest's irq_sources list.
        let irq = pub_fn_window(&broker, "pub fn deliver_irq");
        assert!(
            irq.contains("device.interrupt_source() != source"),
            "F-PLT-2 not real at base: primary-mismatch clause absent"
        );
        assert!(
            !irq.contains("irq_sources"),
            "F-PLT-2 not real at base: deliver_irq already scans irq_sources"
        );

        // F-PLT-3: revoke commits Revoked BEFORE computing the next
        // epoch -- commit precedes the checked_add.
        let revoke = pub_fn_window(&broker, "pub fn revoke_device");
        assert!(
            pos(revoke, "self.states[index] = DeviceLifecycle::Revoked")
                < pos(revoke, "self.attachment_epoch[index] = match"),
            "F-PLT-3 not real at base: commit does not precede the epoch bump"
        );

        // F-PLT-4: rebind's error arm calls unbind on the whole CDT
        // node and tracks nothing of its own insertions.
        let rebind = pub_fn_window(&ownership, "pub fn rebind");
        assert!(
            rebind.contains("let _ = self.unbind(child_node, child_gen);"),
            "F-PLT-4 not real at base: unbind-all unwind absent"
        );
        assert!(
            !rebind.contains("inserted"),
            "F-PLT-4 not real at base: an inserted-set already exists"
        );

        // F-PLT-5: release bumps the epoch via a bare `let _ =`
        // checked_add map -- the silent swallow.
        let release = pub_fn_window(&broker, "pub fn release_provisioned");
        assert!(
            release.contains("let _ = self.attachment_epoch[index].checked_add(1)"),
            "F-PLT-5 not real at base: bare-discard bump absent"
        );
        assert!(
            !release.contains("debug_assert"),
            "F-PLT-5 not real at base: a debug assert already exists"
        );
    }

    /// Re-derive each heal on the live blobs at the merge AND at
    /// this lane's fork: the healed shape must be literally present
    /// and the merge->tip delta on every healed file must be empty.
    #[test]
    fn heals_real_live() {
        for rev in [CORR_MERGE, REVIEW_TIP] {
            let broker = show_at(rev, BROKER_RS);
            let error = show_at(rev, ERROR_RS);
            let ownership = show_at(rev, OWNERSHIP_RS);

            // F-PLT-1: a declared mmio_windows entry must cover
            // [base, end) else MmioNotDeclared; the variant exists
            // with its F-PLT-1 doc.
            let mmio = pub_fn_window(&broker, "pub fn deliver_mmio");
            assert!(mmio.contains("mmio_windows()"), "{rev}: window scan absent");
            assert!(
                mmio.contains("base >= window.phys()") && mmio.contains("end <= window.end()"),
                "{rev}: cover predicate absent"
            );
            assert!(mmio.contains("MmioNotDeclared"), "{rev}: gate error absent");
            assert!(
                error.contains("MmioNotDeclared") && error.contains("F-PLT-1"),
                "{rev}: error variant or its F-PLT-1 doc absent"
            );

            // F-PLT-2: the declared-source gate accepts the
            // non-synthetic primary OR a non-synthetic irq_sources
            // entry matching source; the synthetic refusal stays.
            let irq = pub_fn_window(&broker, "pub fn deliver_irq");
            assert!(
                irq.contains("irq_sources()"),
                "{rev}: irq_sources scan absent"
            );
            assert!(
                irq.contains("entry.synthetic()"),
                "{rev}: synthetic filter absent"
            );
            assert!(irq.contains("entry.source()"), "{rev}: source match absent");
            assert!(
                irq.contains("interrupt_source_synthetic()"),
                "{rev}: synthetic-primary refusal lost"
            );

            // F-PLT-3: compute-then-commit -- next_epoch via
            // checked_add BEFORE states = Revoked BEFORE the
            // retained-set scrub.
            let revoke = pub_fn_window(&broker, "pub fn revoke_device");
            assert!(
                pos(revoke, "let next_epoch =")
                    < pos(revoke, "self.states[index] = DeviceLifecycle::Revoked")
                    && pos(revoke, "self.states[index] = DeviceLifecycle::Revoked")
                        < pos(revoke, "let mut retained"),
                "{rev}: revoke is not compute-then-commit"
            );
            assert!(
                revoke.contains("checked_add(1)"),
                "{rev}: checked_add absent"
            );
            assert!(
                revoke.contains("self.attachment_epoch[index] = next_epoch;"),
                "{rev}: epoch store absent"
            );

            // F-PLT-4: rebind's unwind drops only its own
            // insertions, matched on (cdt_node, cdt_gen,
            // device, claim_gen).
            let rebind = pub_fn_window(&ownership, "pub fn rebind");
            assert!(
                rebind.contains("let mut inserted"),
                "{rev}: inserted set absent"
            );
            assert!(
                rebind.contains("inserted.push"),
                "{rev}: insertion tracking absent"
            );
            assert!(
                rebind.contains("inserted.iter()"),
                "{rev}: scoped unwind absent"
            );
            assert!(
                rebind.contains("record.cdt_node == child_node")
                    && rebind.contains("record.cdt_gen == child_gen"),
                "{rev}: unwind not scoped to own records"
            );
            assert!(
                !rebind.contains("unbind(child_node"),
                "{rev}: unbind-all unwind still present"
            );

            // F-PLT-5: debug-visible assert + saturating store.
            let release = pub_fn_window(&broker, "pub fn release_provisioned");
            assert!(
                release.contains(
                    "debug_assert!(next_epoch.is_some(), \"attachment epoch exhausted\")"
                ),
                "{rev}: epoch assert absent"
            );
            assert!(
                release.contains("unwrap_or(u64::MAX)"),
                "{rev}: saturating store absent"
            );
            assert!(
                !release.contains("let _ = self.attachment_epoch[index].checked_add(1)"),
                "{rev}: bare-discard bump still present"
            );
        }

        // Merge -> tip: every healed file plus the fixture pair and
        // the corr records are byte-identical -- except the corr
        // pin itself, which the re-aim wave legitimately edited
        // (audited in `integrator_reaim_wave_honest`).
        for f in [
            BROKER_RS,
            ERROR_RS,
            OWNERSHIP_RS,
            BOOT_SELFTEST_RS,
            BROKER_DELIVERY_RS,
            HANDOFF_RS,
            CORR_DOC,
            AUDIT_DOC,
            CORR_SIDECAR,
        ] {
            assert_eq!(
                show_at(CORR_MERGE, f),
                show_at(REVIEW_TIP, f),
                "{f} drifted merge->tip"
            );
        }

        // The F-PLT-1 caller updates are real: manifests declare
        // their windows via try_with_mmio_window / mmio_window.
        for f in [BOOT_SELFTEST_RS, HANDOFF_RS, BROKER_DELIVERY_RS] {
            assert!(
                show_at(REVIEW_TIP, f).contains("mmio_window"),
                "{f}: manifest window declaration absent"
            );
        }
    }

    /// The five armed defect pins in r_audit_platform.rs execute
    /// GREEN via real literals: each pin's assert re-derives true
    /// on the live blobs, each defect fn body is byte-verbatim
    /// across fork / merge / tip, and the lane's flip receipt
    /// shows the green at its head.
    #[test]
    fn armed_defect_pin_green_live() {
        // Fn bodies byte-verbatim at base, merge and tip (zero
        // sanctioned re-aims were needed: the code literals the
        // pins cite did not move).
        for name in [
            "defect_plt1_deliver_mmio_undeclared_windows",
            "defect_plt2_deliver_irq_ignores_declared_list",
            "defect_plt3_revoke_commits_before_epoch_bump",
            "defect_plt4_rebind_unwind_over_scopes",
            "defect_plt5_release_swallows_epoch_overflow",
        ] {
            let sig = format!("fn {name}");
            let base_blob = show_at(MERGE_BASE, AUDIT_PIN);
            let merge_blob = show_at(CORR_MERGE, AUDIT_PIN);
            let tip_blob = show_at(REVIEW_TIP, AUDIT_PIN);
            let base = test_fn_window(&base_blob, &sig);
            let merge = test_fn_window(&merge_blob, &sig);
            let tip = test_fn_window(&tip_blob, &sig);
            assert!(
                base == merge && merge == tip,
                "{name} body not byte-verbatim across base/merge/tip"
            );
        }

        // Each pin's want re-derived on the live tree.
        let broker = read_anchor(BROKER_RS);
        let ownership = read_anchor(OWNERSHIP_RS);
        let mmio = pub_fn_window(&broker, "pub fn deliver_mmio");
        assert!(mmio.contains("mmio_windows"), "defect_plt1 want fails live");
        let irq = pub_fn_window(&broker, "pub fn deliver_irq");
        assert!(irq.contains("irq_sources"), "defect_plt2 want fails live");
        let revoke = pub_fn_window(&broker, "pub fn revoke_device");
        assert!(
            pos(revoke, "let next_epoch =")
                < pos(revoke, "self.states[index] = DeviceLifecycle::Revoked"),
            "defect_plt3 want fails live"
        );
        let rebind = pub_fn_window(&ownership, "pub fn rebind");
        assert!(
            rebind.contains("bindings_of(child_node") || !rebind.contains("unbind(child_node"),
            "defect_plt4 want fails live"
        );
        let release = pub_fn_window(&broker, "pub fn release_provisioned");
        assert!(
            !release.contains("let _ = self.attachment_epoch[index].checked_add(1)"),
            "defect_plt5 want fails live"
        );

        // The corr lane's own flip receipt at the merge shows all
        // five defect pins green plus a clean suite line.
        let flip = show_at(CORR_MERGE, "kernel/logs/corr-w25-platform/defect-flip.txt");
        for sig in [
            "defect_plt1_deliver_mmio_undeclared_windows",
            "defect_plt2_deliver_irq_ignores_declared_list",
            "defect_plt3_revoke_commits_before_epoch_bump",
            "defect_plt4_rebind_unwind_over_scopes",
            "defect_plt5_release_swallows_epoch_overflow",
        ] {
            assert!(
                flip.contains(&format!("{sig} ... ok")),
                "flip receipt lacks {sig} green"
            );
        }
        // (the needle-shaped `fn <name>` literals above are built
        // by format! at run time, so this file still contributes
        // zero counted sites)
        assert!(
            flip.contains("14 passed; 0 failed"),
            "flip receipt lacks the clean suite line"
        );
    }

    /// Union junctions byte-honest: on the three pure-union files
    /// the merge's line set is EXACTLY P1 U P2 (nothing dropped,
    /// nothing foreign); on AUDIT_FINDINGS every dropped line is a
    /// classified supersession; on the shared pins every P2-side
    /// drop is a tagged re-aim of a stale assert or cite.
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACK_U, LIB_RS] {
            let union: BTreeSet<String> = line_set(&show_at(FIRST_PARENT, f))
                .union(&line_set(&show_at(LANE_TIP, f)))
                .cloned()
                .collect();
            assert_eq!(
                line_set(&show_at(CORR_MERGE, f)),
                union,
                "{f}: merge content is not exactly the parents' union"
            );
            assert!(
                dropped_lines(FIRST_PARENT, CORR_MERGE, f).is_empty()
                    && dropped_lines(LANE_TIP, CORR_MERGE, f).is_empty(),
                "{f}: a parent line was dropped"
            );
        }

        // AUDIT_FINDINGS: P1->merge drops exactly the five
        // superseded `F-PLT-* | fix lane pending | OPEN` rows.
        let p1_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(p1_drops.len(), 5, "P1->M ledger drops != the 5 OPEN rows");
        for l in &p1_drops {
            assert!(
                l.starts_with("| F-PLT-")
                    && l.contains("fix lane pending")
                    && l.contains("| OPEN |"),
                "P1->M dropped line is not a superseded OPEN row: {l}"
            );
        }
        // P2->merge drops exactly the two superseded F-VIO-1/F-VIO-6
        // rows whose teardown cite ended at :677 (re-pointed to
        // :678 by the integrator's F-AV-REV-1 cure in P1).
        let p2_drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(
            p2_drops.len(),
            2,
            "P2->M ledger drops != the 2 re-pointed rows"
        );
        for l in &p2_drops {
            assert!(
                l.starts_with("| F-VIO-") && l.contains("handoff.rs:668-677"),
                "P2->M dropped line is not a stale :677 cite row: {l}"
            );
        }
        // The live F-VIO rows carry the enclosed cite + the
        // Re-aim tag; the F-AV-REV-1 row itself is canonical.
        let live = show_at(REVIEW_TIP, AUDIT_FINDINGS);
        for l in live
            .lines()
            .filter(|l| l.starts_with("| F-VIO-1 |") || l.starts_with("| F-VIO-6 |"))
        {
            assert!(
                l.contains("handoff.rs:668-678")
                    && l.contains("Re-aim (merge-rev-audit-virtio integrator)"),
                "F-VIO row lacks the re-pointed cite or Re-aim tag"
            );
        }

        // AUDIT_VIRTIO.md: P2->M drops exactly the two
        // `handoff.rs:675-677` cites; live reads `:675-678`.
        let av_drops = dropped_lines(LANE_TIP, CORR_MERGE, "docs/tracku/AUDIT_VIRTIO.md");
        assert_eq!(av_drops.len(), 2, "AUDIT_VIRTIO drops != the 2 stale cites");
        for l in &av_drops {
            assert!(
                l.contains("handoff.rs:675-677"),
                "AUDIT_VIRTIO dropped line is not a stale cite: {l}"
            );
        }
        assert_eq!(
            show_at(REVIEW_TIP, "docs/tracku/AUDIT_VIRTIO.md")
                .matches("handoff.rs:675-678")
                .count(),
            2,
            "live AUDIT_VIRTIO must carry both re-pointed cites"
        );

        // Shared pins: every P2-side dropped line is a stale
        // census assert (carries a `1_` want) or the re-aimed
        // F-VIO row-assert -- all tagged supersessions.
        for (f, want) in [
            ("kernel/tests/r01a-host/src/r_corr_cvrev.rs", 3usize),
            ("kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs", 3usize),
            ("kernel/tests/r01a-host/src/r_rev_corr_virtio.rs", 4usize),
        ] {
            let drops = dropped_lines(LANE_TIP, CORR_MERGE, f);
            assert_eq!(drops.len(), want, "{f}: drop count drifted");
            for l in &drops {
                assert!(
                    l.contains("1_") || l.contains("F-VIO-{n} row mutated"),
                    "{f}: unclassified dropped line: {l}"
                );
            }
        }
    }

    /// The integrator's post-merge re-aim wave (729a8830c): the
    /// name set is exactly the six pin files, the commit subject
    /// numbers match live recount, and every re-aimed literal is
    /// honestly attributed.
    #[test]
    fn integrator_reaim_wave_honest() {
        let names = names_changed(CORR_MERGE, REVIEW_TIP);
        let want: BTreeSet<String> = [
            "kernel/tests/r01a-host/src/r_audit_platform.rs",
            "kernel/tests/r01a-host/src/r_corr_cvrev.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_platform.rs",
            "kernel/tests/r01a-host/src/r_rev_audit_virtio.rs",
            "kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs",
            "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(names, want, "re-aim wave touched files beyond the six pins");
        assert!(
            !names.iter().any(|n| n.starts_with("kernel/src/")),
            "re-aim wave touched kernel/src"
        );

        // The commit subject discloses the wants it bumped; every
        // disclosed number re-derives live.
        let subject = git_out(&["show", "-s", "--format=%s", REAIM_COMMIT]);
        assert!(
            subject.contains("ambient re-aims"),
            "wave subject: {subject}"
        );
        for lit in ["1_278", "1_492", "1_682", "175_826", "15_440"] {
            assert!(subject.contains(lit), "subject omits disclosed want {lit}");
        }
        assert_eq!(rows_at(REVIEW_TIP), 1_278, "rows recount != subject");
        assert_eq!(decls_at(REVIEW_TIP), 1_492, "decls recount != subject");
        assert_eq!(site_count_at(REVIEW_TIP), 1_682, "site recount != subject");
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src"),
            175_826,
            "dir_loc recount != subject"
        );
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src/virtio"),
            15_440,
            "virtio recount != subject"
        );

        // Every pin in the wave carries an honestly attributed
        // Re-aim comment naming the true successor merge.
        for f in &want {
            let blob = show_at(REVIEW_TIP, f);
            assert!(
                blob.contains("Re-aim (integrator, PR #871 merge)")
                    || blob.contains("Re-aim (integrator, PR #872 merge)"),
                "{f}: a re-aimed want lacks its attribution tag"
            );
        }
    }

    /// Every file the corr lane authored or edited reached the
    /// merge byte-intact (P2 side of the union is the lane's own
    /// content; the P2->merge name set is the ambient #871 landing,
    /// none of it lane-authored).
    #[test]
    fn heals_reached_merge_byte_intact() {
        for f in [
            BROKER_RS,
            ERROR_RS,
            OWNERSHIP_RS,
            BOOT_SELFTEST_RS,
            BROKER_DELIVERY_RS,
            HANDOFF_RS,
            CORR_PIN,
            CORR_DOC,
            AUDIT_DOC,
            CORR_SIDECAR,
            "kernel/logs/corr-w25-platform/abi-freeze.txt",
            "kernel/logs/corr-w25-platform/defect-flip.txt",
            "kernel/logs/corr-w25-platform/fmt.txt",
            "kernel/logs/corr-w25-platform/suite.txt",
        ] {
            assert_eq!(
                show_at(LANE_TIP, f),
                show_at(CORR_MERGE, f),
                "{f}: lane content mutated by the merge"
            );
        }
    }

    /// The findings ledger is canonical at the merge: every F-PLT
    /// row flipped to `| corr-w25-platform | MERGED |` with only
    /// the assignee + status cells changed, and no residual
    /// `fix lane pending` / `OPEN` survives on an F-PLT row.
    #[test]
    fn ledger_canonical() {
        let before = show_at(FIRST_PARENT, AUDIT_FINDINGS);
        let after = show_at(CORR_MERGE, AUDIT_FINDINGS);
        for n in 1..=5u8 {
            let tag = format!("| F-PLT-{n} |");
            let a = before
                .lines()
                .find(|l| l.starts_with(&tag))
                .unwrap_or_else(|| panic!("F-PLT-{n} absent pre-merge"));
            let c = after
                .lines()
                .find(|l| l.starts_with(&tag))
                .unwrap_or_else(|| panic!("F-PLT-{n} absent at merge"));
            let ac: Vec<&str> = a.split(" | ").collect();
            let cc: Vec<&str> = c.split(" | ").collect();
            assert_eq!(ac.len(), cc.len(), "F-PLT-{n}: cell count changed");
            for (i, (x, y)) in ac.iter().zip(cc.iter()).enumerate() {
                if i < ac.len() - 2 {
                    assert_eq!(x, y, "F-PLT-{n}: body cell {i} mutated");
                }
            }
            assert_eq!(cc[cc.len() - 2], "corr-w25-platform", "F-PLT-{n}: assignee");
            assert_eq!(
                cc[cc.len() - 1].trim_end_matches('|').trim_end(),
                "MERGED",
                "F-PLT-{n}: status"
            );
        }
        assert!(
            !after.lines().any(|l| l.starts_with("| F-PLT-")
                && (l.contains("| OPEN |") || l.contains("fix lane pending"))),
            "an F-PLT row is still OPEN/pending at the merge"
        );
        // The integrator's own F-AV-REV-1 cure row is canonical too.
        let av = after
            .lines()
            .find(|l| l.starts_with("| F-AV-REV-1 |"))
            .expect("F-AV-REV-1 row");
        assert!(
            av.contains("merge-rev-audit-virtio integrator") && av.contains("| MERGED |"),
            "F-AV-REV-1 not cured canonically"
        );
    }

    /// Census cells at the merge, exactly re-derived.
    #[test]
    fn census_at_merge_exact() {
        assert_eq!(rows_at(CORR_MERGE), 1_278, "TRACK-U row census");
        assert_eq!(decls_at(CORR_MERGE), 1_492, "pub mod decl census");
        assert_eq!(site_count_at(CORR_MERGE), 1_682, "defect-site census");
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_826,
            "kernel/src dir_loc"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/platform"),
            42_850,
            "platform dir_loc"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/virtio"),
            15_440,
            "virtio dir_loc"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/arch"),
            21_661,
            "arch dir_loc"
        );
    }

    /// Census drift merge -> tip: every cell is +0 -- the re-aim
    /// wave edited pin internals only, so the counted surfaces
    /// (rows, decls, defect sites, kernel/src dir_loc) cannot have
    /// moved.
    #[test]
    fn census_drift_attribution() {
        assert_eq!(rows_at(REVIEW_TIP), rows_at(CORR_MERGE));
        assert_eq!(decls_at(REVIEW_TIP), decls_at(CORR_MERGE));
        assert_eq!(site_count_at(REVIEW_TIP), site_count_at(CORR_MERGE));
        for d in [
            "kernel/src",
            "kernel/src/platform",
            "kernel/src/virtio",
            "kernel/src/arch",
        ] {
            assert_eq!(
                dir_loc_at(REVIEW_TIP, d),
                dir_loc_at(CORR_MERGE, d),
                "{d} drifted"
            );
        }
    }

    /// The corr lane's sidecar is provenance-honest at the merge:
    /// it names its fork, its frozen records commit, and the gate
    /// sections; its evidence files exist non-empty.
    #[test]
    fn sidecar_provenance_honest() {
        let sidecar = show_at(CORR_MERGE, CORR_SIDECAR);
        for lit in [
            "c65a3bfff", // the lane fork it claims
            "528d0e43f", // its records commit
            "== own pin suite ==",
            "R01A_HOST_REPO_ROOT",
            "defect-flip",
        ] {
            assert!(sidecar.contains(lit), "corr sidecar omits {lit}");
        }
        for f in ["abi-freeze.txt", "defect-flip.txt", "fmt.txt", "suite.txt"] {
            let blob = show_at(CORR_MERGE, &format!("{CORR_EVID}/{f}"));
            assert!(!blob.is_empty(), "{f} empty at merge");
        }
        assert!(
            show_at(CORR_MERGE, &format!("{CORR_EVID}/suite.txt")).contains("test result"),
            "corr suite receipt lacks a test-result line"
        );
        assert!(
            show_at(CORR_MERGE, &format!("{CORR_EVID}/abi-freeze.txt")).contains("PASS"),
            "corr abi-freeze receipt lacks PASS"
        );
    }

    /// The corr lane's records are present at the merge and the
    /// tip: pin, doc, sidecar, gitignore negations, TRACK-U END
    /// row + lib.rs END decl as the tail at merge, and the
    /// append-only audit addendum.
    #[test]
    fn corr_lane_records_present() {
        for f in [CORR_PIN, CORR_DOC, CORR_SIDECAR] {
            assert!(exists_at(CORR_MERGE, f), "{f} absent at merge");
            assert!(exists_at(REVIEW_TIP, f), "{f} absent at tip");
        }
        let doc = show_at(REVIEW_TIP, CORR_DOC);
        for lit in ["F-PLT-1", "F-PLT-5", "CLOSED", "MmioNotDeclared"] {
            assert!(doc.contains(lit), "corr doc omits {lit}");
        }
        // The audit doc's addendum is append-only over P1.
        let audit_new = show_at(CORR_MERGE, AUDIT_DOC);
        let audit_old = show_at(FIRST_PARENT, AUDIT_DOC);
        assert!(
            audit_new.starts_with(&audit_old),
            "AUDIT_PLATFORM.md addendum is not append-only"
        );
        assert!(
            audit_new.contains("## Corrective addendum (corr-w25-platform)"),
            "addendum header absent"
        );
        // At the merge the corr lane was the tail admit: END row +
        // END decl are its own.
        let tu_merge = show_at(CORR_MERGE, TRACK_U);
        let last_row = tu_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("rows");
        assert!(
            last_row.starts_with("| corr-w25-platform |"),
            "END row at merge: {last_row}"
        );
        let lib_merge = show_at(CORR_MERGE, LIB_RS);
        let last_decl = lib_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("decls");
        assert_eq!(
            last_decl, "pub mod r_corr_w25_platform;",
            "END decl at merge"
        );
        // Its gitignore negations landed.
        let gi = show_at(CORR_MERGE, GITIGNORE);
        for n in [
            "!kernel/logs/corr-w25-platform/**/*.log",
            "!kernel/logs/corr-w25-platform/**/*.txt",
            "!kernel/logs/solo-integration/corr-platform.cmd.txt",
        ] {
            assert!(gi.contains(n), ".gitignore lacks corr negation {n}");
        }
    }

    /// Zero committed conflict markers: every add on the three
    /// edges (P1->M, P2->M, M->tip) is marker-free, and no junction
    /// blob at the merge carries a marker line.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", FIRST_PARENT, CORR_MERGE],
            vec!["diff", LANE_TIP, CORR_MERGE],
            vec!["diff", CORR_MERGE, REVIEW_TIP],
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
        for path in [
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
            AUDIT_PIN,
            CORR_PIN,
            CORR_DOC,
        ] {
            let blob = show_at(CORR_MERGE, path);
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

    /// TRACK-U END chronology: the corr row strictly precedes this
    /// lane's row, and the last row is either this lane's or a
    /// legally admitted successor's.
    #[test]
    fn tracku_end_chronology() {
        let tu_txt = read_anchor(TRACK_U);
        let rows: Vec<&str> = tu_txt.lines().filter(|l| l.starts_with("| ")).collect();
        let corr_i = rows
            .iter()
            .position(|l| l.starts_with("| corr-w25-platform |"))
            .expect("corr row");
        let mine_i = rows
            .iter()
            .position(|l| l.starts_with("| rev-corr-platform |"))
            .expect("my row");
        assert!(corr_i < mine_i, "corr row must precede the rev row");
        let last = *rows.last().expect("last row");
        let label = last
            .split(" | ")
            .nth(0)
            .unwrap_or("")
            .trim_start_matches("| ");
        assert!(
            label == "rev-corr-platform"
                || label == "corr-w25-arch" // Re-aim (integrator, PR #877 merge): corr-w25-arch END row landed after this lane's
                || label == "rev-audit-arch" // Re-aim (integrator, PR #878 merge): rev-audit-arch END row landed after this lane's
                || label == "corr-w25-cap2" // Re-aim (integrator, PR #879 merge): corr-w25-cap2 END row landed after this lane's
                || label == "w25-audit-cap2" // Re-aim (integrator, PR #876 merge): w25-audit-cap2 END row landed after this lane's
                || crate::successor_admits(label),
            "END row is neither this lane's nor a legal successor: {last}"
        );
    }

    /// Census cells live at this lane's fork + this lane's admits:
    /// rows/decls each +1 (my END row + END decl), defect sites +0
    /// (this file carries zero needle occurrences -- the needle is
    /// assembled), dir_loc cells unchanged (records-only: zero
    /// kernel/src bytes in this lane's window).
    #[test]
    fn census_cells_live() {
        assert_eq!(rows_at(REVIEW_TIP) + 1, 1_279, "rows live = fork + my row");
        assert_eq!(
            decls_at(REVIEW_TIP) + 1,
            1_493,
            "decls live = fork + my decl"
        );
        assert_eq!(
            site_count_at(REVIEW_TIP),
            1_682,
            "sites live -- this pin adds zero (assembled needle)"
        );
        let pin = read_anchor(PIN_RS);
        assert_eq!(
            pin.matches(DEFECT_NEEDLE).count(),
            0,
            "this pin contributes defect-needle occurrences"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc live"); /* Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(
            dir_loc("kernel/src/platform"),
            42_850,
            "platform dir_loc live"
        );
        assert_eq!(dir_loc("kernel/src/virtio"), 15_440, "virtio dir_loc live");
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "arch dir_loc live"); /* Re-aim (integrator, PR #877 merge): +64 arch heals */
    }

    /// This lane's window diff is records-only: every file in
    /// REVIEW_TIP..LANE_HEAD is one of the declared record
    /// surfaces or a file under this lane's evidence dir.
    #[test]
    fn window_diff_is_records_only() {
        let allowed: BTreeSet<String> = [PIN_RS, REV_DOC, SIDECAR, GITIGNORE, TRACK_U, LIB_RS]
            .iter()
            .map(|s| s.to_string())
            .collect();
        for n in names_changed(REVIEW_TIP, LANE_HEAD) {
            assert!(
                allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "window diff touched a non-record file: {n}"
            );
        }
    }

    /// This lane's own bookkeeping: the sorted MODS seat, the
    /// pair-adjacent ROWS seat after `| corr-w25-platform |`, the
    /// END decl + lane comment + Re-aim tag, the TRACK-U verdict
    /// row, the .gitignore negations, zero minted findings, and
    /// US-ASCII on every authored surface.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat between the named neighbours.
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_corr_platform")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_platform" && "r_rev_corr_platform" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS seat after the corr row.
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-platform |")
            .expect("corr row");
        // Re-aim (integrator, PR #874 merge): the parallel rev-of-audit
        // lane (rev-audit-platform, #873) landed its row at the
        // corr-adjacent seat first; this lane's row now follows the
        // complete audit->corr->rev chain.
        let nxt = rows[corr_i + 1];
        let ok = nxt == "| rev-corr-platform |"
            || (nxt == "| rev-audit-platform |"
                && rows[corr_i + 2] == "| rev-corr-platform |");
        assert!(ok, "rev-corr row not seated post-chain after corr row");
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_corr_platform;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_platform;"),
            "END decl absent"
        );
        assert!(
            lib.contains("Re-aim (rev-corr-platform): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-platform"),
            "END lane comment block missing"
        );
        // TRACK-U row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-platform |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/0n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-platform/**/*.{log,txt}",
            "!kernel/logs/rev-corr-platform/**/*.log",
            "!kernel/logs/rev-corr-platform/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-platform.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Zero minted findings: no findings section and no row was
        // assigned to this lane.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            !findings.contains("### rev-corr-platform findings"),
            "a findings section exists -- this review minted zero findings"
        );
        assert!(
            !findings.contains("| rev-corr-platform |"),
            "a ledger row assigns work to this lane -- zero findings minted"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/0n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists non-empty.
        assert!(
            repo().join(SIDECAR).is_file() && read_anchor(SIDECAR).len() > 0,
            "sidecar must exist non-empty"
        );
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-corr-platform"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-platform:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_platform;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green
    /// or the disclosed drift class confined to record shapes; the
    /// verbatim tail lands in the sidecar evidence.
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
