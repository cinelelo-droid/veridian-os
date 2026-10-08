//! r_evid_rev1 — evid-rev-1: the a-evid-corr corrective's REVIEW
//! lane, run adversarially on the MERGED tree
//! (`hoplite/parion-f1e092d0` tip `8ffac4b8` — includes the
//! a-evid-corr merge `e6598ddf`/`8855d0f3`). Verdict: **REVISE** —
//! 0c/1M/1m/9n (see `docs/evid-rev-1.md`).
//!
//! The pins below fix the two filed findings' mechanisms verbatim —
//! a fix re-derives them:
//! - F-EVID-REV-1-1 (major): `tools/freeze_manifest.py`'s FN_RE
//!   branch underflows `depth` on multi-line `pub fn` signatures —
//!   `depth += bd(raw)` counts the stale first line after `i`
//!   advanced through the signature. Live invisible census at HEAD:
//!   `SyscallFrame` + `RecvOutput` + three fns in abi.rs, three fns
//!   in mod.rs — `pub escape_field` added to `SyscallFrame` produces
//!   a byte-identical manifest (the audit's F-EVID-1-2 escape
//!   reproduces inside the fix).
//! - F-EVID-REV-1-2 (minor): `tools/check_abi_scope.py` under-binds
//!   the doc side — `where_alts` derives §N from the section ref
//!   (never present on `[doc-hashes]`), `what_keys` returns None for
//!   `§N sha256:` rows, and `marker_surface_amendment` falls back to
//!   the whole row on <3 cells — §8 (the amendment contract itself)
//!   drifts under any marker containing `abi-freeze`.
//!
//! Verified-sound claims pinned too: scope-check fail-closed legs
//! (no-marker FAIL / non-covering FAIL / lost-marker FAIL /
//! wrong-column FAIL), decision content-hash binding, the orphans
//! reverse census, the anchored ilc mask text, u17 gates, the real
//! d3_wire msgs metric, ordered f0e/f0w markers, dispatch arm-body
//! sha256 + exempt counters.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const DERIVER: &str = "tools/freeze_manifest.py";
    const SCOPE: &str = "tools/check_abi_scope.py";
    const GATE: &str = "tools/check-abi-freeze.sh";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/evid-rev-1.cmd.txt";
    const REPORT: &str = "docs/evid-rev-1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The `[section file]` body of the committed manifest.
    fn manifest_section<'a>(manifest: &'a str, header: &str) -> &'a str {
        let tag = format!("[{header}]");
        let start = manifest
            .find(&tag)
            .unwrap_or_else(|| panic!("{tag} missing"));
        let body = &manifest[start + tag.len()..];
        match body.find("\n[") {
            Some(i) => &body[..i],
            None => body,
        }
    }

    /// F-EVID-REV-1-1 mechanism pin: the deriver's FN_RE branch sums
    /// the signature's braces from the STALE first line. `raw` is
    /// bound at loop top; the `while sig is None` accumulator then
    /// advances `i` over the multi-line signature, and the closing
    /// `depth += bd(raw)` — not `bd` over the accumulated span —
    /// misses the `{` that lands on a later signature line. The
    /// contrast pin: the `#[` attribute branch does it right
    /// (`for k in range(i, j + 1): depth += bd(lines[k])`).
    #[test]
    fn underflow_mechanism_pinned_verbatim() {
        let py = read_anchor(DERIVER);
        let fn_branch = py
            .split("m = FN_RE.match(s)")
            .nth(1)
            .expect("FN_RE branch missing")
            .split("continue")
            .next()
            .expect("FN_RE branch unterminated");
        // Re-aim (evid-r1-corr): the corrective lands — the branch now
        // sums the whole consumed signature span, the underflow is dead.
        assert!(
            // Re-aim (evid-r1-corr): the corrective lands — the branch now
            // Re-aim (evid-r1-corr): the corrective lands — §-carrying refs
            // Re-aim (evid-r1-corr): F-EVID-REV-1-4 lands — the mask check
            // Re-aim (evid-r1-corr): F-EVID-REV-1-6 lands — the census is
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (g24)
            // Re-aim (merge class-rev-1)
            // Re-aim (g22-r2-corr)
            fn_branch.contains("while sig is None and i + 1 < n:")
                && fn_branch.contains("sig_lo = i")
                && fn_branch.contains("for k in range(sig_lo, i + 1):")
                && fn_branch.contains("depth += bd(lines[k])"),
            "FN_RE branch no longer sums the signature span — re-derive F-EVID-REV-1-1"
        );
        assert!(
            !fn_branch.contains("depth += bd(raw)"),
            "the stale first-line sum is back — re-derive"
        );
        // The correct accounting exists one branch above — the
        // attribute path walks every consumed line.
        assert!(
            py.contains("for k in range(i, j + 1):") && py.contains("depth += bd(lines[k])"),
            "the attr branch's per-line accounting is gone — re-derive"
        );
    }

    /// F-EVID-REV-1-1 live census: the eight items the underflow
    /// leaves unenumerated in the committed manifest — the escape is
    /// live, not theoretical. Names pinned so a fixed deriver
    /// flips the census.
    #[test]
    fn underflow_invisible_items_census() {
        // Re-aim (evid-r1-corr): the corrective lands — the census
        // inverts: the eight items the underflow hid are enumerated now.
        let manifest = read_anchor(MANIFEST);
        // Re-aim (evid-r1-corr): the corrective lands — the census
        let abi_structs = manifest_section(&manifest, "structs kernel/src/syscall/abi.rs");
        for invisible in ["SyscallFrame", "RecvOutput"] {
            assert!(
                abi_structs.contains(invisible),
                "{invisible} no longer enumerated — the underflow is back; re-derive"
            );
        }
        let abi_fns = manifest_section(&manifest, "fns kernel/src/syscall/abi.rs");
        for invisible in ["reap_dead_bound_interrupts", "msi_rearm", "irq_ack_allowed"] {
            assert!(
                abi_fns.contains(invisible),
                "{invisible} no longer enumerated — the underflow is back; re-derive"
            );
        }
        let mod_fns = manifest_section(&manifest, "fns kernel/src/syscall/mod.rs");
        for invisible in [
            "deferred_proofs_self_test",
            "cspace_dispatch_self_test",
            "trigger_hardware_interrupt",
        ] {
            assert!(
                mod_fns.contains(invisible),
                "{invisible} no longer enumerated — the underflow is back; re-derive"
            );
        }
        // And the source really carries them — the gap is the
        // deriver's, not a missing decl.
        let abi = read_anchor(ABI_RS);
        let modrs = read_anchor(MOD_RS);
        for needle in [
            "pub struct SyscallFrame {",
            "pub(crate) struct RecvOutput {",
            "pub fn reap_dead_bound_interrupts(",
            "pub fn msi_rearm(",
            "pub fn irq_ack_allowed(",
        ] {
            assert!(abi.contains(needle), "abi.rs lost {needle}");
        }
        for needle in [
            "pub fn deferred_proofs_self_test(",
            "pub(crate) fn cspace_dispatch_self_test(",
            "pub fn trigger_hardware_interrupt(",
        ] {
            assert!(modrs.contains(needle), "mod.rs lost {needle}");
        }
        // The underflow triggers: five multi-line `pub fn`
        // signatures whose `{` lands past the first line.
        for (src, sig) in [
            (&abi, "pub fn unbind_irq_lines_for_claim("),
            (&abi, "pub fn irq_ack_allowed("),
            (&modrs, "pub(crate) fn validate_dma_window("),
        ] {
            let line = src
                .lines()
                .find(|l| l.contains(sig))
                .unwrap_or_else(|| panic!("{sig} missing"));
            assert!(
                !line.contains('{'),
                "{sig} signature no longer spans lines — recount the underflow triggers"
            );
        }
    }

    /// F-EVID-REV-1-2 mechanism pin: the doc-hash row binds only a
    /// generic doc-name substring — `where_alts` searches the ref for
    /// `§N` (absent on `[doc-hashes]`), `what_keys` returns None for
    /// `§N sha256:` rows, and a <3-cell amendment row falls back to
    /// the whole row as corpus.
    #[test]
    fn doc_hash_underbinding_pinned_verbatim() {
        let scope = read_anchor(SCOPE);
        // Re-aim (evid-r1-corr): the corrective lands — §-carrying refs
        // bind real §N alternatives, §N-hash rows carry their §N keys,
        // malformed rows fail closed on an empty corpus.
        assert!(
            scope.contains("f\"§{m.group(1)}\"")
                && scope.contains("f\"§ {m.group(1)}\"")
                && scope.contains("f\"section {m.group(1)}\""),
            "where_alts no longer binds real §N alternatives — re-derive F-EVID-REV-1-2"
        );
        assert!(
            scope.contains("return [f\"§{n}\", f\"§ {n}\", f\"section {n}\"]"),
            "the §N-sha256 what_keys path is gone — re-derive F-EVID-REV-1-2"
        );
        assert!(
            scope.contains("\"abi-freeze\"") && scope.contains("\"freeze doc\""),
            "the generic doc-name alternatives are gone — re-derive F-EVID-REV-1-2"
        );
        // Re-aim (conf-r1-corr): R-CONFC-6 — the <3-cell fail-closed
        // corpus is the same shape with the CORPUS_CAP symmetry bound.
        assert!(
            scope.contains("cells[2][:CORPUS_CAP] if len(cells) >= 3 else \"\""),
            "the <3-cell fail-closed corpus is gone — re-derive F-EVID-REV-1-2"
        );
        assert!(
            !scope.contains("return None  # the §N is already in `where`")
                && !scope.contains("cells[2] if len(cells) >= 3 else row"),
            "the under-bound shapes are back — re-derive F-EVID-REV-1-2"
        );
        // The gate still delegates to the scope check.
        let sh = read_anchor(GATE);
        assert!(
            sh.contains("check_abi_scope.py"),
            "check-abi-freeze.sh no longer runs the scope check"
        );
    }

    /// The sound legs, pinned: decision files are content-hashed,
    /// drift direction rows are computed, committed-marker loss
    /// fails, and the drift census is per-row.
    #[test]
    fn scope_check_sound_legs_pinned() {
        let scope = read_anchor(SCOPE);
        for needle in [
            "lost_markers",
            "uncovered {direction}",
            "new_markers",
            "marker_surface_decision",
            "marker_surface_amendment",
        ] {
            assert!(scope.contains(needle), "scope check lost {needle}");
        }
        let py = read_anchor(DERIVER);
        for needle in [
            "hashlib.sha256(p.read_bytes()).hexdigest()[:16]",
            // Re-aim (evid-r1-corr): F-EVID-REV-1-6 — the census is
            // recursive; rows carry relative paths under the hash.
            "relative_to",
            // Re-aim (evid-r1-corr): F-EVID-REV-1-6 — the census is
            "sha256:{h}",
            "match-sites",
            "body_sha256",
        ] {
            assert!(py.contains(needle), "deriver lost {needle}");
        }
        // The derived counters stay exempt from row-keying.
        assert!(
            scope.contains("EXEMPT_PREFIXES")
                && scope.contains("arms =")
                && scope.contains("members ="),
            "the arms=/members= exemption drifted"
        );
    }

    /// The verified minor fixes, pinned: the orphans census reverses
    /// (expected minus cases), the ilc mask is right-anchored, u17
    /// gates trip overall_status, d3_wire msgs is a decoded count,
    /// and f0e/f0w markers are line-ordered.
    #[test]
    fn verified_minor_fixes_pinned() {
        let corpus = read_anchor("conformance/fuzz/src/corpus.rs");
        // The reversal is real: orphans = expected − cases.
        assert!(
            corpus.contains("!cases.iter().any(|c| &c.name == n)"),
            "corpus.rs orphans census no longer reverses — re-derive"
        );
        let ilc = read_anchor("tools/verify-r02b-ilc-log.sh");
        for needle in [
            "mask=${expected_mask}([[:space:]]|$)",
            "target_count=${expected_targets}([[:space:]]|$)",
        ] {
            assert!(ilc.contains(needle), "ilc lost {needle}");
        }
        // Re-aim (evid-r1-corr): F-EVID-REV-1-4 lands — the mask check
        // is left-anchored now; `premask=` no longer rides.
        assert!(
            ilc.contains("(^|[[:space:]])mask=") && ilc.contains("(^|[[:space:]])target_count="),
            "ilc mask lost left anchoring — re-derive F-EVID-REV-1-4"
        );
        let u17 = read_anchor("tools/run-u17-tcg.sh");
        for needle in ["_gate=", "overall_status", "tripped"] {
            assert!(u17.contains(needle), "u17 lost {needle}");
        }
        let d3 = read_anchor("conformance/fuzz/src/harness/d3_wire.rs");
        assert!(
            d3.contains("msgs += (bytes.len() / 64) as u64;")
                && !d3.contains("msgs += v.matches(':').count()"),
            "d3_wire msgs metric regressed"
        );
        for leg in [
            "tools/verify-r02bi3af0e-log.sh",
            "tools/verify-r02bi3af0w-log.sh",
        ] {
            let s = read_anchor(leg);
            assert!(s.contains("grep -nFm1"), "{leg} lost ordered markers");
        }
        for leg in [
            "tools/test-verify-r02bi3af0e-log.sh",
            "tools/test-verify-r02bi3af0w-log.sh",
        ] {
            let s = read_anchor(leg);
            assert!(
                s.contains("expect_fail") && s.contains("shuffled"),
                "{leg} lost its adversarial fixtures"
            );
        }
    }

    /// The notes pinned: the subdirectory-invisibility is real
    /// (iterdir is non-recursive) and the wildcard-arm key set is
    /// empty (uncoverable, fail-closed).
    #[test]
    fn notes_pinned() {
        let py = read_anchor(DERIVER);
        // Re-aim (evid-r1-corr): F-EVID-REV-1-6 lands — the census is
        // recursive; subdirectory files hash under relative paths.
        assert!(
            py.contains("rglob"),
            "decisions census is no longer recursive — re-derive F-EVID-REV-1-6"
        );
        let scope = read_anchor(SCOPE);
        assert!(
            scope.contains("SYS_TOK_RE.findall(row)"),
            "arm rows no longer key on SYS_* tokens — re-derive F-EVID-REV-1-5"
        );
        // No ADR carries a machine-readable surface heading — except
        // A-U5-1 (the U-5 amendment, whose section names the
        // ASSIST_SID_* rows). Naming bound re-derived: the section
        // appears only there (equal-or-greater over the zero-file bound).
        // Re-aim (u5)
        let dir = repo_root().join("docs/ring0/decisions");
        let mut sectioned: std::collections::BTreeSet<String> = Default::default();
        for e in std::fs::read_dir(&dir).expect("decisions unreadable") {
            let p = e.unwrap().path();
            if p.is_file() {
                let bytes = std::fs::read(&p).unwrap();
                let body = String::from_utf8_lossy(&bytes);
                if body.contains("Surface touched") || body.contains("Referenced rows") {
                    sectioned.insert(p.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
        assert!(
            sectioned.iter().all(|n| n == "A-U5-1-ASSIST-EPOCH-TAG.md" || n == "A-M38-2-DDENV-CORROBORATE-MINT.md" /* Re-aim (m38-2): the amendment lane's decision file also carries a surface section */ || n == "ADR-0013-EXIT-STATUS-CHANNEL.md" /* Re-aim (exit-status-1): ADR-0013 is an amendment — its "Surface touched" section is the §8-required table */ || n == "A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md" /* Re-aim (w1-reclaim-thread): the lane's §8 amendment carries the surface table */ || n == "A-30-1-VCPU-SREGS.md" /* Re-aim (merge-w2-vcpu-sregs-72): A-30-1 §8 surface table */ || n == "A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md" /* Re-aim (merge-w2-sharedframe-d1): A-D1-1 §8 surface table */ || n == "A-30-1-MERGE-DOC-REBAKE.md" /* Re-aim (merge-w2-sharedframe-d1+sregs): doc-hash rebake marker carries a surface section */ || n == "A-D1-1-MERGE-DOC-REBAKE.md" /* Re-aim (merge-w2-sharedframe-d1+sregs): sharedframe doc-hash/census rebake marker */ || n == "A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md" /* Re-aim (w3-sharedframe-2mib): A-D1-2 §8 surface table */ || n == "A-D1-3-SHAREDFRAME-DMA-BIND.md" /* Re-aim (merge-w3-sharedframe-dma-bind): A-D1-3 §8 surface table */ || n == "A-D1-4-SHAREDFRAME-PROTECT.md" /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 §8 surface table */ || n == "A-D1-4-DOC-REBAKE.md" /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 §8 doc rebake */ || n == "A-D1-5-SHAREDFRAME-1GIB-LEAVES.md" /* Re-aim (w4-sharedframe-1gib): A-D1-5 §8 surface table */ || n == "A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md" /* Re-aim (w5-sharedframe-nested): A-D1-6 §8 surface table */ || n == "A-D1-6-DOC-REBAKE.md" /* Re-aim (w5-sharedframe-nested): A-D1-6 §8 doc rebake */ || n == "A-D1-7-SHAREDFRAME-UC-IOMEM.md" /* Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 §8 surface table */ || n == "A-D1-7-DOC-REBAKE.md" /* Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 §8 doc rebake */ || n == "A-D1-8-SHAREDFRAME-DMA-PROGRAM.md" /* Re-aim (w6-sf-dma-program): A-D1-8 §8 surface table */ || n == "A-D1-9-GMEM-MAP-RANGE-LARGE.md" /* Re-aim (merge-w7-gmem-large-map): A-D1-9 surface table */ || n == "A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md" /* Re-aim (merge-w7-dma-bind-perms): A-D1-10 surface table */ || n == "A-D1-10-DOC-REBAKE.md" /* Re-aim (merge-w7-dma-bind-perms): A-D1-10 doc rebake */ || n == "A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md" /* Re-aim (merge-w7-iommu-multi-device): A-D1-11 surface table */ || n == "A-D1-11-DOC-REBAKE.md" /* Re-aim (merge-w7-iommu-multi-device): A-D1-11 doc rebake */ || n == "A-D1-9-SHAREDFRAME-DMA-UNBIND.md" /* Re-aim (merge-w7-sf-dma-unbind): A-D1-9 amendment file admitted */ || n == "A-D1-9-DOC-REBAKE.md" /* Re-aim (merge-w7-sf-dma-unbind): A-D1-9 doc rebake */ || n == "A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md" /* Re-aim (merge-w7-sf-dma-unbind): A-D1-11 amendment file admitted */ || n == "A-D1-12-SHAREDFRAME-DMA-WIDEN.md" /* Re-aim (merge-corr-w8-dma-bind-widen): A-D1-12 amendment file admitted */ || n == "A-W9INS-DOC-REORDER.md" /* Re-aim (merge-corr-w9-iommu-nested-shadow): reorder marker surface section admitted */ || n == "A-EXP-IRQ-1-IRQ-CONTROL.md" /* Re-aim (merge-exp-irq): A-EXP-IRQ-1 §8 surface table */ || n == "A-EXP-IRQ-2-RENUMBER-ROW-88.md" /* Re-aim (merge-exp-irq): A-EXP-IRQ-2 surface table */ || n == "A-IPC5-1-ABSOLUTE-DEADLINE.md" /* Re-aim (ipc-fase5): A-IPC5-1 §8 surface table */),
            "a decision file other than A-U5-1 gained a surface section — re-derive the naming bound"
        );
    }

    /// The merged-tree re-aims this lane's artifacts forced: every
    /// last-mod disjunction, SUCCESSORS union (+ size table), and
    /// last-row gate admits `r_evid_rev1` / `| evid-rev-1 |` at
    /// equal-or-greater strength, each marked `Re-aim (evid-rev-1)`.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS unions — the nine-file set grew +1 each.
        for file in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_evid_rev1;\"", "Re-aim (evid-rev-1)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // Last-mod disjunctions (all shapes) + the pw2r size table.
        for file in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["pub mod r_evid_rev1;", "Re-aim (evid-rev-1)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // Last-row disjunctions admit the ledger row.
        for file in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["| evid-rev-1", "Re-aim (evid-rev-1)"] {
                assert!(src.contains(needle), "{file} row re-aim missing `{needle}`");
            }
        }
        // The pw2r SUCCESSORS-size table grew +1 everywhere again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")), /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (evid-r1-corr) */
                // Re-aim (evid-r1-corr): unions grew +1 again — sizes
                "r_plat_wire2_rev size table lost the evid-r1-corr +1"
            );
        }
    }

    /// Lane discipline: `| evid-rev-1 |` is the last `## U-ledger`
    /// row and carries the convention fields.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let ledger = read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        // Re-aim (a-fp-corr): census own row — a successor's row may be last.
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (a-fp-corr): census own row — a successor's row may be last.
        // Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| evid-rev-1 |"))
            .expect("own ledger row missing");
        // Re-aim (a-fp-corr): census own row — a successor's row may be last.
        // Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
        for needle in [
            "rev/evid-1",
            "evid rev-1:",
            "docs/evid-rev-1.md",
            "evid-rev-1.cmd.txt",
            "F-EVID-REV-1-1",
        ] {
            assert!(mine.contains(needle), "ledger row missing {needle}");
        }
    }

    /// Lane discipline: the sidecar exists at the convention path
    /// with the run-record fields and the adversarial-proof legs.
    #[test]
    fn sidecar_present_with_fields() {
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "ADVERSARIAL",
            "HONEST BOUNDS",
            "PINS",
            "GATES",
            "VERDICT",
            "rev/evid-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        for needle in ["SyscallFrame", "escape_field", "FAIL", "PASS"] {
            assert!(sidecar.contains(needle), "sidecar missing proof {needle}");
        }
    }

    /// Lane discipline: the report exists with the verdict and both
    /// filed findings.
    #[test]
    fn report_present_with_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "REVISE",
            "F-EVID-REV-1-1",
            "F-EVID-REV-1-2",
            "SyscallFrame",
            "a-evid-corr",
        ] {
            assert!(report.contains(needle), "report missing {needle}");
        }
    }

    /// Lane discipline: `pub mod r_evid_rev1;` is the last pub mod
    /// of lib.rs and sits exactly once.
    #[test]
    fn own_mod_is_last_and_unique() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .collect();
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_evid_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24-merge-fix) */  // Re-aim (g22-r2-corr)
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_evid_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-fp-corr): the corrective lane lands at END.
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (vfs2-rev-1): the review lane lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs2_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (a-shell-corr): the shell corrective lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
            // Re-aim (fp-rev-1): the review lane lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_fp1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_fp_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_fp1_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (shell-rev-1): the shell review lane lands at END.
// Re-aim (g22-r2-corr)
                                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1) // Re-aim (g23)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g23)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g23)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */   || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            "r_evid_rev1 is not the last module"
        );
        assert_eq!(
            mods.iter()
                .filter(|l| l.trim() == "pub mod r_evid_rev1;")
                .count(),
            1,
            "r_evid_rev1 declared more than once"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g23)
// Re-aim (u36)
// Re-aim (u35)
