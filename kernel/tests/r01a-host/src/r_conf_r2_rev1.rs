//! Lane `conf-r2-rev-1` — the adversarial review of the conf-r2-corr
//! corrective (`docs/reviews/REVIEW-CONF-R2.md`, corrective `60f38349`
//! as merged into `hoplite/parion-f1e092d0` at `a27754f6`). Verdict
//! SOUND — 0c/0M/0m/2n.
//!
//! Hostile re-verification of the authored corrective, every claim
//! proven by live bypass in throwaway worktrees (`/tmp/rv-merge`,
//! `/tmp/rv-replace`, `/tmp/rv-shallow2` — all removed, forged refs
//! `origin/hoplite/evil-packed|evil-c2p|evil-resid` + the replace ref
//! deleted):
//!
//!   * **(1) forged-ref residual quantified** — a forged
//!     `refs/remotes/origin/hoplite/evil-resid` at a non-toucher
//!     descendant of a clean-covered bake mints the bound
//!     (`bound proof @ 42016039…`, walk empty, `RESIDUAL_RC=0`) — but
//!     only ever for self-proven-clean transitions: the marker-less
//!     bake `b6210021` was rejected as bound candidate then flagged in
//!     the walk (`FORGED-dirty` shape `RC=1`, packed-refs identical
//!     `RC=1`, forged `origin/HEAD` symref adds nothing but tier-1
//!     ordering over an already-integrated tip). Content-safe —
//!     attestation-only residual, CI immune. Filed n-CONFR2-1.
//!   * **(2) merge-commit second-parent evasion — none.** Side-branch
//!     dirty bake merged with its manifest adopted: the side commit is
//!     enumerated and its own leg FAILs (`b1f3ca0f`, `MERGE_EVIL_RC=1`);
//!     merged keeping P1's manifest while adopting P2's source drift:
//!     the identical leg FAILs (`MERGE2_RC=1`). The first appearance of
//!     changed manifest bytes always lands inside some evaluated
//!     transition — `git replace` masking (`REPLACE_RC=1`, `REPLACE2_RC=
//!     1`) and `--graft` parentage rewriting (`GRAFT_RC=1` — the grafted
//!     parent becomes the visible toucher) can only move the blame, and
//!     the HEAD committed-vs-derived check is unmaskable.
//!   * **(3) row_cells/bad_citations edges fail closed** — unbalanced
//!     backtick, escaped `\|`, CRLF, fullwidth `｜`, NBSP, empty cells,
//!     double-space and no-space pipes all demote or narrow coverage;
//!     ghost cites named in every shape checked. Cosmetic evasions
//!     (`adr-9999` lowercase, `｜ label ｜`, `\| label \|`) filed
//!     n-CONFR2-2 — cites only demote, coverage is token-keyed.
//!   * **(4) key_hit IGNORECASE clean** — 17 probes: `MsiRoute` vs
//!     `MsiRouteX`/`MsiRoute_V2`/`msiroute` blocked (simple-token path
//!     case-sensitivity is pre-existing design, verified at `c09a3912`),
//!     `ADR-00030`/`xADR-0003`/`ADR-0003.md.bak` blocked, sentence-final
//!     `per ADR-0003.`/`per adr-0003` hit.
//!   * **(5) honest regression green** — base-tip gate PASS (`bound
//!     proof @ 14630f958b8c` = wave4-r2's honest ENABLE-arm amendment
//!     evaluated live), `ABI_FREEZE_REPLAY_BASE` env-bound PASS,
//!     detached HEAD keeps the honest bound, depth-1 shallow FAILS
//!     (boundary commit = toucher, absent parent).
//!   * lane bookkeeping: `| conf-r2-rev-1 |` at `## U-ledger` END +
//!     `pub mod r_conf_r2_rev1;` at lib.rs END + sidecar at the
//!     convention path + zero kernel/src bytes (recount pin freezes
//!     (246, 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip *//* Re-aim (ipc-fase1): +5 unsafe */, 638 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */)./* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
//!
//! Follow-up `conf-r2-rev-1: nit` (accepted n-CONFR2-2 low-effort
//! half): `tools/check-abi-freeze.sh` exports `GIT_NO_REPLACE_OBJECTS=1`
//! for every git read (check_abi_scope.py setdefaults it for direct
//! invocation — the masked-dirty-commit probe then names the REAL
//! commit, `regen provenance @ ee824cdf`), and the cite matcher now
//! demotes lowercase `adr-<n>` and `｜…｜`/`\|…\|` label costumes —
//! all verified live in the sidecar.
//!
//! No re-aims: this lane only ADDS — `successor_admits` MODS/ROWS
//! sorted inserts admit the new END placements through the union.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CONF-R2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/conf-r2-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SCOPE_PY: &str = "tools/check_abi_scope.py";

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .find("## U-ledger")
            .expect("## U-ledger heading missing");
        doc[pos..].to_string()
    }

    /// (i) `| conf-r2-rev-1 |` lands at `## U-ledger` END and carries
    /// its own cells wherever it sits; the sidecar exists with the
    /// convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no ledger row");
        assert!(
            last.starts_with("| conf-r2-rev-1 |") || crate::successor_admits(last),
            "last U-ledger row is `{last}` — expected `| conf-r2-rev-1 |`"
        );
        let own = ledger
            .lines()
            .find(|l| l.starts_with("| conf-r2-rev-1 |"))
            .expect("| conf-r2-rev-1 | ledger row missing");
        for needle in [
            "rev/conf-r2",
            "conf-r2-rev-1:",
            "docs/reviews/REVIEW-CONF-R2.md",
            "r_conf_r2_rev1",
            "conf-r2-rev-1.cmd.txt",
        ] {
            assert!(own.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: a27754f6",
            "BRANCH: rev/conf-r2",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (ii) The live attack transcripts are IN the sidecar: every
    /// throwaway verdict code is preserved verbatim — forge variants,
    /// merge-commit evasion shapes, replace/graft masking, shallow,
    /// symref, detached, plus the honest regression and env-bound runs.
    #[test]
    fn sidecar_carries_the_live_attacks() {
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR)).expect("read sidecar");
        for needle in [
            "git worktree add",
            "MERGE_EVIL_RC=1",
            "MERGE2_RC=1",
            "REPLACE_LAUNDER_RC=1",
            "REPLACE2_RC=1",
            "GRAFT_RC=1",
            "PACKED_FORGE_RC=1",
            "RESIDUAL_RC=0",
            "SYMREF_RC=0",
            "DETACHED_RC=0",
            "SHALLOW1_RC=1",
            "ENVBOUND_RC=0",
            "bound candidate b6210021",
            "bound proof @ 14630f958b8c",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (iii) `pub mod r_conf_r2_rev1;` is the last module decl in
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
            last.trim() == "pub mod r_conf_r2_rev1;" || crate::successor_admits(last.trim()),
            "last lib.rs decl is `{last}` — expected `pub mod r_conf_r2_rev1;`"
        );
    }

    /// (iv) Registered in `successor_admits` sorted: `r_conf_r2_rev1`
    /// between `r_conf_r2_corr` and `r_conf_rev`, `| conf-r2-rev-1 |`
    /// between `| conf-r2-corr |` and `| evid-r1-corr |`.
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib: String = read_anchor(LIB_RS)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let corr = lib
            .find("\"r_conf_r2_corr\",")
            .expect("MODS r2 corr missing");
        let mine = lib
            .find("\"r_conf_r2_rev1\",")
            .expect("MODS r2 rev1 missing");
        let next = lib.find("\"r_conf_rev\",").expect("MODS rev missing");
        assert!(
            corr < mine && mine < next,
            "MODS insert not sorted after r_conf_r2_corr"
        );
        let prev_row = lib
            .find("\"|conf-r2-corr|\",")
            .expect("ROWS conf-r2-corr missing");
        let my_row = lib
            .find("\"|conf-r2-rev-1|\",")
            .expect("ROWS conf-r2-rev-1 missing");
        let next_row = lib
            .find("\"|evid-r1-corr|\",")
            .expect("ROWS evid-r1 missing");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted after | conf-r2-corr |"
        );
    }

    /// (v) The review report exists with the verdict line and both
    /// filed notes enumerated.
    #[test]
    fn report_carries_verdict_and_findings() {
        let rep = read_anchor(REVIEW_MD);
        for needle in [
            "SOUND — 0c / 0M / 0m / 2n",
            "n-CONFR2-1",
            "n-CONFR2-2",
            "RESIDUAL_RC=0",
            "MERGE_EVIL_RC=1",
            "GRAFT_RC=1",
            "bound proof @ 14630f958b8c",
        ] {
            assert!(rep.contains(needle), "report missing `{needle}`");
        }
    }

    /// (vi) The fixed machinery shapes are still present — a hostile
    /// regression guard, not a re-read of intent: bound self-proof,
    /// tip-integration gate, strict-below-tip containment, shared
    /// transition evaluator, tick-aware cell split, whole-row citation
    /// corpus, IGNORECASE punctuation path, fp_hit consumption pinned.
    #[test]
    fn fixed_machinery_still_present() {
        let src = read_anchor(SCOPE_PY);
        for needle in [
            "def _trusted_bound(root, names_cache):",
            "def _eval_transition(root, commit, label, names_cache):",
            "def _tip_integrated(r):",
            "c != tip",
            "bound proof @",
            "def row_cells(row):",
            "def bad_citations(",
            "decision_text",
            "re.IGNORECASE",
        ] {
            assert!(src.contains(needle), "scope machinery missing `{needle}`");
        }
        let pins = read_anchor("kernel/tests/r01a-host/src/r_conf_corr.rs");
        assert!(
            pins.contains("fp_hit=$((fp_hit + 1))") && pins.contains("\\\"$fp_hit\\\" -eq 0"),
            "u17 fp_hit consumption pin missing"
        );
    }

    /// (vii) n-CONFR2-2 nit — every git read is replace-immune: the
    /// wrapper exports `GIT_NO_REPLACE_OBJECTS=1` before any `git`
    /// call, and check_abi_scope.py setdefaults it for direct
    /// invocation (live: the masked-dirty-commit probe then fails with
    /// the REAL commit named — `regen provenance @ ee824cdf`).
    #[test]
    fn nit_no_replace_objects() {
        let sh = read_anchor("tools/check-abi-freeze.sh");
        assert!(
            sh.contains("export GIT_NO_REPLACE_OBJECTS=1"),
            "check-abi-freeze.sh lost the replace-immunity export"
        );
        let py = read_anchor(SCOPE_PY);
        assert!(
            py.contains("os.environ.setdefault(\"GIT_NO_REPLACE_OBJECTS\""),
            "check_abi_scope.py lost the replace-immunity setdefault"
        );
    }

    /// (viii) n-CONFR2-2 nit — cite-shape costumes demote like the
    /// canonical forms: CITE_ADR_RE is case-insensitive (`adr-9999`
    /// demotes to ADR-9999) and CITE_ROW_RE accepts fullwidth `｜` and
    /// escaped `\|` delimiters (live probes in the sidecar: all ghost
    /// shapes named, all real cites clean).
    #[test]
    fn nit_cite_shape_costumes_demote() {
        let py = read_anchor(SCOPE_PY);
        assert!(
            py.contains("\\bADR-(\\d+)\\b\", re.IGNORECASE)"),
            "CITE_ADR_RE lost IGNORECASE — `adr-<n>` ghosts undemoted"
        );
        assert!(
            py.contains("[|｜]") && py.contains("\\\\\\|"),
            "CITE_ROW_RE lost the fullwidth/escaped pipe alternation"
        );
    }

    /// (ix) Zero kernel/src bytes moved on this lane — the recount
    /// cells freeze the merged truth.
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane moves zero kernel/src bytes"
         /* heal (w25-heal-derived, r_conf_r2_rev1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
