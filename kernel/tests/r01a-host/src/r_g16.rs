//! Track G.16 (ai/g16-weights): streamed/on-demand weight loading —
//! the file-backed `WeightsSource` so an instruct-class GGUF does not
//! need a full-RAM stage. `Staged` (resident blob) stays the default
//! impl and the whole decode test surface binds it unchanged;
//! `Pulled` serves each tensor row's *encoded* span through ONE
//! bounded window refilled by a caller-supplied `fetch(off, dst)` leg
//! — host-side a slice copy, in-domain a SEEK+`vfs_read_bulk` armed
//! pull against the vfs door's kept-open `model.gguf` fd. The
//! assistant's `weights-stream` cargo feature gates the whole profile:
//! `stage_weights` pulls only the header scope (the loop exits the
//! moment `parse_scoped` accepts the staged prefix, HDR_CAP-bound),
//! keeps the fd armed, and `load_real_model` binds `Streamed`; the
//! residency the 96 MiB grant carries drops from the whole blob to
//! the header + dequant-row window, so `ctx_cap` is the KV ring's
//! slack bound only (≈512 positions for the 135M class vs 36 staged).
//! Zero wire-shape change: SEEK + READ_BULK are the existing contract
//! ops. tmpfs cannot host a GGUF (64 KiB arena / 8 KiB file cap) —
//! the mandate's "Tmpfs(path)" impl is the vfs-door streamed source.
//!
//! What the pins prove without booting:
//!
//!   * the source abstraction shape — `WeightsSource` with the two
//!     impls, the census fields, the fail-closed read arms, and the
//!     window-refill want clamp;
//!   * `dequant_row`'s single sourced read + `enc` decode surface and
//!     `GgufModel`'s generic `src` field with the `Staged` default;
//!   * the reader's `parse_scoped` header-scope API + its bounds
//!     against `file_len`, and `parse` delegating verbatim;
//!   * the assistant's stream arms — the statics, `stream_armed`,
//!     `stream_fetch`'s SEEK+bulk-pull leg, the `WGT_SOURCE` marker,
//!     the kept-open-fd publish, and the `stage_target` bound gate;
//!   * the parity test file — staged-vs-pulled byte-identical
//!     generation on the pinned stories260k fixture plus the census,
//!     refusal, and scope pins;
//!   * the `| G16 |` row at END of `## G-ledger` and the sidecar
//!     fields at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const WEIGHTS: &str = "assist_engine/decode/src/weights.rs";
    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const READER: &str = "assist_engine/model/src/reader.rs";
    const ERROR: &str = "assist_engine/decode/src/error.rs";
    const DECODE_LIB: &str = "assist_engine/decode/src/lib.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASSISTANT_TOML: &str = "assistant/Cargo.toml";
    const PARITY: &str = "assist_engine/decode/tests/weights_source.rs";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ai-g16.cmd.txt";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";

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

    /// (i) The `WeightsSource` trait + both impls — `Staged` slices the
    /// resident blob exactly as before (verbatim copy arm), `Pulled`
    /// carries the fetch leg + window + census.
    #[test]
    fn weights_source_surface() {
        let w = flat(&read_anchor(WEIGHTS));
        for needle in [
            "pubtraitWeightsSource{",
            "fnfile_len(&self)->u64;",
            "fnread_at(&mutself,off:u64,dst:&mut[u8])->Result<(),DecodeError>;",
            "pubstructStaged<'f>{file:&'f[u8],}",
            "dst.copy_from_slice(&self.file[start..end]);",
            "pubstructPulled<'w,F>{",
            "F:FnMut(u64,&mut[u8])->Result<(),u64>",
            "pubreads:u64,",
            "pubpulls:u64,",
            "pubrefusals:u64,",
            "self.reads+=1;",
            "self.pulls+=1;",
            "self.refusals+=1;",
        ] {
            assert!(w.contains(needle), "weights.rs missing `{needle}`");
        }
        // Fail-closed arms: past-end Truncated, oversize-writes refuse
        // (never stream the residue), fetch errors fold to Io with a
        // refusal counted.
        assert_in_order(
            &w,
            &[
                "ifend>self.len{returnErr(DecodeError::Truncated);}",
                "ifdst.len()>self.win.len(){",
                "returnErr(DecodeError::BufferTooSmall);",
                "letwant=(self.len-off).min(self.win.len()asu64)asusize;",
                "DecodeError::Io",
            ],
        );
    }

    /// (ii) `dequant_row` reads through the source into `enc` and the
    /// model is generic over `S: WeightsSource` with the `Staged`
    /// default — the staged path keeps `GgufModel::load` verbatim.
    #[test]
    fn gguf_model_sourced_rows() {
        let gm = flat(&read_anchor(GGUF_MODEL));
        for needle in [
            "pubconstPULL_WINDOW_BYTES:usize=4096;",
            "pubstructGgufArena<'f>{",
            "pubenc:&'fmut[u8],",
            "pubstructGgufModel<'f,S:WeightsSource=Staged<'f>>{",
            "src:S,",
            "pubfnload_from_source(",
            "fnbind(g:&GgufFile<'f>,src:S,",
            "src.read_at(off,&mutenc[..row_bytes])?;",
            "letdata=&enc[..row_bytes];",
            "impl<'f,S:WeightsSource>ForwardModelforGgufModel<'f,S>{",
        ] {
            assert!(gm.contains(needle), "gguf_model.rs missing `{needle}`");
        }
    }

    /// (iii) The reader's scoped parse — payload bounds vs `file_len`,
    /// scope bound vs `data_start`, `parse` delegating whole-file.
    #[test]
    fn reader_scoped_parse() {
        let r = flat(&read_anchor(READER));
        for needle in [
            "pubfnparse_scoped(data:&'a[u8],file_len:usize)->Result<Self,GgufError>{",
            "ifdata_start>data.len()||data_start>file_len{",
            "ifend>file_len{returnErr(GgufError::TensorDataOutOfBounds);}",
            "pubfnparse(data:&'a[u8])->Result<Self,GgufError>{Self::parse_scoped(data,data.len())}",
        ] {
            assert!(r.contains(needle), "reader.rs missing `{needle}`");
        }
        // New decode error arms (the fetch legs' refusal class).
        let e = flat(&read_anchor(ERROR));
        for needle in [
            "Self::Truncated=>write!(f,\"weightsreadpastfileend\")",
            "Self::Io=>write!(f,\"weightsfetchrefused\")",
        ] {
            assert!(e.contains(needle), "error.rs missing `{needle}`");
        }
        let lib = flat(&read_anchor(DECODE_LIB));
        for needle in [
            "pubmodweights;",
            "pubuseweights::{Pulled,Staged,WeightsSource};",
        ] {
            assert!(lib.contains(needle), "lib.rs missing `{needle}`");
        }
    }

    /// (iv) The domain's stream profile: feature gate, armed-window
    /// stage loop exits on a parseable header, the fd stays armed, the
    /// fetch leg is SEEK + bounded bulk pulls, `LiveModel` binds the
    /// `Streamed` variant only when the door armed.
    #[test]
    fn assistant_stream_profile() {
        let a = flat(&read_anchor(ASSISTANT));
        for needle in [
            "#[cfg(feature=\"weights-stream\")]",
            "#[cfg(not(feature=\"weights-stream\"))]",
            "typeLiveModel=GgufModel<'static>;",
            "enumLiveModel{",
            "Staged(GgufModel<'static>),",
            "Streamed(GgufModel<'static,Pulled<'static,StreamFetch>>),",
            "staticmutENC_BUF:[u8;32*1024]",
            "staticmutWIN_BUF:[u8;16*1024]",
            "staticmutSTREAM_EP:u64=u64::MAX;",
            "staticmutSTREAM_FD:u64=u64::MAX;",
            "staticmutSTREAM_LEN:u64=0;",
            "constHDR_CAP:usize=16*1024*1024;",
            "fnstream_armed()->bool{",
            "fnstream_fetch(off:u64,dst:&mut[u8])->Result<(),u64>{",
            "(file_lenasusize).min(HDR_CAP).min(cap)asu64",
            "ifGgufFile::parse_scoped(hdr,file_lenasusize).is_ok(){",
            "hdr_ok=true;",
            "WGT_SOURCEkind=streamedhdr=",
            "WGT_FAILreason=stream-hdr",
            "*(&rawmutSTREAM_EP)=vfs_ep;",
            "*(&rawmutSTREAM_FD)=fd;",
            "*(&rawmutSTREAM_LEN)=file_len;",
            "Pulled::new(len,win,stream_fetchasStreamFetch)",
            "GgufModel::load_from_source(blob,len,src,ctx_cap,arena)",
            "LiveModel::Streamed(m)",
            "LiveModel::Staged(m)",
            "userland_rt::vfs_read_bulk(",
        ] {
            assert!(a.contains(needle), "assistant missing `{needle}`");
        }
        // The fetch leg's ordering: SEEK first, then bulk pulls till
        // `dst` fills.
        assert_in_order(
            &a,
            &[
                "D3_VFS_SEEK,fd,D3_VFS_SEEK_SET,off",
                "userland_rt::vfs_read_bulk(ep,fd,want,&mutdst[filled..])",
            ],
        );
        // The stage loop still honors the armed-window anchors G-rev-4
        // pins (window bound + pull drain).
        for needle in [
            "letarmed=(file_len-pos).min(VFS_READ_WINDOW);",
            "userland_rt::pull_bounded(",
            "(stage_targetasusize).div_ceil(8).saturating_mul(8)>cap",
        ] {
            assert!(a.contains(needle), "assistant bound `{needle}` gone");
        }
        // The ctx bound's accounting anchors — slack drives ctx_cap.
        for needle in [
            "letctx_cap=(slack/per_tok).min(model_ctxasusize);",
            "MAX_LIVE",
            "PROVIDER_STACK_BYTES",
        ] {
            assert!(a.contains(needle), "ctx bound anchor `{needle}` gone");
        }
        let t = flat(&read_anchor(ASSISTANT_TOML));
        assert!(
            t.contains("weights-stream=[]"),
            "the weights-stream feature arm is gone"
        );
    }

    /// (v) Zero wire change: the streamed leg reuses the existing
    /// contract ops verbatim (SEEK + READ_BULK are already declared).
    #[test]
    fn stream_uses_existing_wire() {
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "pubconstD3_VFS_SEEK:u64=0x46;",
            "pubconstD3_VFS_READ_BULK:u64=0x4A;",
            "pubconstD3_BULK_MAX:",
        ] {
            assert!(d3.contains(needle), "d3 contract missing `{needle}`");
        }
    }

    /// (vi) The parity gate file — staged-vs-pulled generation proven
    /// byte-identical on the pinned fixture, plus the census/refusal/
    /// scope legs.
    #[test]
    fn parity_test_present() {
        let p = flat(&read_anchor(PARITY));
        for needle in [
            "fnstaged_and_pulled_generate_byte_identically()",
            "fnpulled_census_counts_the_refills()",
            "fnpulled_refuses_past_end_and_oversize()",
            "fnheader_scope_parse_rejects_short_stage()",
            "GgufModel::load_from_source(",
            "Pulled::new(GGUF.len()asu64,win,slice_fetch)",
            "assert_eq!(s_ids,p_ids);",
            "assert_eq!(s_text,p_text);",
            "assert_eq!(src.reads,3);",
            "assert_eq!(src.pulls,1);",
        ] {
            assert!(p.contains(needle), "weights_source.rs missing `{needle}`");
        }
    }

    /// (vii) The lane's row sits at the END of `## G-ledger` after
    /// `| G14 |`; successor-lane rows may follow it.
    #[test]
    fn ledger_row_at_end() {
        let ledger = read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string();
        assert_in_order(&ledger, &["| G14 |", "| G16 |"]);
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |") || l.starts_with("| G26 |") /* Re-aim (g26) */ || l.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| G16 |") )
            .expect("the G16 ledger row is gone");
        let row = rows[pos];
        for needle in [
            "ai/g16-weights",
            "ai g16:",
            "weights-stream",
            "ai-g16.cmd.txt",
        ] {
            assert!(row.contains(needle), "G16 row missing `{needle}`");
        }
        let next_row = rows.get(pos + 1).copied();
        assert!(
            next_row.is_none()
                || next_row.unwrap().starts_with("| audit-") || next_row.unwrap().starts_with("| G23 |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.unwrap().starts_with("| g22-r2-corr |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U36 |") /* Re-aim (g23) */ || next_row.unwrap().starts_with("| plat-") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| G") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| a-") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                // Re-aim (g22): the script lane lands at END.
                                                                || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap(). starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ,
            "an unexpected G-ledger row follows G16: {next_row:?}"
        );
    }

    /// (viii) The sidecar exists at the convention path carrying the
    /// runner/verdict/crosscheck fields plus the lane's own evidence
    /// fields (source kind + ctx bound + parity verdict).
    #[test]
    fn sidecar_fields() {
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let s = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g16-weights",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "weights_source=",
            "parity=",
            "ctx_bound=",
            "script=",
        ] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
