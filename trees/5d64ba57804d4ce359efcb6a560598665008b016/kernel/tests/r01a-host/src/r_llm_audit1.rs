//! Lane `audit/llm-1` (audit-llm-1): the twenty-sixth external
//! adversarial audit cycle — the SECOND pass over the AI engine
//! stack the eighth cycle scoped: `assist_engine/` (decode
//! gguf_model/stub forward impls + engine + sampler + scratch +
//! weights streams; model reader + ggml blocks; tokenizer
//! BPE/SPM/pretok/bytes/vocab), `assistant/src/main.rs` (the
//! ask/provider domain: stage_weights armed pulls, stream_fetch
//! SEEK+bulk legs, the grant carve, mbx_turn, provider_server),
//! `llm_agent/` (the bench domain + wire legs), and the
//! tool-authority stack (`shared/src/assist_toolcall.rs` grammar +
//! `userland_rt/src/toolcall.rs` exec + `shell/src/main.rs`
//! ShellConfirmGate/`dispatch_line`). The eighth cycle's
//! F-LLM-1-1..8 (all FIXED by `a-llm-corr`) keep their re-aimed
//! pins verbatim below; this cycle's findings continue the ledger
//! at F-LLM-1-9. Conventions replicated verbatim from the
//! d3/vfs/shell/init/assist cycles. Audit lanes fix nothing outside
//! their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the new report exists at `docs/audit/AUDIT-LLM-1.md`, names
//!     the audited tree `b97e1b56`, covers all commissioned
//!     surfaces with a verdict, and carries every required
//!     section; the prior cycle's report still exists at
//!     `docs/audits/AUDIT-REPORT-LLM-1.md` with its own tally;
//!   * F-LLM-1-9..16 carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every new-finding load-bearing anchor re-derives at HEAD:
//!     F-LLM-1-9's five-of-nine scratch gate + `≥`-vs-`==` copy arm
//!     + pub `Scratch` fields + `dequant_row`'s unbounded `dst`;
//!     F-LLM-1-10's stub `scores < cfg.context` bound vs gguf's
//!     `kv.capacity_tokens()` + whole-slice `rmsnorm`/`ff` spans;
//!     F-LLM-1-11's first-token `run_verb`/`run_verb_ok` vs
//!     `dispatch_line`'s `;`/`&&`/`||`/`|` chain segmentation;
//!     F-LLM-1-12's `stream_fetch` SEEK ACK-without-echo-check arm
//!     beside the same file's verified `(r >> 32) != n` arm;
//!     F-LLM-1-13's `byte_size`-accepted no-dequant gtypes vs the
//!     doc's fail-close claim; F-LLM-1-14's `pos as f32` RoPE arm
//!     at both impls; F-LLM-1-15's retire-vs-in-flight ordering;
//!     F-LLM-1-16's verbatim consent-display write;
//!   * the re-aimed F-LLM-1-1..8 anchors all still hold at HEAD
//!     (the `a-llm-corr` fixes are pinned present — `r_llm_corr`'s
//!     own pin requires ≥9 `a-llm-corr` markers + all eight fids);
//!   * the conformant surfaces' anchors hold (reader disjointness,
//!     ggml fail-closed byte_size, engine stop bounds, tokenizer
//!     loop shrink, the armed-pull sentinel classes, compose's
//!     `+? more` stamp, mem_name_ok's namespace grammar, ring
//!     pos_head, SPM len==vocab);
//!   * the cluster census (per-crate file/LoC counts) and the tool
//!     alphabet recount (TOOL_VERBS=15 + TOOL_RUN_VERBS=9 vs the
//!     conformance grammar);
//!   * the `| audit-llm-1 |` row is the last row of `## U-ledger`
//!     (the prior G-ledger row stays under `## G-ledger`), the
//!     sidecar exists at the convention path, `pub mod
//!     r_llm_audit1;` is lib.rs's last decl, and the merged
//!     kernel/src recount cell stays at merged truth (this lane
//!     adds no kernel/src lines).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit/AUDIT-LLM-1.md";
    const PRIOR_REPORT_MD: &str = "docs/audits/AUDIT-REPORT-LLM-1.md";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-llm-1.cmd.txt";
    const LLM_MAIN: &str = "llm_agent/src/main.rs";
    const LLM_MT: &str = "llm_agent/src/microtensor.rs";
    const GGML: &str = "assist_engine/model/src/ggml.rs";
    const READER: &str = "assist_engine/model/src/reader.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB: &str = "assist_engine/decode/src/stub.rs";
    const ENGINE: &str = "assist_engine/decode/src/engine.rs";
    const SAMPLER: &str = "assist_engine/decode/src/sampler.rs";
    const SCRATCH: &str = "assist_engine/decode/src/scratch.rs";
    const RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const CORE_I4: &str = "crates/microtensor-core/src/quant/int4.rs";
    const TOOLCALL_SHARED: &str = "shared/src/assist_toolcall.rs";
    const TOOLCALL_URT: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const LIBVERIDIAN_TYPES: &str = "libveridian/src/types.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const QUANT_PY: &str = "tools/gguf_quantize.py";
    const BPE: &str = "assist_engine/tokenizer/src/bpe.rs";
    const SPM: &str = "assist_engine/tokenizer/src/spm.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Slice between two markers.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..].find(end).map(|i| s + i).unwrap_or(src.len());
        &src[s..e]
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

    fn u_ledger() -> String {
        // `find` + slice — a split().nth(1) would truncate at the
        // `## U-ledger` mentions inside earlier rows' prose.
        let tracker = read_anchor(TRACKER);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    fn g_ledger() -> String {
        let assessment = read_anchor(ASSESSMENT);
        let pos = assessment.find("## G-ledger").expect("## G-ledger missing");
        assessment[pos..].to_string()
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections + every new finding id.
    #[test]
    /// Re-aim (a-llm-corr): the corr wave's `pub mod r_llm_corr1;`
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "b97e1b56",
            "findings-filed",
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "llm_agent/src/microtensor.rs",
            "assist_engine/decode/src/gguf_model.rs",
            "assist_engine/decode/src/stub.rs",
            "crates/microtensor-kv-cache/src/",
            "shared/src/assist_toolcall.rs",
            "userland_rt/src/toolcall.rs",
            "shell/src/main.rs",
            "assistant/src/main.rs",
            "#### F-LLM-1-9",
            "#### F-LLM-1-10",
            "#### F-LLM-1-11",
            "#### F-LLM-1-12",
            "#### F-LLM-1-13",
            "#### F-LLM-1-14",
            "#### F-LLM-1-15",
            "#### F-LLM-1-16",
            "0c/0M/4m/4n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // The prior cycle's report survives untouched — the same
        // lane id's first-cycle tally lives under docs/audits/.
        let prior = read_anchor(PRIOR_REPORT_MD);
        for needle in ["477f4447", "0c/2M/2m/4n", "#### F-LLM-1-8"] {
            assert!(prior.contains(needle), "prior report missing `{needle}`");
        }
    }

    /// Every new finding entry carries the full field block —
    /// surface, stream, reach, bound analysis, severity + trigger
    /// sketch, owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-LLM-1-9",
            "F-LLM-1-10",
            "F-LLM-1-11",
            "F-LLM-1-12",
            "F-LLM-1-13",
            "F-LLM-1-14",
            "F-LLM-1-15",
            "F-LLM-1-16",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.")
                    .map(|e| start + e)
                    .unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    // Re-aim (a-llm-corr): the retire consolidated into
                    // Re-aim (g22): script joined the alphabet (18).
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    // ── F-LLM-1-1..8: the a-llm-corr fixes, pinned at HEAD ─────────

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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
                if needle.starts_with("shape.iter().try_fold") { 2 } else { 1 },
                "from_safetensors_window checked-arithmetic anchor `{needle}` moved — re-derive the F-LLM-1-1 fix"
            ); // Re-aim (class3-corr): F-C3C-3's `checked_num_elements` reuses the same try_fold idiom — 1 -> 2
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
        /* Re-aim (a-kvcache-corr): F-KVCACHE-1-11 made the bump
        checked — the plain `self.pos_head += 1;` at both arms
        became one `checked_add` inside `commit_token`. */
        assert_eq!(
            ring.matches("self.pos_head+=1;").count(),
            0,
            "a plain pos_head add survived the F-KVCACHE-1-11 fix"
        );
        assert!(
            ring.contains("self.pos_head.checked_add(1)")
                && ring.contains("self.pos_head=next_pos;"),
            "the checked pos_head increment moved"
        );
        assert!(ring.contains("self.pos_head=0;"), "the clear() reset moved");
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim. (The retire's
    /// residual lifetime gap is this cycle's F-LLM-1-15.)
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
        // Re-aim (a-llm-corr): the retire consolidated into
        // `retire_job_ptrs` (F-LLM-1-15's in-flight fence) — the
        // store count inside the helper plus ≥2 call sites carries
        // the same claim.
        assert!(
            main.matches("JOB_C_PTR.store(0,Ordering::Relaxed);")
                .count()
                >= 1,
            "a JOB_C_PTR retire arm moved"
        );
        assert!(
            main.matches("retire_job_ptrs();").count() >= 2,
            "a retire call site moved"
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
    /// Re-aimed (audit-llm-1 second pass): anchors re-derived at
    /// `b97e1b56` — the fix still holds verbatim.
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
            planner
                .matches("self.total_bytes.saturating_add(1023)/1024")
                .count(),
            2,
            "the planner kib saturating display moved"
        );
        assert_eq!(
            planner
                .matches("self.total_bytes.saturating_add(1024*1024-1)/(1024*1024)")
                .count(),
            2,
            "the planner mib saturating display moved"
        );
    }

    // ── F-LLM-1-9..16: this cycle's findings, pinned at HEAD ──────

    /// Re-aimed (a-llm-corr): resolved — `forward()`'s scratch gate
    /// verifies all nine consumed buffers at their consumed
    /// lengths (xn ≥ dim, q/attn ≥ nq, k_all/v_all ≥ nkv, ff ≥
    /// hidden) before the first use; `x` copies at the gated
    /// `[..cfg.dim]` span; `dequant_row` bounds `dst` against `k`
    /// before `copy_from_slice`. Every panic arm is unreachable
    /// under a valid-config engine. Pin asserts the nine gate
    /// fields, the gate→first-use ordering, the pub-field
    /// surface, and the `dst.len()` bound.
    #[test]
    fn f_llm_1_9_forward_gate_five_of_nine() {
        let gm = flat(&read_anchor(GGUF_MODEL));
        // The gate enumerates all nine consumed fields at their
        // consumed lengths.
        for needle in [
            "scratch.logits.len()<cfg.vocab",
            "||scratch.x.len()<cfg.dim",
            "||scratch.xn.len()<cfg.dim",
            "||scratch.q.len()<nq",
            "||scratch.k_all.len()<nkv",
            "||scratch.v_all.len()<nkv",
            "||scratch.attn.len()<nq",
            "||scratch.scores.len()<kv.capacity_tokens()",
            "||scratch.ff.len()<cfg.hidden",
        ] {
            assert!(gm.contains(needle), "gguf gate field `{needle}` moved");
        }
        // nq/nkv are named once above the gate — the gate and the
        // matvec legs read the same consumed length.
        for needle in [
            "letnq=cfg.n_heads*cfg.head_dim;",
            "letnkv=cfg.kv_heads*cfg.head_dim;",
        ] {
            assert!(gm.contains(needle), "the `{needle}` name moved");
        }
        // The gate closes before the first scratch write — x copies
        // at the same `..cfg.dim` bound the gate verifies.
        assert_in_order(
            &gm,
            &[
                "scratch.logits.len()<cfg.vocab",
                "returnErr(DecodeError::BufferTooSmall);",
                "scratch.x[..cfg.dim].copy_from_slice(&self.arena.row[..cfg.dim]);",
            ],
        );
        // The consumed spans are the gated spans.
        assert!(
            gm.contains("scratch.xn[..cfg.dim]") && gm.contains("scratch.v_all"),
            "the bounded xn/v_all consumption sites moved"
        );
        // `Scratch`'s fields are pub — caller-constructible and
        // caller-resizable outside ScratchPlan.
        let sc = flat(&read_anchor(SCRATCH));
        for field in [
            "pubx:&'amut[f32],",
            "pubxn:&'amut[f32],",
            "pubq:&'amut[f32],",
            "pubk_all:&'amut[f32],",
            "pubv_all:&'amut[f32],",
            "pubattn:&'amut[f32],",
            "pubscores:&'amut[f32],",
            "pubff:&'amut[f32],",
            "publogits:&'amut[f32],",
        ] {
            assert!(sc.contains(field), "Scratch field `{field}` moved");
        }
        // `dequant_row` bounds `dst` against `k` before
        // `copy_from_slice` — the typed refusal, not a panic.
        let raw = read_anchor(GGUF_MODEL);
        let dq = fn_body(&raw, "pub fn dequant_row");
        assert!(
            dq.contains("dst.len()") && dq.contains("BufferTooSmall"),
            "dequant_row's dst bound moved"
        );
        // The stub's gate is the same nine fields (its own
        // divergence was F-LLM-1-10).
        let stub = flat(&read_anchor(STUB));
        for needle in [
            "scratch.logits.len()<cfg.vocab",
            "||scratch.x.len()<cfg.dim",
            "||scratch.xn.len()<cfg.dim",
            "||scratch.q.len()<nq",
            "||scratch.k_all.len()<nkv",
            "||scratch.v_all.len()<nkv",
            "||scratch.attn.len()<nq",
            "||scratch.ff.len()<cfg.hidden",
        ] {
            assert!(stub.contains(needle), "stub gate field `{needle}` moved");
        }
    }

    /// Re-aimed (a-llm-corr): resolved — the stub's scores bound
    /// now checks `kv.capacity_tokens()` verbatim, the same
    /// variable the gguf path gates on, and the `rmsnorm`/`ff`
    /// spans are bounded `..cfg.dim`/`..cfg.hidden` — the parity
    /// impl checks the same quantity it consumes.
    #[test]
    fn f_llm_1_10_stub_parity_wrong_variable() {
        let stub = flat(&read_anchor(STUB));
        assert!(
            !stub.contains("||scratch.scores.len()<cfg.context"),
            "the stub's cfg.context scores bound returned"
        );
        assert!(
            stub.contains("scratch.scores.len()<kv.capacity_tokens()"),
            "the stub's capacity bound moved"
        );
        let gm = flat(&read_anchor(GGUF_MODEL));
        assert!(
            gm.contains("||scratch.scores.len()<kv.capacity_tokens()"),
            "the gguf capacity bound moved"
        );
        // The consumed bound is `len = kv.len_tokens()` — the
        // ring's live length, not cfg.context.
        assert!(
            stub.contains("letlen=kv.len_tokens();"),
            "the stub's len derivation moved"
        );
        assert!(
            stub.contains("scratch.scores[t]=") && stub.contains("scratch.scores[..len]"),
            "the stub's scores[t]/softmax[..len] indexing moved"
        );
        // Bounded-slice arms at the gated span — the stub's three
        // rmsnorm calls carry `..cfg.dim`, the ff relu `..cfg.hidden`.
        assert_eq!(
            stub.matches("rmsnorm(&scratch.x[..cfg.dim],").count(),
            3,
            "the stub's bounded rmsnorm count moved"
        );
        assert!(
            stub.contains("forvinscratch.ff[..cfg.hidden].iter_mut()"),
            "the stub's bounded ff relu moved"
        );
        // gguf's bounded equivalents.
        assert!(
            gm.contains("rmsnorm(&scratch.x[..cfg.dim],&self.arena.row[..cfg.dim],eps,&mutscratch.xn[..cfg.dim])"),
            "gguf's bounded rmsnorm arm moved"
        );
        // Host model — the ring-capacity bound is the right gate:
        // capacity C > cfg.context D, scores sized C ≥ len, so
        // scores[t] for t < len is always in-bounds — and a stale
        // cfg.context bound would have been looser than the slice.
        let cfg_context = 4usize;
        let capacity = 8usize;
        let scores = vec![0.0f32; capacity];
        let mut len = 0usize;
        for _ in 0..capacity {
            if len < capacity {
                len += 1;
            }
        }
        assert!(cfg_context < len, "the ring can fill past cfg.context");
        assert_eq!(scores.len(), capacity);
        assert!(
            scores.get(len - 1).is_some(),
            "t < len ≤ capacity is in-bounds"
        );
    }

    /// Re-aimed (a-llm-corr): resolved — the first-token
    /// `run_verb_ok` check now runs UNDER `run_line_ok`'s
    /// whole-line gate: `<line>` is split on the same chain
    /// grammar `dispatch_line` uses (`;`/`&&`/`||` segments, `|`
    /// stages), and EVERY segment's head verb must sit in
    /// TOOL_RUN_VERBS ∪ TOOL_VERBS (the 15-verb observation
    /// alphabet) — a control keyword, an unknown verb, an empty
    /// stage, or an eighth chain/pipe element is a typed
    /// `run: verb not allowed` refusal at parse, before any
    /// `propose`. The run payload is a command list, not a script.
    #[test]
    fn f_llm_1_11_run_verb_first_token_only() {
        let shared = flat(&read_anchor(TOOLCALL_SHARED));
        for needle in [
            "pubfnrun_verb(line:&str)->&str{",
            "matchline.find(''){", // ' ' flattens to ''
            "Some(i)=>&line[..i],",
            "pubfnrun_verb_ok(verb:&str)->bool{",
            "TOOL_RUN_VERBS.contains(&verb)",
        ] {
            assert!(shared.contains(needle), "run_verb anchor `{needle}` moved");
        }
        // The whole-line gate's mechanism — the dispatch grammar's
        // chain/stage split reproduced verbatim, heads whitelisted
        // against the union of both alphabets.
        for needle in [
            "pubfnrun_line_ok(line:&str)->bool{",
            "fnrun_verb_union(verb:&[u8])->bool{",
            "fnrun_stage_verb<'a>(stage:&'a[u8])->&'a[u8]",
            "fnrun_assign_shape(head:&[u8])->bool{",
            "constTOOL_RUN_CHAIN_MAX:usize=8;",
            "constTOOL_RUN_STAGES_MAX:usize=8;",
            "pubconstTOOL_REFUSED_RUN_VERB:&[u8]=b\"refusedrun:verbnotallowed\";",
        ] {
            assert!(
                shared.contains(needle),
                "run_line_ok anchor `{needle}` moved"
            );
        }
        // The nine-verb mutate family is verbatim.
        assert!(
            shared.contains("TOOL_RUN_VERBS:[&str;9]=[\"write\",\"append\",\"rm\",\"cp\",\"mv\",\"mkdir\",\"touch\",\"rmdir\",\"tee\",]"),
            "the TOOL_RUN_VERBS alphabet moved"
        );
        // The exec layer's ordering — first-token check, then the
        // WHOLE-line whitelist gate, then the bound, then propose.
        let urt = flat(&read_anchor(TOOLCALL_URT));
        assert_in_order(
            &urt,
            &[
                "tc::ToolCall::Run{line}=>{",
                "letverb=tc::run_verb(line);",
                "if!tc::run_verb_ok(verb){",
                "}elseif!tc::run_line_ok(line){",
                "}elseifout.runs>=tc::TOOL_RUN_MAX{",
            ],
        );
        // dispatch_line's segmentation — `;` + `&&`/`||` split +
        // bare `|` → pipe sentinel — every segment reaches dispatch.
        let shell = flat(&read_anchor(SHELL));
        for needle in [
            "fndispatch_line(con:u64,line:&[u8])->bool{",
            "b==b'&'&&line.get(i+1)==Some(&b'&')",
            "b==b'|'&&line.get(i+1)==Some(&b'|')",
            "ifb==b';'||wide.is_some()",
            "ifb==b'|'{",
            "fndispatch(con:u64,line:&[u8])->bool{",
        ] {
            assert!(
                shell.contains(needle),
                "dispatch_line chain anchor `{needle}` moved"
            );
        }
        // The tail segments' alphabet — verbs outside
        // TOOL_RUN_VERBS reachable via dispatch.
        for verb in [
            "\"run\"=>cmd_run(con,",
            "\"kill\"=>cmd_kill(con,arg)",
            "\"edit\"|\"ed\"=>{",
            "\"ask\"=>cmd_ask(con,",
            "\"set\"=>cmd_set(con,",
            "\"unset\"=>cmd_unset(con,",
            "\"tool\"=>cmd_tool(con,",
        ] {
            assert!(shell.contains(verb), "dispatch verb `{verb}` moved");
        }
        // NoConfirm at BOTH ask-domain tool_loop sites — the
        // console-less leg's only answer is confirm-required (the
        // work order's axis-7 question: no mutation path under ask).
        let ask = flat(&read_anchor(ASK));
        assert_eq!(
            ask.matches("toolcall::NoConfirm").count(),
            2,
            "ask's NoConfirm gate census moved"
        );
        assert!(
            !ask.contains("ShellConfirmGate"),
            "ask gained a console gate — the no-mutation answer changed"
        );
    }

    /// Re-aimed (a-llm-corr): resolved — `stream_fetch` now
    /// compares the SEEK reply's echoed `new_off` (`r >> 32`)
    /// against the requested `off` exactly, after the ACK class
    /// and before the `got < want` pull: a drifted echo is the
    /// typed `seek echo drift` refusal, matching the write arm's
    /// own `(r >> 32) != n` verification convention.
    #[test]
    fn f_llm_1_12_stream_fetch_seek_echo_unverified() {
        let raw = read_anchor(ASSISTANT);
        let body = fn_body(&raw, "fn stream_fetch(");
        let f = flat(body);
        for needle in [
            "D3_VFS_SEEK,fd,D3_VFS_SEEK_SET,off",
            "ifr&0xffff_ffff!=D3_OP_ACK{returnErr(D3_VFS_ERR_IO);}",
            "Ok(got)ifgot<want=>returnErr(D3_VFS_ERR_IO),",
        ] {
            assert!(f.contains(needle), "stream_fetch arm `{needle}` moved");
        }
        // The echo IS compared inside the fetch leg — exactly,
        // against the requested cursor, before the pull resumes.
        for needle in ["if(r>>32)!=off{", "[ASSIST]seekechodrift"] {
            assert!(
                f.contains(needle),
                "stream_fetch's new_off echo check `{needle}` moved"
            );
        }
        // The check sits after the ACK class and before the pull.
        assert_in_order(
            &f,
            &[
                "ifr&0xffff_ffff!=D3_OP_ACK",
                "(r>>32)!=off",
                "Ok(got)ifgot<want=>returnErr(D3_VFS_ERR_IO),",
            ],
        );
        // The contrast: the same file's write arm verifies the
        // echoed field — the convention exists.
        let all = flat(&raw);
        assert!(
            all.contains("ifr&0xffff_ffff!=D3_OP_ACK||(r>>32)!=nasu64{"),
            "the write arm's `(r >> 32) != n` verification moved"
        );
        // The wire's clamp semantics — the reply carries the
        // server's real cursor.
        let vfs = read_anchor("vfs_server/src/main.rs");
        assert!(
            vfs.contains("clamped reposition, replies") && vfs.contains("`ACK | new_off << 32`"),
            "the SEEK contract's clamped-echo doc moved"
        );
        // The docstring's own claim — "pins the cursor" only when
        // the echo is compared. (The doc wraps a `///` line between
        // the reply and `reply pins`.)
        assert!(
            all.contains("SEEK's`ACK|new_off<<32`") && all.contains("replypinsthecursor"),
            "the stream_fetch doc's pin-the-cursor claim moved"
        );
    }

    /// Re-aimed (a-llm-corr): resolved — `bind()`'s per-tensor
    /// loops now consult `GgmlType::has_row_dequant()` before
    /// `byte_size(k)`: a gtype without a row-dequant arm is the
    /// typed `BadModel("ggml type without row dequant")` refusal
    /// at bind, not a lazy mid-forward `_` arm. The doc's
    /// fail-close claim is load-time truth again.
    #[test]
    fn f_llm_1_13_lazy_gtype_refusal() {
        let raw = read_anchor(GGUF_MODEL);
        // The doc's claim.
        assert!(
            flat(&raw).contains("aggmltypewithoutadequantpath"),
            "the loader doc's fail-close claim moved"
        );
        // bind() sizes rows via byte_size — no dequant-path check.
        let bind = fn_body(&raw, "fn bind(");
        let bf = flat(bind);
        assert!(
            bf.contains("gt.byte_size(k)"),
            "bind's byte_size sizing moved"
        );
        // bind() consults the dequant-path gate at BOTH per-tensor
        // sizing loops — the typed refusal fires at load time.
        assert!(
            bf.contains("if!gt.has_row_dequant(){"),
            "bind's has_row_dequant gate moved"
        );
        assert_eq!(
            bf.matches("if!gt.has_row_dequant(){").count(),
            2,
            "bind's dequant-path gate census moved"
        );
        // The production predicate and its census — exactly the
        // seven row-dequant arms, nothing else.
        let ggml_src = flat(&read_anchor(GGML));
        assert!(
            ggml_src.contains("pubconstfnhas_row_dequant(self)->bool{")
                && ggml_src.contains(
                    "Self::F32|Self::F16|Self::Q4_0|Self::Q4_1|Self::Q5_0|Self::Q5_1|Self::Q8_0"
                ),
            "has_row_dequant's alphabet moved"
        );
        // The lazy refusal stays as the defense-in-depth arm.
        assert!(
            flat(&raw)
                .contains("_=>returnErr(DecodeError::BadModel(\"ggmltypewithoutrowdequant\"))"),
            "dequant_row's lazy BadModel arm moved"
        );
        // The direct types byte_size accepts (the bind-OK set
        // beyond the seven dequant arms).
        let ggml = flat(&read_anchor(GGML));
        for t in ["Self::I8", "Self::I16", "Self::I32"] {
            assert!(
                ggml.contains(t),
                "the non-dequant ggml type `{t}` census moved"
            );
        }
    }

    /// Re-aimed (a-llm-corr): resolved — RoPE's angle leg promotes
    /// to f64 at BOTH impls (`pos as f64 * freq`, `libm::pow`/
    /// `libm::cos`/`libm::sin` in f64, the result narrowed to f32
    /// once at the end), so `pos_head`'s unbounded absolute counter
    /// stays exact to the named `ROPE_F64_POS_EXACT_MAX` (2^53)
    /// bound — positions past 2^24 no longer alias adjacent tokens
    /// to identical angles.
    #[test]
    fn f_llm_1_14_rope_f32_pos_ceiling() {
        // The named bound — a pinned const, not a magic literal.
        let gm = flat(&read_anchor(GGUF_MODEL));
        assert!(
            gm.contains("pubconstROPE_F64_POS_EXACT_MAX:u64=1<<53;"),
            "ROPE_F64_POS_EXACT_MAX moved"
        );
        for (file, name) in [(GGUF_MODEL, "gguf_model"), (STUB, "stub")] {
            let src = flat(&read_anchor(file));
            for needle in [
                "letfreq=libm::pow(thetaasf64,",
                "letang=posasf64*freq;",
                "let(c,s)=(libm::cos(ang)asf32,libm::sin(ang)asf32);",
            ] {
                assert!(
                    src.contains(needle),
                    "{name}'s f64-promotion arm `{needle}` moved"
                );
            }
            assert!(
                !src.contains("letang=posasf32*freq;"),
                "{name}'s f32 angle arm returned"
            );
        }
        // pos_head is unbounded by design (the F-LLM-1-2 fix) —
        // the f32 ceiling sits on the wrap path the counter serves.
        let ring = flat(&read_anchor(RING));
        /* Re-aim (a-kvcache-corr): F-KVCACHE-1-11 — the counter is
        checked at usize::MAX (`checked_add`), not a plain add. */
        assert!(
            ring.contains("pos_head:usize,") && ring.contains("self.pos_head.checked_add(1)"),
            "the unbounded pos_head counter moved"
        );
        // Host model — adjacent positions alias at f32 resolution
        // (the defect's mechanism) and stay distinct at f64 up to
        // the named bound (the fix's claim).
        assert_eq!(
            (1usize << 24) as f32,
            ((1usize << 24) + 1) as f32,
            "the 2^24 f32 alias model"
        );
        assert_ne!((1usize << 22) as f32, ((1usize << 22) + 1) as f32);
        assert_ne!(
            (1u64 << 24) as f64,
            ((1u64 << 24) + 1) as f64,
            "the f64 promotion no longer aliases at 2^24"
        );
        assert_eq!(
            (1u64 << 53) as f64,
            ((1u64 << 53) + 1) as f64,
            "the named bound is the real f64 mantissa ceiling"
        );
    }

    /// Re-aimed (a-llm-corr): resolved — `retire_job_ptrs` fences
    /// in-flight claimants before the caller's buffers die: the
    /// five pointer stores close the late-claimant window, the
    /// `JOB_CLAIM_EPOCH` bump ejects a claimant that slipped
    /// between its in-flight increment and its epoch re-load, and
    /// a bounded drain spins `JOB_CLAIM_IN_FLIGHT` to zero before
    /// return — the retired pointers are provably unreferenced.
    /// Pin asserts the claim preamble (load-epoch → increment →
    /// recheck → back-out), the retire sequence, and both call
    /// sites.
    #[test]
    fn f_llm_1_15_smp_retire_vs_in_flight_claimant() {
        let main = flat(&read_anchor(LLM_MAIN));
        // The claim preamble — the SeqCst Dekker pair against the
        // retire side's epoch-bump-then-drain.
        for needle in [
            "staticJOB_CLAIM_IN_FLIGHT:AtomicUsize=AtomicUsize::new(0);",
            "staticJOB_CLAIM_EPOCH:AtomicU64=AtomicU64::new(0);",
            "letclaim_epoch=JOB_CLAIM_EPOCH.load(Ordering::SeqCst);",
            "JOB_CLAIM_IN_FLIGHT.fetch_add(1,Ordering::SeqCst);",
            "ifJOB_CLAIM_EPOCH.load(Ordering::SeqCst)!=claim_epoch{",
            "JOB_CLAIM_IN_FLIGHT.fetch_sub(1,Ordering::SeqCst);",
        ] {
            assert!(main.contains(needle), "claim fence `{needle}` moved");
        }
        // The null-check arms stay — late claimants still fenced by
        // the retired stores inside the claimed body.
        for needle in [
            "leta_ptr=JOB_A_PTR.load(Ordering::Relaxed)as*constf32;",
            "letc_ptr=JOB_C_PTR.load(Ordering::Relaxed)as*mutf32;",
            "ifa_ptr.is_null()||b_ptr.is_null()||c_ptr.is_null(){",
        ] {
            assert!(main.contains(needle), "worker claim arm `{needle}` moved");
        }
        // The retire mechanism — pointer stores, epoch bump, then
        // the bounded drain, inside the named helper both
        // run_smp_* legs call.
        for needle in [
            "fnretire_job_ptrs(){",
            "JOB_CLAIM_EPOCH.fetch_add(1,Ordering::SeqCst);",
            "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            "RETIRE_DRAIN_SPINS",
            "retiredraintimeout",
        ] {
            assert!(main.contains(needle), "retire drain `{needle}` moved");
        }
        assert_eq!(
            main.matches("JOB_C_PTR.store(0,Ordering::Relaxed);")
                .count(),
            1,
            "the pointer retire moved out of retire_job_ptrs"
        );
        assert!(
            main.matches("retire_job_ptrs();").count() >= 2,
            "a retire call site moved"
        );
        // The ordering inside the helper — stores, epoch bump, drain.
        let raw = read_anchor(LLM_MAIN);
        let retire = fn_body(&raw, "fn retire_job_ptrs");
        let rf = flat(retire);
        assert_in_order(
            &rf,
            &[
                "JOB_C_PTR.store(0,Ordering::Relaxed);",
                "JOB_CLAIM_EPOCH.fetch_add(1,Ordering::SeqCst);",
                "whileJOB_CLAIM_IN_FLIGHT.load(Ordering::SeqCst)!=0{",
            ],
        );
        // The bench tensors are caller locals — the edge the drain
        // now fences.
        assert!(
            main.contains("letbench32_a=make_bench_tensor(32,0.25);"),
            "the caller-local bench tensors moved"
        );
    }

    /// Re-aimed (a-llm-corr): resolved — `propose` renders the
    /// line through `con_write_escaped`: printable ASCII passes
    /// verbatim and every other byte displays as `\\xNN` inside the
    /// line bound — what the user approves is byte-exact what is
    /// displayed.
    #[test]
    fn f_llm_1_16_propose_writes_raw_line() {
        let raw = read_anchor(SHELL);
        // The escaping layer — printable bytes verbatim, the rest
        // `\xNN` lowercase-hex, chunked through the bounded buffer.
        let body = fn_body(&raw, "fn con_write_escaped(");
        let esc = flat(body);
        for needle in [
            "fncon_write_escaped(con:u64,line:&[u8]){",
            "constHEX:&[u8;16]=b\"0123456789abcdef\";",
            "letmutesc=[0u8;tc::TOOL_RUN_LINE_MAX*4];",
            "(0x20..=0x7e).contains(&b)",
            "[b'\\\\',b'x',HEX[(b>>4)asusize],HEX[(b&0xf)asusize]]",
        ] {
            assert!(esc.contains(needle), "escape arm `{needle}` moved");
        }
        let body = fn_body(&raw, "fn propose(");
        let f = flat(body);
        for needle in [
            "con_write(self.con,b\"\\r\\nassist-run:\")",
            "con_write_escaped(self.con,line);",
            "con_write(self.con,b\"\\r\\nconfirm?[y/n]\")",
        ] {
            assert!(f.contains(needle), "propose arm `{needle}` moved");
        }
        // The raw line never reaches the console unescaped — the
        // display path is the escaped writer only.
        assert!(
            !f.contains("con_write(self.con,line);"),
            "propose's raw-line write returned"
        );
        let all = flat(&raw);
        assert!(
            all.contains("constCONFIRM_LINE_MAX:usize=8;"),
            "the bounded confirm answer moved"
        );
    }

    // ── censuses + conformant surfaces ─────────────────────────────

    /// The cluster census — per-crate file/LoC counts at HEAD.
    /// Counted mechanically (newline-terminated lines), not
    /// doc-claimed.
    #[test]
    fn cluster_census() {
        let count = |rel: &str| -> usize {
            std::fs::read(repo_root().join(rel))
                .unwrap_or_else(|_| panic!("{rel} unreadable"))
                .iter()
                .filter(|&&b| b == b'\n')
                .count()
        };
        // assist_engine/decode — nine files.
        let decode = [
            ("assist_engine/decode/src/engine.rs", 140),
            ("assist_engine/decode/src/error.rs", 68),
            // Re-aim (a-llm-corr): +34 — nine-field gate, dst bound,
            // bind dequant gates, f64 RoPE.
            ("assist_engine/decode/src/gguf_model.rs", 713),
            // Re-aim (a-llm-corr): +34 — nine-field gate, dst bound,
            ("assist_engine/decode/src/lib.rs", 32),
            ("assist_engine/decode/src/model.rs", 78),
            ("assist_engine/decode/src/sampler.rs", 26),
            ("assist_engine/decode/src/scratch.rs", 97),
            // Re-aim (a-llm-corr): +17 — nine-field gate parity,
            // bounded spans, checked embed row.
            // Re-aim (mtcore-r1-corr): +64 — R-6 checked WeightPlan +
            // Result-returning quantize closure (455 → 526).
            ("assist_engine/decode/src/stub.rs", 526),
            // Re-aim (a-llm-corr): +17 — nine-field gate parity,
            ("assist_engine/decode/src/weights.rs", 144),
        ];
        let mut total = 0usize;
        for (f, n) in decode {
            assert_eq!(count(f), n, "{f} line count drifted");
            total += n;
        }
        // Re-aim (mtcore-r1-corr): stub.rs +64 → cluster total 1,817.
        assert_eq!(total, 1_824, "decode cluster total drifted");
        let model = [
            ("assist_engine/model/src/error.rs", 63),
            // Re-aim (a-llm-corr): +18 — has_row_dequant.
            ("assist_engine/model/src/ggml.rs", 321),
            // Re-aim (a-llm-corr): +18 — has_row_dequant.
            ("assist_engine/model/src/lib.rs", 22),
            ("assist_engine/model/src/reader.rs", 432),
            ("assist_engine/model/src/value.rs", 328),
        ];
        total = 0;
        for (f, n) in model {
            assert_eq!(count(f), n, "{f} line count drifted");
            total += n;
        }
        assert_eq!(total, 1_166, "model cluster total drifted");
        let tokenizer = [
            ("assist_engine/tokenizer/src/bpe.rs", 164),
            ("assist_engine/tokenizer/src/bytes.rs", 113),
            ("assist_engine/tokenizer/src/error.rs", 43),
            ("assist_engine/tokenizer/src/lib.rs", 26),
            ("assist_engine/tokenizer/src/pretok.rs", 496),
            ("assist_engine/tokenizer/src/spm.rs", 330),
            ("assist_engine/tokenizer/src/vocab.rs", 213),
        ];
        total = 0;
        for (f, n) in tokenizer {
            assert_eq!(count(f), n, "{f} line count drifted");
            total += n;
        }
        assert_eq!(total, 1_385, "tokenizer cluster total drifted");
        let llm_agent = [
            // Re-aim (a-llm-corr): +51 — claim epoch/counter +
            // retire_job_ptrs drain.
            (
                "llm_agent/src/main.rs",
                978, /* Re-aim (merge-w13-guest-oom union): llm_agent/main 976 -> 978 at fused tip */ /* Re-aim (userland-rt-r1): -21 — membered claim onto register_service_boot_class */ /* Re-aim (registry-tidpin): +11 — member pair on the scoped REGISTER */
            ), // Re-aim (door2-r1-corr): +35 scope word + recv-class split + unmap // Re-aim (class3-corr): +6 — Option-unwrap selftest call sites (F-C3C-3) // Re-aim (door2-corr): +58 — F-DOOR-5 accepted-sender shape + deposit release
            // Re-aim (a-llm-corr): +51 — claim epoch/counter +
            ("llm_agent/src/microtensor.rs", 748), // Re-aim (class3-r1-corr): +4 — checked group-count add (R-CLASS3-3) // Re-aim (class3-corr): +11 — Option-returning from_int4_parts (F-C3C-3)
            ("llm_agent/src/kv_cache_smoke.rs", 14),
            ("llm_agent/src/microtensor_core_smoke.rs", 14),
        ];
        total = 0;
        for (f, n) in llm_agent {
            assert_eq!(count(f), n, "{f} line count drifted");
            total += n;
        }
        assert_eq!(total, 1_754 /* Re-aim (merge-w13-guest-oom union): 1_752 -> 1_754 (main +2) */, "llm_agent cluster total drifted"); // Re-aim (userland-rt-r1): -21 — membered claim onto register_service_boot_class // Re-aim (registry-tidpin): +11 — member pair on the scoped REGISTER // Re-aim (class3-r1-corr): +4 — R-CLASS3-3 // Re-aim (class3-corr): +17 — F-C3C-3 Option conversion // Re-aim (door2-corr): +58 — F-DOOR-5 handshake hardening
                                                                     // Re-aim (a-llm-corr + ai-g18): the corr grew the grammar
                                                                     // Re-aim (g18-r1-corr): the honest-bound restatement +
                                                                     // Re-aim (llm-r1-corr): the `$(` close-scan twin +
                                                                     // Re-aim (g18-r1-corr): +26 on assist_toolcall (bound
                                                                     // Re-aim (llm-r2-corr): +100 on assist_toolcall (the
                                                                     // Re-aim (g19): +78 on assist_toolcall.
                                                                     // Re-aim (g20): +332 on assist_toolcall / +46 on
                                                                     // Re-aim (g22-r1-corr): marker + stage class + case rule +88.
                                                                     // Re-aim (g22-r3-corr)
                                                                     // Re-aim (a-shell-corr): +10 — hold-provider table helpers.
                                                                     // Re-aim (g22)
                                                                     // Re-aim (a-llm-corr + ai-g18): the corr grew the grammar
                                                                     // (run_line_ok +185, whole-line arm +10) and the multi-tool
                                                                     // lane +115/+99 on top — merged truth census.
                                                                     // Re-aim (g18-r1-corr): the honest-bound restatement +
                                                                     // ctx-bound row-prefix arm — merged truth 1,285 / 2,477.
                                                                     // Re-aim (u5): +21 — SLOT_EPOCH table + direct-index find_sid.
        assert_eq!(
            count("assistant/src/main.rs"),
            3_519 /* Re-aim (userland-rt-r1): -8 — door legs on the shared helpers */ /* Re-aim (a-wave4-corr): +1 assistant LoC */
        );
        // Re-aim (llm-r1-corr): the `$(` close-scan twin +
        // inner-alphabet census + depth-tagged gate (+141), and
        // the toolcall gate-consult comment names it (+3).
        // Re-aim (g18-r1-corr): +26 on assist_toolcall (bound
        // restatement) and +16 on toolcall (row-prefix arm).
        // Re-aim (llm-r2-corr): +100 on assist_toolcall (the
        // span census grew: `>`/`NAME=VAL` arms, dispatchability,
        // the U21 pipe census, the F-2 named bound).
        // Re-aim (g19): +78 on assist_toolcall.
        // Re-aim (g20): +332 on assist_toolcall / +46 on
        // toolcall (the repair arm in the 'seq walk).
        // Re-aim (g22-r1-corr): marker + stage class + case rule +88.
        assert!(count("shared/src/assist_toolcall.rs") == crate::expected_count("shared/src/assist_toolcall.rs") /* Re-aim (succ-table) */, "r_llm_audit1.rs assist_toolcall count drifted"); // markers preserved: /* Re-aim (merge u40) */ /* Re-aim (merge g27) */ /* Re-aim (merge shell-r3) */ // Re-aim (g26): +125 TOOL_SEARCH parse/canonical arms // Re-aim (g22-r3-corr): +41 census arms: script census + verb // Re-aim (g25): +105
 /* Re-aim (a-wave5-corr) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
        // Re-aim (a-shell-corr): +10 — hold-provider table helpers.
        // Re-aim (u5): +29 — drain_lapsed note + BAD_SID mid-drain classify.
        assert_eq!(count("userland_rt/src/toolcall.rs"), crate::expected_count("userland_rt/src/toolcall.rs") /* Re-aim (merge g27) */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-wave5-corr): +25 — search_file bound guard + emit_more floor guards */ /* Re-aim (g26): +238 exec_search/search_file/search_hit */ /* Re-aim (g25): +245 */ /* Re-aim (a-wave4-corr): +7 toolcall.rs LoC */ /* Re-aim (g25) */); // Re-aim (g22): script arm
 /* Re-aim (a-class2-corr) */ /* Re-aim (merge succ-table) */
        // the 15+9 census the report's coverage matrix stands on.
        let shared = flat(&read_anchor(TOOLCALL_SHARED));
        assert!(
            // Re-aim (g22): script joined the alphabet (18).
            shared.contains("pubconstTOOL_VERBS:[&str;23]="), /* Re-aim (merge g27) */
            "the TOOL_VERBS alphabet size moved"
        );
        assert!(
            shared.contains("TOOL_RUN_VERBS:[&str;9]="),
            "the TOOL_RUN_VERBS alphabet size moved"
        );
        for needle in [
            "TOOL_BUDGET:u32=4",
            "TOOL_RUN_MAX:u32=2",
            "TOOL_TAG_MAX:usize=96",
            "TOOL_TAG_INNER_MAX:usize=TOOL_TAG_MAX-TOOL_TAG_CLOSE.len();",
            "TOOL_RUN_LINE_MAX:usize=TOOL_TAG_INNER_MAX-TOOL_CONFIRM_PREFIX.len();",
            "TOOL_CALL_MAX:usize=TOOL_TAG_MAX;",
            "TOOL_RESULT_MAX:usize=896",
        ] {
            assert!(shared.contains(needle), "tool bound `{needle}` moved");
        }
    }

    /// The dequant block census: five ggml block types with their
    /// byte sizes, five dequantize impls, five parse impls, the
    /// `byte_size` fail-closed arm, dequant_row's five dispatch arms,
    /// and the three in-tree int4 decode conventions.
    #[test]
    fn dequant_block_census() {
        let ggml = flat(&read_anchor(GGML));
        assert_eq!(
            ggml.matches("pubfndequantize(&self,out:&mut[f32])->Result<(),GgufError>{")
                .count(),
            5,
            "the ggml dequantize census changed — re-derive"
        );
        assert_eq!(
            ggml.matches("pubfnparse(buf:&[u8])->Result<Self,GgufError>{")
                .count(),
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
            gm.matches("src.read_at(off,&mutenc[..row_bytes])?;")
                .count(),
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
        // Re-aim (class3-corr): F-C3C-3 converted the panic asserts
        // to `None` refusals — the staged-descriptor panic lever is
        // gone; pin the refusal shapes instead.
        for needle in [
            "ifshape.len()!=2{returnNone;}",
            "ifbytes.len()!=(elems+1)/2{returnNone;}",
            "ifgroup_size==0{returnNone;}",
            "ifSome(scales.len())!=groups.checked_mul(n){returnNone;}",
            "->Option<Self>",
        ] {
            assert!(
                mt.contains(needle),
                "QuantizedTensor refusal `{needle}` moved"
            );
        }
        for needle in [
            "assert_eq!(shape.len(),2);",
            "assert!(group_size>0,\"INT4groupsizemustbenon-zero\");",
        ] {
            assert!(
                !mt.contains(needle),
                "QuantizedTensor panic assert `{needle}` returned"
            );
        }
    }

    /// The conformant surfaces' anchors hold — the transcript
    /// bound-walk + witness, engine-per-turn splice, ctx carve
    /// bound, tokenizer loop shrink, GGUF extent bound, the armed
    /// pull's sentinel classes, the compose `+? more` stamp, the
    /// mem-name grammar, the SPM vocab-length gate, and the
    /// multi-seq cache's shared-block CoW refusal.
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
        assert!(bpe.contains("syms.len()"), "the BPE sym bound moved");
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
        // The armed-pull sentinel discipline — Done only when the
        // sentinel arrives with got ≥ want.
        let urt = flat(&read_anchor(TOOLCALL_URT));
        for needle in [
            "PullDrain::Done{",
            "PullDrain::Ambiguous{",
            "PullDrain::Lapsed{",
            "PullDrain::Overrun{",
            "push_refuse_ambiguity(",
            "\"refusedwire-ambiguity\"",
        ] {
            assert!(urt.contains(needle), "pull sentinel class `{needle}` moved");
        }
        // mem_name_ok — the `assist_mem_<slug>` namespace grammar.
        let shared = flat(&read_anchor(TOOLCALL_SHARED));
        assert!(
            shared.contains("pubfnmem_name_ok(name:&str)->bool{")
                && shared.contains("TOOL_WRITE_PREFIX"),
            "the mem-name grammar moved"
        );
        // The multi-seq cache's CoW refusal + validate-then-mutate
        // fork.
        let multi = flat(&read_anchor(MULTI));
        for needle in [
            "KvCacheError::SharedBlockWrite",
            "ref_counts[physical_block_index]>1",
            "fork_sequence_prefix(",
            "KvCacheError::RefCountOverflow",
        ] {
            assert!(multi.contains(needle), "multi-seq anchor `{needle}` moved");
        }
        // find_tag's first-`[[tool:`-wins + tag window bounds.
        assert!(
            shared.contains("TOOL_TAG_OPEN"),
            "the tool-tag open needle moved"
        );
    }

    /// The coverage matrix rows + bound-class columns exist.
    #[test]
    fn coverage_matrix_rows() {
        let report = read_anchor(REPORT_MD);
        for row in [
            "gguf_model forward",
            "dequant_row/bind",
            "stub forward",
            "engine/sampler/scratch",
            "reader/value/ggml",
            "tokenizer ×5",
            "weights.rs Pulled",
            "assist_toolcall grammar",
            "toolcall exec/tool_loop",
            "assistant main",
            "shell gate/dispatch",
            "llm_agent",
            "kv-cache ×5",
        ] {
            assert!(report.contains(row), "coverage row `{row}` missing");
        }
        for col in [
            "untrusted-parse",
            "shape-product overflow",
            "KV/wrap",
            "tokenizer-mint",
            "pull legs",
            "sampling",
            "verb alphabet",
            "arena re-check",
            "wire legs",
            "index arithmetic",
        ] {
            assert!(report.contains(col), "coverage column `{col}` missing");
        }
    }

    // ── ledger + sidecar + lib.rs + merged recount ────────────────

    /// This lane's own row is the LAST row of `## U-ledger`
    /// (successor lanes append below it under the family
    /// whitelists); the prior cycle's `| audit-llm-1 |` row stays
    /// in `## G-ledger` with `| a-llm-corr |` after it; and the
    /// sidecar exists at the convention path with the required
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-llm-1 |"))
            .expect("the audit-llm-1 U-ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit-llm-1",
            "audit/llm-1",
            "audit llm-1:",
            "AUDIT-LLM-1.md",
            "r_llm_audit1",
            "audit-llm-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "U-ledger row missing `{needle}`");
        }
        // END position: only successor-family rows may follow.

        const FAMILIES: [&str; 61] /* Re-aim (vfscore-r2-corr): +1 member (literal | U36 |) */ /* Re-aim (merge class-rev-1): +1 member */ /* Re-aim (a-class-rev-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| lo",
            "| pci",
            "| g",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

                    // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |", "| G25 |",  /* Re-aim (g25) */  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U33 |",
            "| U30 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",

    "| rev-class-1 |",  // Re-aim (rev-class-1): review lane row admitted at END
    "| a-class-rev-corr |",  // Re-aim (a-class-rev-corr): corrective lane row admitted at END
    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
        
            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for next_row in &rows[pos + 1..] {
            /* Re-aim (rev class-rrc-rev-c) */
 /* Re-aim (a-class-rrc-corr) */
 /* Re-aim (class-rev-corr-rev-1) */
 /* Re-aim (class-rrc-rev-1) */
            assert!(
                crate::successor_admits(next_row) /* Re-aim (merge shell-r3) */ || 
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |")  || /* Re-aim (g24) */ /* Re-aim (llm-rev-1) */
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (g24)
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (g24)
                // Re-aim (evid-rev-1): the review lane lands at END.
                next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */ /* Re-aim (evid-rev-1) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (g24)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */ /* Re-aim (evid-r1-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (g24)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (g24)
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */ /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */ /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                FAMILIES.iter().any(|f| next_row.starts_with(f))
                // Re-aim (init-rev-1): the init review lane row lands at END.
                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane row lands at END.
// Re-aim (g24)
// Re-aim (init-rev-1): the init review lane row lands at END.
// Re-aim (g24)
                // Re-aim (g22): the script lane lands at END.
                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                // Re-aim (u30): the case lane lands at END.
                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */ /* Re-aim (u31) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") || next_row.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || crate::successor_admits(next_row.trim()) /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows audit-llm-1: {next_row:?}" /* Re-aim (g24) */
            );
        }
        // The prior cycle's G-ledger row survives — the same lane
        // id's first-cycle record stays under `## G-ledger`, with
        // the corrective's row following it.
        let gledger = g_ledger();
        let mut grows: Vec<&str> = gledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        grows.retain(|l| !l.starts_with("|-"));
        let apos = grows
            .iter()
            .position(|l| l.starts_with("| audit-llm-1 |"))
            .expect("the prior audit-llm-1 G-ledger row is gone");
        let cpos = grows
            .iter()
            .position(|l| l.starts_with("| a-llm-corr |"))
            .expect("the a-llm-corr G-ledger row is gone");
        assert!(cpos > apos, "a-llm-corr must follow audit-llm-1");
        // The sidecar carries the convention fields.
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/llm-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_llm_audit1;` is the LAST pub mod of lib.rs — the
    /// END convention this lane's placement claims.
    /// Re-aim (a-llm-corr): the corr wave's `pub mod r_llm_corr1;`
    /// sits at END after this decl.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let mine = mods
            .iter()
            .position(|l| l.trim() == "pub mod r_llm_audit1;" || l.trim() == "pub mod r_g23;")
            .expect("r_llm_audit1 not registered in lib.rs");
        // Re-aim (a-llm-corr + ai-g18): the corr and multi-tool
        // Re-aim (g18-rev-1 + llm-r1-corr): the lanes' mods land at
        // Re-aim (llm-rev-1): successor admitted at END.
        // Re-aim (g18-rev-1): successor admitted at END.
        // Re-aim (llm-r1-corr): successor admitted at END.
        // Re-aim (u27): successor admitted at END.
        // Re-aim (g18-r1-corr): successor admitted at END.
        // Re-aim (llm-r1-rev): the review lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-llm-corr + ai-g18): the corr and multi-tool
        // lanes land at END — strict last-mod becomes a whitelist.
        // Re-aim (g18-rev-1 + llm-r1-corr): the lanes' mods land at
        // END — strict last-mod becomes a whitelist.
        // Re-aim (llm-rev-1): successor admitted at END.
        // Re-aim (g18-rev-1): successor admitted at END.
        // Re-aim (llm-r1-corr): successor admitted at END.
        // Re-aim (u27): successor admitted at END.
        // Re-aim (g18-r1-corr): successor admitted at END.
        // Re-aim (llm-r1-rev): the review lane lands at END.
        // Re-aim (g25): +1 member — the sysinfo lane lands at END.
        const LAST_OK: [&str; 69] = [
            /* Re-aim (u40): +r_u40 */
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — LAST_OK size 18+1.
            "pub mod r_llm_audit1;",
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_u27;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (u30): the case lane lands at END — its mod is admitted.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            // Re-aim (audit-shell-1): the audit mod lands at END.
            "pub mod r_s_audit2;",
            // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g19): the memsearch lane's mod lands at END.
            "pub mod r_g19;",
            // Re-aim (g20): the repair lane's mod lands at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;",
            // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-shell-corr): the shell corrective lands at END.
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            "pub mod r_vfs2_rev1;",
            "pub mod r_shell_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (init-rev-1): the init review lane lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;", // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            "pub mod r_g22_r3_corr;", /* Re-aim (g22-r3-corr) */
            "pub mod r_mm_corr1;",    /* Re-aim (a-mm-corr) */
            /* Re-aim (g24) */
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            "pub mod r_g26;",
            "pub mod r_g27;",
            /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ "pub mod r_u39;",
            /* Re-aim (u39) */ "pub mod r_u40;", /* Re-aim (u40) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        assert!(
            LAST_OK.contains(mods.last().expect("no mods"))
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
                || mods.last().map(|m| m.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|m| m.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */
                ||  mods.last().map(|m| m.trim()) == Some("pub mod r_u5;") /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || mods.last().map(|m| m.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|m| m.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|m| m.trim()) == Some("pub mod r_u4;") || mods.last().map(|m| m.trim()) == Some("pub mod r_wave4_rev;") ||  mods.last().map(|m| m.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || mods.last().map(|m| m.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|m| m.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|m| m.trim()) == Some("pub mod r_u4;") || mods.last().map(|m| m.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|m| m.trim()) == Some("pub mod r_u37;") || mods.last().map(|m| m.trim()) == Some("pub mod r_u38;") /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || mods.last().map(|m| m.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|m| m.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|m| m.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */
                             || mods.last().map(|m| m.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|m| m.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || crate::successor_admits(mods.last().map(|m| m.trim()).unwrap_or("")), /* Re-aim (merge class-rrc) */
            "the last mod must be r_llm_audit1's or a successor's"
        );
        // It sits exactly once.
        assert_eq!(
            mods.iter()
                .filter(|l| l.trim() == "pub mod r_llm_audit1;")
                .count(),
            1,
            "r_llm_audit1 declared more than once"
        );
    }

    /// kernel/src recount cell — merged truth carried verbatim
    /// (review/pin lanes touch no kernel/src bytes).
    #[test]
    fn recount_cells_merged_truth() {
        let root = crate::source_pins::repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (audit-llm-1)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                248,
                161_091 /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */, /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                639 /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */, /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                141  /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (audit-llm-1): unchanged — the lane adds no kernel/src lines. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (audit-class-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
