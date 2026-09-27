//! Lane `audit/kvcache-1` (r_kvcache_audit1): the 35th external
//! adversarial cycle — the FIRST dedicated cycle on
//! `crates/microtensor-kv-cache` (1,992 LoC / 11 files): the KV-cache
//! layer the assistant's model path reads and writes per generated
//! token — the flat `RingKvCache` the shipped domain runs, the
//! block-mapped `BlockKvCache`, the block-sharing `MultiSeqKvCache`
//! with prefix forking, the memory planners, and the
//! `VeridianKvRuntime` ring-3 adapter seam. The eighth cycle
//! (audit-llm-1) audited the *consumers* and touched this crate's
//! `len_tokens`/`pos_head` contract through them (F-LLM-1-2/-8); this
//! one reads the cache itself against its own contract.
//!
//! Verdict `findings-filed` — **0c/3M/4m/4n**. Audit lanes fix nothing
//! outside their own pins file; the finding pins stand on the offending
//! shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-kvcache-1.md`, names the
//!     audited tree `d3739da2`, carries the mandated sections
//!     (engagement/adversary/method/verdict, surfaces table, findings
//!     F-KVCACHE-1-1..11, class cross-check, verified-conformant,
//!     reproductions, pins, gates) and files the honest verdict
//!     `0c/3M/4m/4n`;
//!   * the crate's conformant anchors hold verbatim —
//!     `#![forbid(unsafe_code)]`, the checked_mul planners, the
//!     verified F-LLM-1-2 `pos_head` fix and F-LLM-1-8
//!     `Ok(physical_slot)` fix, and the shipped caller's
//!     `fail_on_context_full: true` posture;
//!   * **F-KVCACHE-1-1..11** stand on their offending shapes verbatim:
//!     the `(layers-1, kv_heads-1)` commit coordinate + per-layer
//!     caller read pattern, the `slot = self.head_token` +
//!     `(head + logical) % cap` wrap-tear pair, the bare
//!     `SequenceId(pub usize)`/`SequenceState` (no generation), the
//!     `Ok(next_len - 1)` return diverging from the siblings'
//!     `Ok(physical_slot)`/`Ok(slot)`, the single coordinate-gate site,
//!     `pos_head`'s absence on the paged/multi flavours, the
//!     `SharedBlockWrite` dead-end, the `InvariantViolation` mislabel +
//!     guarded `unwrap`, the identity `block_table[i] = i`, the
//!     adapter's missing read surface, and the `pos_head += 1` edge;
//!   * the `| audit-kvcache-1 |` row is the last row of `## U-ledger`,
//!     the sidecar exists at the convention path, and
//!     `pub mod r_kvcache_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-kvcache-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit_kvcache_1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const KV_LIB: &str = "crates/microtensor-kv-cache/src/lib.rs";
    const KV_ERROR: &str = "crates/microtensor-kv-cache/src/error.rs";
    const KV_LAYOUT: &str = "crates/microtensor-kv-cache/src/layout.rs";
    const KV_STORAGE: &str = "crates/microtensor-kv-cache/src/storage.rs";
    const KV_PLANNER: &str = "crates/microtensor-kv-cache/src/planner.rs";
    const KV_RING: &str = "crates/microtensor-kv-cache/src/ring.rs";
    const KV_PAGED: &str = "crates/microtensor-kv-cache/src/paged.rs";
    const KV_MULTI: &str = "crates/microtensor-kv-cache/src/multi.rs";
    const KV_ADAPTER: &str = "crates/microtensor-kv-cache/src/ring3_adapter.rs";
    const KV_SMOKE: &str = "crates/microtensor-kv-cache/src/ring3_static_buffers_smoke.rs";
    const KV_ENTRY: &str = "crates/microtensor-kv-cache/src/veridianos_ring3_kv_entry.rs";

    const GGUF_MODEL: &str = "assist_engine/decode/src/gguf_model.rs";
    const STUB_MODEL: &str = "assist_engine/decode/src/stub.rs";
    const ENGINE: &str = "assist_engine/decode/src/engine.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const LLM_AGENT: &str = "llm_agent/src/kv_cache_smoke.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Slice `src` between two verbatim markers (inclusive of neither).
    fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = src
            .find(from)
            .unwrap_or_else(|| panic!("marker `{from}` missing"));
        let rest = &src[start + from.len()..];
        let end = rest
            .find(to)
            .unwrap_or_else(|| panic!("marker `{to}` missing"));
        &rest[..end]
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, names the audited
    /// tree, carries the mandated sections + all 11 finding blocks, and
    /// files the honest verdict counts.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "d3739da2",
            "findings-filed",
            "0c/3M/4m/4n",
            "audit/kvcache-1",
            "F-KVCACHE-1-1",
            "F-KVCACHE-1-6",
            "F-KVCACHE-1-11",
            "Surfaces table",
            "Class cross-check",
            "Verified CONFORMANT",
            "Reproduction notes",
            "## ",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // All 11 finding blocks present.
        for n in 1..=11 {
            let needle = format!("F-KVCACHE-1-{n} ");
            assert!(report.contains(&needle), "report missing `{needle}`");
        }
    }

    /// (ii) `| audit-kvcache-1 |` is the last `|` row of `## U-ledger`
    /// and the sidecar carries the run fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| audit-kvcache-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| audit-kvcache-1 |`"
        );
        if last.starts_with("| audit-kvcache-1 |") {
            for needle in [
                "audit/kvcache-1",
                "audit-kvcache-1:",
                "docs/audit-kvcache-1.md",
                "r_kvcache_audit1",
                "audit_kvcache_1.cmd.txt",
            ] {
                assert!(last.contains(needle), "ledger row missing `{needle}`");
            }
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: d3739da2",
            "BRANCH: audit/kvcache-1",
            "COMMITS:",
            "SCOPE: crates/microtensor-kv-cache",
            "VERDICT: findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_kvcache_audit1;` is the last module decl in
    /// lib.rs.
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_kvcache_audit1;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_kvcache_audit1;`"
        );
    }

    /// (iv) Crate census — all 11 source files present at their
    /// audited LoC counts (1,992 total).
    #[test]
    fn crate_source_census() {
        let files: [(&str, usize); 11] = [
            (KV_LIB, 14),
            (KV_ERROR, 31),
            (KV_LAYOUT, 117),
            (KV_STORAGE, 83),
            (KV_PLANNER, 289),
            (KV_RING, 194),
            (KV_PAGED, 220),
            (KV_MULTI, 830),
            (KV_ADAPTER, 111),
            (KV_SMOKE, 89),
            (KV_ENTRY, 14),
        ];
        let mut total = 0usize;
        for (path, want) in files {
            let src = read_anchor(path);
            let got = src.lines().count();
            assert_eq!(got, want, "{path} line count {got} != audited {want}");
            total += got;
        }
        assert_eq!(total, 1992, "crate LoC census drifted: {total}");
    }

    /// (v) Conformant anchors — the verified-SOUND machinery keeps its
    /// shape: the forbids, the checked planner arithmetic, the two
    /// prior fixes (pos_head / physical-slot return), and the shipped
    /// caller's fail-on-full posture.
    #[test]
    fn conformant_anchors_hold() {
        let lib = flat(&read_anchor(KV_LIB));
        assert!(
            lib.contains("#![forbid(unsafe_code)]") && lib.contains("#![no_std]"),
            "crate forbids/no_std anchor drifted"
        );

        let planner = flat(&read_anchor(KV_PLANNER));
        // Every extent product is checked arithmetic.
        assert!(
            count(&planner, "checked_mul") >= 8 && count(&planner, "checked_add") >= 5,
            "planner checked-arithmetic floor drifted"
        );
        // F-LLM-1-8 fix: saturating ceil helpers.
        for needle in ["saturating_add(1023)/1024", "saturating_add(1024*1024-1)"] {
            assert!(
                planner.contains(needle),
                "F-LLM-1-8 planner fix anchor gone: `{needle}`"
            );
        }

        // F-LLM-1-2 fix: the monotonic position counter on the ring.
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            ring.contains("pubfnpos_head(&self)->usize{self.pos_head}"),
            "F-LLM-1-2 pos_head anchor gone"
        );

        // F-LLM-1-8 fix: paged returns the physical slot written.
        let paged = flat(&read_anchor(KV_PAGED));
        assert!(
            paged.contains("Ok(physical_slot)"),
            "F-LLM-1-8 physical-slot return anchor gone"
        );

        // The shipped domain pins fail-on-full (wrap never armed today).
        let assistant = flat(&read_anchor(ASSISTANT));
        assert!(
            assistant.contains("fail_on_context_full:true"),
            "assistant fail_on_context_full posture drifted"
        );

        // No panic channel on any production path.
        let multi = read_anchor(KV_MULTI);
        assert_eq!(
            count(&flat(&multi), "panic!(") + count(&flat(&multi), "assert!("),
            0,
            "panic/assert appeared in multi.rs production code"
        );
    }

    /// (vi) F-KVCACHE-1-1 — whole-token commit at the (L-1,H-1)
    /// coordinate: the in-flight token stays unreadable until the last
    /// layer's last head lands, while both real callers push per layer
    /// then read `len_tokens()` for that layer's attention.
    #[test]
    fn f1_commit_coordinate_vs_per_layer_readers() {
        let ring = flat(&read_anchor(KV_RING));
        // The positional commit gate — a token counts only at (L-1,H-1).
        assert!(
            ring.contains(
                "iflayer==self.layout.shape.layers-1&&head==self.layout.shape.kv_heads-1{ifself.len_tokens<self.capacity_tokens(){self.len_tokens+=1;}self.head_token=(self.head_token+1)%self.capacity_tokens();self.pos_head+=1;}"
            ),
            "F-1 commit-gate anchor gone"
        );
        // Every read is bounded by that count.
        assert!(
            ring.contains("iflogical_token_index>=self.len_tokens{returnErr(KvCacheError::TokenOutOfRange);}"),
            "F-1 len-bounded read anchor gone"
        );
        // Both real callers push (l,kh) slices then read len for THIS
        // layer's attention — the current token is invisible for l<L-1.
        for path in [GGUF_MODEL, STUB_MODEL] {
            let caller = flat(&read_anchor(path));
            assert!(
                caller.contains("forkhin0..cfg.kv_heads{kv.push_token(l,kh,"),
                "F-1 caller push loop anchor gone in {path}"
            );
            assert!(
                caller.contains("letlen=kv.len_tokens();") && caller.contains("kv.get_key(l,kh,t)?"),
                "F-1 caller len/read anchor gone in {path}"
            );
        }
    }

    /// (vii) F-KVCACHE-1-2 — wrap tearing: on a full ring the in-flight
    /// slot is written while it still answers as logical 0 (the oldest
    /// token), and eviction advances only at the commit coordinate —
    /// per-(layer,head) tearing mid-forward.
    #[test]
    fn f2_wrap_eviction_is_per_slice_tearing() {
        let ring = flat(&read_anchor(KV_RING));
        // Write target is head_token even when that slot is still live
        // as logical 0 of the full ring.
        assert!(
            ring.contains("letslot=self.head_token;"),
            "F-2 write-target anchor gone"
        );
        assert!(
            ring.contains("Ok((self.head_token+logical_token_index)%self.capacity_tokens())"),
            "F-2 wrap map anchor gone"
        );
        assert!(
            ring.contains("self.head_token=(self.head_token+1)%self.capacity_tokens();"),
            "F-2 wrap-advance anchor gone"
        );
        // The atomic twin exists but serves only whole-token writes —
        // no in-flight read channel exists between the two APIs.
        assert!(
            ring.contains("pubfnpush_full_token(&mutself,keys:&[T],values:&[T])->Result<usize,KvCacheError>{"),
            "F-2 atomic-push anchor gone"
        );
    }

    /// (viii) F-KVCACHE-1-3 — SequenceId ABA: a bare index + active
    /// bit, no generation — end/start recycles the slot and a stale
    /// handle silently aliases the new sequence's KV.
    #[test]
    fn f3_sequence_id_has_no_generation() {
        let multi = flat(&read_anchor(KV_MULTI));
        // The public handle is a raw index, nothing else.
        assert!(
            multi.contains("pubstructSequenceId(pubusize);"),
            "F-3 bare-SequenceId anchor gone"
        );
        // The per-slot state carries no generation/epoch field.
        assert!(
            multi.contains(
                "pubstructSequenceState{pubactive:bool,publen_tokens:usize,pubhead_token:usize,pubblock_count:usize,}"
            ),
            "F-3 SequenceState shape anchor gone"
        );
        assert_eq!(
            count(&multi, "generation"),
            0,
            "F-3 closed? a generation field appeared in multi.rs"
        );
        // The only liveness gate is the active bit — at start (re-mint),
        // push and read.
        for needle in [
            "ifself.sequence_states[sid].active{returnErr(KvCacheError::SequenceAlreadyActive);}",
            "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}",
        ] {
            assert!(multi.contains(needle), "F-3 active-bit gate gone: `{needle}`");
        }
    }

    /// (ix) F-KVCACHE-1-4 — `MultiSeqKvCache::push_full_token` returns
    /// `Ok(next_len - 1)`, a stored-count index where both siblings
    /// return the physical slot written.
    #[test]
    fn f4_multi_push_return_diverges() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert!(
            multi.contains("Ok(next_len-1)"),
            "F-4 stored-count return anchor gone"
        );
        let paged = flat(&read_anchor(KV_PAGED));
        let ring = flat(&read_anchor(KV_RING));
        // The sibling contract the return diverges from.
        assert!(paged.contains("Ok(physical_slot)"), "F-4 paged twin gone");
        assert!(ring.contains("Ok(slot)"), "F-4 ring twin gone");
    }

    /// (x) F-KVCACHE-1-5 — the commit-by-coordinate convention is the
    /// only place a micro-push can commit, and nothing asserts the
    /// ordering the convention requires.
    #[test]
    fn f5_commit_convention_is_implicit_single_site() {
        let ring = flat(&read_anchor(KV_RING));
        // Exactly one coordinate-gate site — no second convention, no
        // cursor/bitmap enforcing it.
        assert_eq!(
            count(&ring, "iflayer==self.layout.shape.layers-1&&head==self.layout.shape.kv_heads-1"),
            1,
            "F-5 coordinate-gate census drifted"
        );
        assert!(
            ring.contains(
                "pubfnpush_token(&mutself,layer:usize,head:usize,key:&[T],value:&[T],)->Result<usize,KvCacheError>{"
            ),
            "F-5 push_token signature anchor gone"
        );
        // No ordering machinery exists to refuse an out-of-convention
        // push (the defect is the absence, so the pins record it).
        for needle in ["expected_layer", "expected_head", "write_bitmap", "written_mask"] {
            assert_eq!(
                count(&ring, needle),
                0,
                "F-5 closed? ordering machinery `{needle}` appeared"
            );
        }
    }

    /// (xi) F-KVCACHE-1-6 — `pos_head` exists only on the ring; the
    /// paged and multi-seq flavours still expose only the saturating
    /// `len_tokens`, reopening the F-LLM-1-2 class for wrap consumers.
    #[test]
    fn f6_pos_head_only_on_ring() {
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            count(&ring, "pubfnpos_head(&self)->usize") == 1,
            "F-6 ring pos_head anchor drifted"
        );
        for path in [KV_PAGED, KV_MULTI] {
            let src = flat(&read_anchor(path));
            assert_eq!(
                count(&src, "pos_head"),
                0,
                "F-6 closed? pos_head appeared in {path}"
            );
            // The saturating count is the only position signal.
            assert!(
                src.contains("publen_tokens:usize") || src.contains("pubfnlen_tokens(&self)->usize{self.len_tokens}"),
                "F-6 len_tokens anchor gone in {path}"
            );
        }
    }

    /// (xii) F-KVCACHE-1-7 — fork + sliding-window dead-end: writes to
    /// shared blocks refuse `SharedBlockWrite` forever and the crate
    /// carries no unshare/copy path; `prefix_tokens == 0` also mints an
    /// active empty sequence.
    #[test]
    fn f7_shared_block_write_dead_end() {
        let multi = flat(&read_anchor(KV_MULTI));
        for needle in [
            "ifref_counts[physical_block_index]>1{",
            "returnErr(KvCacheError::SharedBlockWrite);",
            "pubfnfork_sequence_prefix(",
        ] {
            assert!(multi.contains(needle), "F-7 anchor gone: `{needle}`");
        }
        // No unshare / copy-on-write door exists.
        for needle in ["fnunshare", "copy_on_write", "fncopy_block"] {
            assert_eq!(
                count(&multi, needle),
                0,
                "F-7 closed? `{needle}` appeared in multi.rs"
            );
        }
        // The zero-prefix edge: `0 % block_size == 0` passes the
        // alignment check, so the early refusal list ends there.
        assert!(
            multi.contains("ifprefix_tokens%self.config.block_size!=0{returnErr(KvCacheError::PrefixLengthNotBlockAligned);}"),
            "F-7 alignment-gate anchor gone"
        );
    }

    /// (xiii) F-KVCACHE-1-8 — `block_ref_count` answers a caller OOB
    /// with `InvariantViolation` (internal-corruption alphabet), and
    /// the crate's only `unwrap()` sits in `validate_invariants`.
    #[test]
    fn f8_error_alphabet_drift_and_guarded_unwrap() {
        let multi = flat(&read_anchor(KV_MULTI));
        let body = between(
            &multi,
            "pubfnblock_ref_count(&self,physical_block:usize)->Result<u16,KvCacheError>{",
            "///Transactionally",
        );
        assert!(
            body.contains("ifphysical_block>=self.config.total_physical_blocks{returnErr(KvCacheError::InvariantViolation);}"),
            "F-8 mislabeled OOB anchor gone"
        );
        assert!(
            multi.contains("self.block_ref_counts.as_ref().unwrap()"),
            "F-8 guarded-unwrap anchor gone"
        );
    }

    /// (xiv) F-KVCACHE-1-9 — the paged `block_table` is a write-once
    /// identity map: initialized `block_table[i] = i` and never
    /// remapped by any API.
    #[test]
    fn f9_paged_block_table_is_identity() {
        let paged = flat(&read_anchor(KV_PAGED));
        // The only write the table ever gets.
        assert!(
            paged.contains("foriin0..block_count{block_table[i]=i;}"),
            "F-9 identity-init anchor gone"
        );
        // The two read sites that resolve through it.
        assert!(
            paged.contains("self.block_table[logical_block_index]"),
            "F-9 table read anchor gone"
        );
        // No remap/alloc/relocate write exists on the table — the only
        // store anywhere is the identity init above.
        assert_eq!(
            count(&paged, "block_table[logical_block_index]=") + count(&paged, "block_table[i]="),
            1,
            "F-9 closed? a non-identity table write appeared"
        );
    }

    /// (xv) F-KVCACHE-1-10 — the `VeridianKvRuntime` adapter exposes
    /// push/fork/start/end/validate but no read surface, and the smoke
    /// never reads back a single value.
    #[test]
    fn f10_adapter_has_no_read_surface() {
        let adapter = flat(&read_anchor(KV_ADAPTER));
        for needle in [
            "pubfnstart_sequence",
            "pubfnend_sequence",
            "pubfnpush_full_token",
            "pubfnfork_sequence_prefix",
            "pubfnvalidate_invariants",
        ] {
            assert!(adapter.contains(needle), "F-10 adapter arm gone: `{needle}`");
        }
        for needle in ["fnget_key", "fnget_value", "fnsequence_len", "fnsequence_is_active"] {
            assert_eq!(
                count(&adapter, needle),
                0,
                "F-10 closed? read arm `{needle}` appeared in ring3_adapter.rs"
            );
        }
        // The smoke exercises write+fork+free but never a KV readback.
        let smoke = flat(&read_anchor(KV_SMOKE));
        assert!(
            smoke.contains("fork_sequence_prefix") && smoke.contains("push_full_token"),
            "F-10 smoke write anchors gone"
        );
        assert_eq!(
            count(&smoke, "get_key") + count(&smoke, "get_value"),
            0,
            "F-10 closed? the smoke now reads KV back"
        );
        // The advertised entry llm_agent boots through.
        let agent = flat(&read_anchor(LLM_AGENT));
        assert!(
            agent.contains("veridianos_ring3_kv_cache_smoke_entry"),
            "F-10 smoke-entry caller gone"
        );
    }

    /// (xvi) F-KVCACHE-1-11 — `pos_head += 1` is a plain add at the
    /// documented `usize::MAX` boundary.
    #[test]
    fn f11_pos_head_boundary_edge() {
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            ring.contains("self.pos_head+=1;"),
            "F-11 pos_head add anchor gone"
        );
        assert!(
            ring.contains("neverwrapsshortof"),
            "F-11 docstring boundary anchor gone"
        );
    }

    /// (xvii) Caller census — the in-tree doors onto the crate are the
    /// decode engine's two forward impls + the assistant ring + the
    /// llm_agent smoke; `BlockKvCache`/`MultiSeqKvCache`/
    /// `VeridianKvRuntime` have no production caller.
    #[test]
    fn caller_census() {
        // Production ring construction + posture in the assistant.
        let assistant = flat(&read_anchor(ASSISTANT));
        assert!(
            assistant.contains("RingKvCache::new("),
            "assistant ring construction gone"
        );
        // The engine keeps the fail-on-full gate shape.
        let engine = flat(&read_anchor(ENGINE));
        assert!(
            engine.contains("self.cfg.fail_on_context_full&&self.kv.is_full()"),
            "engine context_full gate gone"
        );
        // Both forward impls derive RoPE pos from pos_head (F-LLM-1-2).
        for path in [GGUF_MODEL, STUB_MODEL] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains("kv.pos_head()"),
                "pos_head consumer gone in {path}"
            );
        }
    }
}
