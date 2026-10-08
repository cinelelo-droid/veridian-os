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
//! outside their own pins file; the finding pins stood on the
//! offending shapes verbatim so a fix (or a drift) flipped them.
//!
//! Re-aim (a-kvcache-corr): all 11 findings are FIXED — every
//! per-finding pin below now asserts the corrected shape (the
//! in-flight visibility seam + ordering cursor, the token-atomic
//! wrap window, the generated `SequenceId`, the aligned
//! `Ok(physical_slot)` return, `pos_head` on all three flavours, the
//! copy-on-write unshare + `EmptyPrefix`, the `BlockOutOfRange`
//! alphabet + let-else, the documented identity `block_table`, the
//! adapter read surface + smoke readback, and the checked
//! `pos_head` bump). The functional proof lives in
//! `r_kvcache_corr.rs`.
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
//!   * **F-KVCACHE-1-1..11** stand on their FIXED shapes verbatim;
//!   * the `| audit-kvcache-1 |` row's END placement admits the
//!     corrective row via `successor_admits`, the sidecar exists at
//!     the convention path, and `pub mod r_kvcache_audit1;`'s last
//!     decl placement likewise admits `r_kvcache_corr`.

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
    const KV_R1_TESTS: &str = "crates/microtensor-kv-cache/src/r1_regression_tests.rs";
    const KV_R2_TESTS: &str = "crates/microtensor-kv-cache/src/r2_regression_tests.rs";
    const KV_R3_TESTS: &str = "crates/microtensor-kv-cache/src/r3_regression_tests.rs";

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
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| audit-kvcache-1 |"))
            .expect("| audit-kvcache-1 | ledger row missing");
        for needle in [
            "audit/kvcache-1",
            "audit-kvcache-1:",
            "docs/audit-kvcache-1.md",
            "r_kvcache_audit1",
            "audit_kvcache_1.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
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

    /// (iv) Crate census — all source files present. Re-aim
    /// (a-kvcache-corr): counts re-derived at the corrected tree
    /// (2,373 total — the fixes are bigger than the defects: typed
    /// refusals, the ordering cursor, per-slice read gating,
    /// generation handles, the COW unshare, the read surface).
    /// Re-aim (kvcache-r1-corr): 12 files, 2,736 total — the R-1
    /// hoists, the R-2 copy-fork path, the R-3 invariant docs, and
    /// the new cfg(test) regression module `r1_regression_tests.rs`.
    /// Re-aim (kvcache-r2-corr): 13 files, 3,072 total — the R1-1
    /// resolve() sentinel+gate, the R1-2 fork bounds, the R1-3
    /// copy-leg pre-validation, corrupt-harness action 13, and the
    /// new cfg(test) regression module `r2_regression_tests.rs`.
    /// Re-aim (kvcache-r3-corr): 14 files, 3,586 total — the R-2-1
    /// raw-entry bound in l2p, the R-2-2 checked_add epoch mints
    /// (incl. the fork-target pre-mutation pricing and the
    /// end_sequence horizon precheck), the R-2-3 compositional
    /// share-leg bound, corrupt-harness actions 14–18, and the new
    /// cfg(test) regression module `r3_regression_tests.rs`.
    #[test]
    fn crate_source_census() {
        let files: [(&str, usize); 14] = [
            (KV_LIB, 21),
            (KV_ERROR, 42),
            (KV_LAYOUT, 117),
            (KV_STORAGE, 83),
            (KV_PLANNER, 289),
            (KV_RING, 322),
            (KV_PAGED, 262),
            (KV_MULTI, 1207),
            (KV_ADAPTER, 179),
            (KV_SMOKE, 124),
            (KV_ENTRY, 14),
            (KV_R1_TESTS, 272),
            (KV_R2_TESTS, 252),
            (KV_R3_TESTS, 402),
        ];
        let mut total = 0usize;
        for (path, want) in files {
            let src = read_anchor(path);
            let got = src.lines().count();
            assert_eq!(got, want, "{path} line count {got} != pinned {want}");
            total += got;
        }
        assert_eq!(total, 3586, "crate LoC census drifted: {total}");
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

    /// (vi) F-KVCACHE-1-1 — was: whole-token commit at the (L-1,H-1)
    /// coordinate made the in-flight token invisible to per-layer
    /// readers. Re-aim (a-kvcache-corr): FIXED — the in-flight token
    /// occupies the newest logical index and answers at exactly the
    /// (layer, head) slices already pushed this step; an unwritten
    /// in-flight slice refuses `SliceNotCommitted`, never leaks stale
    /// bytes. The callers' push-then-read-per-layer shape is
    /// unchanged and now correct.
    #[test]
    fn f1_commit_coordinate_vs_per_layer_readers() {
        let ring = flat(&read_anchor(KV_RING));
        // The coordinate commit gate is gone; an in-flight cursor
        // tracks the token's slices instead.
        assert!(
            !ring.contains(
                "iflayer==self.layout.shape.layers-1&&head==self.layout.shape.kv_heads-1"
            ),
            "F-1 closed? the (L-1,H-1) commit gate is back"
        );
        /* Re-aim (kvcache-r1-corr): R-1 made commit infallible — it
        receives the pre-checked `next_pos`, so the call sites lost
        their `?`. */
        assert!(
            ring.contains("inflight_slices:usize,")
                && ring.contains("self.inflight_slices+=1;")
                && ring.contains("self.commit_token(next_pos);"),
            "F-1 in-flight cursor anchor gone"
        );
        // Reads bound on the accessor (committed + in-flight), and a
        // not-yet-pushed in-flight slice refuses typed.
        assert!(
            ring.contains("iflogical_token_index>=self.len_tokens(){returnErr(KvCacheError::TokenOutOfRange);}"),
            "F-1 len-bounded read anchor gone"
        );
        assert!(
            ring.contains(
                "iflayer*self.layout.shape.kv_heads+head>=self.inflight_slices{returnErr(KvCacheError::SliceNotCommitted);}"
            ),
            "F-1 slice-gating anchor gone"
        );
        // Both real callers push (l,kh) slices then read len for THIS
        // layer's attention — the in-flight token now answers at its
        // written slices.
        for path in [GGUF_MODEL, STUB_MODEL] {
            let caller = flat(&read_anchor(path));
            assert!(
                caller.contains("forkhin0..cfg.kv_heads{kv.push_token(l,kh,"),
                "F-1 caller push loop anchor gone in {path}"
            );
            assert!(
                caller.contains("letlen=kv.len_tokens();")
                    && caller.contains("kv.get_key(l,kh,t)?"),
                "F-1 caller len/read anchor gone in {path}"
            );
        }
    }

    /// (vii) F-KVCACHE-1-2 — was: wrap-mode per-slice tearing, the
    /// in-flight slot still answering as logical 0 mid-forward.
    /// Re-aim (a-kvcache-corr): FIXED — eviction is token-atomic. On a
    /// full ring the committed window's base shifts to
    /// `head_token + 1` the moment the in-flight push begins, so the
    /// victim slot is unreachable while its cell is overwritten; the
    /// in-flight token itself is the newest logical index. No
    /// logical index ever straddles two tokens.
    #[test]
    fn f2_wrap_eviction_is_per_slice_tearing() {
        let ring = flat(&read_anchor(KV_RING));
        // Write target is still head_token — but the committed
        // window's base has already moved past it on a full ring.
        assert!(
            ring.contains("letslot=self.head_token;"),
            "F-2 write-target anchor gone"
        );
        assert!(
            !ring.contains("Ok((self.head_token+logical_token_index)%self.capacity_tokens())"),
            "F-2 torn wrap map is back"
        );
        assert!(
            ring.contains(
                "letbase=ifself.inflight_slices!=0{(self.head_token+1)%self.capacity_tokens()}else{self.head_token};"
            ),
            "F-2 shifted-window anchor gone"
        );
        assert!(
            ring.contains("Ok((base+logical_token_index)%self.capacity_tokens())"),
            "F-2 wrap map anchor gone"
        );
        assert!(
            ring.contains("self.head_token=(self.head_token+1)%self.capacity_tokens();"),
            "F-2 wrap-advance anchor gone"
        );
        // The atomic twin shares the same commit — one seam, both arms.
        assert!(
            ring.contains(
                "pubfnpush_full_token(&mutself,keys:&[T],values:&[T])->Result<usize,KvCacheError>{"
            ),
            "F-2 atomic-push anchor gone"
        );
        /* Re-aim (kvcache-r1-corr): R-1 hoisted the `checked_add`
        into both push arms — `commit_token` now takes the
        pre-checked `next_pos` and returns `()`. */
        assert!(
            ring.contains("fncommit_token(&mutself,next_pos:usize){"),
            "F-2 shared commit seam gone"
        );
    }

    /// (viii) F-KVCACHE-1-3 — was: `SequenceId(pub usize)` bare index,
    /// no generation — end+start recycled the slot and a stale handle
    /// silently aliased the new sequence's KV.
    /// Re-aim (a-kvcache-corr): FIXED — `SequenceId{slot, generation}`, the
    /// slot's mint epoch bumps on start AND end, and every op resolves
    /// through `resolve()` — stale handles get `InvalidSequence`, never
    /// an alias.
    #[test]
    fn f3_sequence_id_has_no_generation() {
        let multi = flat(&read_anchor(KV_MULTI));
        // The public handle now carries the slot's mint epoch.
        assert!(
            !multi.contains("pubstructSequenceId(pubusize);"),
            "F-3 bare-SequenceId is back"
        );
        assert!(
            multi.contains("pubstructSequenceId{pubslot:usize,pubgeneration:u64,}"),
            "F-3 generated-SequenceId anchor gone"
        );
        // The per-slot state carries the generation + the absolute
        // position counter (F-6).
        assert!(
            multi.contains("pubgeneration:u64,") && multi.contains("pubpos_head:usize,"),
            "F-3 SequenceState generation/pos fields gone"
        );
        // The single resolve gate: bad slot OR stale generation refuse.
        assert!(
            multi.contains(
                "fnresolve(&self,sequence_id:SequenceId)->Result<usize,KvCacheError>{"
            ) && multi.contains(
                "ifsequence_id.generation!=self.sequence_states[sid].generation{returnErr(KvCacheError::InvalidSequence);}"
            ),
            "F-3 resolve gate gone"
        );
        // Generation bumps on both re-mint and retire.
        assert!(
            multi.contains("letsid=self.resolve(sequence_id)?;"),
            "F-3 resolve call sites gone"
        );
        // The liveness gates still stand on the active bit after
        // resolve.
        for needle in [
            "ifself.sequence_states[slot].active{returnErr(KvCacheError::SequenceAlreadyActive);}",
            "if!self.sequence_states[sid].active{returnErr(KvCacheError::SequenceInactive);}",
        ] {
            assert!(
                multi.contains(needle),
                "F-3 active-bit gate gone: `{needle}`"
            );
        }
    }

    /// (ix) F-KVCACHE-1-4 — was: `MultiSeqKvCache::push_full_token`
    /// returned `Ok(next_len - 1)`, a stored-count index.
    /// Re-aim (a-kvcache-corr): FIXED — all three implementations return the
    /// physical slot written; multi joins the sibling contract.
    #[test]
    fn f4_multi_push_return_diverges() {
        let multi = flat(&read_anchor(KV_MULTI));
        assert!(
            !multi.contains("Ok(next_len-1)"),
            "F-4 stored-count return is back"
        );
        assert!(
            multi.contains("Ok(physical_slot)"),
            "F-4 aligned physical-slot return gone"
        );
        let paged = flat(&read_anchor(KV_PAGED));
        let ring = flat(&read_anchor(KV_RING));
        // The sibling contract the return now matches.
        assert!(paged.contains("Ok(physical_slot)"), "F-4 paged twin gone");
        assert!(ring.contains("Ok(slot)"), "F-4 ring twin gone");
    }

    /// (x) F-KVCACHE-1-5 — was: the commit-by-coordinate convention
    /// was implicit, nothing asserted the ordering it required.
    /// Re-aim (a-kvcache-corr): FIXED — an `inflight_slices` cursor
    /// enforces strictly lexicographic `(layer, head)` pushes; any
    /// other coordinate refuses `PushOrderViolation`, and
    /// `push_full_token` refuses while a per-slice token is
    /// mid-flight. The coordinate commit gate is gone entirely.
    #[test]
    fn f5_commit_convention_is_implicit_single_site() {
        let ring = flat(&read_anchor(KV_RING));
        // No coordinate-gate site at all — the cursor owns ordering.
        assert_eq!(
            count(
                &ring,
                "iflayer==self.layout.shape.layers-1&&head==self.layout.shape.kv_heads-1"
            ),
            0,
            "F-5 coordinate-gate is back"
        );
        assert!(
            ring.contains(
                "pubfnpush_token(&mutself,layer:usize,head:usize,key:&[T],value:&[T],)->Result<usize,KvCacheError>{"
            ),
            "F-5 push_token signature anchor gone"
        );
        // The ordering machinery that now refuses out-of-order pushes.
        for needle in [
            "inflight_slices",
            "iflayer!=self.inflight_slices/kv_heads||head!=self.inflight_slices%kv_heads{returnErr(KvCacheError::PushOrderViolation);}",
            "ifself.inflight_slices!=0{returnErr(KvCacheError::PushOrderViolation);}",
        ] {
            assert!(ring.contains(needle), "F-5 ordering gate gone: `{needle}`");
        }
    }

    /// (xi) F-KVCACHE-1-6 — was: `pos_head` existed only on the ring.
    /// Re-aim (a-kvcache-corr): FIXED — the eviction-safe absolute
    /// position is now on all three flavours: `pos_head` on
    /// `BlockKvCache`, `sequence_pos_head` (+ per-sequence `pos_head`
    /// state, forked sequences start at `prefix_tokens`) on
    /// `MultiSeqKvCache`.
    #[test]
    fn f6_pos_head_only_on_ring() {
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            count(&ring, "pubfnpos_head(&self)->usize") == 1,
            "F-6 ring pos_head anchor drifted"
        );
        let paged = flat(&read_anchor(KV_PAGED));
        assert!(
            count(&paged, "pubfnpos_head(&self)->usize") == 1
                && paged.contains("self.pos_head=next_pos;")
                && paged.contains("self.pos_head=0;"),
            "F-6 paged pos_head anchors gone"
        );
        let multi = flat(&read_anchor(KV_MULTI));
        assert!(
            multi.contains(
                "pubfnsequence_pos_head(&self,sequence_id:SequenceId)->Result<usize,KvCacheError>{"
            ) && multi.contains("pubpos_head:usize,")
                && multi.contains("pos_head:prefix_tokens,"),
            "F-6 multi pos_head anchors gone"
        );
        for path in [KV_PAGED, KV_MULTI] {
            let src = flat(&read_anchor(path));
            // The saturating count is still there as occupancy —
            // it is just no longer the only position signal.
            assert!(
                src.contains("publen_tokens:usize")
                    || src.contains("pubfnlen_tokens(&self)->usize{self.len_tokens}"),
                "F-6 len_tokens anchor gone in {path}"
            );
        }
    }

    /// (xii) F-KVCACHE-1-7 — was: fork + sliding-window dead-end and
    /// a silent 0-prefix mint. Re-aim (a-kvcache-corr): FIXED — a push
    /// that lands on a shared block unshares it copy-on-write (copy
    /// the old block into a fresh physical block, dec the shared rc,
    /// install) when a free block exists; `SharedBlockWrite` remains
    /// the typed refusal only when the pool is truly empty. And
    /// `prefix_tokens == 0` refuses `EmptyPrefix` — no empty active
    /// sequences.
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
        // The COW unshare path exists: shared-block pushes copy into
        // a free block instead of dead-ending.
        for needle in [
            "copy_from_block:Option<usize>=None;",
            "copy_from_block=Some(physical_block_index);",
            "self.keys.copy_within(src_range.clone(),dst_range.start);",
            "ref_counts[old_block]-=1;",
        ] {
            assert!(multi.contains(needle), "F-7 COW anchor gone: `{needle}`");
        }
        // The zero-prefix edge is refused typed.
        assert!(
            multi.contains("ifprefix_tokens==0{")
                && multi.contains("returnErr(KvCacheError::EmptyPrefix);"),
            "F-7 empty-prefix gate gone"
        );
        // The alignment gate still stands.
        assert!(
            multi.contains("ifprefix_tokens%self.config.block_size!=0{returnErr(KvCacheError::PrefixLengthNotBlockAligned);}"),
            "F-7 alignment-gate anchor gone"
        );
    }

    /// (xiii) F-KVCACHE-1-8 — was: `block_ref_count` answered a
    /// caller OOB with `InvariantViolation` and the crate's only
    /// `unwrap()` sat in `validate_invariants`.
    /// Re-aim (a-kvcache-corr): FIXED — the OOB arm is `BlockOutOfRange`
    /// (caller-input alphabet) and the unwrap is a `let-else` typed
    /// refusal; multi.rs carries zero unwraps.
    #[test]
    fn f8_error_alphabet_drift_and_guarded_unwrap() {
        let multi = flat(&read_anchor(KV_MULTI));
        let body = between(
            &multi,
            "pubfnblock_ref_count(&self,physical_block:usize)->Result<u16,KvCacheError>{",
            "///Transactionally",
        );
        assert!(
            body.contains("ifphysical_block>=self.config.total_physical_blocks{")
                && body.contains("returnErr(KvCacheError::BlockOutOfRange);"),
            "F-8 corrected OOB alphabet gone"
        );
        assert!(
            multi.contains("letSome(ref_counts)=self.block_ref_counts.as_ref()else{returnErr(KvCacheError::InvariantViolation);};"),
            "F-8 let-else anchor gone"
        );
        assert_eq!(
            count(&multi, ".unwrap()"),
            0,
            "F-8 an unwrap appeared in multi.rs"
        );
    }

    /// (xiv) F-KVCACHE-1-9 — was: the paged `block_table` was an
    /// undocumented write-once identity map. Re-aim (a-kvcache-corr):
    /// DISPOSITIONED — no remap API was added; the indirection is now
    /// *documented* on the struct as a deliberate vestigial seam
    /// (every read/write still resolves through it, so a future remap
    /// lands without touching the lookup path). The pins keep the
    /// identity-init shape verbatim.
    #[test]
    fn f9_paged_block_table_is_identity() {
        let paged = flat(&read_anchor(KV_PAGED));
        // The still-only write the table gets.
        assert!(
            paged.contains("foriin0..block_count{block_table[i]=i;}"),
            "F-9 identity-init anchor gone"
        );
        // The two read sites still resolve through it.
        assert!(
            paged.contains("self.block_table[logical_block_index]"),
            "F-9 table read anchor gone"
        );
        // And the indirection is now documented as deliberate.
        assert!(
            paged.contains("F-KVCACHE-1-9") && paged.contains("identity"),
            "F-9 vestigial-seam doc gone"
        );
        // Still no remap/alloc/relocate write on the table.
        assert_eq!(
            count(&paged, "block_table[logical_block_index]=") + count(&paged, "block_table[i]="),
            1,
            "F-9 a non-identity table write appeared"
        );
    }

    /// (xv) F-KVCACHE-1-10 — was: the `VeridianKvRuntime` adapter had
    /// no read surface and the smoke never read back.
    /// Re-aim (a-kvcache-corr): FIXED — the adapter exposes
    /// get_key/get_value/sequence_len/sequence_pos_head/
    /// sequence_is_active/active_sequences/block_ref_count/
    /// free_physical_blocks, and the smoke reads back every written
    /// token (typed `InvariantViolation` on mismatch — no panic path).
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
            assert!(
                adapter.contains(needle),
                "F-10 adapter arm gone: `{needle}`"
            );
        }
        // The read surface exists now.
        for needle in [
            "pubfnget_key(",
            "pubfnget_value(",
            "pubfnsequence_len(",
            "pubfnsequence_is_active(",
            "pubfnactive_sequences(",
            "pubfnsequence_pos_head(",
        ] {
            assert!(adapter.contains(needle), "F-10 read arm gone: `{needle}`");
        }
        // The smoke exercises write+fork+read-back.
        let smoke = flat(&read_anchor(KV_SMOKE));
        assert!(
            smoke.contains("fork_sequence_prefix") && smoke.contains("push_full_token"),
            "F-10 smoke write anchors gone"
        );
        assert!(
            count(&smoke, "get_key") >= 2 && count(&smoke, "get_value") >= 1,
            "F-10 smoke readback gone"
        );
        // The advertised entry llm_agent boots through.
        let agent = flat(&read_anchor(LLM_AGENT));
        assert!(
            agent.contains("veridianos_ring3_kv_cache_smoke_entry"),
            "F-10 smoke-entry caller gone"
        );
    }

    /// (xvi) F-KVCACHE-1-11 — was: `pos_head += 1` plain add at the
    /// `usize::MAX` boundary. Re-aim (a-kvcache-corr): FIXED — the
    /// commit does `checked_add(1).ok_or(InvariantViolation)` before
    /// any state moves, so the horizon refuses typed instead of
    /// wrapping/panicking; the same checked shape landed on the paged
    /// and multi flavours' `pos_head` bumps.
    #[test]
    fn f11_pos_head_boundary_edge() {
        let ring = flat(&read_anchor(KV_RING));
        assert!(
            !ring.contains("self.pos_head+=1;"),
            "F-11 plain pos_head add is back"
        );
        assert!(
            ring.contains("self.pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;"),
            "F-11 checked pos_head bump gone"
        );
        assert!(
            ring.contains("neverwrapsshortof"),
            "F-11 docstring boundary anchor gone"
        );
        for path in [KV_PAGED, KV_MULTI] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains(".pos_head.checked_add(1).ok_or(KvCacheError::InvariantViolation)?;"),
                "F-11 checked bump gone in {path}"
            );
        }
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
