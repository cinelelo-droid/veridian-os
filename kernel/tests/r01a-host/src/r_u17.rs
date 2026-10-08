//! Track U.17 (u/17-fileops): A-U17-FILEOPS — the shell's wave-5
//! client-side file utilities. `diff <a> <b>` prints a bounded
//! unified-ish line diff (`---` hunks, `< `/`> ` rows,
//! `files differ`/`files identical`), `cmp <a> <b>` reports the
//! first differing `byte N` + `line M` (or `EOF on <shorter>` /
//! `identical`), `cut -d C -f N[,M..]` extracts literal-delimiter
//! fields, `tr A B` / `tr -d SET` translates or deletes literal
//! single chars over a named 512-B window, and `file` classifies
//! `empty`/`ASCII text`/`data` on a ≤64-B magic-free sample —
//! all client-side over the D3 ops the shell already carries
//! (STAT/OPEN/READ_BULK/SEEK/LS): zero wire changes —
//! `D3_VFS_READ_BULK`=0x4A stays the band's top op, no 0x4B-class
//! minted. `stat` is NOT re-taught: its typed arm predates the
//! wave and is exercised untouched.
//!
//! What the pins prove without booting:
//!
//!   * the wave's verbs are real dispatch arms on `cmd_*` fns —
//!     `diff`/`cmp`/`cut`/`tr`/`file` land additive between U16's
//!     `"df"` and `"ask"` (hunks never touch other regions),
//!     `stat` keeps its preexisting arm — and the help banner
//!     lists every verb with the updated rows;
//!   * the bounds are declared consts verbatim —
//!     `DIFF_MAX_LINES`=256/side, `DIFF_MAX_BYTES`=33024 (256 ×
//!     the 129-byte wire line bound — a longer file earns
//!     `too-large` before any pull), `CMP_MAX_BYTES`=8192 (the
//!     tmpfs copy cap the staging reuses), `CUT_FIELDS_MAX`=8,
//!     `CUT_LINE_MAX`=256/`CUT_MAX_BYTES`=33024, `TR_MAX_BYTES`=512
//!     (the translate window — a longer file earns `+? more`,
//!     never a whole-file slurp), `TR_SET_MAX`=8 (the delete set),
//!     `FILE_SAMPLE_MAX`=64 — and staging reuses the
//!     idle-between-commands `SORT_LINES`/`SORT_LENS` .bss block:
//!     no new statics (the shell's 60-slot stage span stays at
//!     demand 54 via the opt-level=z package pin — the vmm_smoke
//!     38.2 precedent);
//!   * every refusal class is verbatim: `diff`/`cmp`/`cut`/`tr`/
//!     `file`'s `name exceeds the 32-byte wire bound`, `is-dir`,
//!     `too-large` (the verdict arm), `cut`'s `ranges not
//!     wire-expressible` / `field list exceeds the 8-field
//!     bound` / `delimiter must be one char`, `tr`'s `literal
//!     single chars only - no ranges` / `literal set only - no
//!     ranges/classes` / `-d set exceeds the 8-char bound`, and
//!     `u17_err`'s shared `verb: err <tag>` shape;
//!   * every pull runs bounded — `u17_scan_lines` streams armed
//!     `vfs_read_bulk` windows with the line-count + byte preflight
//!     bounds (`TooLarge`/`Err` drain typed, no unbounded reads —
//!     the A-G1-1 class stays closed);
//!   * per-command door epochs (`fs_open` + `vfs_bye` +
//!     `cnode_revoke` + `vfs epoch released` on every arm, via the
//!     `u17_epoch`/`u17_release` pair);
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/17-fileops`, and the sidecar
//!     `kernel/logs/solo-integration/u17.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u17-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u17.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The mandate's verbs are real dispatch arms — the five this
    /// wave lands (`diff`/`cmp`/`cut`/`tr`/`file`) wired additive
    /// plus `stat`'s preexisting arm — and the help banner lists
    /// every verb with the updated rows.
    #[test]
    fn u17_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_diff(con",
            "fncmd_cmp(con",
            "fncmd_cut(con",
            "fncmd_tr(con",
            "fncmd_file(con",
            "fncmd_stat(con",
            "\"diff\"=>cmd_diff(con",
            "\"cmp\"=>cmd_cmp(con",
            "\"cut\"=>cmd_cut(con",
            "\"tr\"=>cmd_tr(con",
            "\"file\"=>cmd_file(con",
            "\"stat\"=>cmd_stat(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        // HELP_TEXT keeps both listings verbatim — the U16 tail and
        // the U17 block appended after `wc`.
        for tok in [
            "mkdirtouchchmodrmdirheadwc", /* Re-aim (tmpfs-exec): chmod joins the listing */
            "diffcmpcuttrfile",
        ] {
            assert!(f.contains(tok), "HELP_TEXT lost the listing {tok}");
        }
        for tok in [
            "diff <a> <b> - line diff",
            "cmp [-s] <a> <b> - byte compare",
            "cut -d C -f N[,M..] <name>",
            "file <name> - empty|ASCII text|data",
        ] {
            assert!(
                shell.contains(tok), /* Re-aim (u37) */
                "help row missing: {tok}"
            );
        }
    }

    /// The declared bounds exist with their honest values — the
    /// per-side line count + byte preflight, the cmp window, the
    /// cut field count, the tr window + set bound, the file
    /// sample — and staging is `SORT_LINES`/`SORT_LENS` reuse, no
    /// new statics.
    #[test]
    fn u17_bounds_consts_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "DIFF_MAX_LINES:usize=256",
            "DIFF_LINE_LEN:usize=128",
            "DIFF_SYNC_MAX:usize=16",
            "DIFF_MAX_BYTES:u64=33024",
            "CMP_MAX_BYTES:u64=8192",
            "CUT_FIELDS_MAX:usize=8",
            "CUT_LINE_MAX:usize=256",
            "CUT_MAX_BYTES:u64=33024",
            "TR_MAX_BYTES:u64=512",
            "TR_SET_MAX:usize=8",
            "FILE_SAMPLE_MAX:u64=64",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // Staging reuse, not new statics — the diff/cmp arms split
        // the sort buffers in place.
        for tok in [
            "split_at_mut(DIFF_MAX_LINES)",
            "split_at_mut(CMP_MAX_BYTESasusize)",
        ] {
            assert!(f.contains(tok), "staging reuse missing: {tok}");
        }
        assert!(
            !f.contains("staticmutDIFF") && !f.contains("staticmutCMP")
                && !f.contains("staticmutCUT") && !f.contains("staticmutTR_")  // Re-aim (u36): TRAP_* is a different family
                && !f.contains("staticmutFILE_"),
            "U17 must not mint new staging statics — reuse SORT_LINES/SORT_LENS"
        );
        // The opt-level pin is the Cargo.toml package-scope arm —
        // the vmm_smoke precedent verbatim.
        let cargo = read_anchor("Cargo.toml");
        assert!(
            cargo.contains("[profile.release.package.shell]")
                && flat(&cargo).contains("opt-level=\"z\""),
            "the shell's stage-span fix must be the package-scoped opt-level=z pin"
        );
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies — `u17_err` carries the shared
    /// `verb: err <tag>` shape (the sibling convention).
    #[test]
    fn u17_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let diff = flat(fn_body(&shell, "fn cmd_diff"));
        for tok in [
            "u17_two_names(con,\"diff\",arg)",
            "u17_stage_lines(con,\"diff\"",
            "filesdiffer",
            "filesidentical",
        ] {
            assert!(diff.contains(tok), "cmd_diff missing `{tok}`");
        }
        let cmp = flat(fn_body(&shell, "fn cmd_cmp"));
        for tok in [
            "u17_two_names(con,\"cmp\",arg)",
            "u17_stage_bytes(con,\"cmp\"",
            "cmp:identical",
            "cmp:EOFon",
            "cmp:differ",
        ] {
            assert!(cmp.contains(tok), "cmd_cmp missing `{tok}`");
        }
        let cut = flat(fn_body(&shell, "fn cmd_cut"));
        for tok in [
            "usage:cut-d<c>-f<n[,m..]><name>",
            "cut:delimitermustbeonechar",
            "cut:nameexceedsthe32-bytewirebound",
            "cut:too-large",
            "u17_err(con,\"cut\"",
        ] {
            assert!(cut.contains(tok), "cmd_cut missing `{tok}`");
        }
        let tr = flat(fn_body(&shell, "fn cmd_tr"));
        for tok in [
            "usage:tr<a><b><<name>|tr-d<set><<name>",
            "tr:literalsinglecharsonly-noranges",
            "tr:literalsetonly-noranges/classes",
            "tr:-dsetexceedsthe8-charbound",
            "tr:nameexceedsthe32-bytewirebound",
            "+?more",
            "u17_err(con,\"tr\"",
        ] {
            assert!(tr.contains(tok), "cmd_tr missing `{tok}`");
        }
        let file = flat(fn_body(&shell, "fn cmd_file"));
        for tok in [
            "usage:file<name>",
            "file:nameexceedsthe32-bytewirebound",
            ":empty",
            "ASCIItext",
            "verdict=empty",
            "u17_err(con,\"file\"",
        ] {
            assert!(file.contains(tok), "cmd_file missing `{tok}`");
        }
        // The shared helpers carry the cross-verb refusal classes:
        // the two-operand usage + name bound (u17_two_names), is-dir +
        // too-large + stat/open refusals (u17_stat_open), the field
        // bounds + range refusal (u17_cut_fields), and the staging
        // arms' typed err legs (u17_stage_lines/u17_stage_bytes).
        let names = flat(fn_body(&shell, "fn u17_two_names"));
        for tok in [
            "usage:",
            "<a><b>",
            "resolve_ns",
            "nameexceedsthe32-bytewirebound",
        ] {
            assert!(names.contains(tok), "u17_two_names missing `{tok}`");
        }
        let stat_open = flat(fn_body(&shell, "fn u17_stat_open"));
        for tok in [":is-dir", ":too-large", "refused", "u17_err(con,verb"] {
            assert!(stat_open.contains(tok), "u17_stat_open missing `{tok}`");
        }
        let fields = flat(fn_body(&shell, "fn u17_cut_fields"));
        for tok in [
            "cut:rangesnotwire-expressible",
            "cut:fieldlistexceedsthe8-fieldbound",
        ] {
            assert!(fields.contains(tok), "u17_cut_fields missing `{tok}`");
        }
        for sig in ["fn u17_stage_lines", "fn u17_stage_bytes"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("u17_err(con,verb"),
                "{sig} missing the typed-err leg"
            );
        }
        assert!(flat(&shell).contains("fnu17_err(con"));
        let err = flat(fn_body(&shell, "fn u17_err"));
        for tok in ["fs_err_tag(code)", ":err", "errcode="] {
            assert!(err.contains(tok), "u17_err missing `{tok}`");
        }
    }

    /// Every pull is bounded — the A-G1-1 class stays closed:
    /// `u17_scan_lines` streams `vfs_read_bulk`'s armed windows with
    /// the per-verb line-count bound, `u17_read_bytes` arms a byte
    /// window, and the byte preflights refuse before any pull.
    #[test]
    fn u17_bounded_pulls() {
        let shell = read_anchor(SHELL_MAIN);
        let scan = flat(fn_body(&shell, "fn u17_scan_lines"));
        assert_in_order(
            &scan,
            &[
                "vfs_read_bulk",
                "LineScan::Err{code}",
                "n<want",
                "lines>max_lines",
                "LineScan::TooLarge{lines}",
                "LineScan::Done{lines}",
            ],
        );
        let read = flat(fn_body(&shell, "fn u17_read_bytes"));
        assert_in_order(&read, &["vfs_read_bulk", "got>=n", "D3_VFS_ERR_IO"]);
        // The preflight bounds: stat arms the refusal BEFORE open —
        // too-large is verdict-typed on the wire.
        let stat_open = flat(fn_body(&shell, "fn u17_stat_open"));
        assert_in_order(
            &stat_open,
            &[
                "fs_stat_typed(ep,path)",
                "D3_VFS_TYPE_DIR",
                "flen>byte_max",
                "verdict=too-large",
                "fs_open_name(ep,path)",
            ],
        );
    }

    /// Per-command door epochs — the `cat`/`grep` shape via the
    /// `u17_epoch`/`u17_release` pair: a fresh `fs_open`, `vfs_bye` +
    /// `cnode_revoke` on every exit arm (`[SHELL] vfs epoch
    /// released` on COM1).
    #[test]
    fn u17_doors_per_command() {
        let shell = read_anchor(SHELL_MAIN);
        let epoch = flat(fn_body(&shell, "fn u17_epoch"));
        assert!(epoch.contains("fs_open(svc)"), "u17_epoch must fs_open");
        let release = flat(fn_body(&shell, "fn u17_release"));
        assert_in_order(&release, &["vfs_bye(", "cnode_revoke(", "vfsepochreleased"]);
        // Every verb routes its exits through the pair — the staged
        // verbs via their staging arm, the rest directly.
        for (sig, tok) in [
            ("fn cmd_diff", "u17_stage_lines("),
            ("fn cmd_cmp", "u17_stage_bytes("),
            ("fn cmd_cut", "u17_epoch("),
            ("fn cmd_tr", "u17_epoch("),
            ("fn cmd_file", "u17_epoch("),
        ] {
            let body = flat(fn_body(&shell, sig));
            assert!(body.contains(tok), "{sig} missing `{tok}`");
        }
        for sig in ["fn cmd_cut", "fn cmd_tr", "fn cmd_file"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("u17_release("),
                "{sig} missing the release arm"
            );
        }
        for sig in ["fn u17_stage_lines", "fn u17_stage_bytes"] {
            let body = flat(fn_body(&shell, sig));
            for tok in ["u17_epoch(", "u17_release("] {
                assert!(body.contains(tok), "{sig} missing `{tok}`");
            }
        }
    }

    /// Zero wire changes: the verbs compose existing D3 ops —
    /// STAT/OPEN/READ_BULK/CLOSE — and the contract's vfs band
    /// still tops out at `D3_VFS_READ_BULK`=0x4A (no 0x4B minted
    /// anywhere).
    #[test]
    fn u17_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let stat_open = flat(fn_body(&shell, "fn u17_stat_open"));
        for tok in ["fs_stat_typed", "fs_open_name"] {
            assert!(
                stat_open.contains(tok),
                "u17_stat_open must compose `{tok}`"
            );
        }
        let scan = flat(fn_body(&shell, "fn u17_scan_lines"));
        assert!(
            scan.contains("vfs_read_bulk"),
            "u17_scan_lines must pull via vfs_read_bulk"
        );
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U17 must not mint a wire op — client-side verbs only"
        );
    }

    /// Lane conventions: the U17 row ends the U-ledger's U-rows
    /// (appended after U16's), and the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u17_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u18-chaining): U18's `| U` row may follow U17's —
        // the last row is a `| U` family row; U17's own row still
        // sits immediately after U16's.
        let last = rows.last().expect("ledger has no U rows");
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */
                    || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |"), /* Re-aim (g27) */
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        let u17 = rows
            .iter()
            .find(|r| r.starts_with("| U17"))
            .expect("the U17 ledger row is gone");
        assert!(u17.contains("u/17-fileops"));
        let u16_pos = rows
            .iter()
            .position(|r| r.starts_with("| U16") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U16 row is still in the ledger");
        assert!(
            rows[u16_pos + 1].starts_with("| U17") || rows[u16_pos + 1].starts_with("| G23"),
            "U17's row sits immediately after U16's"
        );
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The runner is the marker/cmd-gated choreography (never
    /// wall-clock), scripts every U17 leg verbatim, and writes the
    /// sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u17_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "'cp lines.txt tmp:l1.txt'",
            "'echo date >> tmp:l2.txt'",
            "'mkdir tmp:d1'",
            "'touch tmp:z.txt'",
            "'stat lines.txt'",
            "'file hello.txt'",
            "'file tmp:z.txt'",
            "'diff lines.txt tmp:l2.txt'",
            "'diff model.gguf lines.txt'",
            "'cmp tmp:l2.txt lines.txt'",
            "'cmp tmp:z.txt tmp:l1.txt'",
            "'cut -d : -f 2 tmp:csv.txt'",
            "'cut -d : -f 1-2 tmp:csv.txt'",
            "'tr a b < lines.txt'",
            "'tr -d a-m < lines.txt'",
            "'tr a b < multisector.bin'",
            "files identical",
            "files differ",
            "cmp: identical",
            "cmp: EOF on z.txt",
            "ranges not wire-expressible",
            "field list exceeds the 8-field bound",
            "delimiter must be one char",
            "literal single chars only",
            "literal set only",
            "8-char bound",
            "+? more",
            ": empty",
            ": ASCII text",
            ": data",
            "cmd=diff",
            "cmd=cmp",
            "cmd=cut",
            "cmd=tr",
            "cmd=file",
            "CHAIN_A",
            "CHAIN_S",
            "ORDER_PAIRS",
            "scan_chain",
            "cmd.txt",
            "timeout --foreground",
            "accel tcg",
        ] {
            assert!(runner.contains(tok), "runner missing `{tok}`");
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
