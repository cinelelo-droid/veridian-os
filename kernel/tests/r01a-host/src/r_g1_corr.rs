//! Lane `a-g1-corr` (corr/a-g1): the audit-assist-1 corrective —
//! the architect's dispositions on `docs/audits/AUDIT-REPORT-
//! ASSIST-TRACK-1.md` made real, mirroring the m-G3-1 corrective
//! shape (the drain's staged-len bound).
//!
//! What the pins prove without booting:
//!
//!   * the shared bounded-pull helper's shape — `want`-bounded stops,
//!     sentinel-inside-window → typed `Ambiguous`, sentinel-at-`want`
//!     → `Done`, data-past-`want` → `Overrun`, call sentinels →
//!     `Lapsed` (`userland_rt::pull_bounded` + the per-alphabet
//!     `d3_pull_word`/`spawn_pull_word` classifiers);
//!   * every audit-pinned pull site calls it with its declared bound;
//!   * A-G1-2's `d3_vfs_is_err` swap landed at both sites;
//!   * the four armed-window sentinel-in-data corpus entries exist
//!     with their `pull:ambiguity` verdicts;
//!   * the assistant domain changed semantically only at the audit
//!     pins — no new ops, no new imports;
//!   * the wire-level fix `D3_OP_CHUNK | armed_len<<32` is recorded
//!     as a carried amendment row, not implemented;
//!   * A-G1-3's disposition is recorded (sanctioned oracle, no code);
//!   * the armed-window `0x35` shape is a typed refusal host-side,
//!     never a hole;
//!   * the lane's ledger row is at END and the sidecar carries the
//!     fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const ASSISTANT: &str = "assistant/src/main.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const URT_TC: &str = "userland_rt/src/toolcall.rs";
    const HARNESS: &str = "conformance/fuzz/src/harness/d3_wire.rs";
    const EXPECTED: &str = "conformance/fuzz/corpus/d3-wire/expected.txt";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-g1-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn g_ledger() -> String {
        read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string()
    }

    /// The helper's bound shape: `want`-bounded stops with the four
    /// verdicts — sentinel before `want` is `Ambiguous` (the typed
    /// `wire-ambiguity` class), at `want` it is `Done` carrying the
    /// terminator verbatim, data past `want` is `Overrun`, the call
    /// sentinels are `Lapsed`. Both provider alphabets classify.
    #[test]
    fn bounded_pull_helper_shape() {
        let l = read_anchor(URT_LIB);
        let f = flat(&l);
        for needle in [
            "pubenumPullWord{Data,Sentinel,Lapsed,}",
            "pubenumPullDrain{",
            "Done{got:usize,tail:u64}",
            "Ambiguous{got:usize,word:u64}",
            "Overrun{got:usize,word:u64}",
            "Lapsed{got:usize}",
            "pubfnpull_bounded(mutnext:implFnMut()->u64,want:usize,class:fn(u64)->PullWord,mutstore:implFnMut(usize,u64),)->PullDrain",
            "PullWord::Lapsed=>returnPullDrain::Lapsed{got}",
            "returnifgot>=want{PullDrain::Done{got,tail:w}}else{PullDrain::Ambiguous{got,word:w}}",
            "returnPullDrain::Overrun{got,word:w};",
            "pubfnd3_pull_word(w:u64)->PullWord",
            "pubfnspawn_pull_word(w:u64)->PullWord",
            "pubfnd3_pull_bounded(ep:u64,want:usize,out:&mut[u8])->PullDrain",
        ] {
            assert!(f.contains(needle), "bounded pull missing `{needle}`");
        }
        // The wire root cause is documented at the helper.
        for needle in ["no armed length", "never a silent hole", "armed_len<<32"] {
            assert!(l.contains(needle), "helper doc missing `{needle}`");
        }
    }

    /// Every audit-pinned site calls the bounded pull with its
    /// declared `want`: stage_weights bound by the manifest's
    /// declared weight len (STAT), load_transcript by the XSCR
    /// header's declared file len (STAT), vfs_read_bulk by the
    /// cap-pull ceiling, ls/cat/ps/status by their own shapes.
    #[test]
    fn every_audit_pinned_site_bounded() {
        let a = read_anchor(ASSISTANT);
        assert_eq!(
            a.matches("userland_rt::pull_bounded(").count(),
            3,
            "assistant pull_bounded call sites drifted"
        );
        for needle in [
            "fs_stat_len(vfs_ep, &svc_name)",
            "fs_stat_len(ep, &xscr_name(lsid))",
            "WGT_FAIL reason=wire-ambiguity",
            "XSCR_RESUME_REFUSED cause=wire-ambiguity",
            "(armed as usize).div_ceil(8)",
        ] {
            assert!(a.contains(needle), "assistant missing `{needle}`");
        }
        let t = read_anchor(URT_TC);
        for needle in [
            "d3_pull_bounded(ep, armed.div_ceil(8), out)",
            "d3_pull_bounded(ep, usize::MAX, out)",
            "refused wire-ambiguity",
            "\"+? more\\n\"",
            "total as usize,",
            "sc::SPAWN_ROW_WORDS,",
            "usize::MAX,",
        ] {
            assert!(t.contains(needle), "toolcall missing `{needle}`");
        }
        assert!(
            t.matches("pull_bounded(").count() >= 4,
            "toolcall lost a bounded pull leg"
        );
        assert_eq!(
            t.matches("spawn_pull_word").count(),
            3,
            "spawn-alphabet sites drifted (import + 2 legs)"
        );
        let l = read_anchor(URT_LIB);
        for needle in [
            "d3_pull_bounded(ep, want, buf)",
            "PullDrain::Overrun { .. } => Err(d3_contract::D3_VFS_ERR_IO)",
        ] {
            assert!(l.contains(needle), "vfs_read_bulk missing `{needle}`");
        }
    }

    /// A-G1-2: both bare `== D3_OP_ERR` compares are gone — vfs-open
    /// classifies through `d3_vfs_is_err` and the pull legs through
    /// `d3_pull_word`, so typed `0x37|code<<32` replies reach their
    /// refusal arms again.
    #[test]
    fn a_g1_2_typed_is_err_swap_both_sites() {
        let a = read_anchor(ASSISTANT);
        for gone in ["fd == D3_OP_ERR", "w == D3_OP_ERR"] {
            assert!(!a.contains(gone), "bare compare survives: `{gone}`");
        }
        // re-aimed post-a-d3-corr: the request-level gate uses the
        // mask predicate (err_reply); `is_err` is pull-wire-exact.
        assert!(
            a.contains("if d3_vfs_err_reply(fd) {"),
            "vfs-open is not the request-level err predicate"
        );
        assert!(
            a.contains("WGT_SKIP reason=vfs-open"),
            "the re-reachable SKIP marker is gone"
        );
    }

    /// The armed-window sentinel-in-data corpus entries exist and the
    /// harness carries the model: `0xFE` plants the staged word, the
    /// pull model re-classifies through `d3_pull_word`'s mirror, and
    /// the expected rows pin `pull:ambiguity` — the typed refusal,
    /// never a hole.
    #[test]
    fn corpus_entries_and_zero_mismatch_shape() {
        for stem in [
            "022-armed-sentinel-done",
            "023-armed-sentinel-err",
            "024-armed-sentinel-short",
            "025-armed-clean-close",
        ] {
            let path = repo_root()
                .join("conformance/fuzz/corpus/d3-wire")
                .join(format!("{stem}.hex"));
            assert!(path.exists(), "missing corpus case {stem}");
        }
        let h = read_anchor(HARNESS);
        for needle in [
            "FUZZ_STAGE: u64 = 0xFE",
            "stage:plant:",
            "pull:ambiguity:",
            "pull:done:",
            "pull:abandoned:",
            "fn d3_pull_classify",
            "userland_rt::d3_pull_word",
        ] {
            assert!(h.contains(needle), "harness missing `{needle}`");
        }
        let e = read_anchor(EXPECTED);
        for needle in [
            "022-armed-sentinel-done = hello:ack:0;stage:plant:2:0x35",
            "pull:ambiguity:2",
            "023-armed-sentinel-err = hello:ack:0;stage:plant:1:0x500000037",
            "024-armed-sentinel-short",
            "025-armed-clean-close",
            "pull:done:2",
        ] {
            assert!(e.contains(needle), "expected.txt missing `{needle}`");
        }
        // Zero drift on the pre-existing corpus: the 21 rows stand.
        for stem in ["005-pull-next", "006-pull-lapse", "021-store-range-huge-count"] {
            assert!(
                e.contains(&format!("{stem} = ")),
                "expected.txt lost {stem}"
            );
        }
    }

    /// The assistant domain is unchanged semantically otherwise: the
    /// request alphabet is still SAVE-only, no tool/pull op exists,
    /// and the import shape didn't grow (D3_OP_ERR's slot dropped,
    /// nothing added).
    #[test]
    fn assistant_domain_unchanged_otherwise() {
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("ASSIST_REQUEST_OPS_V2:[u64;1]=[ASSIST_OP_SAVE]"),
            "the v2 request alphabet drifted from SAVE-only"
        );
        assert!(
            !c.contains("ASSIST_OP_TOOL") && !c.contains("ASSIST_OP_PULL"),
            "a new op appeared in the contract"
        );
        assert_eq!(
            c.matches("pubconstASSIST_OP_").count(),
            15,
            "contract op alphabet count drifted"
        );
        let a = read_anchor(ASSISTANT);
        // G16: +2 cfg-gated imports (DecodeError/ModelConfig/Pulled +
        // the D3_VFS_SEEK/BULK consts) under weights-stream.
        assert_eq!(
            a.matches("\nuse ").count() + a.matches("    use ").count(),
            19,
            "assistant import surface drifted"
        );
        // The wire itself is untouched — `D3_OP_CHUNK` still carries
        // no armed length field.
        let d3 = read_anchor(D3_CONTRACT);
        assert!(!d3.contains("armed_len"), "the wire amendment landed");
        assert!(
            d3.contains("pub const D3_OP_CHUNK: u64 = 0x32"),
            "D3_OP_CHUNK drifted"
        );
    }

    /// The wire-level fix is a carried amendment row — recorded
    /// verbatim in the ledger (`D3_OP_CHUNK | armed_len<<32`, owner
    /// direction-1.x) — never implemented in this lane.
    #[test]
    fn wire_amendment_carried_not_implemented() {
        let ledger = g_ledger();
        assert!(
            ledger.contains("D3_OP_CHUNK \\| armed_len<<32"),
            "the carried amendment row is missing from the ledger"
        );
        let d3 = read_anchor(D3_CONTRACT);
        assert!(
            !d3.contains("armed_len"),
            "the amendment was implemented, not carried"
        );
    }

    /// A-G1-3's disposition is recorded, not coded: the sid-liveness
    /// oracle is sanctioned (live-foreign-sid liveness conveys no
    /// authority) and the ledger row carries it.
    #[test]
    fn a_g1_3_oracle_disposition_recorded() {
        let ledger = g_ledger();
        assert!(
            ledger.contains("sanctioned") || ledger.contains("oracle"),
            "A-G1-3's disposition is missing from the ledger row"
        );
        // The oracle itself is unchanged — busy vs bad-sid stands.
        let a = flat(&read_anchor(ASSISTANT));
        for needle in ["err_reply(op,ASSIST_ERR_BAD_SID)", "err_reply(op,ASSIST_ERR_BUSY)"] {
            assert!(a.contains(needle), "sid gate lost `{needle}`");
        }
    }

    /// A sentinel inside an armed window is the typed refusal — the
    /// audit's reproducer shape asserting the fix: `want`-bounded,
    /// `Ambiguous{got:2}`, zero tail words staged, DONE at `want` the
    /// clean close.
    #[test]
    fn armed_window_sentinel_refuses_typed() {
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
            Done { got: usize, tail: u64 },
            Ambiguous { got: usize, word: u64 },
            Overrun { got: usize, word: u64 },
            Lapsed { got: usize },
        }
        // `userland_rt::pull_bounded` verbatim.
        let pull_bounded = |words: &[u64], want: usize, staged: &mut Vec<u64>| {
            let mut got = 0usize;
            let mut i = words.iter().copied();
            loop {
                let w = i.next().unwrap_or(u64::MAX);
                match classify(w) {
                    Cls::Lapsed => return Drain::Lapsed { got },
                    Cls::Sentinel => {
                        return if got >= want {
                            Drain::Done { got, tail: w }
                        } else {
                            Drain::Ambiguous { got, word: w }
                        };
                    }
                    Cls::Data => {
                        if got >= want {
                            return Drain::Overrun { got, word: w };
                        }
                        staged.push(w);
                        got += 1;
                    }
                }
            }
        };
        // The audit's file: a `0x35` data word at window index 2.
        let window: [u64; 8] = [0xAA, 0xBB, D3_OP_DONE, 0xCC, 0xDD, 0xEE, 0x11, 0x22];
        let mut staged = Vec::new();
        match pull_bounded(&window, 8, &mut staged) {
            Drain::Ambiguous { got, word } => {
                assert_eq!((got, word), (2, D3_OP_DONE));
            }
            _ => panic!("armed-window sentinel must refuse typed"),
        }
        assert_eq!(staged, [0xAA, 0xBB].as_slice(), "no hole, no tail");
        // The can't-know shape: `want` unbounded makes every sentinel
        // ambiguous — the recorded bound, never silent.
        let mut staged2 = Vec::new();
        match pull_bounded(&window, usize::MAX, &mut staged2) {
            Drain::Ambiguous { got, word } => {
                assert_eq!((got, word), (2, D3_OP_DONE));
            }
            _ => panic!("unbounded pull must still surface the sentinel"),
        }
        // A DONE past `want` is the clean close.
        let mut staged3 = Vec::new();
        let mut w2 = [0xAAu64; 8].to_vec();
        w2.push(D3_OP_DONE);
        match pull_bounded(&w2, 8, &mut staged3) {
            Drain::Done { got, tail } => assert_eq!((got, tail), (8, D3_OP_DONE)),
            _ => panic!("post-want DONE must close clean"),
        }
        // And a data word past `want` over-delivers typed.
        let mut staged4 = Vec::new();
        match pull_bounded(&[0xAA, 0xBB], 1, &mut staged4) {
            Drain::Overrun { got, word } => assert_eq!((got, word), (1, 0xBB)),
            _ => panic!("past-want data must be Overrun"),
        }
    }

    /// The lane's row sits in `## G-ledger` carrying its needles and
    /// the sidecar carries the convention fields at the lane path.
    /// Successors append at END — `G-rev-4` (the review of this lane)
    /// followed a-g1-corr; the next row is the G/a- family.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| a-g1-corr |") )
            .expect("ledger missing the a-g1-corr row");
        let tail = ledger.split("| a-g1-corr |").nth(1).expect("row tail");
        let next_row = tail.lines().find(|l| l.starts_with("| ") );
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| G-") || next_row.unwrap().starts_with("| G23 |") /* Re-aim (g23) */
                || next_row.unwrap().starts_with("| a-") || next_row.unwrap().starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23"),
            "an unexpected G-ledger row follows a-g1-corr: {next_row:?}"
        );
        let last = row;
        for needle in ["corr/a-g1", "corr a-g1:", "wire-ambiguity", "CLOSED"] {
            assert!(last.contains(needle), "a-g1-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar =
            std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/a-g1",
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
