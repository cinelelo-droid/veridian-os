//! Track G5 (ai/g5-realmodel): a real small instruct model answering
//! on TCG — `klosax/tinyllamas-stories-260k` (llama arch, all-F32,
//! 291,264 params, vocab 512) staged vfs→mem_grant→domain map, then
//! `GgufFile::parse` → `SpmTokenizer` (score-merged BPE, byte
//! fallback) → `GgufModel` forward → `Engine` greedy decode →
//! detokenized text on the ASSIST NEXT pull.
//!
//! R-AI-3: the claim is real text on T evidence — the G4-fabricated
//! stub engine (`TinyTransformer` + `t<id> ` alphabet) is REMOVED, not
//! hidden behind a flag. R-AI-4: weights AND the per-session KV rings
//! live inside the declared 4 MiB grant — the carve is bound-checked
//! against ASSISTANT_WEIGHT_BYTES before a session can open.
//!
//! Pins: the assistant's real-model wiring (staged-blob handoff,
//! tokenizer field requirements, KV carve bounds, fail-closed absent
//! markers), the engine's gguf_model/spm surfaces, the fixture
//! checksum note, the `--model-file` tool path, and the G5 runner's
//! composition + expected token text.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const ASSISTANT_SRC: &str = "assistant/src/main.rs";
    const ASSISTANT_TOML: &str = "assistant/Cargo.toml";
    const DECODE_GGUF: &str = "assist_engine/decode/src/gguf_model.rs";
    const DECODE_LIB: &str = "assist_engine/decode/src/lib.rs";
    const TOK_SPM: &str = "assist_engine/tokenizer/src/spm.rs";
    const TOK_LIB: &str = "assist_engine/tokenizer/src/lib.rs";
    const D1_TOOL: &str = "tools/build_d1_disk.py";
    const G5_RUNNER: &str = "tools/run-g5-realmodel-tcg.sh";
    const FIXTURE_SUMS: &str = "assist_engine/fixtures/SHA256SUMS.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            prev = idx + m.len();
        }
    }

    /// The stub is gone — no fabricated weights, no `t<id> ` render
    /// alphabet, no byte-identity codec. (Absence pins matter as much
    /// as presence.)
    #[test]
    fn stub_engine_removed() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        for gone in [
            "TinyTransformer",
            "MODEL_SEED",
            "fabricate(",
            "WeightPlan",
        ] {
            assert!(
                !src.contains(gone),
                "stub engine remnant still present: {gone}"
            );
        }
    }

    /// The staged blob hands to the provider: `STAGED` is published by
    /// stage_weights' successful parse arm, and the provider builds
    /// GgufModel + SpmTokenizer over it — fail-closed markers for every
    /// refusal.
    #[test]
    fn real_model_load_path() {
        let src = read_anchor(ASSISTANT_SRC);
        let staged = flat(&between(&src, "fn stage_weights()", "fn call_words("));
        assert!(
            staged.contains("*(&rawmutSTAGED)=Some(staged)"),
            "the staged slice must reach the provider through STAGED"
        );
        let load = flat(&between(&src, "fn load_real_model(", "extern \"C\" fn provider_server"));
        assert_in_order(
            &load,
            &[
                // Codec dispatch reads the tokenizer/meta FIRST (G7):
                // the carve math depends on the codec family, so the
                // tokenizer probe precedes `GgufModel::load`.
                "GgufFile::parse",
                "f.tokenizer()",
                "b\"llama\"",
                "ASSISTANT_WEIGHT_BYTES", // the KV carve bound check
                "GgufModel::load",
                "GgufArena{row:",
                "ScratchPlan::for_config",
                "collect_str_into",
                "MODEL_EOS",
                "tokenizer.ggml.scores",
                "SpmVocab::new",
                "SpmTokenizer::new",
                "KV_OFF",
                "KV_BUF_WORDS",
                "*(&rawmutMODEL)=Some(model)",
            ],
        );
        for marker in [
            "reason=gguf-load",
            "reason=vocab-over-cap",
            "reason=dims-meta",
            "reason=tk-model-not-spm",
            "reason=tk-model-not-bpe",
            "reason=tk-fields",
            "reason=tk-len",
            "reason=kv-over-grant",
            "ASSIST_MODEL_ABSENT",
            "ASSIST_MODELname=",
        ] {
            assert!(load.contains(marker), "load leg missing {marker}");
        }
    }

    /// The KV rings are grant-carved, per-session, bound-checked — the
    /// budget wall moves, the declared grant stays the budget.
    #[test]
    fn kv_carve_inside_grant() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        let carve = between(
            &src,
            "fnkv_bufs(i:usize)",
            "fnnew_engine(i:usize)",
        );
        for token in [
            "KV_BUF_WORDS",
            "ASSISTANT_WEIGHT_BASE",
            "from_raw_parts_mut",
            "2*i",
            "2*i+1",
        ] {
            assert!(carve.contains(token), "kv_bufs missing {token}");
        }
        assert!(
            src.contains("fail_on_context_full:true"),
            "R-AI-4: the ring refuses over-capacity, never wraps"
        );
        // G7: ctx capacity is `ctx_cap` — the model's context_length
        // when the grant's slack carries it, the carve-bounded value
        // otherwise (slack/per_tok — every byte inside the grant).
        for token in ["ctx_cap", "slack/per_tok", "scratch_const"] {
            assert!(src.contains(token), "grant-bounded ctx missing {token}");
        }
    }

    /// The wire path is the real codec now: encode via SpmTokenizer
    /// with BOS, decode per-piece with truncation, and the generated
    /// marker byte-records the emitted ids.
    #[test]
    fn real_codec_and_evidence_leg() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        let enc = between(&src, "fnencode_prompt(", "fnrender_out(");
        assert!(
            enc.contains("t.encode_into(bytes,syms,ids,true)"),
            "SPM path: encode runs the score-merge codec with BOS"
        );
        assert!(
            enc.contains("encode_bpe_spliced(t,bytes,syms,ids)"),
            "BPE path: the ChatML splice drives encode"
        );
        let ren = between(&src, "fnrender_out(", "fngenerate(");
        assert!(ren.contains("decode_into"), "decode emits real text");
        let ev = between(&src, "fnevidence_session()", "ASSIST_EVIDENCE_PASS");
        // The SPM leg's prompt lives in `prompt_req` (extracted — the
        // BPE leg shares the pull); pin the canonical opener there.
        let preq = between(&src, "fnprompt_req(sid:u32)", "fnsend_prompt_chunks");
        assert!(
            preq.contains("b\"Onceuponatime\"") && preq.contains("(48<<32)"),
            "the SPM evidence prompt is the stories260k canonical opener, 48 tokens"
        );
        // The BPE leg drives the fully-templated ChatML string over
        // PROMPT_CHUNK + COMMIT — the caller templating, the domain
        // splicing CONTROL specials verbatim.
        assert!(
            ev.contains("b\"<|im_start|>user\\nWhatisamicrokernel?<|im_end|>\\n<|im_start|>assistant\\n\""),
            "the instruct prompt is the templated ChatML question"
        );
        assert!(
            ev.contains("send_prompt_chunks(sid,prompt)")
                && ev.contains("ac::ASSIST_OP_PROMPT_COMMIT"),
            "the instruct leg stages via chunked prompt + commit"
        );
        assert!(
            src.contains("print(\"ids=\")"),
            "the generated marker byte-records the emitted id stream"
        );
        assert!(
            src.contains("ASSIST_GEN_FAILreason=no-model"),
            "generation without a staged model fails closed, named"
        );
    }

    /// Engine surface pins: GgufModel reads the real llama tensor set
    /// and SwiGLU FFN; SpmTokenizer is the score-merged byte-fallback
    /// codec the model's `llama` tokenizer needs.
    #[test]
    fn engine_op_surfaces() {
        let g = flat(&read_anchor(DECODE_GGUF));
        for token in [
            "llama.embedding_length",
            "llama.block_count",
            "llama.attention.head_count",
            "attn_q.weight",
            "ffn_gate.weight",
            "token_embd.weight",
            "rmsnorm",
            "push_token",
            "rope",
            "arena.ff2",
        ] {
            assert!(g.contains(token), "gguf_model missing {token}");
        }
        // RoPE applies to consecutive pairs (i, i+1) stepping by 2 —
        // the llama order the NumPy reference verified.
        assert!(
            g.contains("(head[i],head[i+1])"),
            "rope pairs are consecutive, not rotate_half"
        );
        let s = flat(&read_anchor(TOK_SPM));
        for token in [
            "score",
            "copy_within(j+2..n,j+1)",
            "byte",
            "0xNN",
        ] {
            assert!(s.contains(token), "spm missing {token}");
        }
        // Linked, not copy-pasted.
        let toml = flat(&read_anchor(ASSISTANT_TOML));
        assert!(
            toml.contains("assistant-tokenizer={path='../assist_engine/tokenizer'"),
            "assistant links assistant-tokenizer"
        );
        let lib = flat(&read_anchor(DECODE_LIB));
        assert!(lib.contains("pubmodgguf_model"));
        let tlib = flat(&read_anchor(TOK_LIB));
        assert!(tlib.contains("pubmodspm") && tlib.contains("SpmTokenizer"));
    }

    /// The committed fixture + checksum + the D1 tool's --model-file
    /// path + the G5 runner's composition (real file, pinned bytes,
    /// the generated-text marker chain).
    #[test]
    fn fixture_tooling_and_runner() {
        let sums = flat(&read_anchor(FIXTURE_SUMS));
        assert!(
            sums.contains("3c4a7c3a8313e00ae6a6b64df717828f4ba18391ea31ffb01abe9a2c4f7bb9a9"),
            "stories260k.gguf sha256 pinned"
        );
        let tool = flat(&read_anchor(D1_TOOL));
        for token in ["--model-file", "model.gguf", "Path(model_file).read_bytes()"] {
            assert!(tool.contains(token), "build_d1_disk missing {token}");
        }
        let run = flat(&read_anchor(G5_RUNNER));
        for token in [
            "run-g5-realmodel-tcg.sh",
            "--model-fileassist_engine/fixtures/stories260k.gguf",
            "WGT_STAGEDbytes=1185344",
            "name=tinyllamas-stories-260k",
            "params=292800",
            "ASSIST_MODELname=",
            "T5pull-doneout=",
            "ASSIST_EVIDENCE_PASS",
        ] {
            assert!(run.contains(token), "G5 runner missing {token}");
        }
        // The expected real text, byte-for-byte — the TCG pin is the
        // host-pinned stream.
        assert!(
            run.contains("littlegirlnamedLily"),
            "the pinned generated text"
        );
    }
}
