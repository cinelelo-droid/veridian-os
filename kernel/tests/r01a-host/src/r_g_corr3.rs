//! Track G-corr-3 (ai/g-corr-3): the REVISE corrective for G-rev-3
//! (0c/1M/5m/4n).
//!
//! Pins: the transcript namespace bound by construction — at
//! `MAX_HISTORY_FILES` live `assist_history_<sid>` files a new sid's
//! persist deletes the oldest own-namespace file before its CREATE
//! (`D3_VFS_DELETE` + `XSCR_RECLAIM`; a gapped lineage refuses typed
//! `cause=lineage-gap` and self-heals; foreign tmpfs files are never
//! reclaim candidates and a foreign CREATE still lands at bound+1) —
//! the TOKEN-len-bounded NEXT drain (the DONE-tail rule made real in
//! all three pull sites), the `]]`-window bound + dead-band typed
//! refusal, the `+N more` truncation markers inside the result
//! budget, the reassembled UTF-8 sink, the ASCR provenance witness
//! (`cause=forgery`), and the contract-doc honesty rows.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNNER: &str = "tools/run-g11-tcg.sh";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g-corr-3.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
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

    fn g_ledger() -> String {
        read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string()
    }

    /// M-G3-1: the namespace bound — a ring of `MAX_HISTORY_FILES`
    /// own-prefix files; `hist_reclaim` deletes the oldest own file
    /// before a new sid's CREATE, the gapped arm refuses typed and
    /// drops the dead entry, the fault arm refuses `cause=reclaim`.
    /// Only `xscr_name`-shaped names are ever deleted.
    #[test]
    fn namespace_bound_reclaim_or_refuse() {
        let src = read_anchor(ASSISTANT);
        let f = flat(&src);
        for m in [
            "MAX_HISTORY_FILES:usize=4",
            "staticmutHIST_RING:[(u32,u64);MAX_HISTORY_FILES]",
            "staticmutHIST_RING_LEN:usize",
            "fnhist_reclaim(ep:u64,sid:u32)->Result<(),u32>",
            "D3_VFS_DELETE",
            "XSCR_RECLAIM",
            "XSCR_SAVE_REFUSEDcause=lineage-gap",
            "XSCR_SAVE_REFUSEDcause=reclaim",
        ] {
            assert!(f.contains(m), "namespace bound missing {m}");
        }
        // The reclaim targets only the ring's own `xscr_name` entries
        // — no literal ServiceName can reach the DELETE.
        let reclaim = pos(&src, "fn hist_reclaim");
        let delete = pos(&src, "xscr_name(oldest).into_words()");
        assert!(reclaim < delete, "the DELETE isn't ring-scoped");
        // …and runs before tmpfs_write_file inside persist_transcript.
        assert_in_order(
            &src,
            &[
                "fn persist_transcript",
                "hist_reclaim(ep, s.sid)?;",
                "tmpfs_write_file(ep, &xscr_name(s.sid)",
            ],
        );
    }

    /// m-G3-1: all three NEXT-drain sites bound by the armed TOKEN
    /// length — the terminal reply alone classifies.
    #[test]
    fn drain_bounds_by_token_len() {
        let uf = flat(&read_anchor(URT));
        for m in [
            "letbound:u64=ifarmed{out.staged}else{u64::MAX};",
            "ifout.pulled>=bound{",
        ] {
            assert!(uf.contains(m), "URT len-bound drain missing {m}");
        }
        let af = flat(&read_anchor(ASK));
        // G.14: the ask client's drain IS the shared `assist_turn`
        // pull (the URT anchors above are its verbatim text) — the
        // demo delegates its whole turn to the shared path.
        assert!(
            af.contains("toolcall::assist_turn(ep,sid,"),
            "ask no longer rides the shared len-bound turn"
        );
        let df = flat(&read_anchor(ASSISTANT));
        for m in [
            "letbound=olenasusize;",
            "ifn>=bound{",
        ] {
            assert!(df.contains(m), "mbx len-bound drain missing {m}");
        }
    }

    /// m-G3-2: `TOOL_TAG_MAX` documented as the `]]`-search window
    /// and the shell gate refuses the dead inner band typed.
    #[test]
    fn tag_window_bound_and_dead_band_refusal() {
        let tf = flat(&read_anchor(TOOLCALL));
        for m in [
            "]]`-search-windowbound",
            "TOOL_TAG_INNER_MAX:usize=TOOL_TAG_MAX-TOOL_TAG_CLOSE.len()",
        ] {
            assert!(tf.contains(m), "window semantics missing {m}");
        }
        let sf = flat(&read_anchor(SHELL));
        // Re-aim (ai-g18): the bound is now a local — `raw` (the
        // toolseq verbatim emitter) takes the 120B stage, every
        // tag-emitting verb still takes INNER_MAX.
        for m in [
            "arg.len()>bound",
            "else{tc::TOOL_TAG_INNER_MAX}",
        ] {
            assert!(sf.contains(m), "the tool gate still admits the dead 95-96 band");
        }
    }

    /// m-G3-3: `+N more` markers inside the result budget on all
    /// three truncating tools (ls rows, ps rows, cat bytes).
    #[test]
    fn truncation_markers_inside_budget() {
        let f = flat(&read_anchor(URT));
        for m in [
            "fnemit_more_rows(",
            "fnemit_more_bytes(out:&mut[u8],n:&mutusize,mutmore:u64)",
            "m[0]=b'+'",
            "b\"more\\n\"",
            "*more+=1",
            "emit_more_rows(out,&mutn,&mutrows,&mutmore,&starts)",
            "emit_more_bytes(out,&mutn,more)",
            "d3::D3_VFS_SEEK_END",
        ] {
            assert!(f.contains(m), "truncation-marker shape missing {m}");
        }
    }

    /// m-G3-4: the ask sink reassembles split multibyte sequences —
    /// `<nutf8>` is per decode unit, never per 8-byte chunk.
    #[test]
    fn sink_reassembles_utf8_units() {
        let f = flat(&read_anchor(ASK));
        for m in [
            "structUtf8Sink{pending:[u8;4],plen:usize,}",
            "fnwrite(&mutself,mutv:&[u8])",
            "fnflush(&mutself)",
            "letmututf8=Utf8Sink::new()",
            "utf8.write(b)",
            "utf8.flush()",
        ] {
            assert!(f.contains(m), "utf8-sink shape missing {m}");
        }
    }

    /// m-G3-5: the provenance witness — the ring carries the persist
    /// tag and RESUME refuses a file the domain cannot witness.
    #[test]
    fn ascr_provenance_witness() {
        let src = read_anchor(ASSISTANT);
        let f = flat(&src);
        for m in [
            "fnxscr_tag(sid:u32,parts:&[&[u8]])->u64",
            "fnhist_witness(sid:u32)->Option<u64>",
            "XSCR_RESUME_REFUSEDcause=forgery",
            "fnhist_ring_push(sid:u32,tag:u64)",
        ] {
            assert!(f.contains(m), "witness shape missing {m}");
        }
        // The tag commits only inside the persist Ok arm; the witness
        // check gates the resume Ok.
        assert_in_order(
            &src,
            &[
                "fn persist_transcript",
                "record_last_sid(s.owner, s.sid)",
                "hist_ring_push(",
            ],
        );
        let witness = pos(&src, "hist_witness(lsid) !=");
        let ok = pos(&src, "Ok(Some((turns, pair_len, lsid)))");
        assert!(witness < ok, "the witness check must gate the Ok");
    }

    /// Contract-doc honesty: the namespace-bound and provenance
    /// paragraphs are recorded verbatim in the wire doc.
    #[test]
    fn contract_doc_records_bound_and_witness() {
        let f = flat(&read_anchor(CONTRACT));
        for m in [
            "Transcriptnamespacebound(M-G3-1)",
            "ring-bounded",
            "cause=lineage-gap",
            "Persisted-artifactprovenance(m-G3-5)",
            "cause=forgery",
            "notaMAC",
        ] {
            assert!(f.contains(m), "contract doc missing {m}");
        }
    }

    /// n-G3-1/2: the ask buffers carry the convention's named consts
    /// and the bound-layering comment records the parse-vs-exec rule.
    #[test]
    fn named_consts_and_bound_layering_comment() {
        let f = flat(&read_anchor(ASK));
        for m in [
            "[0u8;tc::TOOL_RESULT_MAX]",
            "[0u8;tc::TOOL_CALL_MAX]",
            "[0u8;ac::ASSIST_MAX_PROMPT_BYTESasusize]",
        ] {
            assert!(f.contains(m), "named-const buffer missing {m}");
        }
        let tf = flat(&read_anchor(TOOLCALL));
        assert!(
            tf.contains("eachboundrefusesatthelayerthatowns"),
            "the bound-layering comment moved"
        );
    }

    /// n-G3-3: the census detail uses the `tN` form and the count
    /// greps the two halves of the real `[ASK] tN TOOL_LIVE tag=`
    /// lines; the T20/T21 evidence markers gate CHAIN_G.
    #[test]
    fn runner_census_fixed_and_t20_t21_chained() {
        let r = read_anchor(RUNNER);
        for m in [
            "\"[ASK] t1 TOOL_LIVE tag=\"",
            "grep -aF '[ASK]' \"$scan_log\" | grep -acF 'TOOL_LIVE tag='",
            "\"XSCR_SAVE_REFUSED cause=lineage-gap\"",
            "\"[ASSIST] T20c foreign-create ok\"",
            "\"[ASSIST] T20e foreign-untouched ok\"",
            "\"XSCR_RESUME_REFUSED cause=forgery\"",
            "\"[ASSIST] T21 forged-transcript refused ok\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
        // Re-aim (u5): the reclaim's file renders the epoch-tagged
        // sid (slot0, mint4) — admits either literal at
        // equal-or-greater strength.
        assert!(
            r.contains("\"XSCR_RECLAIM file=assist_history_4\"")
                || r.contains("\"XSCR_RECLAIM file=assist_history_769\""),
            "runner missing the T20b reclaim marker"
        );
        // The evidence order: T20 markers precede T21's refuse.
        assert_in_order(
            &r,
            &[
                "\"[ASSIST] T20 namespace-bound ok\"",
                "\"XSCR_RESUME_REFUSED cause=forgery\"",
            ],
        );
        // The T20/T21 legs exist in the domain's evidence session.
        let af = flat(&read_anchor(ASSISTANT));
        for m in [
            "T20breclaim-oldestok",
            "T20cforeign-createok",
            "T20dlineage-gaprefused+healedok",
            "T20eforeign-untouchedok",
            "T20namespace-boundok",
            "T21forged-transcriptrefusedok",
        ] {
            assert!(af.contains(m), "evidence leg missing {m}");
        }
    }

    // ── the corrective-artifact conventions ────────────────────────

    /// The `G-corr-3` row is the ledger's last and carries its
    /// verdict, the finding ids, the commit prefix, and the sidecar.
    #[test]
    fn corr3_row_carries_verdict_and_dispositions() {
        let ledger = g_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| G-corr-3 |") )
            .expect("ledger missing the G-corr-3 row");
        for needle in [
            "M-G3-1",
            "m-G3-1",
            "m-G3-2",
            "m-G3-3",
            "m-G3-4",
            "m-G3-5",
            "n-G3-1",
            "n-G3-4",
            "ai g-corr-3:",
            "g-corr-3.cmd.txt",
            "ai/g-corr-3",
        ] {
            assert!(row.contains(needle), "G-corr-3 row missing `{needle}`");
        }
    }

    /// The sidecar exists and carries the audit convention's fields.
    #[test]
    fn sidecar_present_with_convention_fields() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g-corr-3",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
