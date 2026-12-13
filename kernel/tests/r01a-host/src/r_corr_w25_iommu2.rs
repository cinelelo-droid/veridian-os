//! corr-w25-iommu2 -- the corrective leg for w25-audit-iommu2.
//!
//! Lane `corr-w25-iommu2` (branch `corr/w25-iommu2`) forked at
//! `wave1-integration` tip `df9d10963` (the w25-audit-iommu2
//! merge, PR #888), healing the five OPEN findings the audit
//! minted on `kernel/src/iommu/` (verdict 0c/0M/1m/4n). The
//! audit pin `r_audit_iommu2.rs` arms five `defect_iommu2_*`
//! asserts against the HEALED literals; this lane lands those
//! literals byte-real and every pin flips GREEN -- the defect
//! fn bodies stay byte-verbatim (re-anchored, never weakened).
//!
//! Closures:
//!  F-IOM2-1 (m) -- `qi_submit_sync` polled a SHARED status
//!     dword for the FIXED `const MARKER = 0x51_00_51_00`: a
//!     straggler wait-completion from a prior TIMED-OUT
//!     submission lands post-re-arm and satisfies the next
//!     poll early -> invalidation returns Ok before its own
//!     descriptors drain. CLOSED: the issued marker is the
//!     nonzero template byte OR-ed with a strictly-increasing
//!     per-submission ticket (`QI_WAIT_TICKET` / `qi_wait_marker`),
//!     so a straggler write carries its own already-issued
//!     marker, never the live one.
//!  F-IOM2-2 (n) -- `leaf & 1` tested the Intel SLPT Read bit
//!     as "present" at three sites (`verify_domain_translation`,
//!     `verify_iova_translation`, the revoke post-walk leak
//!     proof): an architected write-only leaf (SLPT_RW alone)
//!     was misjudged absent / invisible. CLOSED: presence is
//!     the architected perm mask (`leaf & 0x3` -- Intel R|W, a
//!     superset of AMD's P bit).
//!  F-IOM2-3 (n) -- `create_authorized_domain`'s orphan-reclaim
//!     gate checked `mappings.is_empty()` but never the FL
//!     claim ledger: stale first-level claims transplanted
//!     into a reclaimed fresh authority. CLOSED: the predicate
//!     also demands `domain.fl_mappings.is_empty()`.
//!  F-IOM2-4 (n) -- `revoke_domain_mappings`' FL drain fed the
//!     SL `(iova,len)` snapshot into gpa-keyed `unmap_fl` and
//!     `let _ =`-swallowed every verdict, so the documented
//!     twins drain never fired and `fl_mappings.clear()` masked
//!     the misses. CLOSED: the drain iterates the FL ledger's
//!     OWN `(gpa,len)` claim tuples on a `fl_snapshot`, misses /
//!     refusals / residue serial-log like the map-unwind
//!     siblings, and the leg precedes the SL-empty early return
//!     so an FL-only domain still drains.
//!  F-IOM2-5 (n) -- bare `?` on `program_device_irte` in BOTH
//!     attach gates propagated a post-note_sid failure (IEC
//!     timeout) past every provenance-gated teardown: the
//!     gate-created sid claim + written IRTE survived a refused
//!     attach. CLOSED: the Err leg runs the
//!     `unprogram_irte_under_lease` consult (slot-preexistence
//!     provenance) before propagating.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_iommu2.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "ab5fd174b";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`df9d10963`, the
    /// w25-audit-iommu2 merge / PR #888).
    const LANE_FORK: &str = "df9d10963";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const INTEL_ENCODING_RS: &str = "kernel/src/iommu/intel_encoding.rs";
    const AMD_ENCODING_RS: &str = "kernel/src/iommu/amd_encoding.rs";
    const DOMAIN_RS: &str = "kernel/src/iommu/domain.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IOMMU2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IOMMU2.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_iommu2.rs";
    /// The sanctioned `Re-aim (corr-w25-iommu2)` surface: the
    /// paired audit pin only -- its live-census record cells and
    /// the healed-site verbatim re-anchor. Checked: no third-party
    /// pin's needles named the pre-heal literals (zero hits for
    /// `0x51_00_51_00`, `leaf & 1`, `snapshot.iter()` as the FL
    /// feed, `let _ = self.unmap_fl`, and the bare
    /// `program_device_irte(...)?;` legs outside the paired pin),
    /// and every needle the sibling pins DO carry stands verbatim
    /// (`r26_10`'s QI spine incl. `encode_qi_wait_sw(.., MARKER)`,
    /// `const MARKER: u32 = 0x` nonzero, `write_volatile(status, 0)`,
    /// `Err(HardwareTimeout)`; `r_iommu_audit1`/`r_iommu_rev1`'s
    /// `debug_assert!(descs.len() + 1 < QI_QUEUE_ENTRIES)` +
    /// `Err(CapacityFull)`; `r_audit_iommu`'s
    /// `fl_mappings.clear()` + zero `let _ =` unprogram discards;
    /// `r_rev_corr_io_irte`'s `if let Err(err)` unprogram census;
    /// the w9 FL-ledger surface in `domain.rs` untouched), so the
    /// tag belongs nowhere else.
    const REAIMED_PINS: &[&str] = &[AUDIT_PIN];
    /// Frozen pins of the iommu heal-surface needle family --
    /// byte-verbatim inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/r26_10.rs",
        "kernel/tests/r01a-host/src/r_audit_iommu.rs",
        "kernel/tests/r01a-host/src/r_class_audit3.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_acfix_rev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_io_amd.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_io_irte.rs",
        "kernel/tests/r01a-host/src/r_corr_w9_iommu_nested_shadow.rs",
        "kernel/tests/r01a-host/src/r_ext_iommu_dma.rs",
        "kernel/tests/r01a-host/src/r_iommu_audit1.rs",
        "kernel/tests/r01a-host/src/r_iommu_corr.rs",
        "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_io_amd.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_io_irte.rs",
        "kernel/tests/r01a-host/src/r_rev_w6_sf_dma_program.rs",
        "kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs",
        "kernel/tests/r01a-host/src/r_rev_w9_iommu_nested_shadow.rs",
        "kernel/tests/r01a-host/src/r_virt_audit1.rs",
        "kernel/tests/r01a-host/src/r_virt_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_rev1.rs",
        "kernel/tests/r01a-host/src/r_w25_iommu2_fixes.rs",
        "kernel/tests/r01a-host/src/r_w6_sf_dma_program.rs",
        "kernel/tests/r01a-host/src/r_w7_iommu_multi_device.rs",
        "kernel/tests/r01a-host/src/r_w9_iommu_nested_shadow.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-iommu2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-iommu2";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-iommu2";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-iommu2";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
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

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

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

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    /// All five healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let m = read_anchor(IOMMU_MOD);
        let vtd = read_anchor(INTEL_VTD_RS);

        // F-IOM2-1: the wait-completion marker is per-submission
        // unique -- a strictly-increasing ticket OR-ed onto the
        // nonzero template byte -- so a straggler wait-completion
        // from a timed-out submission can never equal the live
        // marker the poll matches.
        assert!(vtd.contains("static QI_WAIT_TICKET: AtomicU32 = AtomicU32::new(0);"));
        assert!(vtd.contains("fn qi_wait_ticket() -> u32"));
        assert!(vtd.contains("QI_WAIT_TICKET.fetch_add(1, Ordering::Relaxed) & 0x00FF_FFFF"));
        assert!(vtd.contains("fn qi_wait_marker() -> u32"));
        assert!(vtd.contains("const MARKER: u32 = 0x51_00_0000;"));
        assert!(vtd.contains("MARKER | qi_wait_ticket()"));
        assert!(vtd.contains("let MARKER = qi_wait_marker();"));
        assert!(
            !vtd.contains("const MARKER: u32 = 0x51_00_51_00;"),
            "F-IOM2-1 unhealed: the fixed shared marker still stands"
        );

        // F-IOM2-2: all three presence checks test the architected
        // perm mask, not the Read bit alone.
        assert_eq!(
            m.matches("if leaf & 0x3 == 0 {").count(),
            2,
            "both verify walks must test the full perm mask"
        );
        assert!(m.contains("if walk(root, iova_page)? & 0x3 != 0 {"));
        assert!(
            !m.contains("if leaf & 1 == 0 {"),
            "F-IOM2-2 unhealed: a read-bit-as-present check still stands"
        );
        assert!(
            !m.contains("walk(root, iova_page)? & 1 != 0"),
            "F-IOM2-2 unhealed: the leak proof still reads bit0 only"
        );

        // F-IOM2-3: the orphan-reclaim predicate demands an empty
        // FL claim ledger too.
        let o = region(
            &m,
            "let orphan = self.domains.iter().position(|domain| {",
            "if let Some(index) = orphan {",
        );
        assert!(o.contains("domain.mappings.is_empty()"));
        assert!(
            o.contains("domain.fl_mappings.is_empty()"),
            "F-IOM2-3 unhealed: the orphan gate still ignores fl_mappings"
        );

        // F-IOM2-4: the FL drain iterates the ledger's OWN
        // (gpa,len) claim tuples and surfaces every verdict; the
        // `let _ =` discard and the iova-keyed feed are gone.
        assert!(m.contains("let fl_snapshot: heapless::Vec<(u64, u64), 8>"));
        assert!(m.contains("for &(gpa, len) in fl_snapshot.iter() {"));
        assert!(m.contains("match self.unmap_fl(domain, Gpa(gpa), len) {"));
        assert!(m.contains("revoke FL drain miss"));
        assert!(m.contains("revoke FL drain refused"));
        assert!(m.contains("revoke FL drain residue"));
        assert!(m.contains("fl_mappings.clear();"));
        assert!(
            !m.contains("let _ = self.unmap_fl(domain, Gpa(gpa), len);"),
            "F-IOM2-4 unhealed: the gpa-keyed discard still stands"
        );
        assert!(
            !m.contains("for &(gpa, len) in snapshot.iter() {"),
            "F-IOM2-4 unhealed: the FL drain still feeds the SL snapshot"
        );
        // The FL drain precedes the SL-empty early return so an
        // FL-only domain still drains.
        let fl = pos(&m, "let fl_snapshot");
        let early = pos(&m, "if snapshot.is_empty() {");
        let sl = pos(&m, "for &(iova, len) in snapshot.iter() {");
        assert!(
            fl < early && early < sl,
            "FL drain does not precede the SL drain"
        );

        // F-IOM2-5: zero bare-`?` program legs remain; both gates
        // run the provenance-gated teardown consult on Err.
        assert_eq!(
            m.matches("intel_vtd::program_device_irte(&mut manager, bdf)?;")
                .count(),
            0,
            "F-IOM2-5 unhealed: a bare program leg still escapes teardown"
        );
        assert_eq!(
            m.matches("if let Err(err) = intel_vtd::program_device_irte(&mut manager, bdf) {")
                .count(),
            2,
            "both gates must bind the program leg's Err"
        );
        assert_eq!(
            m.matches("unprogram_irte_under_lease(&mut manager, unit_index, Some(lease), bdf);")
                .count(),
            2,
            "both Err legs must run the lease teardown consult"
        );

        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_iommu2_1_qi_status_shared_marker_aliased",
            "defect_iommu2_2_leaf_bit0_is_read_not_present",
            "defect_iommu2_3_orphan_gate_ignores_fl_ledger",
            "defect_iommu2_4_revoke_fl_drain_wrong_key_swallowed",
            "defect_iommu2_5_program_irte_err_escapes_teardown",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the QI queue
    /// spine (re-arm, IQH read, tail write, timeout), the SLPT/AMD
    /// encoding constants and the write-only leaf shape, the
    /// domain ledger fields, `unmap_fl`'s gpa-keyed position
    /// match, the lease capture + provenance-gated teardown
    /// consult, and `note_sid`-before-program.
    #[test]
    fn healed_mechanism_rederivation() {
        let m = read_anchor(IOMMU_MOD);
        let vtd = read_anchor(INTEL_VTD_RS);
        let enc = read_anchor(INTEL_ENCODING_RS);
        let amd = read_anchor(AMD_ENCODING_RS);
        let domain = read_anchor(DOMAIN_RS);

        // F-IOM2-1 machinery: the QI spine the unique marker rides
        // on is verbatim -- status dword re-arm, IQH write position,
        // wait-descriptor index, IQT tail write, the bounded poll,
        // and the timeout refusal.
        assert!(vtd.contains("core::ptr::write_volatile(status, 0);"));
        assert!(vtd.contains("let head = qi_iqh_index(regs.read32(VT_D_IQH_REG));"));
        assert!(vtd.contains("let wait_index = (head + descs.len()) & MASK;"));
        assert!(vtd.contains("encode_qi_wait_sw(invq.status_base.as_u64(), MARKER)"));
        assert!(vtd.contains("regs.write32(VT_D_IQT_REG, qi_iqt_tail(head + descs.len() + 1));"));
        assert!(vtd.contains("if observed == MARKER {"));
        assert!(vtd.contains("Err(IommuError::HardwareTimeout)"));
        assert!(vtd.contains("if descs.len() + 1 >= QI_QUEUE_ENTRIES {"));
        assert!(vtd.contains("return Err(IommuError::CapacityFull);"));
        assert!(vtd.contains("use core::sync::atomic::{AtomicU32, Ordering, fence};"));

        // F-IOM2-2 machinery: the encoder still mints the
        // architected W-only leaf the checks must now see.
        assert!(enc.contains("pub const SLPT_PRESENT: u64 = 1 << 0;"));
        assert!(enc.contains("pub const SLPT_RW: u64 = 1 << 1;"));
        assert!(enc.contains("pub const SLPT_EXECUTE: u64 = 1 << 2;"));
        assert!(enc.contains("entry |= SLPT_RW;"));
        assert_eq!(0x3u64, 1 << 0 | 1 << 1, "the perm mask covers R|W");
        assert!(amd.contains("pub const AMD_PT_PRESENT: u64 = 1 << 0;"));
        assert!(amd.contains("| AMD_PT_PRESENT"));

        // F-IOM2-3 machinery: the orphan gate's other predicates
        // are verbatim, and the FL ledger field the new check
        // reads is the DmaDomain claim list.
        let o = region(
            &m,
            "let orphan = self.domains.iter().position(|domain| {",
            "if let Some(index) = orphan {",
        );
        assert!(o.contains("domain.state == DmaDomainState::GuestCandidate"));
        assert!(o.contains("bound.domain_token() == authority.domain_token()"));
        assert!(o.contains("!assignments.iter().any(|a| a.domain == domain.id)"));
        assert!(domain.contains("pub fl_mappings: Vec<FlMapping, MAX_DMA_FL_MAPPINGS>"));

        // F-IOM2-4 machinery: unmap_fl still keys on the record's
        // own (gpa,len) -- the drain now feeds it the right axis.
        assert!(m.contains("pub fn unmap_fl("));
        assert!(m.contains(".position(|mapping| mapping.gpa == gpa && mapping.len == len)"));
        assert!(m.contains("heapless::Vec<(u64, u64), 8>"));

        // F-IOM2-5 machinery: the lease capture still precedes
        // program (provenance before note_sid), the teardown
        // consult honors slot-preexistence, and unprogram still
        // runs inside if-let-Err like every sibling call.
        assert_eq!(
            m.matches("GateIrteLease::capture(&manager.units[unit_index].ir, bdf);")
                .count(),
            2,
            "the lease capture must still precede program in both gates"
        );
        assert!(m.contains("fn unprogram_irte_under_lease("));
        assert!(m.contains("if !lease.slot_preexisted() {"));
        assert!(m.contains("if let Err(err) = intel_vtd::unprogram_device_irte("));
        let prog = region(
            &vtd,
            "pub fn program_device_irte(",
            "pub(crate) fn unprogram_device_irte(",
        );
        let note = pos(&prog, "note_sid");
        let table = pos(&prog, "ir.table_ptr()");
        assert!(note < table, "note_sid still precedes the IRTE write");
    }

    /// The kernel/src delta is exactly the three heal files and
    /// kernel/tests carries only the lib.rs admits + this pin
    /// inside the frozen lane window (the audit pin's sanctioned
    /// re-aims ride above LANE_HEAD); every added non-comment
    /// line is a heal literal.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            [INTEL_ENCODING_RS, INTEL_VTD_RS, IOMMU_MOD],
            "kernel/src delta outside the three heal files"
        );
        let mut tsrc = diff_names(LANE_FORK, &["kernel/tests"]);
        tsrc.sort();
        assert_eq!(
            tsrc,
            [LIB_RS, SELF_RS],
            "kernel/tests delta outside admits + this pin"
        );
        // The records surfaces outside kernel/ are exactly the
        // declared set -- nothing else moved in the window (the
        // sidecar + evidence land above LANE_HEAD).
        let mut all: Vec<String> =
            git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")])
                .lines()
                .map(|s| s.to_string())
                .collect();
        all.sort();
        let allowed = [
            GITIGNORE,
            TRACKER,
            LEDGER,
            AUDIT_DOC,
            CORR_DOC,
            LIB_RS,
            SELF_RS,
            IOMMU_MOD,
            INTEL_ENCODING_RS,
            INTEL_VTD_RS,
        ];
        for name in &all {
            assert!(
                allowed.contains(&name.as_str()),
                "window diff escaped the records surface: {name}"
            );
        }
        // Every added non-comment line must be heal-family: a named
        // literal, a structural token of the restructured blocks, or
        // a continuation fragment of those same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("let ")
                || t.starts_with("if ")
                || t.starts_with("for ")
                || t.starts_with("match ")
                || t.starts_with("return")
                || t.starts_with("static ")
                || t.starts_with("fn ")
                || t.starts_with("const ")
                || t.starts_with("use ")
                || t.starts_with("pub ")
                || t.starts_with("&&")
                || t.starts_with(".")
                || t.starts_with("{")
                || t.starts_with("#[")
                || t.starts_with('"')
                || t.starts_with("Ok(")
                || t.starts_with("Err(")
                || t.starts_with("crate::")
                || t.starts_with("domain_ref.")
                || t.starts_with("unprogram_irte_under_lease")
                || t.starts_with("QI_WAIT")
                || t.starts_with("MARKER")
                || t == ")"
                || t == "),"
                || t == ");"
                || t == "}"
                || t == "},"
                || t == "err"
                || t == "gpa,"
                || t == "len"
                || t == "len,"
        };
        let mut moved = 0usize;
        for file in [IOMMU_MOD, INTEL_ENCODING_RS, INTEL_VTD_RS] {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                    (&l[1..], true)
                } else if l.starts_with('-') && !l.starts_with("---") {
                    (&l[1..], false)
                } else {
                    continue;
                };
                let t = body.trim();
                if added && !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                    assert!(heal_line(t), "added non-heal line in {file}: {t}");
                }
                if !added {
                    moved += 1;
                }
            }
        }
        assert!(moved > 0, "window diff carried no lines");
    }

    /// The frozen lane window: zero edits to every frozen needle
    /// file, this lane's `Re-aim (corr-w25-iommu2)` tag appears in
    /// no pin but the paired audit pin, every defect fn body
    /// stays byte-verbatim against the LANE_FORK blob, and all
    /// five defect asserts stay armed.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edits this lane makes are the
        // sanctioned re-aims -- the paired audit pin's live-census +
        // healed-site record cells. They ride commits above
        // LANE_HEAD, so the window diff above stays empty and the
        // tag stays off every other pin.
        for &frozen in FROZEN_PINS.iter().filter(|p| !REAIMED_PINS.contains(p)) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The sanctioned re-aim target actually carries the tag.
        for &target in REAIMED_PINS {
            let body = read_anchor(target);
            assert!(
                body.contains(&format!("Re-aim ({MARK})")),
                "{target} lost this lane's sanctioned re-aim tag"
            );
        }
        // The audit pin still arms all five defect asserts, each
        // fn body byte-verbatim against the LANE_FORK blob -- the
        // pins were re-anchored, never weakened.
        let ap = read_anchor(AUDIT_PIN);
        let old_ap = git(&["show", &format!("{LANE_FORK}:{AUDIT_PIN}")]);
        for pin in [
            "defect_iommu2_1_qi_status_shared_marker_aliased",
            "defect_iommu2_2_leaf_bit0_is_read_not_present",
            "defect_iommu2_3_orphan_gate_ignores_fl_ledger",
            "defect_iommu2_4_revoke_fl_drain_wrong_key_swallowed",
            "defect_iommu2_5_program_irte_err_escapes_teardown",
        ] {
            let sig = format!("fn {pin}");
            assert!(ap.contains(&sig), "defect assert moved: {pin}");
            assert_eq!(
                region(&ap, &sig, "#[test]"),
                region(&old_ap, &sig, "#[test]"),
                "defect fn body drifted from the armed pin: {pin}"
            );
        }
    }

    /// The five `| F-IOM2-* |` ledger rows carry this lane's
    /// assignee cell and flip to `MERGED` at the corrective leg's
    /// land; the row ids are exactly F-IOM2-1..5.
    #[test]
    fn ledger_row_wants() {
        let f = read_anchor(LEDGER);
        let fiom_rows: Vec<&str> = f
            .lines()
            .filter(|l| {
                l.starts_with("| F-IOM2-")
                    && l.as_bytes()
                        .get(9)
                        .map(|c| c.is_ascii_digit())
                        .unwrap_or(false)
                    && l.as_bytes().get(10).map(|c| *c == b' ').unwrap_or(false)
            })
            .collect();
        assert_eq!(fiom_rows.len(), 5, "exactly F-IOM2-1..5 ledger rows");
        for (i, r) in fiom_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-IOM2-{}", i + 1), "F-IOM2 row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-IOM2 row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-IOM2 row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-IOM2 row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-IOM2-1..5 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the five row
    /// flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-iommu2)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=5 {
            assert!(
                add.contains(&format!("F-IOM2-{id} | CLOSED")),
                "addendum missing F-IOM2-{id} CLOSED"
            );
        }
        for needle in [
            "qi_wait_marker",
            "0x3",
            "fl_mappings.is_empty()",
            "fl_snapshot",
            "unprogram_irte_under_lease",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=5 {
            assert!(
                doc.contains(&format!("F-IOM2-{id}")),
                "audit doc lost F-IOM2-{id}"
            );
        }
        // Append-only: the frozen base content survives
        // byte-identical except on lines carrying a sanctioned
        // integrator re-aim marker.
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            assert!(
                o == n || n.contains("Re-aim (integrator") || n.contains("Re-aim (merge-"),
                "audit doc base line mutated without a re-aim marker: {n}"
            );
        }
        // The ledger delta is the five row flips, nothing else.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (5, 5),
            "ledger delta beyond the five F-IOM2 row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src +
    /// kernel/src/iommu -- all re-derived at the lane head (this
    /// lane adds one row, one decl, zero defect sites of its own
    /// (the needle is assembled), and the heal delta inside
    /// kernel/src and iommu).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_300 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (integrator, PR #891 merge): +1 w25-audit-guestctl row via sibling merge 398b816a5 over the lane's 1_299 */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_515 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (integrator, PR #891 merge): +1 r_w25_audit_guestctl END decl via sibling merge 398b816a5 over the lane's 1_514 */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body)
                        .matches(concat!("fn ", "defect_"))
                        .count();
                }
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(concat!("fn ", "defect_"))
            .count();
        assert_eq!(sites, 1_728 + mine, "defect-site census drifted"); /* Re-aim (integrator, PR #891 merge): +2 defect fns from sibling-family pins over the lane's 1_726 -- this pin still adds zero occurrences */
        assert_eq!(dir_loc("kernel/src"), 176_189, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-iommu2): live 176_189 at merged tip (+104 heal lines +12 from sibling merges over the audit pin's 176_073) */
        assert_eq!(
            dir_loc("kernel/src/iommu"),
            9_558,
            "kernel/src/iommu dir_loc drifted"
        ); /* Re-aim (corr-w25-iommu2): live 9_558 at lane head (+104 over the audit pin's 9_454) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-iommu2 |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_iommu2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_iommu2;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_iommu2\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_io_uring < r_corr_w25_iommu2
        // < r_corr_w25_ipc_doors.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_iommu2\"");
        let prev = line_idx(&lib, "\"r_corr_w25_io_uring\"");
        let next = line_idx(&lib, "\"r_corr_w25_ipc_doors\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-iommu2 |
        // (interleaved post-chain rows admitted).
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-iommu2 |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert!(
            my_row > audit_row_idx,
            "corr row not seated after the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-IOM2-1",
            "F-IOM2-5",
            "CLOSED",
            "qi_wait_marker",
            "unprogram_irte_under_lease",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_iommu2") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-IOM2-") && l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII F-IOM2 row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-iommu2/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-iommu2/suite.txt",
            "kernel/logs/corr-w25-iommu2/defect-flip.txt",
            "kernel/logs/corr-w25-iommu2/abi-freeze.txt",
            "kernel/logs/corr-w25-iommu2/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-iommu2/**/*.{log,txt}",
            "!kernel/logs/corr-w25-iommu2/**/*.log",
            "!kernel/logs/corr-w25-iommu2/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-iommu2.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
