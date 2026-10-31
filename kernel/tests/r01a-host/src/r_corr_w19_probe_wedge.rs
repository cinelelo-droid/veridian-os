//! CORRECTIVE leg -- lane `corr-w19-probe-wedge` closing all five
//! findings of the hostile review `rev-w19-probe-wedge` (verdict
//! REVISE -- 0c/1M/2m/2n, report
//! `docs/review/REVIEW-W19-PROBE-WEDGE.md`; lane branched off the
//! wave1/integration tip carrying the review's merge, `f9578c0e2`,
//! and rebased onto `08ea6073a` once corr/w19-rng-bind merged
//! ahead). The `defect_*_w19pw_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w19_probe_wedge.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). The only production bytes
//! here are the REV-1/REV-4 production fix in
//! `vmm_smoke/src/boot/acpi.rs` (`emit_dsdt` patches `_MAX` too)
//! plus the two decode-semantics re-aims the review's fixed shape
//! names (`r_w19_probe_wedge` + `r30_3`) -- everything else lands
//! on the wedge lane's own docs/pins + census bookkeeping; zero
//! `kernel/src`/`shared`/`tools`/`init` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W19PW-REV-1 (M) -- the union's unreachable template-equality
//!      asserts are re-aimed to decode semantics in BOTH pin files
//!      (r_w19_probe_wedge::emitted_window_tracks_the_floor and
//!      r30_3::acpi_tables_signatures_checksums_structure): emitted
//!      `_MIN` = emit arg, `_LEN` = `0x40000000 - arg`, decoded end
//!      = 0x3FFFFFFF; byte-equality with `DSDT_AML` proven
//!      unreachable at every floor by driving the real emit path.
//!      The impl sidecar + doc carry the union truth.
//!  F-W19PW-REV-2 (m) -- the doc no longer attributes `w17r done:
//!      reqs=0` to the wedged log: the wedged log is re-parsed
//!      live (zero `w17r` lines -- it parked at the w4 halt before
//!      that census point) and the post-fix log is shown to carry
//!      the line.
//!  F-W19PW-REV-3 (m) -- the headline `ignoring host bridge
//!      window` guest line IS on committed record (the review's
//!      prose scan missed `rev-w19-net-traffic/
//!      carrier-f4cf74778-netdiag.log`, landed by 90bc44a35; the
//!      defect pin's found_in_log leg was green at base). The doc
//!      cites the line at its committed path and keeps the w19p
//!      ring print marked uncommitted; the wedged-log e820
//!      Reserved span + io=0,0 corroboration is re-derived.
//!  F-W19PW-REV-4 (n) -- `emit_dsdt` now patches `_MAX` too
//!      (`CRS_MEM_WIN_MAX_OFF` = 141, value 0x3FFFFFFF): the
//!      emitted descriptor is self-consistent
//!      (`_MIN + _LEN - 1 == _MAX`) for every floor, re-derived by
//!      walking the AML template and driving `emit_dsdt` at three
//!      floors. The stale `matches the byte template's _MAX`
//!      comment is corrected.
//!  F-W19PW-REV-5 (n) -- the doc cites the committed count: the
//!      wedged log is re-counted live (`w16 inj v=0xe` x48, `w16
//!      inj` x56 of which 8 are the v=0x40 contract-probe defers
//!      the x8 was taken from, `w16 ref` x0) and the x8 literal is
//!      gone.
//!
//! Corr doc `docs/tracku/CORR_W19_PROBE_WEDGE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w19-probe-wedge.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::acpi;

    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w19_probe_wedge.rs";
    const R30_3: &str = "kernel/tests/r01a-host/src/r30_3.rs";
    const LOG_POSTFIX: &str = "kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log";
    const LOG_WEDGED: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W19_PROBE_WEDGE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w19-probe-wedge.cmd.txt";
    const REVIEW_DOC: &str = "docs/review/REVIEW-W19-PROBE-WEDGE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w19_probe_wedge.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W19_PROBE_WEDGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w19-probe-wedge.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w19_probe_wedge.rs";
    const MARK: &str = "corr (w19-probe-wedge";

    /// Strip whitespace for shape needles.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === F-W19PW-REV-1 (M): decode-semantics re-aim landed ===

    /// Drive the real emit path (`emit_all` -> `emit_dsdt`) at
    /// three floors and decode the last DWordMemory descriptor's
    /// fields: `_MIN` = the caller's arg, `_LEN` =
    /// `0x40000000 - arg`, `_MAX` = 0x3FFFFFFF emitted patched --
    /// `_MIN + _LEN - 1 == _MAX` every time. Byte-equality with
    /// `DSDT_AML` is proven unreachable for every floor (the
    /// template's stored `_LEN` 0xB0000000 is never
    /// `0x40000000 - floor`), and both re-aimed pin files are
    /// checked to have dropped the `,&acpi::DSDT_AML` assert
    /// argument.
    #[test]
    fn corr_rev1_decode_semantics_reaimed() {
        let mut image = [0u8; acpi::ACPI_IMAGE_LEN];
        for floor in [0x10_0000u64, 0x1000_0000, 0x4000_0000] {
            acpi::emit_all(&mut image, 0xF0000, &[0], floor).expect("emit");
            let body = &image[0x500 + 36..0x500 + 36 + acpi::DSDT_AML.len()];
            let min = u32::from_le_bytes([body[137], body[138], body[139], body[140]]);
            let max = u32::from_le_bytes([body[141], body[142], body[143], body[144]]);
            let len = u32::from_le_bytes([body[149], body[150], body[151], body[152]]);
            assert_eq!(min as u64, floor, "emitted _MIN is the emit arg");
            assert_eq!(max, 0x3FFF_FFFF, "emitted _MAX is the pinned ceiling");
            assert_eq!(
                min as u64 + len as u64 - 1,
                max as u64,
                "emitted descriptor self-consistent at floor {floor:#x}"
            );
            // The emitted body can never equal the union template.
            assert_ne!(
                body,
                &acpi::DSDT_AML[..],
                "floor {floor:#x} unexpectedly round-trips the template"
            );
        }
        // Both pin files re-aimed: the template-equality assert
        // argument is gone from both, the re-aim mark is present.
        for path in [LANE_PINS, R30_3] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains(",&acpi::DSDT_AML"),
                "{path} still asserts byte-equality against DSDT_AML"
            );
            assert!(
                src.contains("Re-aim(corr-w19-probe-wedge)"),
                "{path} lost the re-aim mark"
            );
        }
        // Impl sidecar + doc restated for union truth: the stale
        // "6/6 GREEN" claim is kept on record verbatim (the rev
        // file's green pin binds the string) and qualified, and
        // the doc's round-trip clause is replaced by the decode-
        // semantics binding.
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["CORRECTIVE NOTE (corr-w19-probe-wedge", "6/6 GREEN", "5/6"] {
            assert!(sidecar.contains(needle), "impl sidecar lost {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("round-trips byte-identical"),
            "doc still claims template round-trip is reachable"
        );
        assert!(
            doc.contains("decode semantics"),
            "doc missing the decode-semantics binding"
        );
    }

    // === F-W19PW-REV-2 (m): w17r attribution corrected ===

    /// Re-parse both committed logs live: the wedged log carries
    /// ZERO `w17r` census lines (it parked at the w4 halt before
    /// that census point) while the post-fix log carries `w17r
    /// done: reqs=0`. Then re-run the defect pin's own doc legs:
    /// neither attribution survives in the doc.
    #[test]
    fn corr_rev2_w17r_attribution_fixed() {
        let wedged = read_anchor(LOG_WEDGED);
        assert_eq!(
            count_lines(&wedged, "w17r"),
            0,
            "wedged log carries a w17r line -- the parked-halt shape moved"
        );
        let postfix = read_anchor(LOG_POSTFIX);
        assert!(
            postfix.contains("w17r done: reqs=0"),
            "post-fix log lost the w17r census line"
        );
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("wedgelogrecords`w17rdone:reqs=0`"),
            "doc still attributes reqs=0 to the wedged log"
        );
        let at = doc
            .find("(`kernel/logs/w19-net-traffic/`)")
            .expect("wedged-tip citation anchor");
        assert!(
            !doc[at..(at + 240).min(doc.len())].contains("reqs=0"),
            "doc still cites reqs=0 in the vs-the-wedged-tip comparison"
        );
        // The honest replacement is on record: the wedged log
        // carries zero w17r census lines of any kind.
        assert!(
            doc.contains("zero`w17r`censuslines"),
            "doc lost the zero-w17r restatement"
        );
    }

    // === F-W19PW-REV-3 (m): verbatim line on committed record ===

    /// Re-run the defect pin's own scan -- and find what the
    /// review's scan missed: `ignoring host bridge window` IS
    /// carried by a committed `.log` (the rev-w19-net-traffic
    /// lane's `carrier-f4cf74778-netdiag.log`, landed by
    /// 90bc44a35 long before this review's base). The doc's
    /// closure is therefore the citation leg: the verbatim line
    /// is named at its committed location while the lane's own
    /// w19p ring print is honestly marked uncommitted. The
    /// corroborating committed evidence is re-derived: the
    /// wedged log's e820 Reserved span (the very span quoted in
    /// the message) plus the io=0,0 wedge census shape.
    #[test]
    fn corr_rev3_claim_on_committed_record() {
        let mut carriers = Vec::new();
        let logs_dir = repo_root().join("kernel/logs");
        let mut stack = vec![logs_dir];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("read_dir") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().map(|e| e == "log").unwrap_or(false) {
                    let content = std::fs::read_to_string(&path).unwrap_or_default();
                    if content.contains("ignoring host bridge window") {
                        carriers.push(path);
                    }
                }
            }
        }
        assert!(
            !carriers.is_empty(),
            "no committed .log carries `ignoring host bridge window` -- \
             the committed-record citation is void"
        );
        let netdiag =
            repo_root().join("kernel/logs/rev-w19-net-traffic/carrier-f4cf74778-netdiag.log");
        assert!(
            carriers.contains(&netdiag),
            "the committed netdiag evidence lost the verbatim guest line"
        );
        let doc = read_anchor(LANE_DOC);
        // The doc names the committed record at its path.
        assert!(
            doc.contains("carrier-f4cf74778-netdiag.log"),
            "doc lost the committed-record citation"
        );
        assert!(
            doc.contains("on committed record"),
            "doc lost the committed-record claim"
        );
        // And stays honest about the lane's own print: the w19p
        // diag ring output was never committed (zero `w19p` hits
        // in committed .log).
        assert!(
            doc.contains("never committed"),
            "doc lost the w19p-uncommitted note"
        );
        // The corroboration stays committed: the e820 Reserved
        // span quoted in the message is byte-identical in the
        // wedged log, and the wedge census is the dropped-window
        // shape.
        let wedged = read_anchor(LOG_WEDGED);
        for needle in [
            "BIOS-e820: [mem 0x00000000000f0000-0x0000000000ed2fff]  device reserved",
            "w15net done: cfg=172,18 io=0,0",
        ] {
            assert!(wedged.contains(needle), "wedged log lost {needle}");
        }
    }

    // === F-W19PW-REV-4 (n): emitted _MAX self-consistent ===

    /// Re-derive the descriptor field offsets by walking the AML
    /// template (the review's own parse), prove `emit_dsdt`
    /// writes `CRS_MEM_WIN_MAX` at the `_MAX` offset, then drive
    /// `emit_dsdt` at three floors: `_MIN + _LEN - 1 == _MAX ==
    /// 0x3FFFFFFF` every time.
    #[test]
    fn corr_rev4_emitted_max_consistent() {
        let aml: &[u8] = &acpi::DSDT_AML;
        let mut desc_at = None;
        for i in 0..aml.len() - 26 {
            if aml[i] == 0x87 && u16::from_le_bytes([aml[i + 1], aml[i + 2]]) == 23 {
                desc_at = Some(i);
            }
        }
        let at = desc_at.expect("last DWordSpace descriptor");
        assert_eq!(at, 127, "descriptor anchor drifted");
        assert_eq!(at + 3 + 7, 137, "_MIN offset re-derived");
        assert_eq!(at + 3 + 11, 141, "_MAX offset re-derived");
        assert_eq!(at + 3 + 19, 149, "_LEN offset re-derived");
        let src = flat(&read_anchor(ACPI_RS));
        for needle in [
            "constCRS_MEM_WIN_MAX_OFF:usize=141;",
            "put_u32(body,CRS_MEM_WIN_MAX_OFF,CRS_MEM_WIN_MAXasu32);",
        ] {
            assert!(src.contains(needle), "acpi.rs lost {needle}");
        }
        let mut d = [0u8; acpi::DSDT_LEN];
        for floor in [0x10_0000u64, 0x1000_0000, 0x4000_0000] {
            acpi::emit_dsdt(&mut d, floor);
            let body = &d[36..36 + acpi::DSDT_AML.len()];
            let u32at = |o: usize| -> u64 {
                u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]) as u64
            };
            assert_eq!(u32at(137), floor, "emitted _MIN tracks the floor");
            assert_eq!(u32at(141), 0x3FFF_FFFF, "emitted _MAX patched");
            assert_eq!(
                u32at(137) + u32at(149) - 1,
                u32at(141),
                "floor {floor:#x}: _MIN+_LEN-1 must equal stored _MAX"
            );
        }
    }

    // === F-W19PW-REV-5 (n): committed inject count ===

    /// Re-count the wedged log live: `w16 inj v=0xe` x48 (56
    /// `w16 inj` lines total, of which 8 are the v=0x40
    /// contract-probe defers the x8 was taken from; `w16 ref`
    /// zero) -- and the doc carries the committed count, not the
    /// miscited one.
    #[test]
    fn corr_rev5_inj_count_recited() {
        let wedged = read_anchor(LOG_WEDGED);
        assert_eq!(count_lines(&wedged, "w16 inj v=0xe"), 48);
        assert_eq!(count_lines(&wedged, "w16 inject defer vec=0x40"), 8);
        assert_eq!(count_lines(&wedged, "w16 inj"), 56);
        assert_eq!(count_lines(&wedged, "w16 ref"), 0);
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("`w16injv=0xe`x8") && !doc.contains("v=0xe`x8"),
            "doc still cites the x8 miscite"
        );
        assert!(
            doc.contains("`w16injv=0xe`x48"),
            "doc does not carry the committed x48 count"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w19pw_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes exactly the
    /// five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_M_w19pw_rev1_template_equality_unreachable",
            "defect_m_w19pw_rev2_w17r_misattributed",
            "defect_m_w19pw_rev3_guest_line_uncommitted",
            "defect_n_w19pw_rev4_emitted_max_inconsistent",
            "defect_n_w19pw_rev5_inj_count_miscited",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W19PW-REV-{n}")),
                "finding F-W19PW-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + .gitignore negation all present; US-ASCII
    /// on this file, the corr doc, the corrected impl doc +
    /// sidecar, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w19-probe-wedge |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w19-probe-wedge |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w19_probe_wedge;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w19_probe_wedge;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w19_probe_wedge\""), "MODS admit");
        assert!(lib.contains("\"| corr-w19-probe-wedge |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W19PW-REV-{n}")),
                "corr doc missing F-W19PW-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w19-probe-wedge/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "impl doc US-ASCII");
        assert!(
            read_anchor(LANE_SIDECAR).is_ascii(),
            "impl sidecar US-ASCII"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // This pin file stays OUT of the central census table --
        // the review file's green users-count pins cannot be
        // re-aimed (zero review-file edits).
        let selfsrc = read_anchor(SELF_RS);
        // Token halves are concatenated so this file does not
        // itself carry a banned literal.
        for banned in [
            concat!("current", "_value"),
            concat!("expected", "_count"),
            concat!("expected", "_str_len"),
            concat!("SUCCESSORS", "_SIZES"),
        ] {
            assert!(
                !selfsrc.contains(banned),
                "corr pin must not carry census-table token {banned}"
            );
        }
    }
}
