//! Track G.9 (ai/g9-multiturn): the personal-assistant leg — multi-turn
//! conversation + persisted history on the ASSIST domain.
//!
//! Pins: the v2 contract-internal wire extension (op appended past the
//! reply band, flag alphabet closed, VB1 negotiation untouched), the
//! session's bounded turn history and its named eviction paths, the
//! ChatML render splice, the tmpfs transcript round-trip through the
//! normal D3 write path (never a kernel door), the strict untrusted-
//! transcript parse with typed refusals, the v2-vs-v1 generate
//! dispatch, the `user/ask` and shell client shapes, the conformance
//! suite's v2 legs, and the TCG evidence runner's chain.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const USER_ASK: &str = "user/ask/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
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

    /// (i) The wire extension is contract-internal: SAVE continues the
    /// op sequence past the reply band, the HELLO flag alphabet is
    /// closed, and the version bump is SPAWN-style VB1 — MIN stays 1
    /// so a v1 client still negotiates.
    #[test]
    fn contract_v2_extension_shape() {
        let f = flat(&read_anchor(CONTRACT));
        for m in [
            "ASSIST_VERSION:u16=2",
            "ASSIST_VERSION_MIN:u16=1",
            "ASSIST_VERSION_MAX:u16=2",
            "ASSIST_OP_SAVE:u64=0x5e",
            "ASSIST_FLAG_RESUME:u64=1<<0",
            "ASSIST_FLAGS_KNOWN:u64=ASSIST_FLAG_RESUME",
            "ASSIST_MAX_TRANSCRIPT_BYTES",
            "ASSIST_REQUEST_OPS_V2",
            "\"SAVE\"",
        ] {
            assert!(f.contains(m), "contract missing {m}");
        }
        // The v1 ops table must be untouched (SPAWN-style: existing
        // shapes never change).
        for m in [
            "ASSIST_OP_HELLO",
            "ASSIST_OP_PROMPT",
            "ASSIST_OP_CLOSE",
            "ASSIST_ERR_MALFORMED",
            "ASSIST_ERR_UNSUPPORTED_VERSION",
            "ASSIST_ERR_CONTEXT_FULL",
        ] {
            assert!(f.contains(m), "contract lost v1 alphabet {m}");
        }
    }

    /// The session carries the negotiated version plus the packed
    /// turn-history store — bounded by the named constants, sized so a
    /// transcript never overruns the tmpfs write bound.
    #[test]
    fn session_history_store_bounded() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "ver:u16",
            "hist:[u8;HIST_MAX]",
            "hist_len:usize",
            "hist_turns:u32",
            "HIST_MAX",
            "TURN_HDR:usize=4",
            "XSCR_HDR:usize=8",
            "XSCR_MAGIC",
            "XSCR_PREFIX:&[u8]=b\"assist_history_\"",
            "TRANSCRIPT_MAX",
            "SPLICE_MAX",
        ] {
            assert!(f.contains(m), "assistant missing bound {m}");
        }
    }

    /// (ii) Eviction is named, whole-turn, and never mid-token: the
    /// store bound drops oldest turns (HIST_DROP), the ctx bound
    /// evicts before decode (HIST_EVICT reason=ctx|store|render), and
    /// the splice render carries turn records in order.
    #[test]
    fn eviction_and_splice_named() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "fnevict_oldest_turn",
            "HIST_EVICTreason=",
            "HIST_DROP",
            "fnrender_splice",
            "fnturn_record_len",
            "IM_START_USER",
            "IM_TO_ASST",
            "generate_v2",
        ] {
            assert!(f.contains(m), "assistant missing {m}");
        }
    }

    /// (iii) Persistence rides the normal D3 write path to tmpfs —
    /// lookup by service name (bounded retries for the bring-up race),
    /// CREATE/WRITE/CLOSE, never a kernel door — and the load side
    /// parses untrusted bytes with typed refusals.
    #[test]
    fn transcript_write_path_is_tmpfs_only() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "fntmpfs_ep",
            "TMPFS_LOOKUP_RETRIES",
            "\"tmpfs\"",
            "fntmpfs_write_file",
            "D3_VFS_CREATE",
            "D3_VFS_WRITE",
            "D3_VFS_CLOSE",
            "fnpersist_transcript",
            "\"XSCR_SAVE\"",
            "\"XSCR_AUTO_SAVE\"",
            "XSCR_SAVE_REFUSEDcause=",
            "fnload_transcript",
            "XSCR_RESUME_REFUSEDcause=",
            "XSCR_RESUMEturns=",
        ] {
            assert!(f.contains(m), "assistant missing {m}");
        }
        // The load parse is the G-corr discipline: the walk is bounded
        // by the header-declared pair region (pulls pad the last word,
        // so the pulled length is never trusted), every index checked
        // before arithmetic.
        assert!(f.contains("turn_record_len(&buf[..end],off)"));
        assert!(f.contains("XSCR_HDR+pair_len>len"));
    }

    /// (ii)+(iii) The dispatch gate: SAVE is version-bound
    /// (unsupported-version under a v1 epoch), RESUME loads before the
    /// mint (no half-open session over unverified bytes), RESET clears
    /// history, CLOSE auto-persists.
    #[test]
    fn dispatch_v2_discipline() {
        let f = flat(&read_anchor(ASSISTANT));
        assert_in_order(
            &f,
            &[
                "ASSIST_OP_HELLO=>",
                "letflags=w[3];",
                "ASSIST_FLAGS_KNOWN!=0",
                "ver<2&&flags!=0",
                "w[4]|w[5]|w[6]|w[7]!=0",
                "find_owner(tid)",
                "load_transcript(tid)",
            ],
        );
        for m in [
            "ASSIST_OP_SAVE=>",
            "s.ver<2",
            "ASSIST_ERR_UNSUPPORTED_VERSION",
            "s.hist_len=0",
            "s.hist_turns=0",
        ] {
            assert!(f.contains(m), "assistant missing {m}");
        }
    }

    /// The in-domain evidence legs exist and print the greppable
    /// markers the runner chains.
    #[test]
    fn evidence_legs_present() {
        let f = flat(&read_anchor(ASSISTANT));
        for m in [
            "T14bounds",
            "T15hello-v2sid=",
            "T16ctx-evictlegsdone",
            "T17savebytes=",
            "T18resumeok",
            "T19malformed-transcriptrefusedok",
            "SPLICEturns=",
            "XSCR_RESUMEnone",
        ] {
            assert!(f.contains(m), "assistant missing {m}");
        }
    }

    /// (iv) The spawned client drives the full v2 flow: v2 HELLO, two
    /// turns, SAVE, CLOSE, RESUME hello, a third turn.
    #[test]
    fn user_ask_client_shape() {
        let f = flat(&read_anchor(USER_ASK));
        assert_in_order(
            &f,
            &[
                "hello(ep,ac::ASSIST_FLAG_RESUME)",
                "ask_turn(ep,sidasu32,ASK_T1",
                "ask_turn(ep,sidasu32,ASK_T2",
                "ASSIST_OP_SAVE",
                "ASSIST_OP_CLOSE",
                "[ASK]closed",
                "[ASK]emitted=",
            ],
        );
        for m in ["savebytes=", "resume-refused", "closed"] {
            assert!(f.contains(m), "user/ask missing marker {m}");
        }
    }

    /// The shell keeps one persistent conversation sid: probe the
    /// live sid, mint RESUME on first use, SAVE after every turn,
    /// never CLOSE between asks.
    #[test]
    fn shell_persistent_conversation() {
        let f = flat(&read_anchor(SHELL));
        assert_in_order(
            &f,
            &[
                "staticmutASK_SID:u32=0;",
                "ASSIST_OP_ABORT",
                "ASSIST_ERR_BAD_SID",
                "ASSIST_FLAG_RESUME",
                "ASSIST_OP_SAVE",
            ],
        );
    }

    /// The conformance oracle covers v2: version-bound SAVE, closed
    /// flag alphabet, context carriage, reset, round-trip + autosave,
    /// absent-resume — and the mutation self-checks exist.
    #[test]
    fn conformance_v2_legs_and_pin() {
        let f = flat(&read_anchor(MODEL));
        for m in [
            "ver:u16",
            "hist:Vec<Turn>",
            "saved:BTreeMap<u64,Vec<Turn>>",
            "SaveOnV1",
            "LooseHelloFlags",
            "ASSIST_OP_SAVE=>",
            "transcript_bytes",
        ] {
            assert!(f.contains(m), "model missing {m}");
        }
        let c = flat(&read_anchor(CASES));
        for m in [
            "save-on-v1-refusal",
            "hello-flags-closed",
            "save-empty-ack",
            "multiturn-context",
            "reset-clears-history",
            "save-roundtrip-resume",
            "close-autosave-resume",
            "resume-absent-fresh",
            "resume-owner-isolation",
            // CASE_COUNT grows as later lanes append legs — G.11
            // added the six tool-convention legs (34 → 40).
            "CASE_COUNT:usize=49",
        ] {
            assert!(c.contains(m), "cases missing {m}");
        }
        let e = read_anchor(EXPECTED);
        assert!(e.contains("ASSIST-CONF v2 provider=model"));
        assert!(e.contains("summary\tpass=49 fail=0"));
    }

    /// The TCG runner exists, runs the manifest through the same
    /// scripted pipeline, and chains the G9 markers in order — under
    /// the per-session namespace the transcript name is resolved from
    /// the SAVE markers, never hard-coded.
    #[test]
    fn runner_shape_and_chain() {
        let f = flat(&read_anchor(RUNNER));
        for m in [
            "assist_history_",
            "run ask",
            "CHAIN_G9",
            "scan_nth_chain",
            "wait_nth_marker",
            "xscr_file_nth",
            "XSCR_RESUME_REFUSED",
            "GARBAGE9",
        ] {
            assert!(f.contains(&flat(m)), "runner missing {m}");
        }
    }
}
