//! Track G corrective (ai/g-corr): the G-rev majors landed —
//! M-G-1 (wire `off` wrap → typed bound before arithmetic), M-G-2
//! (strs_carve workspace bound against the provider-stack band),
//! M-G-3 (every `provision_domain_grant` fail arm revokes the in-flight
//! grant-slot cap), M-G-4 (`spawn_unwind` reclaims the parked grant),
//! and the fix-in-lane minors (m-G-1 gmem extent arm, m-G-4 store radix
//! on the minted floor, staged-byte fidelity (M-G-1 sweep), m-G-8 layer-tensor
//! shapes).
//!
//! Pins: the wrap-cell bound, the named wire-index sweep (the only
//! unmasked wire offset is the chunk arm's `w[2] as usize`), the
//! carve-bound ordering, the shared-unwind cells and their order, the
//! T13 malformed-wire evidence legs (source + runner chain), and the
//! gmem extent-overlap consult.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const ASSISTANT_SRC: &str = "assistant/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const KERNEL_SPACE: &str = "kernel/src/cap/space.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const G3_RUNNER: &str = "tools/run-g3-assist-tcg.sh";
    const MIGRATOR: &str = "tools/gguf_v1_to_v3.py";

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
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// M-G-1: the chunk bound is typed BEFORE any arithmetic that can
    /// wrap — `off` compares against the last legal start, and the
    /// wrap-capable `off + ASSIST_CHUNK_BYTES` form is gone from the
    /// whole file.
    #[test]
    fn chunk_bound_is_wrap_safe() {
        let src = read_anchor(ASSISTANT_SRC);
        let arm = flat(&between(
            &src,
            "ASSIST_OP_PROMPT_CHUNK =>",
            "ASSIST_OP_PROMPT_COMMIT =>",
        ));
        assert_in_order(
            &arm,
            &[
                "letoff=w[2]asusize;",
                "ifoff>PROMPT_MAX.saturating_sub(ASSIST_CHUNK_BYTES){",
                "returnerr_reply(op,ASSIST_ERR_OVERSIZE);",
                "s.prompt[off+i*8..off+i*8+8]",
                "s.staged=s.staged.max(off+ASSIST_CHUNK_BYTES);",
            ],
        );
        // The wrap-capable shape must not survive anywhere.
        assert!(
            !flat(&src).contains("off+ASSIST_CHUNK_BYTES>"),
            "wrap-capable chunk bound remains"
        );
        // Mirror math: the bound is exactly inclusive at 984.
        const PROMPT_MAX: usize = 1024;
        const CHUNK: usize = 40;
        let last = PROMPT_MAX.saturating_sub(CHUNK);
        assert_eq!(last, 984);
        for off in [0usize, 1, 983, 984] {
            assert!(off + CHUNK <= PROMPT_MAX);
        }
        for off in [985usize, usize::MAX - 8, usize::MAX] {
            assert!(off > last, "off={off} must refuse");
        }
    }

    /// M-G-1's named sweep: the only unmasked wire-derived index in the
    /// domain is the chunk arm's `w[2] as usize` (bound-checked above);
    /// every other wire word feeding arithmetic is masked u32 or is a
    /// compared-only field. `w[2] as usize` occurs exactly once.
    #[test]
    fn wire_index_sweep_named() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        assert_eq!(
            src.matches("w[2]asusize").count(),
            1,
            "exactly one unmasked wire offset (the chunk arm)"
        );
        // The other w[2] consumers are u32-masked before arithmetic.
        for token in ["w[2]&0xffff_ffff", "(w[2]&0xffff_ffff)asusize"] {
            assert!(src.contains(token), "masked w[2] consumer missing {token}");
        }
        // The door/mailbox word buffers are fixed [u64; 8] — no
        // wire-sized index feeds them.
        assert!(src.contains("w:&[u64;8]"), "dispatch takes a fixed 8-word");
    }

    /// M-G-2: the grant band bound covers the LARGER of the two carve
    /// extents — KV rings and the transient merge-string workspace that
    /// shares the band — typed before `grant_slice(kv_off, merges_n)`.
    #[test]
    fn carve_bound_covers_workspace() {
        let src = read_anchor(ASSISTANT_SRC);
        let carve = flat(&between(
            &src,
            "let kv_off =",
            "let toks_carve",
        ));
        assert_in_order(
            &carve,
            &[
                "letkv_total=MAX_LIVE*2*kv_words*4;",
                "ifkv_off+kv_total.max(merges_n*16)>grant-PROVIDER_STACK_BYTES{",
                "return;",
            ],
        );
        assert!(
            carve.contains("reason=kv-over-grant"),
            "the typed refusal is named"
        );
        let after = flat(&between(&src, "reason=kv-over-grant", "BpeVocab::new"));
        assert!(
            after.contains("grant_slice(kv_off,merges_n)"),
            "strs carve stays at kv_off under the widened bound"
        );
    }

    /// M-G-3: a single shared unwind revokes the in-flight grant-slot
    /// cap AND the stores; every fail arm in provision_domain_grant
    /// routes through it — `revoke_grant_stores` is never called
    /// directly inside the function.
    #[test]
    fn provision_fail_arms_revoke_grant_slot() {
        let src = read_anchor(INIT_LOADER);
        let helper = flat(&between(&src, "fn revoke_grant(upto: usize)", "}\n"));
        assert_in_order(
            &helper,
            &["cnode_revoke(AGENT_MEM_GRANT_SLOT);", "revoke_grant_stores(upto);"],
        );
        let prov = flat(&between(
            &src,
            "fn provision_domain_grant",
            "/// Revoke the first `upto` grant stores",
        ));
        // Six fail arms — all through the shared helper.
        assert_eq!(
            prov.matches("revoke_grant(").count(),
            6,
            "every provision fail arm unwinds through revoke_grant"
        );
        assert!(
            !prov.contains("revoke_grant_stores("),
            "no fail arm may bypass the slot revoke"
        );
        assert_eq!(
            prov.matches("returnfalse;").count(),
            6,
            "six fail arms, six refusals"
        );
    }

    /// M-G-4: spawn_unwind reclaims the parked grant — the recycle slot
    /// and every store CNode — gated on the spec's declared grant and
    /// ordered before the stage-slot sweep.
    #[test]
    fn spawn_unwind_reclaims_parked_grant() {
        let src = read_anchor(INIT_LOADER);
        let uw = flat(&between(
            &src,
            "fn spawn_unwind(",
            "pub fn spawn_driver_domain(",
        ));
        assert_in_order(
            &uw,
            &[
                "ifletSome(aux)=&spec.aux_tcb{",
                "ifspec.mem_grant.is_some(){",
                "cnode_revoke(AGENT_MEM_GRANT_SLOT);",
                "revoke_grant_stores(GRANT_STORE_CNODE_SLOTS.len());",
                "forslotinspec.stage_span.base..stage_hi{",
                "tcb_delete(spec.tcb_slot)",
                "cnode_revoke(spec.cnode_slot);",
            ],
        );
    }

    /// m-G-4: the zeroed-region store radix is sized on the minted-
    /// object floor (the simulated huge/4 KiB cadence), never on the
    /// raw 4 KiB page count.
    #[test]
    fn zeroed_region_radix_on_mint_floor() {
        let src = read_anchor(INIT_LOADER);
        let zr = flat(&between(
            &src,
            "fn provision_zeroed_region(",
            "fn provision_domain_grant(",
        ));
        assert_in_order(
            &zr,
            &[
                "letpages=size/4096;",
                "letmutmint_floor=0u64;",
                "pages-q>=GRANT_HUGE_PAGES",
                "mint_floor+=1;",
                "while(1u64<<store_radix)<mint_floor{",
                "retype_cnode_into(store_slot,store_radix)",
            ],
        );
        assert!(
            !zr.contains("while(1u64<<store_radix)<pages{"),
            "radix is no longer page-counted"
        );
        // Mirror: the cadence floor for the agent-heap shapes.
        fn floor(base: u64, pages: u64) -> u64 {
            let (mut n, mut q) = (0u64, 0u64);
            while q < pages {
                if (base + q * 4096) % (512 * 4096) == 0 && pages - q >= 512 {
                    q += 512;
                } else {
                    q += 1;
                }
                n += 1;
            }
            n
        }
        assert_eq!(floor(0x5000_0000_0000, 4096), 8); // 16 MiB LLM heap
        assert_eq!(floor(0x5000_0000_0000, 512), 1); // 2 MiB vision heap
        assert_eq!(floor(0x5200_0000_0000 + 0x10000, 4), 4); // unaligned stack
    }

    /// m-G-1: the gmem arm consults every interval overlapping the
    /// frame's WHOLE extent and clears each overlapping leaf — a 2 MiB
    /// frame's tail can no longer stay live in a covering interval.
    #[test]
    fn gmem_arm_covers_frame_extent() {
        let src = read_anchor(KERNEL_SPACE);
        let arm = flat(&between(
            &src,
            "fn unmap_frame_translations",
            "fn reclaim_pins",
        ));
        assert_in_order(
            &arm,
            &[
                "letframe_size_bits=frame.size_bits();",
                "letframe_end=phys+(1u64<<frame_size_bits);",
                "iv.hpa_base<frame_end&&phys<iv.hpa_end()",
                "letleaf_len=1u64<<iv.granule_bits;",
                "whileiv.hpa_base+off<ov_hi{",
                "gmem.unmap_4k(gpa)",
            ],
        );
        // The base-page-only consult is gone.
        assert!(
            !arm.contains("iv.covers_hpa(phys)"),
            "the arm no longer consults just the base page"
        );
    }

    /// M-G-1 sweep, second cell: COMMIT's `total` is bounded by
    /// the staged high-water mark a PROMPT/CHUNK actually wrote.
    #[test]
    fn commit_fidelity_bound() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        assert_in_order(
            &src,
            &[
                "ASSIST_OP_PROMPT_COMMIT=>{",
                "total==0||total>PROMPT_MAX",
                "iftotal>s.staged{",
                "returnerr_reply(op,ASSIST_ERR_MALFORMED);",
                "s.prompt_len=total;",
            ],
        );
        // The stage accounting writes: HELLO zeroes, PROMPT/PROMPT_CHUNK
        // set it, RESET clears it.
        for token in [
            "staged:0,",
            "s.staged=byte_len;",
            "s.staged=s.staged.max(off+ASSIST_CHUNK_BYTES);",
            "s.staged=0;",
        ] {
            assert!(src.contains(token), "staged accounting missing {token}");
        }
    }

    /// m-G-8: every layer tensor's shape is validated against the
    /// parsed config — a mis-shaped tensor is BadModel, never a silent
    /// stride through forward().
    #[test]
    fn layer_tensors_shape_checked() {
        let src = flat(&read_anchor(GGUF_MODEL));
        let block = between(
            &src,
            "letw=LayerW{",
            "*slot=Some(w);",
        );
        for token in [
            "!vec(&w.attn_norm)",
            "!vec(&w.ffn_norm)",
            "!shp(&w.wq,dim,nq)",
            "!shp(&w.wk,dim,nkv)",
            "!shp(&w.wv,dim,nkv)",
            "!shp(&w.wo,nq,dim)",
            "!shp(&w.gate,dim,hidden)",
            "!shp(&w.up,dim,hidden)",
            "!shp(&w.down,hidden,dim)",
            "BadModel(\"layertensorshape\")",
        ] {
            assert!(flat(&block).contains(token), "layer shape check missing {token}");
        }
    }

    /// T13 evidence: the malformed-wire legs exist in the evidence
    /// session AND the runner's ordered chain requires them before
    /// ASSIST_EVIDENCE_PASS.
    #[test]
    fn t13_malformed_wire_legs() {
        let src = flat(&read_anchor(ASSISTANT_SRC));
        for token in [
            "u64::MAX-8;",
            "PROMPT_MAX-ASSIST_CHUNK_BYTES+1",
            "T13acommit-over-stagedrefusedok",
            "T13bmalformed-chunkrefused+ackedok",
            "T13malformed-wiretyped-refusalok",
            "FAILreason=commit-over-staged",
            "FAILreason=chunk-wrap-off",
            "FAILreason=chunk-edge-off",
            "FAILreason=chunk-edge-ack",
            "FAILreason=post-refusal-reset",
        ] {
            assert!(src.contains(token), "evidence leg missing {token}");
        }
        let runner = flat(&read_anchor(G3_RUNNER));
        assert_in_order(
            &runner,
            &[
                "T12fresh-epochsid=",
                "T13acommit-over-stagedrefusedok",
                "T13bmalformed-chunkrefused+ackedok",
                "T13malformed-wiretyped-refusalok",
                "ASSIST_EVIDENCE_PASS",
                "servingdoor=97",
            ],
        );
    }

    /// Contract text converged: the foreign-tid BUSY refusal is
    /// evaluated before lapse (m-G-3), WORD replies are payload-opaque
    /// under the armed length (m-G-5), and COMMIT's total_len is
    /// bounded by the staged high-water (M-G-1 sweep).
    #[test]
    fn contract_text_converged() {
        let src = flat(&read_anchor(CONTRACT));
        for token in [
            "foreign-tidrefusal",
            "ERRBUSY`)isevaluatedbeforelapse",
            "payload-opaque",
            "DONE-tailrule",
            "mayneverexceedthehighestbyte",
            "ERRMALFORMED`(theM-G-1sweep'sstaged-bytebound)",
        ] {
            assert!(src.contains(token), "contract text missing {token}");
        }
    }

    /// The small carries: forbid(unsafe_code) in the KV crate (n-G-1),
    /// the saturating len_tokens contract documented (m-G-2), and the
    /// migrator's Q5_1 block size is the real 24B ggml shape (G6 flag
    /// discharged).
    #[test]
    fn minor_carries_landed() {
        let kv = flat(&read_anchor(KV_LIB));
        assert!(kv.contains("#![forbid(unsafe_code)]"));
        assert!(!kv.contains("#![deny(unsafe_code)]"));
        let ring = flat(&read_anchor(KV_RING));
        assert!(ring.contains("saturating:") && ring.contains("head_token"));
        let mig = flat(&read_anchor(MIGRATOR));
        assert!(mig.contains("7:(32,24)"), "Q5_1 = (32,24)");
    }
}
