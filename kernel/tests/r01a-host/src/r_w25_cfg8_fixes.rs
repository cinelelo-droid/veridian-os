//! W25-CFG8-FIXES lane -- the kernel-src grant implementing the one
//! defect the ext-cfgspace formal lane proved with a
//! production-executed witness and retained expected-red
//! (docs/tracku/EXT_CFGSPACE_CORRECTNESS.md; products
//! docs/verification/cfgspace_projection.py over
//! cfgspace_products.rs):
//!
//!   F-CFG-8 (native terminal capability-chain bound) --
//!     kernel/src/pci/ecam.rs's `read_capability_evidence` ran the
//!     hop bound (`hops >= capchain::MAX_STANDARD_CAP_HOPS`) before
//!     reading the cap's terminal next byte, so a legal 48-cap
//!     standard chain (dword-aligned links `0x40..=0xFC`, final
//!     next=0 -- the maximum the standard region can carry) was
//!     marked `list_malformed` even though it terminated correctly.
//!     The production-executed witness: 4 states / 4 transitions / 1
//!     violation on the `native_caps` product (`production
//!     configuration seed=3` = the 48-cap seed). The bound now reads
//!     the next link first and marks malformed only when the chain
//!     would continue past it (`next != 0 && hops >= MAX`); the
//!     corrected product re-derives 5 states; 4 transitions; 0
//!     violations at head (the formerly violated edge expands to a
//!     terminal safe state, the F-IOMMU-2 witness shape).
//!
//! Scope: kernel/src bytes limited to ecam.rs (the proven defect
//! site) -- the dispatch grant, per the ext-smp / w25-ept-fixes /
//! w25-tmr6-fixes / w25-iommu2-fixes precedent (a defect proven with
//! a production-executed witness grants the fix). Everything else is
//! records/test-domain: this pin file, the ext-cfgspace
//! defect_m_cfg_8 + witness re-anchors (Re-aim (w25-cfg8-fixes) tags;
//! the pin goes live), the lane doc + sidecar + gate logs, lib.rs x3
//! admits, TRACK-U row, .gitignore negations.
//!
//! Lane doc `docs/tracku/W25_CFG8_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-cfg8-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-cfg8-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_cfg8_fixes.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const CAPCHAIN_RS: &str = "kernel/src/pci/capchain.rs";
    const EXT_CFG_RS: &str = "kernel/tests/r01a-host/src/r_ext_cfgspace.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_CFG8_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-cfg8-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `needle`'s brace-balanced body inside `text`.
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies (the native capability walk's own
    /// `read_capability_evidence` is compiled byte-identically), runs
    /// them on the shared BFS engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-cfg8-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/cfgspace_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .current_dir(repo_root().join("docs/verification"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                output.status.success(),
                "production products failed: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            stdout
        })
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself once
    /// this lane is merged, which would empty every
    /// `base..HEAD` delta these guards re-derive. Base = the
    /// integration tip this lane branched off (`a742a967d`
    /// -- the w25-bpf heal tip); head = this lane's
    /// content commit.
    // Re-aim (integrator, union with w25-inj-fixes): pinned to
    // the lane's content tip so the scope window covers only
    // this lane's commits -- at merged HEAD the diff would also
    // carry inj-fixes' vmxrun.rs/vm.rs kernel/src bytes.
    const LANE_HEAD: &str = "6f2b1b68f54b4ed574f83291057fe14c97da1db5";
    fn merge_base() -> String {
        "a742a967d800386ec258da9be3409b6d66310561".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// F-CFG-8 FIXED: `read_capability_evidence` reads the terminal
    /// next link before the hop bound decides -- a legal 48-cap
    /// standard chain ending next=0 is well-formed, never
    /// `list_malformed`, and only a walk that would continue past the
    /// bound marks the list malformed.
    #[test]
    fn defect_f_cfg_8_terminal_next_read_before_bound() {
        let ecam = read_anchor(ECAM_RS);
        let walk = body(&ecam, "fn read_capability_evidence(");
        let flat_walk = flat(&walk);
        // The fixed ordering -- terminal next byte read, then the
        // bound consulted only when the chain continues.
        assert!(
            flat_walk.contains("hops+=1;letnext=((dword>>8)&0xff)asu16;"),
            "read_capability_evidence lost the terminal-next read"
        );
        assert!(
            flat_walk.contains("ifnext!=0&&hops>=capchain::MAX_STANDARD_CAP_HOPS"),
            "the hop bound no longer fires only on a continuing chain"
        );
        assert!(
            flat_walk.contains("pointer=next;"),
            "the walk lost the next-link advance"
        );
        assert!(
            !flat_walk.contains("hops>=capchain::MAX_STANDARD_CAP_HOPS{evidence.list_malformed"),
            "the pre-terminal-read bound ordering is back"
        );
        assert!(
            !flat_walk.contains("hops>=48"),
            "a divergent hop-bound literal returned"
        );
        // Both malformed arms retained: the invalid-link arm and the
        // continuing-chain bound arm.
        assert_eq!(
            walk.matches("evidence.list_malformed = true").count(),
            2,
            "the malformed-link and hop-bound degrade arms drifted"
        );
        // The shared invariants are untouched -- capchain constants
        // and the Status gate are byte-identical.
        let chain = read_anchor(CAPCHAIN_RS);
        assert!(chain.contains("pub(crate) const MAX_STANDARD_CAP_HOPS: usize = 48"));
        assert!(chain.contains("pub fn standard_cap_link_valid(pointer: u16) -> bool"));
        // Behavioral: the production-executed product re-derived at
        // head reports the corrected state and no witness.
        assert!(products().contains(
            "F-CFG-8 native capability terminal bound: 5 states; 4 transitions; 0 violations;"
        ));
        assert!(products().contains(
            "F-CFG-8 native capability terminal bound: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(
            !products().contains("WITNESS F-CFG-8"),
            "F-CFG-8 still emits a witness"
        );
    }

    /// The positive products and the fixed F-CFG-1..7 defect
    /// subproducts do not move -- the fix perturbs nothing outside
    /// the defect site.
    #[test]
    fn positive_products_unchanged() {
        for needle in [
            "CFG header capability integrity: 6221 states; 6220 transitions; 0 violations;",
            "CFG BAR per-dword lifecycle: 93621 states; 93620 transitions; 0 violations;",
            "CFG canonical sizing composition: 49 states; 48 transitions; 0 violations;",
            "CFG MSI-X table PBA indexing: 9363 states; 9362 transitions; 0 violations;",
            "CFG passthrough mirror composition: 13996 states; 13995 transitions; 0 violations;",
            "CFG passthrough hostile capabilities: 9 states; 8 transitions; 0 violations;",
            "CFG passthrough register readback: 4682 states; 4681 transitions; 0 violations;",
            "CFG BDF latch lane isolation: 1453 states; 1452 transitions; 0 violations;",
            "CFG declared claimed extent integrity: 3 states; 2 transitions; 0 violations;",
            "CFG two-device carrier routing: 22223 states; 22222 transitions; 0 violations;",
            "F-CFG-1 partial BAR type and latch: 3 states; 2 transitions; 0 violations;",
            "F-CFG-2 64-bit independent probe halves: 3 states; 2 transitions; 0 violations;",
            "F-CFG-3 legal top page commit: 3 states; 2 transitions; 0 violations;",
            "F-CFG-4 nonrepresentable extent: 2 states; 1 transitions; 0 violations;",
            "F-CFG-4 claimed extent mismatch: 2 states; 1 transitions; 0 violations;",
            "F-CFG-5 cyclic guest capability chain: 2 states; 1 transitions; 0 violations;",
            "F-CFG-5 truncated MSI-X capability: 2 states; 1 transitions; 0 violations;",
            "F-CFG-6 carrier reserved readback: 3 states; 2 transitions; 0 violations;",
            "F-CFG-6 cross-device window overlap: 4 states; 3 transitions; 0 violations;",
            "F-CFG-6 unassign maps RAM0: 4 states; 3 transitions; 0 violations;",
            "F-CFG-6 map refusal stale claim: 4 states; 3 transitions; 0 violations;",
            "F-CFG-6 unmap refusal stale route: 4 states; 3 transitions; 0 violations;",
            "F-CFG-6 notify rewrite stale route: 4 states; 3 transitions; 0 violations;",
            "F-CFG-7 unassigned MSI-X delivery: 3 states; 2 transitions; 0 violations;",
            "F-CFG-7 direct table index alias: 3 states; 2 transitions; 0 violations;",
            "SPEC I3 passthrough curated BIR: 1 states; 1 transitions; 1 violations;",
            "SPEC I2 active sizing read: 2 states; 2 transitions; 1 violations;",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The ext-cfgspace pin file re-anchored: defect_m_cfg_8 is live
    /// (F-CFG-8 fixed here) and the former shortest-witness pin now
    /// asserts the corrected product.
    #[test]
    fn ext_cfgspace_re_anchors_f_cfg_8_live() {
        let ext = read_anchor(EXT_CFG_RS);
        assert!(ext.contains("Re-aim (w25-cfg8-fixes)"));
        // The corrected-state pin replaced the witness-retained pin.
        assert!(ext.contains("fn f_cfg_8_fixed_terminal_chain_never_malformed"));
        assert!(
            !ext.contains("fn native_cfg_8_shortest_witness_retained"),
            "the witness-retained pin survives the fix"
        );
        // Live: the defect pin's EXPECTED-RED prose is gone -- it
        // asserts the corrected state directly.
        let idx = ext
            .find("fn defect_m_cfg_8_valid_terminal_capability_chain_never_malformed")
            .unwrap();
        assert!(
            !ext[..idx].contains("#[ignore"),
            "defect_m_cfg_8 still ignored"
        );
        assert!(ext[..idx].contains("the EXPECTED-RED corrected-state pin\n    /// is now live"));
    }

    /// The dispatch's kernel-src grant covers exactly the proven
    /// defect site: ecam.rs (the `read_capability_evidence` bound
    /// ordering). Nothing else under kernel/src may differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_site() {
        let mut names = diff_names(&merge_base(), &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec!["kernel/src/pci/ecam.rs".to_string(),],
            "kernel/src scope beyond the defect site: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3 admits,
    /// lane doc + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-cfg8-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-cfg8-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_cfg8_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_cfg8_fixes;"));
        assert!(lib.contains("\"r_w25_cfg8_fixes\""));
        assert!(lib.contains("\"| w25-cfg8-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-cfg8-fixes/**/*.log",
            "!kernel/logs/w25-cfg8-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
