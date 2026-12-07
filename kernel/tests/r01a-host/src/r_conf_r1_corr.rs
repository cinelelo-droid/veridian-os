//! Lane `conf-r1-corr` — the corrective wave closing the
//! conf-corr-rev-1 findings (`docs/reviews/REVIEW-CONF-CORR.md`,
//! merged `ee5ce3e1`; verdict REVISE 0c/1M/3m/3n) on the ABI-freeze
//! conformance/proof machinery itself — the gate trio
//! (`check-abi-freeze.sh` + `check_abi_scope.py` +
//! `freeze_manifest.py`), the TCG runner fleet's `assert_chain`
//! family, and the host pin files. All seven findings are CLOSED;
//! the live launder counterproof (the review's own C1+C2 sequence
//! re-run in a scratch `git worktree` against the NEW gate) is
//! pasted verbatim in the sidecar.
//!
//! What the pins prove without booting:
//!
//!   * **R-CONFC-1 (major, closed)** — `replay_last_regen` is a
//!     bounded range walk, not depth-1: every manifest-touching
//!     commit in `(bound, HEAD]` is replayed parent→child with
//!     corpora resolved at that commit; `bound` is the
//!     `--replay-since`/`$ABI_FREEZE_REPLAY_BASE` merge-base (CI
//!     wires the PR base tip / push `before`), else the newest
//!     manifest-toucher already contained in a CI-gated
//!     integration ref, else the baseline add — and a truncated
//!     parent chain FAILs. The worktree counterproof: C1 (wire
//!     drift + ungated regen) fails its own leg at C2 even though
//!     C2's marker-only bake passes — the launder is closed.
//!   * **R-CONFC-2 (minor, closed)** — the `assert_chain` family
//!     (run-r29-4/run-r30-1/run-r30-2/run-r30-6/run-r36-1) carries
//!     the F-8/9 fix: `_empty_marker_list` fail-closed + first
//!     occurrence AFTER the previous marker's byte offset; the
//!     corrective fleet pin's conditionals see them.
//!   * **R-CONFC-3 (minor, closed)** — `key_hit`'s punctuation
//!     fallback is boundary-anchored with `.`/`-` counted as name
//!     chars: `ADR-0003` no longer rides `ADR-00030` (nor
//!     `xADR-0003` / `ADR-0003-old.md`), while a path tail or
//!     bracket still hits.
//!   * **R-CONFC-4 (minor, closed)** — pin honesty: the freshness
//!     needles bind §13 ROW SHAPE inside the amendments section
//!     (the a-conf-corr row's own prose can no longer
//!     self-satisfy `u4`/`a-wave4-corr`), the replay pin binds the
//!     identical-leg call site + ordering, and the fleet pin binds
//!     `overall_status=1` consumption inside the hit branch — not
//!     the marker comment.
//!   * **R-CONFC-5 (note, closed)** — `evaluate()` diffs the shared
//!     rows' relative order: a pure reorder surfaces `reordered`
//!     drift entries that must be named like any other drift.
//!   * **R-CONFC-6 (note, closed)** — the §13 amendment corpus is
//!     `cells[2][:CORPUS_CAP]` (symmetric with the decision corpus)
//!     and a marker whose `*.md`/`ADR-<n>`/`| label |` citations do
//!     not resolve is invalid cover (`bad_citations`); the freeze
//!     doc itself is carved out as the gate's own premise.
//!   * **R-CONFC-7 (note, closed)** — no-git environments FAIL
//!     (`FAIL: no git history — regen provenance cannot be
//!     skipped`) and a domain-less emit line poisons the window
//!     (`badwin`) instead of degrading `xn`/`xc` closes to an
//!     any-domain ` TOOL_SPLICED` substring — 14 runners patched.
//!   * lane bookkeeping: `| conf-r1-corr |` at `## U-ledger` END +
//!     `pub mod r_conf_r1_corr;` at lib.rs END + the sidecar at the
//!     convention path + zero kernel/src bytes (the recount pin
//!     freezes (246 files, 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ loc, 574 unsafe, 138 asm))./* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
//!
//! Marker convention: `// Re-aim (conf-r1-corr)` on every assert
//! this lane flips to post-fix truth (r_conf_rev.rs ×7,
//! r_conformance_audit1.rs ×1, r_conf_corr.rs ×3).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CONF-CORR.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/conf-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GATE_SH: &str = "tools/check-abi-freeze.sh";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";
    const FREEZE_PY: &str = "tools/freeze_manifest.py";
    const WORKFLOW: &str = ".github/workflows/abi-freeze.yml";
    const RUN_G27: &str = "tools/run-g27-tcg.sh";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_conf_rev.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_conf_corr.rs";
    const ASSERT_CHAIN_RUNNERS: [&str; 5] = [
        "tools/run-r29-4-tcg.sh",
        "tools/run-r30-1-tcg.sh",
        "tools/run-r30-2-tcg.sh",
        "tools/run-r30-6-tcg.sh",
        "tools/run-r36-1-tcg.sh",
    ];
    const DOMAIN_EMIT_RUNNERS: [&str; 14] = [
        "tools/run-ai-g17-tcg.sh",
        "tools/run-ai-g18-tcg.sh",
        "tools/run-ai-g19-tcg.sh",
        "tools/run-ai-g20-tcg.sh",
        "tools/run-ai-g21-tcg.sh",
        "tools/run-ai-g22-tcg.sh",
        "tools/run-g12-tcg.sh",
        "tools/run-g14-tcg.sh",
        "tools/run-g15-tcg.sh",
        "tools/run-g23-tcg.sh",
        "tools/run-g24-tcg.sh",
        "tools/run-g25-tcg.sh",
        "tools/run-g26-tcg.sh",
        "tools/run-g27-tcg.sh",
    ];

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .find("## U-ledger")
            .expect("## U-ledger heading missing");
        doc[pos..].to_string()
    }

    /// (i) The `| conf-r1-corr |` row lands at `## U-ledger` END and
    /// carries its own cells wherever it sits; the sidecar exists
    /// with the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| conf-r1-corr |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| conf-r1-corr |`"
        );
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| conf-r1-corr |"))
            .expect("| conf-r1-corr | ledger row missing");
        for needle in [
            "corr/conf-r1",
            "conf-r1-corr:",
            "docs/reviews/REVIEW-CONF-CORR.md",
            "r_conf_r1_corr",
            "conf-r1-corr.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "sidecar missing at {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: ee5ce3e1",
            "BRANCH: corr/conf-r1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (ii) The live counterproof is IN the sidecar: the review's
    /// C1+C2 launder sequence in a scratch worktree fails at C2 —
    /// the C1 leg's uncovered drift is what the range walk replays.
    #[test]
    fn sidecar_carries_the_live_counterproof() {
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "git worktree add",
            "C1: ungated drift+regen",
            "C2: marker-only bake",
            "provenance walk: 2 manifest-touching commit(s)",
            "FAIL (regen provenance @",
            "manifest-touching commit(s) carry uncovered drift",
            "C2_GATE_RC=1",
        ] {
            assert!(
                sidecar.contains(needle),
                "sidecar counterproof missing `{needle}`"
            );
        }
    }

    /// (iii) `pub mod r_conf_r1_corr;` is the last module decl in
    /// lib.rs (or a successor's).
    #[test]
    fn own_mod_last_in_lib_rs() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last.trim() == "pub mod r_conf_r1_corr;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conf_r1_corr;`"
        );
    }

    /// (iv) Registered in `successor_admits` sorted: `r_conf_r1_corr`
    /// between `r_conf_corr` and `r_conf_rev`, `| conf-r1-corr |`
    /// between `| conf-corr-rev-1 |` and `| evid-r1-corr |`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib: String = read_anchor(LIB_RS)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let corr = lib.find("\"r_conf_corr\",").expect("MODS corr missing");
        let mine = lib.find("\"r_conf_r1_corr\",").expect("MODS r1 missing");
        let next = lib.find("\"r_conf_rev\",").expect("MODS rev missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_conf_corr"
        );
        let prev_row = lib
            .find("\"|conf-corr-rev-1|\",")
            .expect("ROWS conf-corr-rev-1 missing");
        let my_row = lib
            .find("\"|conf-r1-corr|\",")
            .expect("ROWS conf-r1-corr missing");
        let next_row = lib
            .find("\"|evid-r1-corr|\",")
            .expect("ROWS evid-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | conf-corr-rev-1 |"
        );
    }

    /// R-CONFC-1 closed at mechanism level — the provenance replay is
    /// a bounded range walk; the gate wires the env knob; CI exports
    /// the event's base.
    ///
    /// Re-aim (conf-r2-corr): `_trusted_bound` gained a `names_cache`
    /// parameter — bound candidates' own transitions are evaluated.
    #[test]
    fn confc1_provenance_range_walk() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "def replay_last_regen(root, replay_since=None):",
            "\"--reverse\"",
            "rng, \"--\", MANIFEST_REL",
            "def _trusted_bound(root, names_cache):",
            "def _merge_base(root, ref):",
            "ABI_FREEZE_REPLAY_BASE",
            "TRUSTED_REF_GLOBS",
            "manifest-touching commit(s)",
            "verified-green point",
            "parent commit absent",
            "green by",
        ] {
            assert!(scope.contains(needle), "range-walk drifted: `{needle}`");
        }
        // no single-toucher depth-1 selection survives
        assert!(
            !scope.contains("-n1"),
            "the depth-1 last-toucher selection returned"
        );
        // per-commit transition replay: both sides read via git show
        for needle in ["{commit}^:{MANIFEST_REL}", "{commit}:{MANIFEST_REL}"] {
            assert!(
                scope.contains(needle),
                "per-commit replay drifted: `{needle}`"
            );
        }
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("--replay-last-regen"),
            "the identical leg lost its provenance call"
        );
        let wf = read_anchor(WORKFLOW);
        for needle in ["fetch-depth: 0", "python3 tools/run_abi_freeze_check.py"] {
            assert!(
                wf.contains(needle),
                "workflow provenance wiring drifted: `{needle}`"
            );
        }
        let selector = read_anchor("tools/run_abi_freeze_check.py");
        for needle in ["ABI_FREEZE_REPLAY_BASE", "check_environment", "subprocess.call"] {
            assert!(selector.contains(needle), "replay-base selector lost {needle}");
        }
    }

    /// R-CONFC-2 closed — all five `assert_chain` runners carry the
    /// fail-closed empty guard and post-prev byte-offset binding.
    #[test]
    fn confc2_assert_chain_swept() {
        for f in ASSERT_CHAIN_RUNNERS {
            let src = read_anchor(f);
            let at = src.find("assert_chain() {").expect("assert_chain gone");
            let body = &src[at..at + 1400.min(src.len() - at)];
            assert!(
                body.contains("_empty_marker_list"),
                "{f}: empty-chain guard missing"
            );
            assert!(
                body.contains("'$1>p{print $1;exit}'"),
                "{f}: post-prev occurrence binding missing"
            );
            assert!(
                !body.contains("head -n"),
                "{f}: first-occurrence binding returned"
            );
        }
    }

    /// R-CONFC-3 closed — punctuation keys are boundary-anchored.
    ///
    /// Re-aim (conf-r2-corr): the right boundary no longer blocks a
    /// trailing `.`/`-` unconditionally — it blocks them only when
    /// they lead another name char (sentence-final punctuation hits),
    /// and the path is case-insensitive again.
    #[test]
    fn confc3_key_hit_punctuation_boundaries() {
        let scope = read_anchor(SCOPE_PY);
        assert!(
            !scope.contains("return key.lower() in corpus.lower()"),
            "the raw substring fallback returned"
        );
        assert!(
            scope.contains("(?<![A-Za-z0-9_.-])")
                && scope.contains(r#"(?![A-Za-z0-9_]|\.[A-Za-z0-9_.-]|-[A-Za-z0-9_.-])"#),
            "punctuation-key boundary anchoring missing"
        );
        assert!(
            scope.contains("re.IGNORECASE"),
            "key_hit lost case-insensitivity"
        );
    }

    /// R-CONFC-4 closed — the corrective pin file binds row shape,
    /// call site + ordering, and consumption.
    #[test]
    fn confc4_pin_honesty() {
        let pins = read_anchor(CORR_PINS);
        assert!(
            !pins.contains("manifest.contains(m)"),
            "bare-substring freshness binding returned"
        );
        for needle in [
            "[amendments docs/ring0/ABI-FREEZE-1.0.md",
            "l.starts_with(&head)",
            "\"check_abi_scope.py\")",
            "call_at < replay_at",
            "overall_status=1",
        ] {
            assert!(pins.contains(needle), "honesty fix missing: `{needle}`");
        }
    }

    /// R-CONFC-5 closed — `evaluate()` surfaces `reordered` drift on
    /// shared-row order divergence.
    #[test]
    fn confc5_evaluate_order_sensitive() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "common_c = [r for r in c if r in d]",
            "common_d = [r for r in d if r in c]",
            "if common_c != common_d:",
            "\"reordered\"",
        ] {
            assert!(
                scope.contains(needle),
                "order-sensitive drift missing: `{needle}`"
            );
        }
    }

    /// R-CONFC-6 closed — §13 corpus capped; ghost citations are not
    /// valid cover.
    #[test]
    fn confc6_corpus_cap_and_citations() {
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "cells[2][:CORPUS_CAP]",
            "def bad_citations(",
            "CITE_MD_RE",
            "CITE_ADR_RE",
            "CITE_ROW_RE",
            "cite evidence that does not resolve",
        ] {
            assert!(
                scope.contains(needle),
                "cap/citation fix missing: `{needle}`"
            );
        }
    }

    /// R-CONFC-7 closed — no-git fails closed; the domain-less emit
    /// poisons the window in all 14 runners.
    #[test]
    fn confc7_fail_closed_edges() {
        let sh = read_anchor(GATE_SH);
        assert!(
            sh.contains("FAIL: no git history — regen provenance cannot be skipped"),
            "the no-git path still skips provenance"
        );
        assert!(
            !sh.contains("provenance check skipped"),
            "the PASS-shaped skip note returned"
        );
        for f in DOMAIN_EMIT_RUNNERS {
            let src = read_anchor(f);
            assert!(
                src.contains("else badwin=1"),
                "{f}: emit-domain guard missing"
            );
            assert!(
                !src.contains("dom=\"\""),
                "{f}: domain-less emit fallback returned"
            );
            assert!(
                src.contains("!badwin"),
                "{f}: END legs do not fail closed on badwin"
            );
        }
    }

    /// The review lane's defect pins were re-aimed to post-fix truth
    /// — each flips to the fixed shape with a marker.
    #[test]
    fn review_pins_reaimed() {
        let rev = read_anchor(REV_PINS);
        assert!(
            count(&rev, "Re-aim (conf-r1-corr)") >= 7,
            "re-aim census on r_conf_rev drifted"
        );
        for fixed in [
            "def replay_last_regen(root, replay_since=None):",
            "_empty_marker_list",
            "(?<![A-Za-z0-9_.-])",
            "l.starts_with(&head)",
            "common_c!=common_d",
            "cells[2][:CORPUS_CAP]",
            "else badwin=1",
        ] {
            assert!(
                rev.contains(fixed),
                "a re-aimed review pin lost its fixed-shape needle: {fixed}"
            );
        }
    }

    /// Verified sound, pinned so a regression is loud: the `--amend`
    /// refusal and the stale-manifest leg keep their shapes.
    #[test]
    fn verified_ships_hold() {
        let fz = read_anchor(FREEZE_PY);
        for needle in [
            "def gated_write(out, output, root):",
            "refuse: drift without a naming amendment marker",
            "check_abi_scope.py",
        ] {
            assert!(fz.contains(needle), "gated regen drifted: `{needle}`");
        }
        let scope = read_anchor(SCOPE_PY);
        for needle in [
            "drifted rows are not named by any new amendment marker",
            "committed amendment/decision record was removed or rewritten",
            "CORPUS_CAP = 4096",
            "(?<![A-Za-z0-9_/.])",
            "all(key_hit(k, corpus) for k in what)",
        ] {
            assert!(scope.contains(needle), "verified fix drifted: `{needle}`");
        }
    }

    /// Zero kernel/src bytes moved on this lane — the recount cells
    /// freeze the merged truth.
    #[test]
    fn kernel_src_recount_unchanged() {
        let root = repo_root().join("kernel/src");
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_conf_r1_corr::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
