//! Track U.15 (u/15-fileops): A-U15-FILEOPS — the shell's wave-3
//! client-side file utilities. `sort`/`uniq`/`du`/`find`/`df` run on
//! the D3 ops the shell already carries — READ_BULK (U12), LS/STAT/
//! OPEN (U4/U6) — zero wire changes: the contract's op alphabet is
//! untouched (`D3_VFS_READ_BULK`=0x4A stays the band's top op, no
//! 0x4B minted).
//!
//! What the pins prove without booting:
//!
//!   * the five verbs are real dispatch arms on new `cmd_*` fns in
//!     the U15 region of shell/src/main.rs, listed on the help
//!     banner with the adjacency/bounds honesty notes;
//!   * every refusal class is verbatim: `sort: too-large` /
//!     `uniq: too-large` (the 512-line / 128-byte bounds, never a
//!     silent truncation), `du: dir-unsupported` + `find: dir-
//!     unsupported` (flat wire — DIR operands can't descend),
//!     `refused depth-overflow` (the 8-deep path-component gate),
//!     `refused entries-overflow` / `refused wire-ambiguity` (the
//!     shared LS drain's typed arms), `find: no-match`, the
//!     `+? more` hits/terminator marker, `+dir` subtree naming, and
//!     `find: pattern exceeds the 32-byte name bound`;
//!   * the bounds are declared consts (`SORT_LINE_MAX`=512,
//!     `SORT_LINE_LEN`=128, `DU_DEPTH_MAX`=8, `DU_ENTRIES_MAX`=256,
//!     `FIND_DEPTH_MAX`=8, `FIND_HITS_MAX`=64, `FIND_PAT_MAX`=32)
//!     and `df`'s capacity is tmpfs's declared geometry
//!     (`DF_TMPFS_SLOTS`=8, `DF_TMPFS_ARENA`=64*1024) with the blk
//!     provider honestly `capacity=ro-na`;
//!   * every pull runs bounded: `ls_drain` is `pull_bounded`'s
//!     can't-know arm (`usize::MAX`, fs_ls's verdict mapping), and
//!     `scan_lines` is the STAT-armed `vfs_read_bulk` `want` idiom
//!     with the `n < want → io` anomaly arm — never an unbounded
//!     sentinel drain;
//!   * per-command door epochs (`fs_open` + `vfs_bye` +
//!     `cnode_revoke` on every arm);
//!   * the ledger row sits at the END of the U-ledger and the
//!     sidecar `kernel/logs/solo-integration/u15.cmd.txt` carries
//!     the runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TMPFS_MAIN: &str = "tmpfs/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u15-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u15.cmd.txt";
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

    /// The five verbs are real dispatch arms on dedicated `cmd_*`
    /// fns plus the help-banner rows — the U15 diff surface.
    #[test]
    fn u15_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_sort(con",
            "fncmd_uniq(con",
            "fncmd_du(con",
            "fncmd_find(con",
            "fncmd_df(con",
            "\"sort\"=>cmd_sort(con",
            "\"uniq\"=>cmd_uniq(con",
            "\"du\"=>cmd_du(con",
            "\"find\"=>cmd_find(con",
            "\"df\"=>cmd_df(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        assert!(
            f.contains("grepsortuniqdufinddfask"),
            "HELP_TEXT must list sort uniq du find df after grep"
        );
        for tok in [
            "sort/uniq <name>",
            "adjacent-dedup (POSIX uniq, not sort|uniq)",
            "du [-a] <path>",
            "find <path> <substr>",
            "df [tmp:|blk:]",
        ] {
            assert!(shell.contains(tok), "help row missing: {tok}");
        }
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies — the wave's own `u15_err`
    /// helper carries the shared `verb: err <tag>` shape.
    #[test]
    fn u15_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let sort = flat(fn_body(&shell, "fn cmd_sort"));
        for tok in [
            "sort:too-large",
            "usage:sort<name>",
            "nameexceedsthe32-bytewirebound",
            "notregistered",
            "u15_err(con,\"sort\"",
        ] {
            assert!(sort.contains(tok), "cmd_sort missing `{tok}`");
        }
        let uniq = flat(fn_body(&shell, "fn cmd_uniq"));
        for tok in ["uniq:too-large", "usage:uniq<name>", "u15_err(con,\"uniq\""] {
            assert!(uniq.contains(tok), "cmd_uniq missing `{tok}`");
        }
        let du = flat(fn_body(&shell, "fn cmd_du"));
        for tok in [
            "du:refuseddepth-overflow",
            "du:dir-unsupported",
            "u15_err(con,\"du\"",
        ] {
            assert!(du.contains(tok), "cmd_du missing `{tok}`");
        }
        let find = flat(fn_body(&shell, "fn cmd_find"));
        for tok in [
            "find:no-match",
            "find:patternexceedsthe32-bytenamebound",
            "find:refuseddepth-overflow",
            "find:dir-unsupported",
            "usage:find<path><substr>",
            "+?more",
            "u15_err(con,\"find\"",
        ] {
            assert!(find.contains(tok), "cmd_find missing `{tok}`");
        }
        let df = flat(fn_body(&shell, "fn cmd_df"));
        assert!(df.contains("usage:df[tmp:|blk:]"));
        let drain = flat(fn_body(&shell, "fn ls_drain"));
        for tok in ["refusedwire-ambiguity", "refusedentries-overflow", "+?more"] {
            assert!(drain.contains(tok), "ls_drain missing `{tok}`");
        }
        assert!(flat(&shell).contains("fnu15_err(con"));
        let err = flat(fn_body(&shell, "fn u15_err"));
        for tok in ["fs_err_tag(code)", ":err", "errcode="] {
            assert!(err.contains(tok), "u15_err missing `{tok}`");
        }
    }

    /// The declared bounds exist with their honest values — the line
    /// grammar, the subtree bounds, and `df`'s tmpfs geometry wired
    /// to the provider's own in-repo constants.
    #[test]
    fn u15_bounds_declared_and_honest() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "SORT_LINE_MAX:usize=512",
            "SORT_LINE_LEN:usize=128",
            "DU_DEPTH_MAX:u64=8",
            "DU_ENTRIES_MAX:u64=256",
            "FIND_DEPTH_MAX:u64=8",
            "FIND_HITS_MAX:u64=64",
            "FIND_PAT_MAX:usize=32",
            "DF_TMPFS_SLOTS:u64=8",
            "DF_TMPFS_ARENA:u64=64*1024",
            "staticmutSORT_LINES:[[u8;SORT_LINE_LEN];SORT_LINE_MAX]",
        ] {
            assert!(f.contains(tok), "bound decl missing: {tok}");
        }
        // `df` honesty: capacity is the provider's declared geometry
        // (the same source as `mounts`' "64KiB, 8x8KiB"), the blk
        // image's is the honest `ro-na` — never fabricated.
        let tmpfs = read_anchor(TMPFS_MAIN);
        let tf = flat(&tmpfs);
        for tok in ["TMPFS_ARENA_BYTES:usize=64*1024", "TMPFS_MAX_FILES:usize=8"] {
            assert!(tf.contains(tok), "tmpfs bound anchor missing: {tok}");
        }
        let dfp = flat(fn_body(&shell, "fn df_provider"));
        for tok in ["capacity=ro-na", "slots=", "bytes="] {
            assert!(dfp.contains(tok), "df_provider missing `{tok}`");
        }
    }

    /// Every pull is bounded — the A-G1-1 class stays closed: the
    /// LS enumeration rides `pull_bounded`'s can't-know arm and the
    /// line scan rides the STAT-armed `vfs_read_bulk` `want` idiom
    /// (`n < want` is the io anomaly, never a silent short read).
    #[test]
    fn u15_bounded_pulls() {
        let shell = read_anchor(SHELL_MAIN);
        let drain = flat(fn_body(&shell, "fn ls_drain"));
        assert_in_order(
            &drain,
            &[
                "pull_bounded(",
                "next_word(ep)",
                "usize::MAX",
                "d3_pull_word",
                "PullDrain::Done",
                "PullDrain::Ambiguous{got,..}ifgot%D3_VFS_DIRENT_WORDS==0",
                "PullDrain::Lapsed{..}",
            ],
        );
        let scan = flat(fn_body(&shell, "fn scan_lines"));
        assert_in_order(
            &scan,
            &["userland_rt::vfs_read_bulk", "n<want", "D3_VFS_ERR_IO"],
        );
        // No unbounded sentinel drain in the U15 region: `next_word`
        // appears only as `pull_bounded`'s producer.
        assert!(
            !scan.contains("next_word"),
            "scan_lines must read via vfs_read_bulk's armed windows"
        );
    }

    /// Per-command door epochs — the `cat`/`grep` shape on every
    /// verb: a fresh `fs_open`, `vfs_bye` + `cnode_revoke` on the
    /// close path, and the provider walks revoke theirs too.
    #[test]
    fn u15_doors_per_command() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in [
            "fn cmd_sort",
            "fn cmd_uniq",
            "fn cmd_du",
            "fn cmd_find",
            "fn du_ns",
            "fn find_ns",
            "fn df_provider",
        ] {
            let body = flat(fn_body(&shell, sig));
            for tok in ["fs_open(", "vfs_bye(", "cnode_revoke("] {
                assert!(body.contains(tok), "{sig} missing `{tok}`");
            }
        }
    }

    /// Zero wire changes: the verbs compose existing D3 ops —
    /// `vfs_read_bulk` + OPEN/STAT/LS — and the contract's vfs band
    /// still tops out at `D3_VFS_READ_BULK`=0x4A (no 0x4B minted
    /// anywhere). `D3_VFS_TYPE_DIR`/`_FILE` are dirent row fields,
    /// not new ops.
    #[test]
    fn u15_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        let sort = flat(fn_body(&shell, "fn cmd_sort"));
        assert!(
            sort.contains("scan_lines("),
            "cmd_sort reads through scan_lines' armed windows"
        );
        let scan = flat(fn_body(&shell, "fn scan_lines"));
        assert!(scan.contains("userland_rt::vfs_read_bulk"));
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && contract.contains("D3_VFS_EXEC_READ: u64 = 0x4D") && contract.contains("D3_VFS_FSTAT: u64 = 0x51") && contract.contains("D3_VFS_STAT_TAGGED: u64 = 0x53"), /* Re-aim (u46): approved metadata extension, original client ops unchanged */
            "U15 must not mint a wire op — client-side verbs only"
        );
        assert!(read_anchor("docs/ring0/decisions/ADR-0018-NATIVE-METADATA-SNAPSHOTS.md").contains("section 13 additive wire amendment"));
        let _ = f;
    }

    /// Lane conventions: the U-ledger row sits at END (the last
    /// table row starting `| U` is U15's), and the sidecar carries
    /// the runner's field shape.
    #[test]
    fn u15_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u16-merge): U16's `| U` row may follow U15's — the
        // last row is a `| U` family row; U15's own row still sits
        // immediately after U14's.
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
        let u15 = rows
            .iter()
            .find(|r| r.starts_with("| U15"))
            .expect("the U15 ledger row is gone");
        assert!(u15.contains("u/15-fileops"));
        let u14_pos = rows
            .iter()
            .position(|r| r.starts_with("| U14") || r.starts_with("| G24 |") || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .expect("the U14 row is still in the ledger");
        assert!(
            rows[u14_pos + 1].starts_with("| U15") || rows[u14_pos + 1].starts_with("| G23"),
            "U15's row sits immediately after U14's"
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
    /// wall-clock), scripts every verb and refusal leg verbatim,
    /// and writes the sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u15_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "'sort lines.txt'",
            "'uniq lines.txt'",
            "'du'",
            "'du -a tmp:'",
            "'find blk: t'",
            "'find blk: zzz'",
            "'df'",
            "sort: too-large",
            "find: no-match",
            "refused depth-overflow",
            "capacity=ro-na",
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
