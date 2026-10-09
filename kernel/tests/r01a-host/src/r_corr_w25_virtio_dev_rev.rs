//! Lane `corr-w25-virtio-dev-rev` -- the corrective leg closing
//! the five findings of `rev-w25-virtio-dev` (PR #734, merged
//! `62d4475e9`; review doc
//! docs/tracku/reviews/rev-w25-virtio-dev.md; ledger
//! F-VR-1..5; verdict CLEAN 0C/0M/0m/5n). The rev lane's five
//! `defect_*` pins in r_rev_w25_virtio_dev.rs assert the FIXED
//! states; they flip green on this heal.
//!
//! This lane branched off `origin/wave1-integration` tip
//! `62d4475e9e464b96cd4eabbba30767b1a013bd2f` (BASE) -- the
//! review's own merge, so no fuse is needed. The authored
//! window `BASE..LANE_HEAD` carries one production surface --
//! `vmm_smoke/src/linux_leg.rs`, in the F-VR-5 dispatch grant
//! (vmm_smoke/src/virtio/*.rs was licensed "ONLY if needed" and
//! stays untouched) -- plus records and pin-file surfaces.
//!
//!   * F-VR-1 (n) -- durable records restated the fix pin count
//!     as "8": FIX_W25_VIRTIO_DEV.md gates `PASS (8/8)` + the
//!     TRACK-U `| w25-virtio-dev |` row `8 tests`/`(8/8)`; the
//!     module carries 10 tests. Both editable records now read
//!     10; the immutable commit subject is disclosed in the
//!     corr doc.
//!   * F-VR-2 (n) -- AUDIT_FINDINGS F-VD-2's site cell named a
//!     nonexistent `kernel/src/boot/` path; re-anchored to
//!     `vmm_smoke/src/linux_leg.rs:2880-2990`, claim text kept
//!     verbatim, drifted name not re-quoted on the row.
//!   * F-VR-3 (n) -- the re-aimed F-VD-4 assert needled the
//!     comment-satisfiable bare token `BUS_MASTER`; it now
//!     needles the conjunct `PCI_COMMAND_BUS_MASTER == 0`
//!     (tagged re-aim in the audit pin).
//!   * F-VR-4 (n) -- the re-aimed F-VD-1 assert was
//!     presence-only though claiming both legs; it now counts
//!     `total_bytes > SPEC_MAX_TOTAL_BYTES` sites == 2
//!     (tagged re-aim in the audit pin).
//!   * F-VR-5 (n) -- PIO `in`-leg consuming reads committed
//!     before the fallible RAX retire. Heal: the `w25in_stage`
//!     replay journal arms (port,size,rip,value) ahead of the
//!     writeback, the chain-head consult serves the staged
//!     value on a failed-writeback replay, and success retires
//!     the cell. The ten consuming calls keep their seats
//!     inside the guarded window; the defect pin is re-aimed
//!     to the guarded ordering its own comment sanctions. The
//!     +34-line scope recount rides as tagged re-aims in both
//!     census pins (60,737 -> 60,771).
//!
//! `| corr-w25-virtio-dev-rev |` is the TRACK-U END row and
//! `kernel/logs/solo-integration/corr-w25-virtio-dev-rev.cmd.txt`
//! holds the verbatim gate tails. 9 tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_virtio_dev_rev.rs";
    /// The fork base: the `origin/wave1-integration` tip this
    /// lane branched off -- the rev-w25-virtio-dev merge itself,
    /// so the review merge is the base (no fuse).
    const BASE: &str = "62d4475e9e464b96cd4eabbba30767b1a013bd2f";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Frozen to the content commit's sha by the freeze commit.
    const LANE_HEAD: &str = "971994033bb1facd45bde7a0825f73f428a3abb7";
    /// The placeholder literal for the window hatch.
    const PENDING: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-w25-virtio-dev.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_virtio_dev.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_VIRTIO_DEV.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VIRTIO_DEV_REV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-virtio-dev-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const EVIDENCE_DIR: &str = "kernel/logs/corr-w25-virtio-dev-rev";
    const MARK: &str = "corr-w25-virtio-dev-rev";
    const ADDENDUM_HEAD: &str = "## Corrective addendum (corr-w25-virtio-dev-rev)";

    /// The ten consuming-read calls the defect pin names -- each
    /// must sit inside the journal-guarded consult window.
    const CONSUMING: &[&str] = &[
        "uart_rx.reg_read(",
        "pit.read_data(",
        "pit2.read(",
        "rtc.read_data()",
        "pic.read_data(",
        "w11_cf8.read(",
        "w11_blk.io_read(",
        "w12_net.io_read(",
        "w13_rng.io_read(",
        "w22_con.io_read(",
    ];

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>`.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(path: &str) -> String {
        let range = format!("{BASE}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// The payload lines of a diff carrying sign `-` (removed).
    fn removed_lines(diff: &str) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The corrective addendum tail of the review doc.
    fn addendum_tail() -> String {
        let doc = read_anchor(REVIEW_DOC);
        doc.split(ADDENDUM_HEAD)
            .nth(1)
            .expect("corr addendum missing")
            .to_string()
    }

    /// Window pins diff committed bytes only: while LANE_HEAD is
    /// the placeholder the window cannot resolve and these tests
    /// are the expected bootstrap reds.
    fn window_ready() {
        assert_ne!(
            LANE_HEAD, PENDING,
            "LANE_HEAD is the placeholder -- the freeze commit is pending"
        );
    }

    // === F-VR-1 (n): the editable records carry the true test
    //        count (10); the immutable commit subject is disclosed
    //        in the corr doc instead of rewritten history.

    /// FIX_W25_VIRTIO_DEV.md gates and the TRACK-U fix row both
    /// state the true count; the corr doc discloses the commit
    /// subject it cannot edit.
    #[test]
    fn corr_fvr1_records_count_ten() {
        let doc = read_anchor(FIX_DOC);
        assert!(
            !doc.contains("(8/8)"),
            "FIX doc still claims the stale (8/8) gate"
        );
        assert!(
            doc.contains("(10/10)"),
            "FIX doc gates not restated to (10/10)"
        );
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev |"))
            .unwrap_or("");
        assert!(
            row.contains("10 tests") && row.contains("(10/10)"),
            "TRACK-U fix row not restated to the true count"
        );
        assert!(
            !row.contains("8 tests") && !row.contains("(8/8)"),
            "TRACK-U fix row still claims 8 tests"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("commit subject") && corr.contains("immutable"),
            "corr doc does not disclose the immutable commit subject"
        );
    }

    // === F-VR-2 (n): F-VD-2's site cell names vmm_smoke, the
    //        claim stays verbatim, the drifted name is absent.

    /// The F-VD-2 ledger row is re-anchored to the real path and
    /// does not re-quote the drifted one.
    #[test]
    fn corr_fvr2_site_cell_reanchored() {
        let findings = read_anchor(FINDINGS);
        let row = findings
            .lines()
            .find(|l| l.contains("F-VD-2"))
            .expect("F-VD-2 row");
        assert!(
            row.contains("vmm_smoke/src/linux_leg.rs"),
            "F-VD-2 site cell not re-anchored to vmm_smoke"
        );
        assert!(
            !row.contains("kernel/src/boot/linux_leg.rs"),
            "F-VD-2 row still names the nonexistent path"
        );
        // The original claim text is preserved verbatim in the row.
        assert!(
            row.contains("MMIO emulation applies device effect before retire commit"),
            "F-VD-2 claim text drifted"
        );
        assert!(
            row.contains("failed writeback re-faults+replays"),
            "F-VD-2 claim tail drifted"
        );
    }

    // === F-VR-3 (n): the audit pin's F-VD-4 assert needles the
    //        conjunct itself -- no longer comment-satisfiable.

    /// The defect_state_pins window carries the strengthened
    /// needle and the conjunct is verified live in msix_decide.
    #[test]
    fn corr_fvr3_vd4_conjunct_needle() {
        let audit = read_anchor(AUDIT_PIN);
        let dsp = &audit[audit
            .find("fn defect_state_pins")
            .expect("defect_state_pins")..];
        let dsp_end = dsp.find("\n    ///").unwrap_or(dsp.len());
        let dsp = &dsp[..dsp_end];
        assert!(
            dsp.contains("PCI_COMMAND_BUS_MASTER == 0"),
            "F-VD-4 pin still needles a comment-satisfiable token"
        );
        assert!(
            dsp.contains("Re-aim (corr-w25-virtio-dev-rev, F-VR-3)"),
            "the strengthen carries no corr re-aim tag"
        );
        // Live re-derivation: the gate itself holds the conjunct.
        let pci = read_anchor(PCI_RS);
        let dec = &pci[pci.find("fn msix_decide").expect("msix_decide")..];
        let end = dec.find("\n    ///").unwrap_or(dec.len());
        let body = &dec[..end.min(6_000)];
        assert!(
            body.contains("command() & PCI_COMMAND_BUS_MASTER == 0"),
            "msix_decide lacks the bus-master conjunct"
        );
    }

    // === F-VR-4 (n): the audit pin's F-VD-1 assert counts both
    //        comparison sites -- a one-leg regression greens no
    //        longer.

    /// The defect_state_pins window counts the two sites and the
    /// live queue.rs recount re-derives the count.
    #[test]
    fn corr_fvr4_vd1_two_site_count() {
        let audit = read_anchor(AUDIT_PIN);
        let dsp = &audit[audit
            .find("fn defect_state_pins")
            .expect("defect_state_pins")..];
        let vd1_end = dsp.find("fn service_rx").unwrap_or(dsp.len());
        let vd1 = &dsp[..vd1_end];
        assert!(
            vd1.contains("matches(\"total_bytes > SPEC_MAX_TOTAL_BYTES\")"),
            "F-VD-1 pin lacks the two-site count"
        );
        assert!(
            vd1.contains("Re-aim (corr-w25-virtio-dev-rev, F-VR-4)"),
            "the strengthen carries no corr re-aim tag"
        );
        // Live re-derivation: both chain-walk legs enforce.
        let q = read_anchor(QUEUE_RS);
        assert_eq!(
            q.matches("total_bytes > SPEC_MAX_TOTAL_BYTES").count(),
            2,
            "queue.rs no longer carries both bound-enforcement sites"
        );
    }

    // === F-VR-5 (n): the `in` leg's consuming reads are
    //        journal-guarded -- a failed RAX writeback replays
    //        `in` against the staged value instead of re-draining
    //        device state.

    /// The `w25in_stage` consult is declared, consulted at chain
    /// head, armed ahead of the writeback, and retired after it;
    /// every named consuming call sits inside the guarded window
    /// and the sibling-pinned literals survive.
    #[test]
    fn corr_fvr5_inleg_journal_guard() {
        let ll = read_anchor(LEG);
        let decl = ll
            .find("let mut w25in_stage: Option<(u16, u64, u64, u64)>")
            .expect("stage declaration missing");
        let consult = ll.find("match w25in_stage").expect("stage consult missing");
        let arm = ll
            .find("w25in_stage = Some((port, in_size, in_rip, v));")
            .expect("stage arm missing");
        let rax = ll
            .find("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err()")
            .expect("in-leg RAX writeback");
        let disarm = ll[rax..]
            .find("w25in_stage = None")
            .map(|i| rax + i)
            .expect("stage disarm missing");
        assert!(
            decl < consult && consult < arm && arm < rax && rax < disarm,
            "w25in_stage decl/consult/arm/retire/disarm ordering broken"
        );
        // The consult is keyed on the exit's identity so a stale
        // stage can never serve a different `in`.
        let consult_win = &ll[consult..arm];
        for key in ["p_ == port", "s_ == in_size", "r_ == in_rip"] {
            assert!(
                consult_win.contains(key),
                "stage consult lacks the {key} key"
            );
        }
        // Every consuming-read call sits inside the guarded window
        // (the retry serves the staged value, never re-drains).
        for needle in CONSUMING {
            let i = ll.find(needle).unwrap_or(usize::MAX);
            assert!(
                consult < i && i < rax,
                "consuming read {needle} outside the journal-guarded window"
            );
        }
        // The literals sibling pins require are still present.
        for lit in [
            "uart_rx.reg_read(",
            "pit.read_data(0)",
            "pit2.read(1)",
            "rtc.read_data()",
            "rtc.index_byte()",
            "pic.read_data(",
            "w11_cf8.read(",
            "w11_cfg_decode(&w11_cf8",
            "pit2.read_port_b",
            "w22_con.io_read(",
        ] {
            assert!(ll.contains(lit), "sibling-pinned literal {lit} lost");
        }
        // The disarm lands between the writeback and the arm close.
        let tail = &ll[rax..disarm];
        assert!(
            !tail.contains("w25in_stage = Some("),
            "a second arm sneaks between retire and disarm"
        );
    }

    // === Census re-aims riding F-VR-5: the +34-line scope recount
    //        is recorded in both frozen recount sites and the
    //        numbers re-derive live.

    /// The audit pin's SCOPE list recounts to the re-aimed total
    /// and both pin files carry the tagged re-aim.
    #[test]
    fn corr_census_reaims_verified() {
        let audit = read_anchor(AUDIT_PIN);
        let scope_blk = &audit[audit.find("const SCOPE").expect("SCOPE const")..];
        let scope_blk = &scope_blk[..scope_blk.find("];").expect("SCOPE end")];
        let files: Vec<&str> = scope_blk.split('"').skip(1).step_by(2).collect();
        assert_eq!(files.len(), 25, "audit SCOPE list drifted");
        let mut lines = 0usize;
        for f in files {
            lines += read_anchor(f).lines().count();
        }
        assert_eq!(lines, 60_771, "live scope recount != the re-aimed 60,771");
        let rev = read_anchor(REV_PIN);
        assert!(
            audit.contains("60_771") && rev.contains("60_771"),
            "a frozen recount site missed the re-aim"
        );
        for tag in ["Re-aim (corr-w25-virtio-dev-rev"] {
            assert!(audit.contains(tag), "audit pin lacks the re-aim tag");
            assert!(rev.contains(tag), "rev pin lacks the re-aim tag");
        }
    }

    // === Lane window discipline: the authored delta is confined
    //        to declared surfaces, the review doc is append-only,
    //        and the only production bytes are the F-VR-5 grant.

    /// BASE..LANE_HEAD diffs only declared surfaces; the review
    /// doc delta appends only; TRACKER and .gitignore deltas are
    /// additive per convention; production bytes are confined to
    /// the dispatch grant (linux_leg.rs; virtio/*.rs licensed but
    /// unused).
    #[test]
    fn corr_records_window_discipline() {
        window_ready();
        // The review doc delta is append-only (no removed lines).
        for l in removed_lines(&diff_text(REVIEW_DOC)) {
            panic!("review doc delta removed a line: {l:?}");
        }
        // TRACKER delta adds only this lane's END row and the
        // restated `| w25-virtio-dev |` row (the F-VR-1 heal).
        for l in diff_text(TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                let b = &l[1..];
                assert!(
                    b.starts_with("| w25-virtio-dev |"),
                    "TRACKER delta removed another row: {b:?}"
                );
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-virtio-dev-rev |")
                            || b.starts_with("| w25-virtio-dev |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta adds only negations/comment lines.
        let gi_removed = removed_lines(&diff_text(GITIGNORE));
        assert!(
            gi_removed.is_empty(),
            ".gitignore delta removed lines: {gi_removed:?}"
        );
        // Everything authored sits on declared surfaces.
        let declared = [
            LEG, AUDIT_PIN, REV_PIN, LIB_RS, FINDINGS, FIX_DOC, REVIEW_DOC, CORR_DOC, TRACKER,
            GITIGNORE, SELF_RS, SIDECAR,
        ];
        for f in diff_names(&["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with(&format!("{EVIDENCE_DIR}/")),
                "undeclared file in the lane delta: {f}"
            );
        }
        // The only production-byte delta is the F-VR-5 grant:
        // vmm_smoke/src/linux_leg.rs (the virtio/*.rs license went
        // unused -- the journal consult covers the io_read family).
        for f in diff_names(&[
            "vmm_smoke",
            "kernel/src",
            "kernel/tools",
            "init",
            "persona",
            "libveridian",
            "crates",
        ]) {
            assert_eq!(f, LEG, "production byte outside the F-VR-5 grant: {f}");
        }
    }

    /// The addendum closes exactly the five findings and the rev
    /// pin file still carries all five defect asserts (each is
    /// re-derived live by the per-finding pins above, so the flip
    /// is verified on the bytes).
    #[test]
    fn corr_defect_flips_closed() {
        let tail = addendum_tail();
        assert_eq!(
            tail.matches("| CLOSED |").count(),
            5,
            "addendum does not close exactly the five findings"
        );
        for id in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            assert!(tail.contains(id), "addendum missing {id}");
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_vdrev1_test_count_restate",
            "defect_n_vdrev2_findings_site_cell",
            "defect_n_vdrev3_vd4_bare_token_needle",
            "defect_n_vdrev4_vd1_presence_only",
            "defect_n_vdrev5_inleg_consuming_reads",
        ] {
            assert!(rev.contains(pin), "rev pin file lost {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            assert!(doc.contains(id), "review doc lost finding {id}");
        }
    }

    /// TRACK-U END row + lib.rs x3 admits + corr doc + sidecar +
    /// evidence + .gitignore negations + authored-surface ASCII +
    /// the F-VR ledger rows queued to this lane staying OPEN.
    #[test]
    fn corr_bookkeeping() {
        window_ready();
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-virtio-dev-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w25-virtio-dev-rev |"))
            .expect("TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_virtio_dev_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("\"r_corr_w25_virtio_dev_rev\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-virtio-dev-rev |\""),
            "ROWS admit"
        );
        // Sorted MODS seat:
        // r_corr_w25_vfs_links < r_corr_w25_virtio_dev_rev <
        // r_corr_w25_xattr.
        let mine = line_idx(&lib, "\"r_corr_w25_virtio_dev_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_vfs_links\"");
        let next = line_idx(&lib, "\"r_corr_w25_xattr\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: the corr row seats after the
        // `| w25-virtio-dev-rev |` review row.
        let rev_row = line_idx(&lib, "\"| w25-virtio-dev-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-virtio-dev-rev |\"");
        assert!(
            my_row > rev_row,
            "corr row must seat chronologically after the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(
            anchor_path(&format!("{EVIDENCE_DIR}/own-pins.log")).exists(),
            "own-module evidence absent"
        );
        let corr = read_anchor(CORR_DOC);
        for id in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_virtio_dev_rev") || l.contains("corr-w25-virtio-dev-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains(MARK), "review addendum unmarked");
        // The F-VR ledger rows are queued to this lane and stay
        // OPEN -- lanes never flip their own ledger rows.
        let findings = read_anchor(FINDINGS);
        for id in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {id} ")))
                .unwrap_or("");
            assert!(
                row.contains("corr-w25-virtio-dev-rev"),
                "{id} not queued to this lane"
            );
            assert!(row.ends_with("| OPEN |"), "{id} status not OPEN");
        }
        // .gitignore carries the lane's brace line, the unbraced
        // twins, and the sidecar negation.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-virtio-dev-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-virtio-dev-rev/**/*.log",
            "!kernel/logs/corr-w25-virtio-dev-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-virtio-dev-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
