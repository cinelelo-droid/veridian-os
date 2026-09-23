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
    #[test]
    fn f_llm_1_1_safetensors_header_wrap_and_no_extent() {
        let mt = flat(&read_anchor(LLM_MT));
        // The three load-bearing expressions, each exactly once.
        for needle in [
            "core::ptr::read_unaligned(base_ptras*constu64)",
            "base_ptr.add(8+n)",
            "data_ptrasusize%align_of::<f32>(),0,",
            "core::slice::from_raw_parts(data_ptras*constf32,num_elements)",
        ] {
            assert_eq!(
                mt.matches(needle).count(),
                1,
                "from_safetensors_ptr anchor `{needle}` moved — re-derive F-LLM-1-1"
            );
        }
        // The function carries NO checked_add and NO extent operand —
        // a bound check added here must re-pin this test.
        let fn_start = mt
            .find("pubfnfrom_safetensors_ptr")
            .expect("from_safetensors_ptr gone");
        let fn_body = &mt[fn_start..fn_start + 1400.min(mt.len() - fn_start)];
        assert!(
            !fn_body.contains("checked_add"),
            "a bound check appeared inside from_safetensors_ptr — re-derive F-LLM-1-1"
        );
        // The call is unconditional on boot.
        let main = flat(&read_anchor(LLM_MAIN));
        assert!(
            main.contains("letmapped_ptr=WEIGHTS_VADDRas*constu8;"),
            "the WEIGHTS_VADDR read moved"
        );
        assert!(
            main.contains("microtensor::Tensor::from_safetensors_ptr(mapped_ptr,shape.clone())"),
            "the unconditional weights parse moved"
        );
        // The loader stages only on `Some` — the absent arm maps
        // nothing (F-LLM-1-5's sibling anchor).
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader.contains("ifletSome(safetensors)=safetensors_data"),
            "the optional-staging arm moved"
        );
        let init = flat(&read_anchor(INIT_MAIN));
        assert!(
            init.contains("archive.find_file(\"dummy.safetensors\")"),
            "the initramfs weights lookup moved"
        );
        // Host model — the wrap arm: `8 + n` at n = 2^64 - 4 lands
        // base+4, which passes the f32-alignment gate (4 % 4 == 0).
        let n_wrap = 0xFFFF_FFFF_FFFF_FFFCu64 as usize;
        let off = 8usize.wrapping_add(n_wrap);
        assert_eq!(off, 4, "the 8+n wrap shape changed");
        assert_eq!(off % core::mem::align_of::<f32>(), 0);
        // The overread arm: any non-wrapping n > staged_len − 8.
        let staged_len = 4096usize; // one staged page
        let n_big = 0x0000_0001_0000_0000u64 as usize;
        assert!(8usize.wrapping_add(n_big) + 256 * 4 > staged_len);
    }

    /// F-LLM-1-2 — `pos = kv.len_tokens()` appears at BOTH real
    /// ForwardModel impls, the ring's own docstring forbids the
    /// derivation under wrap, `len_tokens` saturates while
    /// `head_token` wraps, and the engine's only fail-on-full gate
    /// is `fail_on_context_full` — which the shipped domain pins
    /// true. Host model: pos freezes at cap.
    #[test]
    fn f_llm_1_2_wrap_mode_rope_pos_freeze() {
        for (file, name) in [(GGUF_MODEL, "gguf_model"), (STUB, "stub")] {
            let src = flat(&read_anchor(file));
            assert!(
                src.contains("letpos=kv.len_tokens();"),
                "{name} lost the `pos = kv.len_tokens()` line — re-derive F-LLM-1-2"
            );
        }
        let ring = flat(&read_anchor(RING));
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
        // Host model — len_tokens saturating counter + forbidden
        // derivation reproduce the freeze.
        let cap = 4usize;
        let mut len = 0usize;
        let mut head = 0usize;
        let mut positions = Vec::new();
        for _ in 0..cap + 3 {
            positions.push(len); // pos = kv.len_tokens()
            if len < cap {
                len += 1;
            }
            head = (head + 1) % cap;
        }
        assert_eq!(&positions[cap..], &[cap, cap, cap], "pos must freeze at cap");
        assert_eq!(head, 3, "head keeps wrapping");
    }

    /// F-LLM-1-3 — `JOB_DONE_BITS` is a bare per-worker mask with no
    /// generation; it is cleared at publish; both waits time out
    /// and PROCEED; the worker ORs its bit unconditionally after
    /// running the job it claimed.
    #[test]
    fn f_llm_1_3_smp_done_bits_not_generation_stamped() {
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "staticJOB_DONE_BITS:AtomicU64=AtomicU64::new(0);",
            "staticJOB_GENERATION:AtomicU64=AtomicU64::new(0);",
            "JOB_DONE_BITS.store(0,Ordering::Relaxed);",
            "JOB_DONE_BITS.fetch_or(1u64<<worker_idx,Ordering::Release);",
            "\"[llm_agent]workeridletimeoutbits=\"",
            "\"[llm_agent]workerdonetimeoutbits=\"",
        ] {
            assert!(
                main.contains(needle),
                "SMP anchor `{needle}` moved — re-derive F-LLM-1-3"
            );
        }
        // The done mask carries no generation token — the or
        // argument is the bare worker bit.
        assert!(
            !main.contains("JOB_DONE_BITS.fetch_or(generation"),
            "a generation-stamped done bit appeared — re-derive F-LLM-1-3"
        );
        // Both waits end in fall-through return (fence then return /
        // implicit) — no refusal propagates.
        assert!(
            main.contains("fence(Ordering::Acquire);"),
            "the wait's acquire fence moved"
        );
        // The stale-pointer arm: JOB_C_PTR is a raw ptr to master's
        // buffer, read by workers on the claimed job.
        assert!(
            main.contains("JOB_C_PTR.store(result.as_mut_slice().as_mut_ptr()asusize,"),
            "the JOB_C_PTR publish moved"
        );
    }

    /// F-LLM-1-4 — `(signed_nibble − zero_point)` in i8 at the
    /// scalar and AVX2 legs; host model shows the wrap arms.
    #[test]
    fn f_llm_1_4_i8_zero_point_wrap() {
        let mt = flat(&read_anchor(LLM_MT));
        assert!(
            mt.contains("letq=(b.signed_nibble(idx)-b.zero_point)asf32;"),
            "the scalar zp subtract moved — re-derive F-LLM-1-4"
        );
        assert!(
            mt.contains("(b.signed_nibble(base)-zp)asi32,"),
            "the AVX2 zp subtract moved — re-derive F-LLM-1-4"
        );
        assert!(
            mt.contains("pubzero_point:i8,"),
            "the i8 zero_point field moved"
        );
        // Host model — the wrap arms of `nibble − zp` in i8.
        assert_eq!(7i8.wrapping_sub(-128i8), -121i8);
        assert_eq!((-8i8).wrapping_sub(127i8), 121i8);
        // The in-band arm is wrap-free: nibble ∈ [-8,7], zp ∈ [-8,15]
        // keeps the difference inside [-128,127].
        for nibble in -8i8..=7 {
            for zp in -8i8..=15 {
                let _ = nibble.checked_sub(zp).expect("in-band wraps");
            }
        }
    }

    /// F-LLM-1-5 — the absent-weights arm: loader's Option staging
    /// vs the domain's unconditional WEIGHTS_VADDR read. (Anchors
    /// shared with F-LLM-1-1's pin are asserted there.)
    #[test]
    fn f_llm_1_5_absent_weights_boot_fault() {
        let init = flat(&read_anchor(INIT_MAIN));
        assert!(
            init.contains("archive.find_file(\"dummy.safetensors\")"),
            "the safetensors find_file moved"
        );
        let loader = flat(&read_anchor(LOADER));
        // The staged mapping is page-by-page inside `if let Some`.
        assert!(
            loader.contains("ifletSome(safetensors)=safetensors_data"),
            "the optional staging arm moved"
        );
        let main = flat(&read_anchor(LLM_MAIN));
        // No presence probe exists before the parse — the call sits
        // directly on WEIGHTS_VADDR.
        assert!(
            !main.contains("weights_present") && !main.contains("safetensors_len"),
            "a weights-presence probe appeared — re-derive F-LLM-1-5"
        );
    }

    /// F-LLM-1-6 — claims-honesty anchors: (a) header-skip-only
    /// safetensors "parse"; (b) Greedy-only sampler vs the "G5"
    /// doc; (c) register-then-idle service name; (d) dead
    /// ScratchPlan unwrap arms; (e) bounded GGUF reads (overlap
    /// unvalidated); (f) f16 inf/NaN propagation; (g) compose's
    /// untrimmed preamble/turn arms.
    #[test]
    fn f_llm_1_6_claims_honesty_anchors() {
        // (a) The "parse" is a u64 read + add — no JSON walk.
        let mt = read_anchor(LLM_MT);
        let fpos = mt.find("pub fn from_safetensors_ptr").unwrap();
        let body = &mt[fpos..(fpos + 1200).min(mt.len())];
        for absent in ["dtype", "\"data_offsets\"", "json"] {
            assert!(
                !body.to_lowercase().contains(absent),
                "a real safetensors header parse appeared — re-derive F-LLM-1-6(a)"
            );
        }
        // (b) Greedy is the only Sampler impl; the doc names G5.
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
            sampler.contains("temperature/top-p"),
            "the advertised sampler roadmap moved"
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
        // (d) The dead-in-practice unwrap arms.
        let assistant = read_anchor(ASSISTANT);
        assert_eq!(
            assistant
                .matches("ScratchPlan::for_config(model.config()).unwrap()")
                .count(),
            2,
            "a ScratchPlan unwrap arm moved — re-derive F-LLM-1-6(d)"
        );
        // (e) The GGUF reader bounds every tensor's end but records
        // no overlap check between tensors.
        let reader = read_anchor(READER);
        assert!(
            reader.contains("data.len()"),
            "the reader extent bound moved"
        );
        assert!(
            !reader.contains("overlap"),
            "a tensor-overlap check appeared — re-derive F-LLM-1-6(e)"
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
    }

    /// F-LLM-1-7 — the nibble-order inversion: llm_agent even→HIGH,
    /// microtensor-core even→LOW, GGML lo=elem i / hi=elem i+16.
    #[test]
    fn f_llm_1_7_nibble_convention_inversion() {
        let mt = read_anchor(LLM_MT);
        // llm_agent: even index → high nibble.
        let pos = mt.find("fn signed_nibble").expect("signed_nibble gone");
        let body = flat(&mt[pos..(pos + 700).min(mt.len())]);
        assert!(
            body.contains("ifidx%2==0{(byte>>4)&0x0f}else{byte&0x0f}"),
            "llm_agent's even→HIGH nibble arm moved — re-derive F-LLM-1-7"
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
        // And the two domains decode the same byte differently —
        // the asymmetric byte proves the divergence the 0x11 smoke
        // cannot see.
        let byte = 0x12u8;
        let llm_agent_even = (byte >> 4) & 0x0f; // 1
        let core_even = byte & 0x0f; // 2
        assert_ne!(llm_agent_even, core_even);
    }

    /// F-LLM-1-8 — the paged `push_full_token` wrap-mode return
    /// wart vs ring's physical-slot return, plus the planner
    /// display wrap.
    #[test]
    fn f_llm_1_8_paged_return_and_planner_wrap() {
        let paged = flat(&read_anchor(PAGED));
        assert!(
            paged.contains("Ok(self.len_tokens-1)"),
            "the paged len_tokens-1 return moved — re-derive F-LLM-1-8"
        );
        let ring = flat(&read_anchor(RING));
        assert!(
            ring.contains("letslot=self.head_token;"),
            "the ring physical-slot return moved"
        );
        let planner = flat(&read_anchor(PLANNER));
        assert_eq!(
            planner.matches("(self.total_bytes+1023)/1024").count(),
            2,
            "the planner kib display wrap moved"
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
        // Every arm's stride is checked-mul'd and extent-bounded.
        assert!(
            gm.matches("checked_mul(blocks).and_then(|v|v.checked_mul(BS)).is_none()")
                .count()
                == 5,
            "a dequant_row checked-stride bound moved — re-derive"
        );
        assert_eq!(
            gm.matches(">data.len(){returnErr(DecodeError::BadModel(\"rowoutofbounds\"));}")
                .count(),
            7,
            "a dequant_row extent bound moved — re-derive"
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
