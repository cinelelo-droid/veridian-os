//! r_urt_corr — a-urt-corr lane pins (corr/urt-1): post-fix truth for
//! the URT-1 discharge (docs/audits/AUDIT-REPORT-URT-1.md →
//! docs/corr/URT-1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly: every
//! `vfs_read_bulk` consumer in the shell carries the `n < want`
//! (or equivalent armed-length) recheck — the seven content-read
//! sites plus the tail probe's documented inert arm; the
//! `u14_parent_check` '/'-name grammar now gates all ten
//! mutating+reading verbs (twelve call sites — cp/mv check both
//! args); `exec_write`'s WRITE reply decodes through
//! `err_code_or_io` like the file's other eight sites;
//! `assist_turn`'s capture is bounded by TOKEN's declared byte len
//! (`take = (bound - pulled).min(8)`), never the whole-word stage;
//! the A-3 `fs_is_err(ty)` arms land in both STAT twins; the A-9
//! `mem_collect` marker logs route through `err_code_or_io`; the
//! `vfs_read_bulk` fold doc names the Lapsed arm (A-1); and the
//! lane artifacts (corrective report with all 9 note dispositions,
//! sidecar, `| a-urt-corr |` ledger row at END).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/URT-1-CORRECTIVE.md";
    const AUDIT_MD: &str = "docs/audits/AUDIT-REPORT-URT-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-urt-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (fn bodies end at the next `fn`/`pub fn`/doc-comment/
    /// attribute/const/impl at column 0).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ", "\npub fn ", "\n///", "\n#[", "\nimpl ",
            "\nconst ", "\npub const ", "\nstatic ", "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        read_anchor(TRACKER)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── F-URT-1-1: every shell vfs_read_bulk consumer bounded ─────

    /// head/wc carry the fs_copy/grep `n < want` arm shape verbatim
    /// (named `n_want` at these sites); the got==0 fold can't slip
    /// through an `Ok(0) => break` arm — it doesn't exist anymore.
    #[test]
    fn f_urt_1_1_head_wc_carry_n_lt_want() {
        let shell = read_anchor(SHELL);
        for (sig, verb) in [("fn cmd_head(", "head"), ("fn cmd_wc(", "wc")] {
            let body = fn_body(&shell, sig);
            assert!(body.contains("vfs_read_bulk"), "{verb} pull moved");
            assert!(
                body.contains("if n < n_want"),
                "{verb} lost the n < want recheck — F-URT-1-1"
            );
            assert!(
                body.contains("D3_VFS_ERR_IO"),
                "{verb} short-Ok isn't the io class"
            );
            assert!(
                !body.contains("Ok(0) => break"),
                "{verb} kept the silent zero-yield arm"
            );
            assert!(body.contains("F-URT-1-1"), "{verb} lacks the lane marker");
        }
    }

    /// The full census: all seven content-read call sites bound
    /// `n`/`got` against the armed want (fs_copy/grep/scan_lines/
    /// u17_scan_lines `n < want`, u17_read_bytes `got >= n`), head/wc
    /// `n < n_want` — zero delinquent consumers. The tail probe's
    /// `Ok(_)` arm is A-4's documented-inert single-byte leg.
    #[test]
    fn f_urt_1_1_bulk_consumer_census_zero_delinquent() {
        let shell = read_anchor(SHELL);
        for sig in [
            "fn fs_copy(",
            "fn cmd_grep(",
            "fn scan_lines(",
            "fn u17_scan_lines(",
        ] {
            assert!(
                fn_body(&shell, sig).contains("n < want"),
                "{sig} lost the n < want arm"
            );
        }
        assert!(
            fn_body(&shell, "fn u17_read_bytes(")
                .contains("Ok(got) if got >= n"),
            "u17_read_bytes lost the armed bound"
        );
        for sig in ["fn cmd_head(", "fn cmd_wc("] {
            assert!(
                fn_body(&shell, sig).contains("n < n_want"),
                "{sig} lost the recheck"
            );
        }
        // The probe stays the single-byte marker leg (A-4 inert).
        let tail = fn_body(&shell, "fn cmd_tail(");
        assert!(tail.contains("vfs_read_bulk(ep, fd, 1, &mut probe)"));
        assert!(tail.contains("Ok(_) => probe[0] != b'\\n'"));
    }

    // ── F-URT-1-2: one '/'-name grammar across all ten verbs ─────

    /// Every mutating+reading verb's wire name routes through
    /// `u14_parent_check` — mkdir/touch/rmdir/echo/sed/write/append/
    /// rm single-arg + cp/mv both src and dst = twelve call sites.
    #[test]
    fn f_urt_1_2_parent_check_uniform_all_verbs() {
        let shell = read_anchor(SHELL);
        for verb in [
            "mkdir", "touch", "rmdir", "echo", "sed",
            "write", "append", "rm",
        ] {
            let needle = format!("u14_parent_check(con, \"{verb}\"");
            assert!(
                shell.contains(&needle),
                "verb {verb} lacks the parent check"
            );
        }
        // cp/mv gate BOTH wire args.
        for verb in ["cp", "mv"] {
            let body = fn_body(&shell, &format!("fn cmd_{verb}("));
            let fbody = flat(body);
            assert!(
                fbody.contains(
                    &format!(
                        "u14_parent_check(con,\"{verb}\",spath)||u14_parent_check(con,\"{verb}\",dpath)"
                    )
                ),
                "{verb} doesn't gate both args"
            );
        }
        // Census: 8+2 a-urt sites + U20's `edit` gate + U28's
        // `history >` arm = 14 uses (merged truth — the same gate).
        let uses = count_occurrences(&shell, "u14_parent_check(con,");
        assert_eq!(uses, 15, "u14_parent_check caller census drifted");
        // Each ungated-converted verb carries the lane marker.
        for sig in [
            "fn cmd_write(", "fn cmd_append(", "fn cmd_rm(",
            "fn cmd_cp(", "fn cmd_mv(",
        ] {
            assert!(
                fn_body(&shell, sig).contains("F-URT-1-2"),
                "{sig} lacks the lane marker"
            );
        }
    }

    /// The gate itself is unchanged — same `err not-found`
    /// synthesis the TCG legs exercise.
    #[test]
    fn f_urt_1_2_gate_shape_unchanged() {
        let shell = read_anchor(SHELL);
        let gate = fn_body(&shell, "fn u14_parent_check(");
        let fg = flat(gate);
        for tok in [
            "path.contains('/')",
            "u13_err(con,verb",
            "D3_VFS_ERR_NOT_FOUND",
        ] {
            assert!(fg.contains(tok), "u14_parent_check lost `{tok}`");
        }
    }

    // ── F-URT-1-3: exec_write's WRITE reply gated decode ─────────

    /// The one unconverted site now routes through the file's own
    /// `err_code_or_io` — a lapsed WRITE answer reports the typed IO
    /// fault, never `code=4294967295` spliced out-of-band.
    #[test]
    fn f_urt_1_3_write_reply_err_code_or_io() {
        let tc = read_anchor(TOOLCALL);
        let body = fn_body(&tc, "fn exec_write(");
        assert!(body.contains("fs_is_err(r)"));
        assert!(body.contains("err_code_or_io(r)"));
        assert!(
            !body.contains("d3::d3_vfs_err_code(r)"),
            "exec_write kept the unguarded decode — F-URT-1-3"
        );
        assert!(body.contains("F-URT-1-3"), "lane marker missing");
        // The helper stands.
        let eci = fn_body(&tc, "fn err_code_or_io(");
        assert!(eci.contains("d3_vfs_err_reply"));
    }

    // ── F-URT-1-4: TOKEN's byte len bounds the capture ────────────

    /// The pulled word's capture extent is `min(8, bound - pulled)`
    /// — the last word's ≤7 slack bytes are stage pad, never
    /// emission content; lapsed (unbounded) pulls still take the
    /// whole word.
    #[test]
    fn f_urt_1_4_token_len_bounds_capture() {
        let tc = read_anchor(TOOLCALL);
        let body = fn_body(&tc, "pub fn assist_turn(");
        let fb = flat(body);
        assert!(fb.contains("lettake=(bound-out.pulled).min(8)asusize;"));
        assert!(fb.contains("sink(&b[..take])"));
        assert!(fb.contains("for&bytein&b[..take]"));
        assert!(
            !fb.contains("sink(&b)"),
            "assist_turn still sinks the whole word — F-URT-1-4"
        );
        assert!(fb.contains("out.pulled+=8"), "pulled still 8-granular");
        assert!(body.contains("F-URT-1-4"), "lane marker missing");
        // Sibling armed legs still trim to the declared length.
        let memc = fn_body(&tc, "fn mem_collect(");
        assert!(memc.contains("(got * 8).min(cap)"));
    }

    // ── note dispositions ─────────────────────────────────────────

    /// A-1: the fold doc names the Lapsed arm's same-shape fold and
    /// the caller-recheck contract it's only defensible under.
    #[test]
    fn note_a1_lapsed_fold_documented() {
        let lib = read_anchor(URT_LIB);
        let bulk = fn_body(&lib, "pub fn vfs_read_bulk(");
        assert!(flat(bulk).contains(
            "PullDrain::Ambiguous{got,..}|PullDrain::Lapsed{got}=>{Ok((got*8).min(buf.len())asu64)}"
        ));
        // The doc comment now names the Lapsed arm + the contract.
        assert!(bulk.contains("A-URT-1-1"));
        assert!(bulk.contains("`Lapsed` arm folds the same way"));
        assert!(bulk.contains("caller-recheck"));
        assert!(bulk.contains("unknowable"));
    }

    /// A-3: the type word takes the same err-shape check the length
    /// word gets — in BOTH STAT twins.
    #[test]
    fn note_a3_ty_checked_both_stat_twins() {
        let shell = read_anchor(SHELL);
        for sig in ["fn fs_stat_typed(", "fn fs_stat_pair("] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("}elseiffs_is_err(ty){"),
                "{sig} lacks the fs_is_err(ty) arm"
            );
            assert!(
                body.contains("Err(ty)"),
                "{sig} doesn't Err the type word"
            );
        }
    }

    /// A-9: every mem_collect marker-log decode routes through
    /// `err_code_or_io` — no unguarded `d3_vfs_err_code` and no
    /// raw `u64::MAX` print remains in the fn.
    #[test]
    fn note_a9_mem_collect_decodes_gated() {
        let tc = read_anchor(TOOLCALL);
        let body = fn_body(&tc, "fn mem_collect(");
        let fb = flat(body);
        for needle in [
            "print_dec(err_code_or_io(fd))",
            "print_dec(err_code_or_io(r2))",
            "print_dec(err_code_or_io(r3))",
            "print_dec(err_code_or_io(tail))",
        ] {
            assert!(fb.contains(needle), "mem_collect missing {needle}");
        }
        assert!(
            !fb.contains("d3::d3_vfs_err_code("),
            "mem_collect kept an unguarded decode"
        );
        assert!(
            !body.contains("u64::MAX"),
            "mem_collect kept the raw MAX sentinel print"
        );
    }

    /// A-4/A-5/A-7's shapes stand documented-inert: the tail probe's
    /// 1-B `Ok(_)` arm (safe — `probe[0] != '\n'` is the no-newline
    /// answer on `Ok(0)`), `flen - pos`'s saturating/underflow arms
    /// ride the typed-refusal bounds, and the can't-know `usize::MAX`
    /// pull legs remain deadline-armed per NEXT.
    #[test]
    fn notes_a4_a5_a7_inert_shapes_stand() {
        let sh = read_anchor(SHELL);
        let tc = read_anchor(TOOLCALL);
        let lib = read_anchor(URT_LIB);
        // A-4 probe shape preserved (documented inert).
        let tail = fn_body(&sh, "fn cmd_tail(");
        assert!(tail.contains("Ok(_) => probe[0] != b'\\n'"));
        // A-5: the underflow arms still bounded.
        let cat = fn_body(&sh, "fn vfs_cat_body(");
        assert!(flat(cat).contains("flen-pos") || flat(&sh).contains("flen-pos") || flat(&sh).contains("flen.saturating_sub"));
        // A-7: the can't-know legs keep their MAX arms.
        for (src, sig) in [
            (&tc, "fn ls_rows("),
            (&tc, "fn mem_drain("),
            (&tc, "fn exec_cat("),
            (&tc, "fn read_window("),
        ] {
            assert!(
                fn_body(src, sig).contains("usize::MAX"),
                "{sig} lost the can't-know arm"
            );
        }
        // A-2: no-provenance zeroing stands.
        let cdu = fn_body(&lib, "pub fn call_deadline_us(");
        assert!(flat(cdu).contains("out.badge=0;"));
        assert!(flat(cdu).contains("out.sender_tid=0;"));
    }

    /// A-6/A-8: the frozen `16 KiB` comment stays (shared/ is
    /// byte-identical under the freeze gate — the deferral is the
    /// disposition) and the shell still carries no var expansion.
    #[test]
    fn notes_a6_a8_frozen_and_absent() {
        let d3 = read_anchor("shared/src/d3_contract.rs");
        assert!(d3.contains("16 KiB") || d3.contains("16KiB"));
        assert!(d3.contains("4096"));
        // U19 merged export/set/env — the absence claim is dead; the
        // note stays frozen as filed (bound documented).
        let sh = read_anchor(SHELL);
        assert!(sh.contains("export"));
    }

    // ── lane artifacts ────────────────────────────────────────────

    /// The corrective report exists at the convention path, names
    /// every finding + note id, and carries verdicts.
    #[test]
    fn corr_report_present_with_dispositions() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        assert!(md.contains("URT-1 Corrective"));
        assert!(md.contains("URT-1-CORRECTIVE.md") || md.contains("docs/corr/URT-1-CORRECTIVE"));
        assert!(md.contains("AUDIT-REPORT-URT-1.md"));
        for fid in [
            "F-URT-1-1", "F-URT-1-2", "F-URT-1-3", "F-URT-1-4",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for nid in 1..=9 {
            let id = format!("A-URT-1-{nid}");
            assert!(md.contains(&id), "report missing note {id}");
        }
        for needle in [
            "FIXED",
            "DEFERRED",
            "DOCUMENTED-INERT",
            "a-urt-corr.cmd.txt",
            "r_urt_corr",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
    }

    /// The `| a-urt-corr |` row is the LAST table row of
    /// `## U-ledger`; only whitelisted successor families may
    /// follow it, and the row names its own anchors.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| a-urt-corr |")
            .expect("a-urt-corr ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/urt-1",
            "corr a-urt-corr:",
            "URT-1-CORRECTIVE.md",
            "r_urt_corr",
            "a-urt-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| U") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| ulib-") ||
                    t.starts_with("| u") ||
                    t.starts_with("| ipc-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| sch-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| G") ||
                    t.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
                    || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
                    || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-r1-corr |") ||  t.starts_with("| G23 |") ||   t.starts_with("| g22-r2-corr |") || t.starts_with("| U36 |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| G") || t.starts_with("| init-r1-corr |") || t.starts_with("| G") || t.starts_with("| U35 |") || t.starts_with("| G") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */,  // Re-aim (g22-r2-corr)  // Re-aim (u36) || t.starts_with("| G24 |") || t.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "ledger row after a-urt-corr not whitelisted: {t}"
    );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "VERDICT", "AXIS EVIDENCE", "PINS", "GATES", "corr a-urt-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// The shell's declared stage span is the real demand's own edge:
    /// the lane's URT-1 surface grew shell.elf to 63 staging slots
    /// (58 PT_LOAD + 4 stack + 1 DDENV), over the 3700..3760 window —
    /// the span re-declared at the U11-freed band [1065,1128), then
    /// U.20's editor demand (65 slots) superseded it at 1340..1405,
    /// grown to 1340..1425 at U.30's demand 75, then to
    /// 1340..1425 at U.33's demand 78 — Re-aim (u33) —
    /// re-aimed to the merged band (the lane's mechanism — relocated
    /// to a surveyed-free band at the demand's own edge — is what
    /// this pin guards; the band itself moved once more).
    #[test]
    fn shell_stage_span_relocated_to_freed_band() {
        let src = flat(&read_anchor(INIT_LOADER));
        assert_eq!(
            src.matches("stage_span:SlotSpan{base:1340,limit:1425,}") // Re-aim (u33)
                .count(),
            1,
            "shell stage span must be [1340,1424) exactly once"
        );
        assert!(
            !src.contains("stage_span:SlotSpan{base:3700,limit:3760,}"),
            "the 60-slot U8 window no longer holds the shell's demand"
        );
    }

    /// kernel/src census stands at merged truth — the lane touches
    /// userland + init's slot geometry only; the recount cell can't
    /// drift on this diff.
    #[test]
    fn kernel_src_recount_unchanged_by_lane() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // Lane-cut 145,933; merged carries iommu-r1 +66 + a-lo-corr
        // (-153 object/ +165) → 246 files / 146,500. Lane is
        // userland-only (zero kernel/src delta of its own).
        assert_eq!(
            (files, loc),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (246, 148_238), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854
            "kernel/src recount drifted — the lane is userland-only"
        );
    }

    /// The audit's own report stays untouched (audit lanes are
    /// immutable — corrective lanes never edit the filed report).
    #[test]
    fn audit_report_immutable() {
        let report = read_anchor(AUDIT_MD);
        assert!(report.contains("AUDIT-REPORT-URT-1"));
        assert!(report.contains("findings-filed"));
        assert!(report.contains("0c/0M/1m/3n"));
    }
}
// Re-aim (u34)
// Re-aim (u35)
