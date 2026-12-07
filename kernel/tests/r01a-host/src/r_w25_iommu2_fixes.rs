//! W25-IOMMU2-FIXES lane -- the kernel-src grant implementing the one
//! defect the ext-iommu-dma formal lane proved with a
//! production-executed witness and retained expected-red
//! (docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md; products
//! docs/verification/interrupt_projection.py --iommu over
//! iommu_products.rs):
//!
//!   F-IOMMU-2 (kernel write-only DMA widening) --
//!     kernel/src/iommu/intel_vtd.rs's `map_domain_page` hardwired the
//!     read bit in the SLPT leaf encoding
//!     (`encode_slpt_leaf_entry(hpa.0, true, perms.write)`), so a
//!     granted write-only DMA request silently landed a read+write
//!     leaf -- authority amplification below every admit door. A VT-d
//!     SLPT leaf carries independent R/W permission bits; the entry is
//!     present while either bit is set, so a W-only leaf is
//!     architected (CAP.ZLR exists precisely to describe zero-length
//!     reads on write-only pages; `intel_encoding::cap_zlr` decodes
//!     it; SPR28-class errata concern device read behavior on those
//!     pages, never a license to widen the granted mask). The
//!     production-executed witness was a W-only request (perms=2)
//!     admitted by the SYS_DMA_MAP gate whose leaf landed 0xa003 and
//!     whose dma_read moved data. The arm now encodes `perms.read`
//!     verbatim; the product re-derives 3 states; 2 transitions; 0
//!     violations at head (leaf 0xa002, device read faults
//!     ReadDenied, zero bytes copied).
//!
//! Scope: kernel/src bytes limited to intel_vtd.rs (the proven defect
//! site) -- the dispatch grant, per the ext-smp / w25-ept-fixes /
//! w25-tmr6-fixes precedent (a defect proven with a
//! production-executed witness grants the fix). Everything else is
//! records/test-domain: this pin file, the ext-iommu-dma
//! defect_m_iommu_2 + witness re-anchors (Re-aim (w25-iommu2-fixes)
//! tags; the pin goes live), the lane doc + sidecar + gate logs,
//! lib.rs x3 admits, TRACK-U row, .gitignore negations.
//!
//! Lane doc `docs/tracku/W25_IOMMU2_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-iommu2-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-iommu2-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_iommu2_fixes.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const INTEL_ENC_RS: &str = "kernel/src/iommu/intel_encoding.rs";
    const EXT_IOMMU_RS: &str = "kernel/tests/r01a-host/src/r_ext_iommu_dma.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_IOMMU2_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-iommu2-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies, runs them on the shared BFS
    /// engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-iommu2-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .arg("--iommu")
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
    /// integration tip this lane branched off (`8f858235b`
    /// -- the rev-w25-rseq heal tip); head = this lane's
    /// last commit `LANE_HEAD`. /* heal (integrator,
    /// w25-iommu2-fixes union tip): literal window per the
    /// r_corr_w25_vfs_links pattern */
    const LANE_HEAD: &str = "98899b961e0d58c08bea64ad995fcc7dd821e233";
    fn merge_base() -> String {
        "8f858235baedacc979a2a958ef005b2b9c6a5178".to_string()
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

    /// F-IOMMU-2 FIXED: `map_domain_page` encodes the caller's read
    /// bit verbatim -- a granted W-only DMA request lands a W-only
    /// leaf, never the silent read+write widening.
    #[test]
    fn defect_f_iommu_2_w_only_mask_preserved_verbatim() {
        let flat_vtd = flat(&read_anchor(INTEL_VTD_RS));
        // The fixed call arm -- names exactly the corrected encoding.
        assert!(
            flat_vtd.contains("encode_slpt_leaf_entry(hpa.0,perms.read,perms.write);"),
            "map_domain_page lost the verbatim perms.read encoding"
        );
        assert!(
            !flat_vtd.contains("encode_slpt_leaf_entry(hpa.0,true,perms.write)"),
            "the hardwired read bit is back"
        );
        // The corrected comment carries the architected W-only
        // premise and the retracted F-20 claim.
        assert!(
            flat_vtd.contains("W-onlyleafisarchitected(CAP.ZLR"),
            "map_domain_page lost the W-only-architected comment"
        );
        assert!(
            flat_vtd.contains("premiseretracted;"),
            "map_domain_page lost the F-20 retraction record"
        );
        // The encoder itself is untouched -- honest R/W bits.
        let enc = read_anchor(INTEL_ENC_RS);
        assert!(enc.contains("pub const fn encode_slpt_leaf_entry("));
        assert!(enc.contains("SLPT_PRESENT"));
        assert!(enc.contains("cap_zlr"));
        // Behavioral: the production-executed product re-derived at
        // head reports the witness closed and zero violations.
        assert!(products().contains(
            "F-IOMMU-2 native write-only widening: 3 states; 2 transitions; 0 violations;"
        ));
        assert!(products().contains(
            "F-IOMMU-2 native write-only widening: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(products().contains("native W-only witness leaf=0xa002 DMA-read=Err("));
        assert!(products().contains("reason: ReadDenied"));
        assert!(products().contains("copied=0"));
        assert!(
            !products().contains("WITNESS F-IOMMU-2"),
            "F-IOMMU-2 still emits a witness"
        );
    }

    /// The positive products do not move -- the fix perturbs nothing
    /// outside the defect site.
    #[test]
    fn positive_products_unchanged() {
        for needle in [
            "IOMMU RID domain lifecycle: 112348 states; 112347 transitions; 0 violations;",
            "IOMMU cache scope publication: 112348 states; 112347 transitions; 0 violations;",
            "IOMMU hierarchical R/W: 37489 states; 37488 transitions; 0 violations;",
            "IOMMU fault remap copies: 14044 states; 14043 transitions; 0 violations;",
            "IOMMU context TT refusal: 5457 states; 5456 transitions; 0 violations;",
            "IOMMU boundaries reuse overflow: 79 states; 78 transitions; 0 violations;",
            "IOMMU native invalidation policy: 49 states; 48 transitions; 0 violations;",
            "SPEC I1 bypass premise: 1 states; 1 transitions; 1 violations;",
            "SPEC I3 publish premise: 1 states; 1 transitions; 1 violations;",
            "SPEC I5 omitted context: 1 states; 1 transitions; 1 violations;",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The ext-iommu-dma pin file re-anchored: defect_m_iommu_2 is
    /// live (F-IOMMU-2 fixed here) and the former shortest-witness
    /// pin now asserts the corrected product.
    #[test]
    fn ext_iommu_dma_re_anchors_f_iommu_2_live() {
        let ext = read_anchor(EXT_IOMMU_RS);
        assert!(ext.contains("Re-aim (w25-iommu2-fixes)"));
        // Live: no #[ignore] between the re-aim doc and the fn.
        let idx = ext
            .find("fn defect_m_iommu_2_write_only_never_adds_read")
            .unwrap();
        assert!(
            !ext[..idx].contains("#[ignore = \"EXPECTED-RED F-IOMMU-2"),
            "defect_m_iommu_2 still ignored"
        );
        assert!(ext[..idx].contains("F-IOMMU-2 is fixed"));
        // The corrected-state pin replaced the witness-retained pin.
        assert!(ext.contains("fn f_iommu_2_fixed_w_only_request_never_widened"));
    }

    /// The dispatch's kernel-src grant covers exactly the proven
    /// defect site: intel_vtd.rs (the `map_domain_page` leaf
    /// encoding). Nothing else under kernel/src may differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_site() {
        let mut names = diff_names(&merge_base(), &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec!["kernel/src/iommu/intel_vtd.rs".to_string(),],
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
            last_row.starts_with("| w25-iommu2-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-iommu2-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_iommu2_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_iommu2_fixes;"));
        assert!(lib.contains("\"r_w25_iommu2_fixes\""));
        assert!(lib.contains("\"| w25-iommu2-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-iommu2-fixes/**/*.log",
            "!kernel/logs/w25-iommu2-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
