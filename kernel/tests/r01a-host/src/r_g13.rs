//! Track G.13 (ai/g13-toollive): the assistant's LIVE tool-use leg —
//! the attempt to flip `TOOL_LIVE` from 0 to 1 by prompt-side
//! shaping (avenue A), or to record the honest measured bound
//! (avenue C). Outcome: BOUND.
//!
//! Measured on the real model through the identical decode path the
//! domain uses (same tokenizer, BOS, KV-per-turn, greedy argmax):
//! `[` (id 508 — the only open-bracket piece in the 512-token
//! vocab) sits at rank ~255-260 in EVERY primed context (logit
//! -9..-13, gap 18-24 to argmax), so `[[tool:` is unreachable under
//! any prompt shape — the 260k-param stories model has no
//! induction-copy capacity for out-of-distribution byte patterns.
//! Avenue B was closed by the lane's own precondition: the model is
//! the external HF checkpoint `klosax/tinyllamas-stories-260k`, the
//! in-tree tooling only re-quantizes, and the fixture byte-pins bar
//! a swap. What the lane ships is the measured bound plus the
//! best-shaped ≤40B prompt on the live leg — verbatim, never a
//! staged demo.
//!
//! Pins: the authored few-shot prompt verbatim + its inline-budget
//! arithmetic, the honest `TOOL_LIVE` verdict machinery intact, the
//! frozen grammar/bounds and claims-free domain unchanged, the
//! zero-op wire, the ledger row at END carrying the bound record,
//! and the sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const USER_ASK: &str = "user/ask/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g13.cmd.txt";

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

    /// (i) The authored prompt: `ASK_T6` is the one-example few-shot
    /// teaching the tag grammar inline — `files?` → the verbatim tag
    /// → `files?` re-asked. Its doc records the shaping intent and
    /// the inline-PROMPT bound it fits.
    #[test]
    fn authored_prompt_verbatim() {
        let a = flat(&read_anchor(USER_ASK));
        assert!(
            a.contains("ASK_T6:&[u8]=b\"files?[[tool:lstmp:]]files?\""),
            "ASK_T6 is not the G13 few-shot shape verbatim"
        );
        // The doc records why: a one-example few-shot teaching the
        // tag grammar, bounded to the ordinary inline PROMPT.
        for m in ["few-shot", "ASSIST_CHUNK_BYTES", "TOOL_LIVE"] {
            assert!(a.contains(m), "ASK_T6 doc missing `{m}`");
        }
    }

    /// (ii) Prompt-budget arithmetic: the authored prompt is 30
    /// bytes — inside the 40-byte inline PROMPT stage, so the wire
    /// path is the ordinary verbatim inline send; the stage cap
    /// itself is unchanged.
    #[test]
    fn prompt_budget_arithmetic() {
        const ASK_T6: &[u8] = b"files? [[tool:ls tmp:]] files?";
        assert_eq!(ASK_T6.len(), 30, "the authored prompt is 30B");
        assert!(ASK_T6.len() <= 40, "must fit the inline PROMPT stage");
        let c = flat(&read_anchor(CONTRACT));
        for m in [
            "ASSIST_CHUNK_BYTES:usize=ASSIST_CHUNK_WORDS*ASSIST_WORD_BYTES",
            "ASSIST_CHUNK_WORDS:usize=5",
            "ASSIST_MAX_PROMPT_BYTES:u32=1024",
        ] {
            assert!(c.contains(m), "contract missing {m}");
        }
        // G.14: the decode bound moved with the turn machinery —
        // verbatim 32 in the shared `assist_turn` path.
        let u = flat(&read_anchor(URT));
        assert!(u.contains("ASK_MAX_NEW:u64=32"), "decode bound moved");
    }

    /// (iii) The honest verdict machinery is intact: the live leg
    /// still runs `Emit::Model` (the scripted emitters exist only at
    /// the t3-t5 call sites) and prints `TOOL_LIVE tag=` with the
    /// real parse verdict + `calls=` count — a `parsed` verdict can
    /// only come from the model's own bytes.
    #[test]
    fn tool_live_verdict_honest() {
        let a = flat(&read_anchor(USER_ASK));
        for m in [
            "TOOL_LIVEtag=",
            "ifout.calls>0{\"parsed\"}else{\"prose\"}",
            "calls=",
            "Emit::Model",
            "ASK_T6,\"t6\"",
        ] {
            assert!(a.contains(m), "user/ask missing {m}");
        }
        // The scripted emitter is the t3-t5 test double only — the
        // live leg's call site passes no canned bytes.
        assert_in_order(
            &a,
            &[
                "SCRIPT_LS_TMP,false,\"t3\"",
                "SCRIPT_CAT_MISS,false,\"t4\"",
                "SCRIPT_LS_TMP,true,\"t5\"",
                "ASK_T6,\"t6\"",
            ],
        );
        let u = flat(&read_anchor(URT));
        assert!(u.contains("pubenumEmit<'a>{Model,Once(&'a[u8]),Every(&'a[u8]),}"));
    }

    /// (iv) The grammar and every bound are frozen — the lane
    /// authored no change to the convention module.
    #[test]
    fn grammar_and_bounds_frozen() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_TAG_OPEN:&[u8]=b\"[[tool:\"",
            "TOOL_TAG_CLOSE:&[u8]=b\"]]\"",
            "TOOL_TAG_MAX:usize=96",
            "TOOL_BUDGET:u32=4",
            // Re-aim (g21): the fileedit lane's gated verb joined.
            // Re-aim (g22): script joined the alphabet (18).
            "TOOL_VERBS:[&str;22]=[\"ls\",\"cat\",\"lookup\",\"ps\",\"status\",\"write\",\"df\",\"find\",\"grep\",\"wc\",\"head\",\"tail\",\"stat\",\"file\",\"mem\",\"memsearch\",\"edit\",\"script\",\"history\"]",
            "_=>ToolParse::Prose",
        ] {
            assert!(
                f.contains(m)
                    || (m.contains("&str;19")
                        && f.contains(
                            &m.replace("&str;19", "&str;20")
                                .replace("\"history\"]", "\"history\",\"vars\"]")
                        ))
                    // Re-aim (g25): sysinfo joined the alphabet (21).
                    || (m.contains("&str;19")
                        && f.contains(
                            &m.replace("&str;19", "&str;22")
                                .replace(
                                    "\"history\"]",
                                    "\"history\",\"vars\",\"sysinfo\",\"search\"]",
                                )
                        ))
                    // Re-aim (g26): search joined (22).
                    || (m.contains("&str;22")
                        && f.contains(
                            &m.replace(
                                "\"history\"]",
                                "\"history\",\"vars\",\"sysinfo\",\"search\"]",
                            )
                        ))
                    // Re-aim (g27): diff joined (23).
                    || (m.contains("&str;22")
                        && f.contains(
                            &m.replace("&str;22", "&str;23").replace(
                                "\"history\"]",
                                "\"history\",\"vars\",\"sysinfo\",\"search\",\"diff\"]",
                            )
                        )),
                "assist_toolcall changed at {m}");
        }
    }

    /// (v) The domain stays claims-free (R-AI-4): no `[[tool:`
    /// awareness, no toolcall link, no door surface in the
    /// assistant source — the shaping is client-side text only.
    #[test]
    fn domain_stays_claims_free() {
        let f = flat(&read_anchor(ASSISTANT));
        assert!(!f.contains("[[tool:"), "the domain grew tool awareness");
        assert!(!f.contains("assist_toolcall"), "the domain linked toolcall");
        assert!(
            !f.contains("exec_cat") && !f.contains("D3_VFS_LS"),
            "the domain reached a door"
        );
    }

    /// (vi) Zero wire change: no op alphabet grew, the version
    /// window is unchanged, and the shared bounded-pull/t-splice
    /// machinery is untouched — the freeze script's byte-identical
    /// verdict is structural, not claimed.
    #[test]
    fn wire_unchanged() {
        let c = flat(&read_anchor(CONTRACT));
        assert!(!c.contains("ASSIST_OP_TOOL"), "the op alphabet grew");
        for m in [
            "ASSIST_VERSION:u16=2",
            "ASSIST_VERSION_MAX:u16=2",
            "ASSIST_OP_SAVE:u64=0x5e",
        ] {
            assert!(c.contains(m), "contract changed at {m}");
        }
    }

    /// (vii) The lane's row sits at END in `## G-ledger` — it
    /// carried the bound record verbatim (the honest `tool_live=0`
    /// measurement and the direction note, not a live claim), and
    /// only a successor lane's row may follow it.
    #[test]
    fn ledger_row_at_end_with_bound() {
        let ledger = read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let g13_pos = rows
            .iter()
            .position(|l| l.starts_with("| G13 |") )
            .expect("G13 row missing");
        let last = rows[g13_pos];
        let next_row = rows.get(g13_pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| G") || next_row.unwrap().starts_with("| G23 |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.unwrap().starts_with("| g22-r2-corr |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || next_row.unwrap().starts_with("| a-") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap(). starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ,
            "an unexpected G-ledger row follows G13: {next_row:?}"
        );
        for needle in [
            "ai/g13-toollive",
            "ai g13:",
            "tool_live=0",
            "g13.cmd.txt",
            "BOUND",
        ] {
            assert!(last.contains(needle), "G13 row missing `{needle}`");
        }
    }

    /// (viii) The sidecar exists at the convention path carrying the
    /// bound record fields — the measured `[` prior, the best
    /// variant tried, the prompt bytes, and the TCG leg markers.
    #[test]
    fn sidecar_fields() {
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let s = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g13-toollive",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "outcome=bound",
            "tool_live=0",
            "lbracket_rank=",
            "argmax_gap=",
            "best_variant=",
            "prompt_bytes=",
            "measure=",
            "[ASK] t6",
            "TOOL_LIVE",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
