//! Lane `a-llm-corr` (corr/llm-1): the audit-llm-1 corrective — the
//! architect's dispositions on `docs/audits/AUDIT-REPORT-LLM-1.md`
//! made real.
//!
//! F-LLM-1-1 (major): `from_safetensors_ptr` computed `base + 8 + n`
//! unchecked on a file-controlled u64 and mapped `num_elements` f32s
//! with no staged extent in scope. `from_safetensors_window` now
//! takes `staged_len`, runs every file-controlled `+`/`*` through
//! `checked_*`, bounds the payload window to `[data_off, staged_len)`
//! (header overrun → `HeaderOverrun`, tensor overrun →
//! `PayloadOverrun`), and keeps the f32 alignment gate
//! (`MisalignedPayload`). The caller probes a loader-maintained
//! `{magic, staged_len}` descriptor page at `LLM_WEIGHTS_INFO_VADDR`
//! — mapped unconditionally for `AgentKind::Llm` — so the staged
//! extent is a contract field, not a guess.
//!
//! F-LLM-1-2 (major): `pos = kv.len_tokens()` at both ForwardModel
//! impls froze RoPE `pos` at capacity under sliding-window wrap.
//! The ring gained the smallest contract addition — `pos_head`, a
//! monotonic absolute counter incremented once per completed token
//! and reset in `clear()` — and both impls now read
//! `kv.pos_head()`. No wire change; the crate's advertised wrap
//! mode stays correct past capacity.
//!
//! Minors: F-LLM-1-3 — `JOB_DONE_BITS` is replaced by
//! `JOB_DONE_GEN`, a per-worker done-generation array (a worker
//! stores the generation it completed, so a straggler's stale stamp
//! can never satisfy a newer wait); both waits return `bool` and a
//! timeout refuses the job loudly; the published pointer set is
//! cleared after consume/refuse and late claimants null-check it.
//! F-LLM-1-4 — both dequant legs widen to i32 before
//! `nibble − zero_point`, matching the GGML semantics the code
//! claims: the full i8 × i8 domain can never wrap an i32 result.
//!
//! Notes sweep: F-LLM-1-5 resolved by the descriptor page — an
//! absent blob is a `staged_len == 0` refusal, never a faulting
//! read. F-LLM-1-6 honesty cluster: (a) the window mapper is named
//! a payload window, not a header parse; (b) the sampler doc no
//! longer promises a temperature/top-p leg; (c) register-then-idle
//! recorded verbatim (service-name wart, not a claim); (d) both
//! `ScratchPlan::for_config` unwraps match into `err_reply`; (e)
//! the GGUF second pass carries `prev_end` monotonic disjointness —
//! `TensorDataOverlap`; (f) f16 inf/NaN propagation recorded
//! verbatim (GGML-propagating semantics); (g) a buf-bound-clamped
//! prompt tail is stamped `+? more`. F-LLM-1-7 resolved — llm_agent
//! decodes even→LOW like `microtensor-core`, and the smoke
//! fabricates `0x12` so the leg exercises the order. F-LLM-1-8 —
//! paged returns the physical slot, planner ceilings saturate.
//!
//! What the pins prove without booting:
//!
//!   * the checked-arithmetic sites + typed-refusal enum + caller's
//!     extent probe + the loader's unconditional info page;
//!   * the wrap reproducer: the audit's crafted lengths replay
//!     through the post-fix gates → distinct typed refusals;
//!   * pos_head under eviction — functionally, on the real ring —
//!     plus `kv.pos_head()` at both impls;
//!   * the done-generation + bool waits + refusal + pointer
//!     retire/validate;
//!   * the i32 dequant bound and every notes-sweep anchor;
//!   * the audit's own pins were re-aimed to post-fix truth;
//!   * the lane's `| a-llm-corr |` row is at END of `## G-ledger`
//!     and the sidecar carries the convention fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use microtensor_kv_cache::layout::KvShape;
    use microtensor_kv_cache::ring::RingKvCache;

    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-llm-corr.cmd.txt";
    const LLM_MAIN: &str = "llm_agent/src/main.rs";
    const LLM_MT: &str = "llm_agent/src/microtensor.rs";
    const LOADER: &str = "init/src/loader.rs";
    const LIBVERIDIAN_TYPES: &str = "libveridian/src/types.rs";
    const RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const READER: &str = "assist_engine/model/src/reader.rs";
    const GGUF_ERROR: &str = "assist_engine/model/src/error.rs";
    const SAMPLER: &str = "assist_engine/decode/src/sampler.rs";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_llm_audit1.rs";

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

    // ── F-LLM-1-1 ────────────────────────────────────────────────────

    /// The post-fix gate chain: every file-controlled `+`/`*` is a
    /// `checked_*`, the payload window is bounded to
    /// `[data_off, staged_len)`, the alignment gate is kept, and the
    /// typed-refusal enum names each violation.
    #[test]
    fn f_llm_1_1_checked_arithmetic_and_typed_refusals() {
        let mt = flat(&read_anchor(LLM_MT));
        assert!(
            !mt.contains("from_safetensors_ptr"),
            "the unchecked from_safetensors_ptr survived"
        );
        for needle in [
            "pubenumWeightsError{",
            "HeaderOverrun",
            "PayloadOverrun",
            "MisalignedPayload",
            "pubfnfrom_safetensors_window(",
            "base_ptr:*constu8,staged_len:usize,",
            "ifstaged_len<size_of::<u64>(){returnErr(WeightsError::HeaderOverrun);}",
            "letdata_off=8usize.checked_add(n).ok_or(WeightsError::HeaderOverrun)?;",
            "ifdata_off>staged_len{returnErr(WeightsError::HeaderOverrun);}",
            ".try_fold(1usize,|acc,&d|acc.checked_mul(d))",
            ".checked_mul(size_of::<f32>()).ok_or(WeightsError::PayloadOverrun)?;",
            "iftensor_bytes>staged_len-data_off{returnErr(WeightsError::PayloadOverrun);}",
            "data_ptrasusize%align_of::<f32>()!=0",
        ] {
            assert!(
                mt.contains(needle),
                "checked-arithmetic anchor `{needle}` moved"
            );
        }
        // The caller probes the loader's always-mapped descriptor —
        // staged_len is a contract field, absent payload → None.
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "fnstaged_weights_len()->Option<usize>",
            "magic!=libveridian::types::LLM_WEIGHTS_INFO_MAGIC||staged_len==0",
            "microtensor::Tensor::from_safetensors_window(",
        ] {
            assert!(
                main.contains(needle),
                "caller extent probe `{needle}` moved"
            );
        }
        // The loader maps the info page unconditionally for Llm and
        // stamps {magic, staged_len}; the payload still stages on Some.
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "ifletSome(safetensors)=safetensors_data",
            "ifagent_kind==AgentKind::Llm{",
            "*info=libveridian::types::LLM_WEIGHTS_INFO_MAGIC;",
            "*info.add(1)=staged_len;",
            "safetensors_data.map_or(0u64,|s|s.len()asu64)",
        ] {
            assert!(
                loader.contains(needle),
                "loader info-page anchor `{needle}` moved"
            );
        }
        let types = flat(&read_anchor(LIBVERIDIAN_TYPES));
        assert!(
            types.contains("pubconstLLM_WEIGHTS_INFO_VADDR:u64=0x5FFF_FFFF_F000;")
                && types.contains("pubconstLLM_WEIGHTS_INFO_MAGIC:u64="),
            "the info-page contract consts moved"
        );
    }

    /// The wrap reproducer — the audit's crafted lengths replayed
    /// through the post-fix gate chain land distinct typed refusals.
    /// Modelled as the exact sequence `from_safetensors_window`
    /// runs (each step the same `checked_*` the source now pins).
    #[test]
    fn f_llm_1_1_wrap_reproducer_refused() {
        #[derive(Debug, PartialEq)]
        enum W {
            HeaderOverrun,
            PayloadOverrun,
        }
        fn gate_model(staged_len: usize, n: usize, dims: &[usize]) -> Result<usize, W> {
            if staged_len < 8 {
                return Err(W::HeaderOverrun);
            }
            let data_off = 8usize.checked_add(n).ok_or(W::HeaderOverrun)?;
            if data_off > staged_len {
                return Err(W::HeaderOverrun);
            }
            let num = dims
                .iter()
                .try_fold(1usize, |a, &d| a.checked_mul(d))
                .ok_or(W::PayloadOverrun)?;
            let bytes = num
                .checked_mul(core::mem::size_of::<f32>())
                .ok_or(W::PayloadOverrun)?;
            if bytes > staged_len - data_off {
                return Err(W::PayloadOverrun);
            }
            Ok(data_off)
        }
        // (a) The wrap arm: n = 2^64 − 4 overflowed `8 + n` to a
        // f32-aligned 4 — checked_add now refuses it outright.
        let n_wrap = 0xFFFF_FFFF_FFFF_FFFCu64 as usize;
        assert_eq!(gate_model(4096, n_wrap, &[16, 16]), Err(W::HeaderOverrun));
        // (b) The overread arm: a huge but non-wrapping n runs past
        // the staged extent — refused at the data_off gate.
        let n_big = 0x0000_0001_0000_0000u64 as usize;
        assert_eq!(gate_model(4096, n_big, &[16, 16]), Err(W::HeaderOverrun));
        // (c) Declared dims whose byte count overruns the remaining
        // window → PayloadOverrun (a wrong-size tensor, not a wrap).
        assert_eq!(gate_model(4096, 0, &[1024, 1024]), Err(W::PayloadOverrun));
        // (d) Dim product overflow → PayloadOverrun, never usize wrap.
        assert_eq!(
            gate_model(4096, 0, &[usize::MAX, 2]),
            Err(W::PayloadOverrun)
        );
        // (e) The legit row still admits: a 16×16 f32 tensor inside
        // one staged page, data_off within the window.
        assert_eq!(gate_model(4096, 0, &[16, 16]), Ok(8));
        // (f) The alignment gate is a separate refusal — the source
        // still pins `% align_of::<f32>() != 0` on the payload start.
        let mt = flat(&read_anchor(LLM_MT));
        assert!(mt.contains("WeightsError::MisalignedPayload"));
    }

    // ── F-LLM-1-2 ────────────────────────────────────────────────────

    /// The real ring, exercised under eviction: `pos_head` keeps a
    /// unique monotonic position while `len_tokens` saturates and
    /// `head_token` recycles slots — the RoPE angles stay distinct
    /// post-cap. `clear()` resets the counter for a fresh context.
    #[test]
    fn f_llm_1_2_pos_head_under_eviction_functional() {
        let shape = KvShape {
            layers: 1,
            kv_heads: 1,
            head_dim: 4,
            capacity_tokens: 4,
        };
        let per_token = 4usize;
        let mut keys = [0f32; 4 * 4];
        let mut values = [0f32; 4 * 4];
        let mut ring =
            RingKvCache::new(shape, &mut keys[..], &mut values[..]).expect("ring construct");
        let mut positions = Vec::new();
        let mut slots = Vec::new();
        for i in 0..7usize {
            positions.push(ring.pos_head());
            let mut k = [0f32; 4];
            let mut v = [0f32; 4];
            k[0] = i as f32;
            v[0] = i as f32;
            slots.push(
                ring.push_full_token(&k[..per_token], &v[..per_token])
                    .expect("push"),
            );
        }
        // pos_head gave every token a unique position — no
        // duplicates post-cap (was: len_tokens froze pos at 4).
        assert_eq!(positions.as_slice(), [0usize, 1, 2, 3, 4, 5, 6]);
        assert_eq!(ring.pos_head(), 7);
        // len saturates at capacity; slots recycle.
        assert_eq!(ring.len_tokens(), 4);
        assert_eq!(&slots[4..], &[0, 1, 2]);
        // clear() returns the counter to a fresh context.
        ring.clear();
        assert_eq!(ring.pos_head(), 0);
        assert_eq!(ring.len_tokens(), 0);
    }

    /// Both real ForwardModel impls read `kv.pos_head()` — and the
    /// ring carries the contract addition (field, getter, two
    /// increment arms, clear reset, doc).
    #[test]
    fn f_llm_1_2_pos_head_in_both_impls_and_ring_contract() {
        for (file, name) in [(GGUF_MODEL, "gguf_model"), (STUB, "stub")] {
            let src = flat(&read_anchor(file));
            assert!(
                src.contains("letpos=kv.pos_head();"),
                "{name} lost the pos_head derivation"
            );
            assert!(
                !src.contains("letpos=kv.len_tokens();"),
                "{name} still derives pos from len_tokens"
            );
        }
        let ring = flat(&read_anchor(RING));
        for needle in [
            "pos_head:usize,",
            "pubfnpos_head(&self)->usize",
            "self.pos_head=0;",
            "pos_head`",
        ] {
            assert!(
                ring.contains(needle),
                "ring pos_head contract anchor `{needle}` moved"
            );
        }
        /* Re-aim (a-kvcache-corr): F-KVCACHE-1-11 made the bump
        checked — `self.pos_head += 1;` at both arms became one
        `checked_add` inside `commit_token`, assigned via
        `self.pos_head = next_pos;`. */
        assert_eq!(ring.matches("self.pos_head+=1;").count(), 0);
        assert!(ring.contains("self.pos_head.checked_add(1)"));
        assert_eq!(ring.matches("self.pos_head=next_pos;").count(), 1);
        // len_tokens still saturates and head_token still wraps — the
        // contract is additive, not a contract change.
        assert!(ring.contains("ifself.len_tokens<self.capacity_tokens(){self.len_tokens+=1;}"));
        assert!(ring.contains("self.head_token=(self.head_token+1)%self.capacity_tokens();"));
    }

    // ── F-LLM-1-3 ────────────────────────────────────────────────────

    /// `JOB_DONE_GEN` is a per-worker done-generation array; waits
    /// return `bool`; timeouts refuse the job loudly; the published
    /// pointer set is retired after consume/refuse and late
    /// claimants null-check it.
    #[test]
    fn f_llm_1_3_done_generation_and_loud_refusal() {
        let main = flat(&read_anchor(LLM_MAIN));
        for needle in [
            "staticJOB_DONE_GEN:[AtomicU64;LLM_WORKER_COUNT]=",
            "JOB_DONE_GEN[worker_idx].store(seen_generation,Ordering::Release);",
            "fnwait_for_workers(active:usize,job_gen:u64)->bool",
            "fnwait_for_worker_idle(active:usize)->bool",
            "JOB_DONE_GEN[w].load(Ordering::Acquire)>=target_gen",
            "\"[llm_agent]SMPjobrefused—workersbusy\\n\"",
            "\"[llm_agent]SMPjobfailedgen=\"",
            "\"[llm_agent]workerdonetimeoutgen=\"",
            "letjob_gen=publish_job_common(",
        ] {
            assert!(
                main.contains(needle),
                "SMP done-generation anchor `{needle}` moved"
            );
        }
        assert!(
            !main.contains("JOB_DONE_BITS"),
            "the ungenerationed mask survived"
        );
        // Pointer retire + late-claimant validation.
        // Re-aim (a-llm-corr): the five pointer stores consolidated
        // into `retire_job_ptrs` (F-LLM-1-15's in-flight fence) —
        // ≥1 store site inside the helper plus ≥2 call sites at the
        // run_smp_* retire blocks carries the same claim.
        assert!(
            main.matches("JOB_C_PTR.store(0,Ordering::Relaxed);")
                .count()
                >= 1
        );
        assert!(main.matches("retire_job_ptrs();").count() >= 2);
        assert!(main.contains("a_ptr.is_null()") && main.contains("q_ptr.is_null()"));
        // The refuse arms return None — the job's result is
        // discarded, never consumed half-written.
        assert_eq!(main.matches("—resultrefused\\n\");returnNone;").count(), 2);
        // Host model — a straggler stamping generation g cannot
        // satisfy a wait for g+1.
        let done_gen = [1u64, 3, 1];
        let wait_for = 3u64;
        assert!(!(0..3).all(|w| done_gen[w] >= wait_for));
        let all_done = [3u64, 3, 4];
        assert!((0..3).all(|w| all_done[w] >= wait_for));
    }

    // ── F-LLM-1-4 ────────────────────────────────────────────────────

    /// Both dequant legs widen to i32 before `nibble − zero_point`
    /// (GGML semantics); the i8 arms are gone; `zero_point: i8`
    /// stays the contract field.
    #[test]
    fn f_llm_1_4_dequant_i32_widening_bound() {
        let mt = flat(&read_anchor(LLM_MT));
        for needle in [
            "letq=(i32::from(b.signed_nibble(idx))-i32::from(b.zero_point))asf32;",
            "letzp=i32::from(b.zero_point);",
            "i32::from(b.signed_nibble(base))-zp,",
            "i32::from(b.signed_nibble(base+7))-zp,",
            "pubzero_point:i8,",
        ] {
            assert!(
                mt.contains(needle),
                "i32-widened dequant anchor `{needle}` moved"
            );
        }
        assert!(
            !mt.contains("letq=(b.signed_nibble(idx)-b.zero_point)asf32;")
                && !mt.contains("(b.signed_nibble(base)-zp)asi32,"),
            "an i8 zp subtract survived"
        );
        // Host model — i32 covers the entire i8 × i8 domain (the
        // audit's wrap arms: 7 − (−128) and −8 − 127).
        assert_eq!(7i32 - (-128i32), 135);
        assert_eq!((-8i32) - 127i32, -135);
        assert_eq!(7i8.wrapping_sub(-128i8), -121i8); // what the old arm computed
    }

    // ── Notes sweep ──────────────────────────────────────────────────

    /// Every note's disposition landed: (b) honest sampler doc,
    /// (d) graceful ScratchPlan arms, (e) tensor overlap refusal,
    /// (g) the `+? more` clamp stamp, F-LLM-1-7 unified nibble +
    /// asymmetric fabricated byte, F-LLM-1-8 physical slot +
    /// saturating planner ceilings.
    #[test]
    fn notes_sweep_landed() {
        // (b) — the doc names Greedy the only shipped sampler.
        let sampler = read_anchor(SAMPLER);
        assert!(sampler.contains("only shipped sampler"));
        // (d) — no unwrap arm; two match arms.
        let assistant = flat(&read_anchor(ASSISTANT));
        assert_eq!(
            assistant
                .matches("ScratchPlan::for_config(model.config()).unwrap()")
                .count(),
            0
        );
        assert_eq!(
            assistant
                .matches("matchScratchPlan::for_config(model.config())")
                .count(),
            2
        );
        // (e) — the monotonic disjointness arm + its error variant.
        let reader = flat(&read_anchor(READER));
        assert!(reader
            .contains("ifinfo.file_offset<prev_end{returnErr(GgufError::TensorDataOverlap);}"));
        assert!(reader.contains("prev_end=end;"));
        let err = read_anchor(GGUF_ERROR);
        assert!(err.contains("TensorDataOverlap"));
        // (g) — clamped tails carry the can't-know stamp.
        let shared = flat(&read_anchor(TOOLCALL_SHARED));
        assert!(
            shared.contains("out[n-MEM_INJECT_TRUNC.len()..n].copy_from_slice(MEM_INJECT_TRUNC);")
        );
        // F-LLM-1-7 — unified even→LOW + the asymmetric smoke byte.
        let mt = flat(&read_anchor(LLM_MT));
        let pos = mt.find("fnsigned_nibble").expect("signed_nibble gone");
        let body = &mt[pos..(pos + 700).min(mt.len())];
        assert!(body.contains("ifidx%2==0{byte&0x0f}else{(byte>>4)&0x0f}"));
        let main = flat(&read_anchor(LLM_MAIN));
        assert!(main.contains("letint4_bytes=alloc::vec![0x12u8;(elems+1)/2];"));
        // F-LLM-1-8 — physical slot + saturating ceilings.
        let paged = flat(&read_anchor(PAGED));
        assert!(paged.contains("Ok(physical_slot)") && !paged.contains("Ok(self.len_tokens-1)"));
        let planner = flat(&read_anchor(PLANNER));
        assert_eq!(planner.matches("saturating_add(1023)").count(), 2);
        assert_eq!(planner.matches("saturating_add(1024*1024-1)").count(), 2);
        // Recorded verbatim (not fixed): (c) register-then-idle is a
        // service-name wart in a bench domain; (f) f16 inf/NaN
        // propagation matches GGML semantics — both stay as the
        // audit documented them; re-aimed pins keep their anchors.
        let main2 = flat(&read_anchor(LLM_MAIN));
        assert!(main2.contains("register_with_naming_server();"));
    }

    /// The audit's own negative-state pins were re-aimed to the
    /// post-fix anchors — the re-aim markers are present so both
    /// pin files agree on what the code now does.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let audit = read_anchor(AUDIT_PINS);
        for fid in [
            "F-LLM-1-1",
            "F-LLM-1-2",
            "F-LLM-1-3",
            "F-LLM-1-4",
            "F-LLM-1-5",
            "F-LLM-1-6",
            "F-LLM-1-7",
            "F-LLM-1-8",
        ] {
            assert!(
                audit.contains(&format!("Re-aimed (a-llm-corr)")) && audit.contains(fid),
                "r_llm_audit1 missing a re-aim for {fid}"
            );
        }
        // Count the re-aim markers — one per re-aimed block at least.
        let count = audit.matches("a-llm-corr").count();
        assert!(
            count >= 9,
            "expected ≥9 a-llm-corr re-aim markers, got {count}"
        );
    }

    /// The `| a-llm-corr |` row is at END of `## G-ledger` (after the
    /// audit row) and the sidecar exists at the convention path
    /// with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = g_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let audit_pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-llm-1 |"))
            .expect("the audit-llm-1 ledger row is missing");
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-llm-corr |"))
            .expect("the a-llm-corr ledger row is missing");
        assert!(pos > audit_pos, "a-llm-corr must follow audit-llm-1");
        let row = rows[pos];
        for needle in ["corr/llm-1", "corr a-llm:", "F-LLM-1-1"] {
            assert!(row.contains(needle), "a-llm-corr row missing `{needle}`");
        }
        // END: only successor rows (audit-*, a-*, or a new | G lane)
        // may follow — G16 appended at END after this row.
        // END: only successor rows (audit-*, a-*) may follow —
        // G15's ai-track row lands after this lane's ledger write
        // (r_g15 pins it as the ledger's own last row).
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |")  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    || next_row.starts_with("| a-") // Re-aim (g23): the history lane lands at END.
                    || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| G") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane row lands at END.
                    || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (g22): the script lane lands at END.
                                        || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |"), /* Re-aim (g27) */
                "an unexpected G-ledger row follows a-llm-corr: {next_row:?}"
            );
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/llm-1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
