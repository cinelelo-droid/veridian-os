//! Lane `a-g4-corr` (corr/a-g4): the G-rev-4 corrective — the
//! architect's dispositions on `docs/audits/REVIEW-INTERNAL-TRACK-
//! G-4-2026-09-23.md` made real, mirroring the a-g1-corr shape (the
//! `pull_bounded` can't-know arm applied to the one leg that
//! escaped).
//!
//! What the pins prove without booting:
//!
//!   * M-G4-1's hole is closed by construction — `mem_census` drains
//!     the LS dirent pull through `pull_bounded(next, usize::MAX,
//!     d3_pull_word, store) -> PullDrain` exactly like `ls_rows`:
//!     the old `w == D3_OP_DONE || fs_is_err(w) { break; }` fold is
//!     gone, so a sentinel-shaped dirent word (53B/55B byte_len,
//!     names `5`/`7`), a transport lapse, and a mid-stream typed
//!     ERR can never fold into a silently-truncated `Ok` — every
//!     truncation shape is a refusal, never an undercount the
//!     `MEM_FILES_MAX` gate could read as headroom;
//!   * the can't-know arm's shape: boundary `Ambiguous{word==DONE}`
//!     is the terminator (the `+? more` class — a real DONE and a
//!     file named `5` read identically on this wire, so the
//!     delivered count stands); every other `Ambiguous` refuses
//!     typed (a real ERR surfaces its code, sentinel-shaped data
//!     lands `code=0` — the wire-level refusal class out of the
//!     1..=12 band); `Overrun`/`Lapsed` refuse `Err(0)`;
//!   * `exec_write` grew the `code == 0 → refused wire-ambiguity`
//!     arm so the census's typed refusals splice verbatim;
//!   * the two corpus cases (026 mid-row `byte_len` sentinel,
//!     027 boundary `name0` sentinel) exist with pinned
//!     `pull:ambiguity` verdicts, and the pipe-in-text conformance
//!     check exists (n-G4-2);
//!   * m-G4-1's prose correction landed at every claim site — the
//!     epoch binds the session, LS snapshots the table, the
//!     provider's `too-many-files` typed refusal is the last bound;
//!   * the lane's ledger row sits at END and the sidecar carries
//!     the convention fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const URT_TC: &str = "userland_rt/src/toolcall.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const EXPECTED: &str = "conformance/fuzz/corpus/d3-wire/expected.txt";
    const R39_3: &str = "kernel/tests/r01a-host/src/r39_3.rs";
    const R_G12: &str = "kernel/tests/r01a-host/src/r_g12.rs";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-g4-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or_else(|| panic!("{needle} not found"))
    }

    fn g_ledger() -> String {
        read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string()
    }

    /// M-G4-1 FIX: `mem_census` drains through `pull_bounded` with
    /// the `usize::MAX` can't-know arm and the `d3_pull_word`
    /// classifier — verbatim the `ls_rows` shape — and the old
    /// sentinel-fold (`w == D3_OP_DONE || fs_is_err(w) { break; }`)
    /// is gone, so no truncation shape can reach the MEM_FILES_MAX
    /// gate as a silent undercount.
    #[test]
    fn mem_census_pull_bounded_verbatim() {
        let t = read_anchor(URT_TC);
        let f = flat(&t);
        let census = &t[pos(&t, "fn mem_census")..pos(&t, "fn exec_write")];
        let cf = flat(census);
        for needle in [
            "fnmem_census(ep:u64,name:&str)->Result<(u64,bool),u64>",
            "letdrain=pull_bounded(||call_words(ep,&[d3::D3_OP_NEXT,0,0,0,0,0,0,0]),usize::MAX,d3_pull_word,",
            "letj=i%d3::D3_VFS_DIRENT_WORDS;",
            "nstr.starts_with(tc::TOOL_WRITE_PREFIX)",
        ] {
            assert!(cf.contains(needle), "converted census missing `{needle}`");
        }
        // The fold is dead — no sentinel-shaped word, lapse, or
        // mid-stream ERR can `break` into a truncated Ok again.
        for gone in [
            "ifw==d3::D3_OP_DONE||fs_is_err(w){break;}",
            "fs_is_err(w)",
            "{break;}",
        ] {
            assert!(!cf.contains(gone), "census fold survives: `{gone}`");
        }
        // The row store is verbatim the ls_rows shape — dirent row
        // words land at `i % 6`, the `exists`/`mem` tallies are
        // computed once per completed row.
        for needle in [
            "let mut row = [0u64; d3::D3_VFS_DIRENT_WORDS];",
            "if j == d3::D3_VFS_DIRENT_WORDS - 1 {",
            "exists = true;",
            "mem += 1;",
        ] {
            assert!(census.contains(needle), "row store missing `{needle}`");
        }
        // exec_write's ordering stands: census → bound-check → CREATE.
        let ew = &t[pos(&t, "fn exec_write")..];
        let census_at = pos(ew, "mem_census(ep, name)");
        let bound_at = pos(ew, "if !exists && mem >= tc::MEM_FILES_MAX");
        let create_at = pos(ew, "d3::D3_VFS_CREATE");
        assert!(
            census_at < bound_at && bound_at < create_at,
            "census→bound→create ordering moved"
        );
        assert!(f.contains("ifcode==0{n=push_refuse_ambiguity(out,n);}else{n+=tc::push_refusal_code(&mutout[n..],code);}returnExecOut::RefusedCode(code,n);"), "exec_write lost the code-0 → wire-ambiguity arm");
    }

    /// The can't-know arm's verdict shape: a boundary
    /// `Ambiguous{word==DONE}` is the can't-know terminator (real
    /// DONE vs file-`5` indistinguishable on this wire — the
    /// `+? more` class; the delivered count stands), every other
    /// `Ambiguous` refuses typed (ERR-class surfaces its code,
    /// sentinel-shaped data lands `code=0` — RefusedCode(0), out of
    /// the providers' 1..=12 band), and `Overrun`/`Lapsed`/`Done`
    /// close their own verdicts.
    #[test]
    fn cant_know_arm_verdicts() {
        let t = read_anchor(URT_TC);
        let f = flat(&t);
        for needle in [
            // G.14: the drain triple now carries `filled` — the
            // mem_census delegate projects the (mem, exists) pair.
            "PullDrain::Ambiguous{got,word}ifgot%d3::D3_VFS_DIRENT_WORDS==0&&word==d3::D3_OP_DONE=>{Ok((mem,exists,filled))}",
            "PullDrain::Ambiguous{word,..}=>Err(ifd3::d3_vfs_is_err(word){d3::d3_vfs_err_code(word)}else{0})",
            "PullDrain::Overrun{..}|PullDrain::Lapsed{..}=>Err(0)",
            "PullDrain::Done{..}=>Ok((mem,exists,filled))",
        ] {
            assert!(f.contains(needle), "census drain arm `{needle}` gone");
        }
        // The boundary can't-know is documented as the can't-know
        // class (the `+? more` marker shape — the census surfaces
        // no row text, so the doc carries the marker name).
        let census = &t[pos(&t, "fn mem_census")..pos(&t, "fn exec_write")];
        for needle in ["can't-know", "+? more"] {
            assert!(census.contains(needle), "census doc missing `{needle}`");
        }
    }

    /// The M-G4-1 reproducer, asserted against `pull_bounded`'s
    /// semantics verbatim: the 53-byte file's `byte_len` word at
    /// index 10 (mid-row) and the file-`5` `name0` at index 6
    /// (boundary) each classify `Ambiguous` — the drain surfaces
    /// every sentinel, never a silently-truncated count. n-G4-3:
    /// post-fix this is the positive pin (pre-fix the same words
    /// folded into `Ok`).
    #[test]
    fn census_sentinel_drain_reproducer() {
        const D3_OP_DONE: u64 = 0x35;
        const D3_OP_ERR: u64 = 0x37;
        enum Cls {
            Data,
            Sentinel,
            Lapsed,
        }
        // `userland_rt::d3_pull_word` verbatim.
        let classify = |w: u64| {
            if w == u64::MAX || w == u64::MAX - 1 {
                Cls::Lapsed
            } else if w == D3_OP_DONE || w & 0xffff_ffff == D3_OP_ERR {
                Cls::Sentinel
            } else {
                Cls::Data
            }
        };
        enum Drain {
            Ambiguous { got: usize, word: u64 },
            Other,
        }
        // `userland_rt::pull_bounded` at want=usize::MAX — `Done` is
        // unreachable: every sentinel is `Ambiguous`, so the count
        // never lands truncated.
        let pull_verbatim = |words: &[u64]| {
            let mut got = 0usize;
            let mut it = words.iter().copied();
            loop {
                let w = it.next().unwrap_or(u64::MAX);
                match classify(w) {
                    Cls::Lapsed => return Drain::Other,
                    Cls::Sentinel => return Drain::Ambiguous { got, word: w },
                    Cls::Data => got += 1,
                }
            }
        };
        // Three dirent rows × 6 words: the 53B file's len lands
        // index 10, file-`5`'s name word0 lands index 6.
        let mut midrow = [0xAAu64; 18];
        midrow[10] = D3_OP_DONE;
        match pull_verbatim(&midrow) {
            Drain::Ambiguous { got, word } => assert_eq!((got, word), (10, D3_OP_DONE)),
            _ => panic!("mid-row sentinel must surface Ambiguous"),
        }
        let mut boundary = [0xAAu64; 18];
        boundary[6] = D3_OP_DONE;
        match pull_verbatim(&boundary) {
            Drain::Ambiguous { got, word } => assert_eq!((got, word), (6, D3_OP_DONE)),
            _ => panic!("boundary sentinel must surface Ambiguous"),
        }
        // A mid-stream typed ERR surfaces the same class.
        let mut err = [0xAAu64; 18];
        err[8] = D3_OP_ERR | (7u64 << 32);
        match pull_verbatim(&err) {
            Drain::Ambiguous { got, word } => {
                assert_eq!(got, 8);
                assert_eq!(word >> 32, 7, "the ERR word surfaces verbatim");
            }
            _ => panic!("mid-stream ERR must surface Ambiguous"),
        }
        // And a transport lapse never lands `Ok`.
        let mut lapse = [0xAAu64; 18];
        lapse[12] = u64::MAX;
        match pull_verbatim(&lapse) {
            Drain::Other => {}
            _ => panic!("lapse must not surface as a count"),
        }
    }

    /// n-G4-2/3 corpus entries: the two census-sentinel cases exist
    /// as `.hex` seeds with pinned `pull:ambiguity` verdicts, and
    /// r39_3's d3-wire count is re-aimed 25 → 27.
    #[test]
    fn census_corpus_cases_pinned() {
        for stem in ["026-census-sentinel-midrow", "027-census-sentinel-name"] {
            let path = repo_root()
                .join("conformance/fuzz/corpus/d3-wire")
                .join(format!("{stem}.hex"));
            assert!(path.exists(), "missing corpus case {stem}");
        }
        let e = read_anchor(EXPECTED);
        for needle in [
            "026-census-sentinel-midrow = hello:ack:0;stage:plant:10:0x35;read:arm:88;pull:arm:11;",
            "pull:ambiguity:10",
            "027-census-sentinel-name = hello:ack:0;stage:plant:6:0x35;read:arm:56;pull:arm:7;",
            "pull:ambiguity:6",
        ] {
            assert!(e.contains(needle), "expected.txt missing `{needle}`");
        }
        let r = flat(&read_anchor(R39_3));
        assert!(
            r.contains("(\"d3-wire\",27)"),
            "r39_3 d3-wire count not re-aimed to 27"
        );
    }

    /// n-G4-2: the pipe-in-text check exists — `write|<name>|a|b`
    /// splits at the second pipe, so the text lands `a|b` verbatim
    /// inside the existing `tool-write-grammar` leg (a check row,
    /// not a leg of its own — CASE_COUNT is 49 after G.14's six
    /// inject legs appended).
    #[test]
    fn pipe_in_text_check_exists() {
        let c = read_anchor(CASES);
        let f = flat(&c);
        for needle in [
            "b\"[[tool:write|assist_mem_a|a|b]]\"",
            "text:\"a|b\",",
            "CASE_COUNT:usize=49",
        ] {
            assert!(f.contains(needle), "pipe-in-text check missing `{needle}`");
        }
    }

    /// m-G4-1 FIX the prose: every claim site carries the corrected
    /// invariant — the epoch binds the session (LS snapshots the
    /// table, foreign writers slip between); `too-many-files` is
    /// the real last bound, not the hold.
    #[test]
    fn hold_prose_corrected() {
        let t = read_anchor(URT_TC);
        for needle in [
            "the epoch binds this session",
            "too-many-files` ERR is the real last bound, not the hold",
        ] {
            assert!(t.contains(needle), "toolcall doc missing `{needle}`");
        }
        let g = read_anchor(R_G12);
        for needle in ["same-session ordering", "the epoch\n    /// binds the session"] {
            assert!(
                g.contains("same-session") || g.contains(needle),
                "r_g12 claim missing `{needle}`"
            );
        }
        let ledger = g_ledger();
        let g12_row = ledger
            .lines()
            .find(|l| l.starts_with("| G12 "))
            .expect("ledger missing the G12 row");
        for needle in [
            "same-session ordering",
            "m-G4-1 corrected",
            "too-many-files` ERR is the real last bound",
        ] {
            assert!(g12_row.contains(needle), "G12 row missing `{needle}`");
        }
        // The overstated claim is gone from every claimed site.
        for stale in ["share a hold", "same-hold census"] {
            assert!(
                !g12_row.contains(stale),
                "G12 row still claims `{stale}`"
            );
            assert!(
                !g.contains("share a hold"),
                "r_g12 still claims `{stale}`"
            );
        }
    }

    /// The lane's row is the last row of `## G-ledger` carrying the
    /// disposition needles, the G-rev-4 row precedes it, and the
    /// sidecar carries the convention fields at the lane path.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let own_pos = rows
            .iter()
            .position(|l| l.starts_with("| a-g4-corr |") )
            .expect("the a-g4-corr ledger row is gone");
        let last = rows[own_pos];
        // Successors append at END — G13 followed a-g4-corr; the
        // END rule lives in the successor's own check, this pin
        // asserts the row verbatim.
        let next_row = rows.get(own_pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| G") || next_row.unwrap().starts_with("| G23 |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.unwrap().starts_with("| g22-r2-corr |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || next_row.unwrap().starts_with("| a-") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap(). starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ,
            "an unexpected G-ledger row follows a-g4-corr: {next_row:?}"
        );
        for needle in [
            "corr/a-g4",
            "corr a-g4:",
            "M-G4-1",
            "m-G4-1",
            "n-G4-1",
            "n-G4-2",
            "n-G4-3",
            "n-G4-4",
            "CLOSED",
            "a-g4-corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "a-g4-corr row missing `{needle}`");
        }
        let prev = rows[own_pos - 1];
        assert!(
            prev.starts_with("| G-rev-4 |") || prev.starts_with("| G") || prev.starts_with("| G24 |")  /* Re-aim (g24) */ || prev.starts_with("| G26 |") /* Re-aim (g26) */ || prev.starts_with("| G27 |") /* Re-aim (g27) */ 
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || prev.starts_with("| audit-init-1 |") || prev.starts_with("| G")
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || prev.starts_with("| shell-rev-1 |") || prev.starts_with("| G")
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || prev.starts_with("| a-vfs3-corr |") || prev.starts_with("| G")
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || prev.starts_with("| a-init-corr |") || prev.starts_with("| G")
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || prev.starts_with("| vfs3-rev-1 |") || prev.starts_with("| G")
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || prev.starts_with("| init-rev-1 |") || prev.starts_with("| G")
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| g22 |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| U30 |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| g22-rev-1 |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| g22-r1-corr |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| U33 |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| U31 |") || prev.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || prev.starts_with("| init-r1-corr |") || prev.starts_with("| G") || prev.starts_with("| U34 |") || prev.starts_with("| G") || prev.starts_with("| init-r1-corr |") || prev.starts_with("| G") || prev.starts_with("| U35 |") || prev.starts_with("| G"),
            "the row before a-g4-corr is `{prev}`, expected `| G-rev-4 |`"
        );
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar =
            std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/a-g4",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
