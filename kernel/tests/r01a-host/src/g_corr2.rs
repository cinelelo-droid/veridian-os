//! Track G-corr-2 (ai/g-corr-2): the G-rev-2 corrective for Track G.
//!
//! Pins: the per-session transcript namespace (`assist_history_<sid>`
//! composed only from the domain-side owner lineage, never a wire
//! word), the refusal-by-construction property (a foreign sid's file
//! is unaddressable on the RESUME path), the corrected conformance
//! oracle (empty SAVE commits the 8B header — `ACK|8`), and the
//! runner's occurrence-exact (nth-indexed) marker gates.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const MODEL: &str = "conformance/assist/src/model.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const EXPECTED: &str = "conformance/assist/expected/model.txt";
    const RUNNER: &str = "tools/run-g9-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// M-G2-1: the transcript name carries the owning sid —
    /// `assist_history_<sid>` composed by `xscr_name` from the
    /// domain-side lineage table, never a request word.
    #[test]
    fn transcript_namespace_per_session() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "XSCR_PREFIX:&[u8]=b\"assist_history_\"",
            "LAST_SID_CAP",
            "staticmutLAST_SID:[(u64,u32);LAST_SID_CAP]",
            "fnlast_sid(tid:u64)",
            "fnrecord_last_sid(tid:u64,sid:u32)",
            "fnxscr_name(sid:u32)->ServiceName",
            "fnprint_xscr_file(sid:u32)",
            "file=assist_history_",
        ] {
            assert!(f.contains(m), "assistant missing {m}");
        }
        // The save side writes under the session's own sid name and
        // records the lineage only on a committed persist.
        assert!(f.contains("tmpfs_write_file(ep,&xscr_name(s.sid)"));
        assert!(f.contains("record_last_sid(s.owner,s.sid)"));
    }

    /// M-G2-1: the RESUME path composes the file name only from the
    /// authenticated tid's lineage — the wire carries no naming
    /// surface, so a foreign session's file is unaddressable by
    /// construction (the load keys on `tid`, not a request word).
    #[test]
    fn resume_refusal_by_construction() {
        let f = flat(&read_anchor(ASSISTANT));
        assert_in_order(
            &f,
            &[
                "fnload_transcript(tid:u64)",
                "letlsid=last_sid(tid);",
                "iflsid==0",
                "XSCR_RESUMEnone",
                "xscr_name(lsid).into_words()",
            ],
        );
        // The HELLO arm's only naming input is the authenticated tid —
        // load_transcript takes tid, and the RESUME marker names the
        // sid whose file was actually read.
        assert!(f.contains("matchload_transcript(tid)"));
        assert!(f.contains("print_xscr_file(resume_file_sid)"));
        // The T19 hostile plant writes exactly the name the mailbox
        // principal's RESUME resolves — the typed refusal is still
        // exercised on a name the wire can reach.
        assert!(f.contains("xscr_name(gsid).into_words()"));
    }

    /// The contract declares the namespace semantics in the
    /// SAVE/RESUME prose.
    #[test]
    fn contract_declares_namespace() {
        let c = flat(&read_anchor(CONTRACT));
        assert!(c.contains("assist_history_<sid>"), "contract missing the namespace declaration");
        assert!(c.contains("unaddressable"), "contract missing the by-construction claim");
    }

    /// m-G2-1: the oracle agrees with the wire — an empty SAVE still
    /// commits the 8B ASCR header (`ACK|8`), the store keys on the
    /// owning tid, and the new isolation leg exists.
    #[test]
    fn oracle_owner_keyed_and_header_honest() {
        let m = flat(&read_anchor(MODEL));
        for x in [
            "saved:BTreeMap<u64,Vec<Turn>>",
            "self.saved.get(&tid).cloned().unwrap_or_default()",
            "self.saved.insert(s.owner,persist_hist(self.mutation,&s.hist))",
        ] {
            assert!(m.contains(x), "model missing {x}");
        }
        let c = flat(&read_anchor(CASES));
        for x in [
            "resume-owner-isolation",
            "ifn!=8",
            "CASE_COUNT:usize=43",
        ] {
            assert!(c.contains(x), "cases missing {x}");
        }
        let e = read_anchor(EXPECTED);
        assert!(e.contains("summary\tpass=43 fail=0"));
    }

    /// m-G2-2: the runner gates are occurrence-exact — nth-indexed
    /// wait and order-pair sides, and the save-marker file names are
    /// resolved dynamically (no hard-coded global name).
    #[test]
    fn runner_occurrence_exact_gates() {
        let f = flat(&read_anchor(RUNNER));
        for m in [
            "wait_nth_marker",
            "xscr_file_nth",
            "order_pair_ok=${na}x",
            "order_pair_violated=${na}x",
            "XSCR_RESUMEnone",
            "file=assist_history_",
        ] {
            assert!(f.contains(m), "runner missing {m}");
        }
        // The single global name is gone: no bare `assist_history`
        // command targets remain (every scripted path is sid-named).
        for m in ["cat tmp:assist_history\\n", "write tmp:assist_history GARBAGE9"] {
            assert!(
                !f.contains(&flat(m)),
                "runner still targets the global file: {m}"
            );
        }
    }
}
