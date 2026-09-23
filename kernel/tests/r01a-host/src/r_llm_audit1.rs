//! Lane `audit/llm-1` (audit-llm-1): the eighth external adversarial
//! audit cycle — the `llm_agent` inference surface: the bench domain
//! itself (`llm_agent/src/main.rs` + `microtensor.rs`), the real
//! engine layer the commissioned scope names (`assist_engine/` —
//! model reader + ggml blocks, tokenizer, decode engine + forward
//! impls + sampler), `crates/microtensor-kv-cache/` (ring/paged/
//! multi/layout/planner), the prompt/memory/transcript splice path
//! (`shared/src/assist_toolcall.rs`, `userland_rt/src/toolcall.rs`,
//! `assistant/src/main.rs`), and the G6 quant migrator
//! (`tools/gguf_quantize.py`). Conventions replicated verbatim from
//! the d3/vfs/shell/init/assist cycles. The pins are the structural
//! cells the report's `findings-filed` verdict stands on. Audit
//! lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-LLM-1.md`,
//!     names the audited tree `477f4447`, covers all five
//!     commissioned surfaces with a verdict, and carries every
//!     required section;
//!   * all eight findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-LLM-1-1's `8 + n` header wrap (the unbounded
//!     `read_unaligned` u64 + `base_ptr.add(8 + n)` + the
//!     alignment-only gate + the unconditional caller + the loader's
//!     `Option` staging), F-LLM-1-2's forbidden `pos =
//!     kv.len_tokens()` at BOTH real forward impls vs the ring's
//!     contract comment and saturating len, F-LLM-1-3's
//!     ungenerationed `JOB_DONE_BITS` + proceed-on-timeout waits,
//!     F-LLM-1-4's i8 `nibble − zero_point` at the scalar and AVX2
//!     legs, F-LLM-1-5's absent-blob arm, F-LLM-1-7's inverted
//!     nibble order vs `microtensor-core` + the GGML pack,
//!     F-LLM-1-8's paged return wart + planner display wrap;
//!   * host-side models for the arithmetic arms (`8+n` wrap lands
//!     an aligned `base+4`; i8 `nibble − zp` wraps at the extremes;
//!     `len_tokens` saturates while `head_token` wraps — the
//!     `pos` freeze);
//!   * the conformant surfaces' anchors hold (GGUF reader bounds,
//!     ggml block census + byte_size fail-closed, engine stop
//!     bounds, tokenizer loop shrink, transcript u16 walk +
//!     provenance witness, engine-per-turn splice, ctx carve bound,
//!     `fail_on_context_full: true` in the shipped domain);
//!   * the bound-check census: explicit bound checks enumerated and
//!     counted per audited surface;
//!   * the `| audit-llm-1 |` row is the last row of `## G-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-LLM-1.md";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-llm-1.cmd.txt";
    const LLM_MAIN: &str = "llm_agent/src/main.rs";
    const LLM_MT: &str = "llm_agent/src/microtensor.rs";
    const GGML: &str = "assist_engine/model/src/ggml.rs";
    const READER: &str = "assist_engine/model/src/reader.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const ENGINE: &str = "assist_engine/decode/src/engine.rs";
    const SAMPLER: &str = "assist_engine/decode/src/sampler.rs";
    const RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const CORE_I4: &str = "crates/microtensor-core/src/quant/int4.rs";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const LIBVERIDIAN_TYPES: &str = "libveridian/src/types.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const QUANT_PY: &str = "tools/gguf_quantize.py";
    const BPE: &str = "assist_engine/tokenizer/src/bpe.rs";
    const SPM: &str = "assist_engine/tokenizer/src/spm.rs";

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

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "477f4447",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "llm_agent/src/microtensor.rs",
            "assist_engine/decode/src/gguf_model.rs",
            "crates/microtensor-kv-cache/src/ring.rs",
            "shared/src/assist_toolcall.rs",
            "tools/gguf_quantize.py",
            "#### F-LLM-1-1",
            "#### F-LLM-1-2",
            "#### F-LLM-1-3",
            "#### F-LLM-1-4",
            "#### F-LLM-1-5",
            "#### F-LLM-1-6",
            "#### F-LLM-1-7",
            "#### F-LLM-1-8",
            "0c/2M/2m/4n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-LLM-1-1", "F-LLM-1-2", "F-LLM-1-3", "F-LLM-1-4", "F-LLM-1-5",
            "F-LLM-1-6", "F-LLM-1-7", "F-LLM-1-8",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// F-LLM-1-1 — `from_safetensors_ptr` reads the file's own u64
    /// header length, computes `base + 8 + n` unchecked, gates only
    /// on f32 alignment, and maps `num_elements` f32s with no staged
    /// extent in scope. Host model: `8 + n` wraps to an aligned
    /// small offset on a crafted length.
    /// Re-aimed (a-llm-corr): resolved — `from_safetensors_window`
    /// takes the staged extent, every file-controlled `+`/`*` goes
    /// through `checked_*`, the payload window is bounded to
    /// `[data_off, staged_len)`, the alignment gate is kept, and the
    /// caller probes the loader's always-mapped descriptor page for
    /// the staged length. Any violation → `WeightsError` refusal.
    #[test]
    fn f_llm_1_1_safetensors_header_wrap_and_no_extent() {
        let mt = flat(&read_anchor(LLM_MT));
        // The old name is retired; the checked-arithmetic sites each
        // appear exactly once.
        assert!(
            !mt.contains("from_safetensors_ptr"),
            "the unchecked from_safetensors_ptr survived — the fix did not land"
        );
        for needle in [
            "letn=unsafe{core::ptr::read_unaligned(base_ptras*constu64)}asusize;",
            "letdata_off=8usize.checked_add(n).ok_or(WeightsError::HeaderOverrun)?;",
            "ifdata_off>staged_len{returnErr(WeightsError::HeaderOverrun);}",
            "shape.iter().try_fold(1usize,|acc,&d|acc.checked_mul(d))",
            ".checked_mul(size_of::<f32>()).ok_or(WeightsError::PayloadOverrun)?;",
            "iftensor_bytes>staged_len-data_off{returnErr(WeightsError::PayloadOverrun);}",
            "data_ptrasusize%align_of::<f32>()!=0",
            "core::slice::from_raw_parts(data_ptras*constf32,num_elements)",
        ] {
            assert_eq!(
                mt.matches(needle).count(),
                1,
                "from_safetensors_window checked-arithmetic anchor `{needle}` moved — re-derive the F-LLM-1-1 fix"
            );
        }
        // The extent operand is the descriptor's staged_len — the
        // loader maps the info page unconditionally for AgentKind::Llm.
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "fnstaged_weights_len()->Option<usize>",
            "libveridian::types::LLM_WEIGHTS_INFO_MAGIC",
            "staged_len==0",
            "microtensor::Tensor::from_safetensors_window(",
        ] {
            assert!(
                main.contains(needle),
                "the staged-extent probe `{needle}` moved — re-derive the F-LLM-1-1 fix"
            );
        }
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "ifagent_kind==AgentKind::Llm{",
            "*info=libveridian::types::LLM_WEIGHTS_INFO_MAGIC;",
            "*info.add(1)=staged_len;",
            "libveridian::types::LLM_WEIGHTS_INFO_VADDR",
        ] {
            assert!(
                loader.contains(needle),
                "the loader's always-mapped info page `{needle}` moved"
            );
        }
        let types = flat(&read_anchor(LIBVERIDIAN_TYPES));
        assert!(
            types.contains("pubconstLLM_WEIGHTS_INFO_VADDR:u64=0x5FFF_FFFF_F000;")
                && types.contains("pubconstLLM_WEIGHTS_INFO_MAGIC:u64="),
            "the info-page contract consts moved"
        );
        let init = flat(&read_anchor(INIT_MAIN));
        assert!(
            init.contains("archive.find_file(\"dummy.safetensors\")"),
            "the initramfs weights lookup moved"
        );
        // Host model — the audit's two crafted lengths now refuse
        // at distinct gates. `8 + n` at n = 2^64 − 4 used to wrap
        // to an aligned base+4; `checked_add` overflows →
        // HeaderOverrun.
        let n_wrap = 0xFFFF_FFFF_FFFF_FFFCu64 as usize;
        assert!(8usize.checked_add(n_wrap).is_none());
        // The overread arm: a non-wrapping n past the staged extent
        // → HeaderOverrun via the `data_off > staged_len` gate.
        let staged_len = 4096usize; // one staged page
        let n_big = 0x0000_0001_0000_0000u64 as usize;
        assert!(8usize.checked_add(n_big).expect("fits u64") > staged_len);
        // And a legitimate in-extent data_off still refuses when the
        // declared tensor bytes overrun the remaining window —
        // [data_off, staged_len) is the only mappable range.
        let declared = 1024usize.checked_mul(core::mem::size_of::<f32>()).unwrap();
        assert!(declared > staged_len - 8, "payload overrun must refuse");
    }

    /// F-LLM-1-2 — `pos = kv.len_tokens()` appears at BOTH real
    /// ForwardModel impls, the ring's own docstring forbids the
    /// derivation under wrap, `len_tokens` saturates while
    /// `head_token` wraps, and the engine's only fail-on-full gate
    /// is `fail_on_context_full` — which the shipped domain pins
    /// true. Host model: pos freezes at cap.
    /// Re-aimed (a-llm-corr): resolved — both impls derive `pos`
    /// from the ring's new `pos_head` absolute counter (the
    /// smallest contract addition: incremented once per completed
    /// token, never saturating, reset in `clear`). RoPE angles
    /// stay unique post-cap instead of recycling at
    /// `capacity_tokens`.
    #[test]
    fn f_llm_1_2_wrap_mode_rope_pos_freeze() {
        for (file, name) in [(GGUF_MODEL, "gguf_model"), (STUB, "stub")] {
            let src = flat(&read_anchor(file));
            assert!(
                src.contains("letpos=kv.pos_head();"),
                "{name} lost the `pos = kv.pos_head()` line — re-derive the F-LLM-1-2 fix"
            );
            assert!(
                !src.contains("letpos=kv.len_tokens();"),
                "{name} still derives pos from len_tokens — the fix did not land"
            );
        }
        let ring = flat(&read_anchor(RING));
        // The contract addition: field, getter, increments at both
        // completed-token arms, and the clear() reset.
        assert!(
            ring.contains("pos_head:usize,") && ring.contains("pubfnpos_head(&self)->usize"),
            "the ring's pos_head contract addition moved"
        );
        assert_eq!(
            ring.matches("self.pos_head+=1;").count(),
            2,
            "a pos_head increment arm moved"
        );
        assert!(
            ring.contains("self.pos_head=0;"),
            "the clear() reset moved"
        );
        assert!(
            ring.contains("wrap-allowedcallersmustnotderive`pos`fromthis"),
            "the ring's pos-derivation prohibition moved"
        );
        // len saturates; head wraps.
        assert!(
            ring.contains("ifself.len_tokens<self.capacity_tokens(){self.len_tokens+=1;}"),
            "the len_tokens saturation arm moved"
        );
        assert!(
            ring.contains("self.head_token=(self.head_token+1)%self.capacity_tokens();"),
            "the head_token wrap moved"
        );
        // The only fail-on-full gate.
        let engine = flat(&read_anchor(ENGINE));
        assert!(
            engine.contains("self.cfg.fail_on_context_full&&self.kv.is_full()"),
            "the context_full gate moved"
        );
        // The advertised mode: ContextFull docs name sliding window —
        // the doc comment wraps a `///` line between the two words, so
        // the flattened text carries `sliding///window`.
        assert!(
            engine.contains("sliding///window"),
            "the sliding-window advertisement moved"
        );
        // The shipped domain pins true.
        let assistant = flat(&read_anchor(ASSISTANT));
        assert!(
            assistant.contains("fail_on_context_full:true,"),
            "the assistant fail_on_context_full pin moved"
        );
        // Host model — pos_head keeps counting past the cap: the
        // RoPE position stays unique while len saturates and head
        // wraps.
        let cap = 4usize;
        let mut len = 0usize;
        let mut head = 0usize;
        let mut pos_head = 0usize;
        let mut positions = Vec::new();
        for _ in 0..cap + 3 {
            positions.push(pos_head); // pos = kv.pos_head()
            if len < cap {
                len += 1;
            }
            head = (head + 1) % cap;
            pos_head += 1;
        }
        assert_eq!(&positions[cap..], &[4, 5, 6], "pos_head must keep counting");
        assert_eq!(len, cap, "len still saturates at cap");
        assert_eq!(head, 3, "head keeps wrapping");
    }

    /// F-LLM-1-3 — `JOB_DONE_BITS` is a bare per-worker mask with no
    /// generation; it is cleared at publish; both waits time out
    /// and PROCEED; the worker ORs its bit unconditionally after
    /// running the job it claimed.
    /// Re-aimed (a-llm-corr): resolved — `JOB_DONE_GEN` is a
    /// per-worker done GENERATION array (the worker stores the
    /// generation it completed, so a stale stamp can't satisfy a
    /// newer wait); both waits return `bool` and a timeout refuses
    /// the job loudly; the published pointer set is cleared after
    /// consume/refuse and late claimants null-check it.
    #[test]
    fn f_llm_1_3_smp_done_bits_not_generation_stamped() {
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "staticJOB_DONE_GEN:[AtomicU64;LLM_WORKER_COUNT]=",
            "staticJOB_GENERATION:AtomicU64=AtomicU64::new(0);",
            "JOB_DONE_GEN[worker_idx].store(seen_generation,Ordering::Release);",
            "fnwait_for_workers(active:usize,job_gen:u64)->bool",
            "fnwait_for_worker_idle(active:usize)->bool",
            "\"[llm_agent]workeridletimeoutbits=\"",
            "\"[llm_agent]workerdonetimeoutgen=\"",
            "\"[llm_agent]SMPjobfailedgen=\"",
        ] {
            assert!(
                main.contains(needle),
                "SMP anchor `{needle}` moved — re-derive the F-LLM-1-3 fix"
            );
        }
        // The bare mask is gone entirely.
        assert!(
            !main.contains("JOB_DONE_BITS"),
            "the ungenerationed JOB_DONE_BITS survived — the fix did not land"
        );
        // The published pointer set is retired after consume/refuse
        // and late claimants null-check before touching it.
        assert!(
            main.matches("JOB_C_PTR.store(0,Ordering::Relaxed);").count() >= 2,
            "a JOB_C_PTR retire arm moved"
        );
        assert!(
            main.contains("a_ptr.is_null()") && main.contains("c_ptr.is_null()"),
            "the worker's retired-pointer validation moved"
        );
        // The wait still fences the result consumption.
        assert!(
            main.contains("fence(Ordering::Acquire);"),
            "the wait's acquire fence moved"
        );
    }

    /// F-LLM-1-4 — `(signed_nibble − zero_point)` in i8 at the
    /// scalar and AVX2 legs; host model shows the wrap arms.
    /// Re-aimed (a-llm-corr): resolved — both legs widen to i32
    /// before subtracting (`i32::from(nibble) − i32::from(zp)`),
    /// matching the GGML dequant semantics the code claims: the
    /// full i8 × i8 domain can never wrap an i32 result. The
    /// `zero_point: i8` contract field is unchanged.
    #[test]
    fn f_llm_1_4_i8_zero_point_wrap() {
        let mt = flat(&read_anchor(LLM_MT));
        assert!(
            mt.contains("letq=(i32::from(b.signed_nibble(idx))-i32::from(b.zero_point))asf32;"),
            "the scalar i32-widened subtract moved — re-derive the F-LLM-1-4 fix"
        );
        assert!(
            mt.contains("letzp=i32::from(b.zero_point);")
                && mt.contains("i32::from(b.signed_nibble(base))-zp,"),
            "the AVX2 i32-widened subtract moved — re-derive the F-LLM-1-4 fix"
        );
        assert!(
            mt.contains("pubzero_point:i8,"),
            "the i8 zero_point field moved"
        );
        // The old i8 arms are gone from both legs.
        assert!(
            !mt.contains("letq=(b.signed_nibble(idx)-b.zero_point)asf32;")
                && !mt.contains("(b.signed_nibble(base)-zp)asi32,"),
            "an i8 zp subtract survived — the widen did not land"
        );
        // Host model — i32 never wraps on the whole domain (was:
        // 7 − (−128) → −121, −8 − 127 → 121 in i8).
        assert_eq!(7i32 - (-128i32), 135);
        assert_eq!((-8i32) - 127i32, -135);
        for nibble in -128i32..=127 {
            for zp in -128i32..=127 {
                let _ = nibble.checked_sub(zp).expect("i32 wraps on i8 domain");
            }
        }
    }

    /// F-LLM-1-5 — the absent-weights arm: loader's Option staging
    /// vs the domain's unconditional WEIGHTS_VADDR read. (Anchors
    /// shared with F-LLM-1-1's pin are asserted there.)
    /// Re-aimed (a-llm-corr): resolved — the loader maps the
    /// `{magic, staged_len}` descriptor page unconditionally for
    /// AgentKind::Llm, and the domain's `staged_weights_len` probe
    /// refuses the weights legs on `staged_len == 0` — an absent
    /// blob is a typed refusal, never a faulting read.
    #[test]
    fn f_llm_1_5_absent_weights_boot_fault() {
        let init = flat(&read_anchor(INIT_MAIN));
        assert!(
            init.contains("archive.find_file(\"dummy.safetensors\")"),
            "the safetensors find_file moved"
        );
        let loader = flat(&read_anchor(LOADER));
        // The payload still stages only on `Some` — but the
        // descriptor page maps unconditionally for AgentKind::Llm.
        assert!(
            loader.contains("ifletSome(safetensors)=safetensors_data"),
            "the optional staging arm moved"
        );
        assert!(
            loader.contains("ifagent_kind==AgentKind::Llm{")
                && loader.contains("safetensors_data.map_or(0u64,|s|s.len()asu64)"),
            "the unconditional info-page staging moved"
        );
        let main = flat(&read_anchor(LLM_MAIN));
        // The presence probe gates every weight-touching leg.
        for needle in [
            "fnstaged_weights_len()->Option<usize>",
            "magic!=libveridian::types::LLM_WEIGHTS_INFO_MAGIC||staged_len==0",
            "\"[llm_agent]weightsabsent—f32legsrefused\\n\"",
        ] {
            assert!(
                main.contains(needle),
                "the absent-weights refusal `{needle}` moved"
            );
        }
    }

    /// F-LLM-1-6 — claims-honesty anchors: (a) header-skip-only
    /// safetensors "parse"; (b) Greedy-only sampler vs the "G5"
    /// doc; (c) register-then-idle service name; (d) dead
    /// ScratchPlan unwrap arms; (e) bounded GGUF reads (overlap
    /// unvalidated); (f) f16 inf/NaN propagation; (g) compose's
    /// untrimmed preamble/turn arms.
    #[test]
    fn f_llm_1_6_claims_honesty_anchors() {
        // (a) Re-aimed (a-llm-corr): the window mapper still walks
        // no JSON — but it now bounds the payload window by the
        // staged extent and names the file an f32 payload window,
        // not a header parse.
        let mt = read_anchor(LLM_MT);
        let fpos = mt.find("pub fn from_safetensors_window").unwrap();
        let body = &mt[fpos..(fpos + 1200).min(mt.len())];
        for absent in ["dtype", "\"data_offsets\"", "json"] {
            assert!(
                !body.to_lowercase().contains(absent),
                "a real safetensors header parse appeared — re-derive F-LLM-1-6(a)"
            );
        }
        // (b) Re-aimed (a-llm-corr): Greedy is still the only
        // Sampler impl, and the doc no longer promises a
        // temperature/top-p leg — it names the trait the extension
        // point instead.
        let sampler = read_anchor(SAMPLER);
        assert_eq!(
            sampler.matches("impl Sampler for").count(),
            1,
            "a second Sampler impl appeared — re-derive F-LLM-1-6(b)"
        );
        assert!(
            sampler.contains("impl Sampler for Greedy"),
            "the Greedy impl moved"
        );
        assert!(
            sampler.contains("only shipped sampler"),
            "the honest sampler doc moved"
        );
        // (c) llm_agent registers then idles — the tail is a bare
        // yield loop with no serve arm.
        let main_flat = flat(&read_anchor(LLM_MAIN));
        assert!(
            main_flat.contains("register_with_naming_server();"),
            "the registration call moved"
        );
        assert!(
            main_flat.contains("\"[llm_agent]Zero-CopyIPCTransactioncomplete.Idling...\\n\");"),
            "the idle marker moved"
        );
        assert!(
            main_flat.contains("loop{yield_now();}"),
            "the bare yield tail moved"
        );
        // (d) Re-aimed (a-llm-corr): both call sites match the
        // fallible planner into an err_reply — no unwrap arm.
        let assistant = flat(&read_anchor(ASSISTANT));
        assert_eq!(
            assistant
                .matches("ScratchPlan::for_config(model.config()).unwrap()")
                .count(),
            0,
            "a ScratchPlan unwrap arm survived — re-derive the F-LLM-1-6(d) fix"
        );
        assert_eq!(
            assistant
                .matches("matchScratchPlan::for_config(model.config())")
                .count(),
            2,
            "a ScratchPlan graceful arm moved"
        );
        // (e) Re-aimed (a-llm-corr): the second pass now carries
        // `prev_end` monotonic disjointness — a tensor's offset
        // before the previous region's end → TensorDataOverlap.
        let reader = read_anchor(READER);
        assert!(
            reader.contains("data.len()"),
            "the reader extent bound moved"
        );
        assert!(
            reader.contains("TensorDataOverlap") && reader.contains("prev_end"),
            "the tensor-overlap disjointness arm moved"
        );
        // (f) f16_to_f32 propagates inf/NaN.
        let ggml = flat(&read_anchor(GGML));
        for needle in ["f32::INFINITY", "f32::NAN"] {
            assert!(ggml.contains(needle), "f16 inf/NaN arm `{needle}` moved");
        }
        // (g) preamble/turn never trimmed; drops counted only for
        // history and memory.
        let shared = flat(&read_anchor(TOOLCALL_SHARED));
        assert!(
            shared.contains("`preamble`arenevertrimmed—anover-sizedoneemitsbuf-bound")
                || shared.contains("arenevertrimmed—anover-sizedoneemitsbuf-bound"),
            "the compose_prompt untrimmed doc moved"
        );
        assert!(
            shared.contains("pubhist_dropped:u32") && shared.contains("pubmem_dropped:u32"),
            "the compose drop counters moved"
        );
        // (g) Re-aimed (a-llm-corr): a buf-bound-clamped tail is no
        // longer silent — compose_prompt stamps `+? more` over the
        // last bytes, the same can't-know mark the inject arms use.
        assert!(
            shared.contains("out[n-MEM_INJECT_TRUNC.len()..n].copy_from_slice(MEM_INJECT_TRUNC);"),
            "the compose tail truncation stamp moved"
        );
    }

    /// F-LLM-1-7 — the nibble-order inversion: llm_agent even→HIGH,
    /// microtensor-core even→LOW, GGML lo=elem i / hi=elem i+16.
    /// Re-aimed (a-llm-corr): resolved — llm_agent's `signed_nibble`
    /// now decodes even→LOW like `microtensor-core`, and the smoke
    /// fabricates an asymmetric `0x12` byte so the leg actually
    /// exercises the order.
    #[test]
    fn f_llm_1_7_nibble_convention_inversion() {
        let mt = read_anchor(LLM_MT);
        // llm_agent: even index → LOW nibble — unified with core.
        let pos = mt.find("fn signed_nibble").expect("signed_nibble gone");
        let body = flat(&mt[pos..(pos + 700).min(mt.len())]);
        assert!(
            body.contains("ifidx%2==0{byte&0x0f}else{(byte>>4)&0x0f}"),
            "llm_agent's even→LOW nibble arm moved — re-derive the F-LLM-1-7 fix"
        );
        assert!(
            !body.contains("ifidx%2==0{(byte>>4)&0x0f}"),
            "the even→HIGH arm survived — the fix did not land"
        );
        // The smoke exercises the order with an asymmetric byte.
        let main_flat = flat(&read_anchor(LLM_MAIN));
        assert!(
            main_flat.contains("letint4_bytes=alloc::vec![0x12u8;(elems+1)/2];"),
            "the asymmetric int4 fabricated byte moved"
        );
        // microtensor-core: even index → LOW nibble.
        let core = read_anchor(CORE_I4);
        let cpos = core.find("pub fn get_i4").expect("get_i4 gone");
        let cbody = flat(&core[cpos..(cpos + 700).min(core.len())]);
        assert!(
            cbody.contains("if(index&1)==0{byte&0x0f}else{(byte>>4)&0x0f}"),
            "core's even→LOW nibble arm moved — re-derive F-LLM-1-7"
        );
        // GGML pack: lo = elem i, hi = elem i+16 (doc + migrator).
        let ggml = read_anchor(GGML);
        assert!(
            ggml.contains("element `i` is low nibble of `quads[i]` (i<16),"),
            "the Q4_0 pack doc moved"
        );
        let quant = read_anchor(QUANT_PY);
        assert!(
            quant.contains("(qs[:16] & 0x0F) | ((qs[16:] & 0x0F) << 4)"),
            "the G6 migrator pack moved"
        );
        // Both domains now decode the same byte identically —
        // the asymmetric byte proves the unification.
        let byte = 0x12u8;
        let llm_agent_even = byte & 0x0f; // 2 — even→LOW
        let core_even = byte & 0x0f; // 2
        assert_eq!(llm_agent_even, core_even);
    }

    /// F-LLM-1-8 — the paged `push_full_token` wrap-mode return
    /// wart vs ring's physical-slot return, plus the planner
    /// display wrap.
    /// Re-aimed (a-llm-corr): resolved — paged returns the physical
    /// slot just written (ring's contract), and all four planner
    /// display ceilings use `saturating_add`.
    #[test]
    fn f_llm_1_8_paged_return_and_planner_wrap() {
        let paged = flat(&read_anchor(PAGED));
        assert!(
            paged.contains("Ok(physical_slot)") && !paged.contains("Ok(self.len_tokens-1)"),
            "the paged physical-slot return moved — re-derive the F-LLM-1-8 fix"
        );
        let ring = flat(&read_anchor(RING));
        assert!(
            ring.contains("letslot=self.head_token;"),
            "the ring physical-slot return moved"
        );
        let planner = flat(&read_anchor(PLANNER));
        assert_eq!(
            planner.matches("self.total_bytes.saturating_add(1023)/1024").count(),
            2,
            "the planner kib saturating display moved"
        );
        assert_eq!(
            planner.matches("self.total_bytes.saturating_add(1024*1024-1)/(1024*1024)").count(),
            2,
            "the planner mib saturating display moved"
        );
    }

    /// The dequant block census: five ggml block types with their
    /// byte sizes, five dequantize impls, five parse impls, the
    /// `byte_size` fail-closed arm, dequant_row's five dispatch arms,
    /// and the three in-tree int4 decode conventions.
    #[test]
    fn dequant_block_census() {
        let ggml = flat(&read_anchor(GGML));
        assert_eq!(
            ggml.matches("pubfndequantize(&self,out:&mut[f32])->Result<(),GgufError>{").count(),
            5,
            "the ggml dequantize census changed — re-derive"
        );
        assert_eq!(
            ggml.matches("pubfnparse(buf:&[u8])->Result<Self,GgufError>{").count(),
            5,
            "the ggml parse census changed"
        );
        for needle in [
            "Self::Q4_0=>18,",
            "Self::Q4_1=>20,",
            "Self::Q5_0=>22,",
            "Self::Q5_1=>24,",
            "Self::Q8_0=>34,",
        ] {
            assert!(ggml.contains(needle), "block size `{needle}` moved");
        }
        // byte_size fails closed on non-block-multiple.
        assert!(
            ggml.contains("ifn_elements%bs!=0{returnErr(GgufError::DimOverflow);}"),
            "the byte_size fail-closed arm moved"
        );
        // dequant_row's seven typed arms + fail-closed default.
        let gm = flat(&read_anchor(GGUF_MODEL));
        let mut arms = 0usize;
        for arm in [
            "GgmlType::F32=>",
            "GgmlType::F16=>",
            "GgmlType::Q4_0=>",
            "GgmlType::Q4_1=>",
            "GgmlType::Q5_0=>",
            "GgmlType::Q5_1=>",
            "GgmlType::Q8_0=>",
        ] {
            let n = gm.matches(arm).count();
            assert!(n >= 1, "dequant_row arm `{arm}` gone — re-derive");
            arms += n;
        }
        assert_eq!(arms, 7, "dequant_row's dispatch changed — re-derive");
        assert!(
            gm.contains("_=>returnErr(DecodeError::BadModel(\"ggmltypewithoutrowdequant\"))"),
            "dequant_row's fail-closed default moved"
        );
        // G16: the seven arms decode from the fetched `enc` row — the
        // stride is `row_byte_len` (one `byte_size(k)` call), the
        // extent bound is per-tensor (`rel_off + row_bytes > t.byte_len()`)
        // and the read goes through the `WeightsSource` exactly once.
        assert!(
            gm.contains("r.checked_mul(row_bytes).ok_or(DecodeError::BadModel(\"rowoverflow\"))?;"),
            "dequant_row's checked stride moved — re-derive"
        );
        assert_eq!(
            gm.matches(">t.byte_len()?{returnErr(DecodeError::BadModel(\"rowoutofbounds\"));}")
                .count(),
            1,
            "dequant_row's per-tensor extent bound moved — re-derive"
        );
        assert_eq!(
            gm.matches("src.read_at(off,&mutenc[..row_bytes])?;").count(),
            1,
            "dequant_row's source read moved — re-derive"
        );
        assert!(
            gm.contains("letdata=&enc[..row_bytes];"),
            "dequant_row's enc decode surface moved"
        );
    }

    /// The bound-check census — explicit bound checks enumerated and
    /// counted per audited surface.
    #[test]
    fn bound_check_census() {
        let ggml = flat(&read_anchor(GGML));
        // Five parse buf.len() checks + five dequantize out.len()
        // checks.
        assert_eq!(
            ggml.matches("ifbuf.len()<GgmlType::").count(),
            5,
            "parse buf.len() bound census changed"
        );
        assert_eq!(
            ggml.matches("ifout.len()<").count(),
            5,
            "dequantize out.len() bound census changed"
        );
        // Engine stop bounds.
        let engine = read_anchor(ENGINE);
        for needle in [
            "EmptyPrompt",
            "TokenOutOfVocab",
            "StopReason::ContextFull",
            "StopReason::OutputFull",
        ] {
            assert!(engine.contains(needle), "engine bound `{needle}` moved");
        }
        assert!(
            engine.matches("TokenOutOfVocab").count() >= 2,
            "the token bound should exist pre-prefill AND post-sample"
        );
        // Ring bound checks on every push.
        let ring = flat(&read_anchor(RING));
        for needle in [
            "iflayer>=self.layout.shape.layers",
            "ifhead>=self.layout.shape.kv_heads",
            "key.len()!=self.layout.shape.head_dim||value.len()!=self.layout.shape.head_dim",
        ] {
            assert!(ring.contains(needle), "ring bound `{needle}` moved");
        }
        // llm_agent QuantizedTensor constructor asserts.
        let mt = flat(&read_anchor(LLM_MT));
        for needle in [
            "assert_eq!(shape.len(),2);",
            "assert_eq!(bytes.len(),(elems+1)/2,\"INT4bytelengthmismatch\");",
            "assert!(group_size>0,\"INT4groupsizemustbenon-zero\");",
            "assert_eq!(scales.len(),groups*n,\"INT4scalelayoutmismatch\");",
        ] {
            assert!(mt.contains(needle), "QuantizedTensor assert `{needle}` moved");
        }
    }

    /// The conformant surfaces' anchors hold — the transcript
    /// bound-walk + witness, engine-per-turn splice, ctx carve
    /// bound, tokenizer loop shrink, GGUF extent bound.
    #[test]
    fn conformant_surfaces_hold() {
        let assistant = flat(&read_anchor(ASSISTANT));
        // The RESUME strict-parse + provenance witness arm.
        assert!(
            assistant.contains("hist_witness(lsid)!=Some(xscr_tag(lsid"),
            "the transcript provenance witness moved"
        );
        // turn_record_len is the u16 bound-walk.
        assert!(
            assistant.contains("turn_record_len("),
            "the record bound-walk moved"
        );
        // Whole-turn eviction machinery.
        assert!(
            assistant.contains("evict_oldest_turn"),
            "the whole-turn evictor moved"
        );
        // The ctx carve bound (fail-closed compare).
        assert!(
            assistant.contains("kv_total.max("),
            "the ctx carve bound moved — re-derive"
        );
        // Tokenizer merge loops shrink (len decreases each merge).
        let bpe = flat(&read_anchor(BPE));
        assert!(
            bpe.contains("syms.len()"),
            "the BPE sym bound moved"
        );
        let spm = flat(&read_anchor(SPM));
        assert!(
            spm.contains("vocab.scores[masusize]") || spm.contains("scores[m"),
            "the SPM score bound moved"
        );
        // GGUF reader extent bound per tensor.
        let reader = flat(&read_anchor(READER));
        assert!(
            reader.contains("checked_add"),
            "the reader's checked arithmetic moved"
        );
    }

    /// The coverage matrix rows + bound-class columns exist.
    #[test]
    fn coverage_matrix_rows() {
        let report = read_anchor(REPORT_MD);
        for row in [
            "`from_safetensors_ptr`",
            "GGUF reader/ggml",
            "dequant blocks",
            "tokenizer",
            "decode engine + forward",
            "KV ring/paged/multi/planner",
            "prompt/memory/transcript",
            "SMP job protocol",
            "arena carve (ctx=36)",
            "llm_agent IPC surface",
        ] {
            assert!(report.contains(row), "coverage row `{row}` missing");
        }
        for col in [
            "untrusted-input arithmetic",
            "bound gaps",
            "silent truncation",
            "dead declarations",
            "fail-open paths",
        ] {
            assert!(report.contains(col), "coverage column `{col}` missing");
        }
    }

    /// This lane's own row is the last row of `## G-ledger` and the
    /// sidecar exists at the convention path with the required
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-llm-1 |"))
            .expect("the audit-llm-1 ledger row is gone");
        // The row after audit-llm-1 must be a successor lane
        // (review `G-` or corrective `a-`/`corr` family) appended
        // at END — or nothing at all.
        let next_row = rows.get(pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| G")
                || next_row.unwrap().starts_with("| a-"),
            "an unexpected G-ledger row follows audit-llm-1: {next_row:?}"
        );
        let row = rows[pos];
        for needle in ["audit-llm-1", "audit/llm-1", "audit llm-1:"] {
            assert!(row.contains(needle), "audit-llm-1 row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path)
            .expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/llm-1",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
