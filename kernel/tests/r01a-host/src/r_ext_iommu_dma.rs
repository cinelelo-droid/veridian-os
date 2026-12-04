//! EXT-IOMMU-DMA: real SLPT/cache/DMA composition; native widening retained.
//! Re-aim (w25-iommu2-fixes): F-IOMMU-2 is fixed in kernel/src (branch
//! fix/w25-iommu2-fixes) -- `map_domain_page` preserves the caller's
//! read bit, so a W-only request lands a W-only leaf and the product
//! proves the corrected state (3 states, 2 transitions, 0 violations,
//! no WITNESS edge). The expected-red corrected-state pin goes live;
//! fixed-state detail lives in r_w25_iommu2_fixes.rs.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    const BASE: &str = "eca5e30549a66fcd58a007b468536aef6990d54b";
    const SOURCE_HEAD: &str = "aad80d997015998b55c36b428a6ecfe18a11cf47";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn identity() {
        for (path, compiled) in [
            (
                "vmm_smoke/src/iommu.rs",
                include_str!("../../../../vmm_smoke/src/iommu.rs"),
            ),
            (
                "vmm_smoke/src/virtio/guestmem.rs",
                include_str!("../../../../vmm_smoke/src/virtio/guestmem.rs"),
            ),
            (
                "vmm_smoke/src/virtio/pci.rs",
                include_str!("../../../../vmm_smoke/src/virtio/pci.rs"),
            ),
            (
                "vmm_smoke/src/virtio/blk.rs",
                include_str!("../../../../vmm_smoke/src/virtio/blk.rs"),
            ),
            (
                "vmm_smoke/src/virtio/net.rs",
                include_str!("../../../../vmm_smoke/src/virtio/net.rs"),
            ),
            (
                "vmm_smoke/src/virtio/rng.rs",
                include_str!("../../../../vmm_smoke/src/virtio/rng.rs"),
            ),
            (
                "vmm_smoke/src/virtio/console.rs",
                include_str!("../../../../vmm_smoke/src/virtio/console.rs"),
            ),
            (
                "kernel/src/iommu/intel_encoding.rs",
                include_str!("../../../src/iommu/intel_encoding.rs"),
            ),
            (
                "kernel/src/iommu/intel_caps.rs",
                include_str!("../../../src/iommu/intel_caps.rs"),
            ),
            (
                "kernel/src/iommu/intel_invscope.rs",
                include_str!("../../../src/iommu/intel_invscope.rs"),
            ),
            (
                "kernel/src/iommu/intel_vtd.rs",
                include_str!("../../../src/iommu/intel_vtd.rs"),
            ),
            (
                "kernel/src/cap/space.rs",
                include_str!("../../../src/cap/space.rs"),
            ),
            (
                "kernel/src/platform/broker/authority.rs",
                include_str!("../../../src/platform/broker/authority.rs"),
            ),
        ] {
            assert_eq!(compiled, source(path), "production source identity: {path}");
        }
    }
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
        panic!("unclosed production body")
    }
    fn report() -> &'static str {
        static REPORT: OnceLock<String> = OnceLock::new();
        REPORT.get_or_init(|| {
            identity();
            let repo = root();
            let out = repo.join("target/ext-iommu-dma-products");
            let _generator_turn = crate::source_pins::generator_turn();
            let result = Command::new("python3")
                .arg(repo.join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .arg("--iommu")
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "production execution: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let compiler = fs::read_to_string(out.join("production-executed.rs")).unwrap();
            assert!(
                compiler.contains(&body(
                    &source("kernel/src/iommu/intel_vtd.rs"),
                    "fn map_domain_page("
                )),
                "native mapper body modified"
            );
            assert!(
                compiler.contains(&body(
                    &source("kernel/src/platform/broker/authority.rs"),
                    "impl DmaPermissions {"
                )),
                "native authority predicate modified"
            );
            let cap = body(
                &source("kernel/src/cap/space.rs"),
                "pub(crate) fn dma_domain_map(",
            );
            let gate = &cap[cap.find("        // Permission validity").unwrap()
                ..cap.find("        // IOVA alignment").unwrap()];
            assert!(
                compiler.contains(gate),
                "native caller permission gate modified"
            );
            for needle in [
                "vmm_smoke/src/iommu.rs",
                "vmm_smoke/src/virtio/mod.rs",
                "iommu_products.rs",
                "pm_tests/virtq_graph_products.rs",
            ] {
                assert!(compiler.contains(needle));
            }
            assert!(
                source("docs/verification/interrupt_projection.py").contains("assert body in code")
            );
            let stdout = String::from_utf8(result.stdout).unwrap();
            print!("{stdout}");
            stdout
        })
    }
    fn counts(name: &str) -> (u64, u64, u64) {
        let line = report()
            .lines()
            .find(|l| l.starts_with(&format!("{name}: ")) && l.contains(" states;"))
            .unwrap();
        let n: Vec<u64> = line
            .split_once(": ")
            .unwrap()
            .1
            .split(';')
            .take(3)
            .map(|s| s.trim().split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        (n[0], n[1], n[2])
    }
    fn green() {
        identity();
        for (name, expected) in [
            ("IOMMU RID domain lifecycle", (112348, 112347, 0)),
            ("IOMMU cache scope publication", (112348, 112347, 0)),
            ("IOMMU hierarchical R/W", (37489, 37488, 0)),
            ("IOMMU fault remap copies", (14044, 14043, 0)),
            ("IOMMU context TT refusal", (5457, 5456, 0)),
            ("IOMMU boundaries reuse overflow", (79, 78, 0)),
            ("IOMMU native invalidation policy", (49, 48, 0)),
        ] {
            assert_eq!(counts(name), expected, "re-derived product {name}");
            assert!(report().contains(&format!(
                "{name}: 0 states cannot reach a terminal via safe edges"
            )));
        }
    }
    #[test]
    fn i1_full_rid_domain_isolation() {
        green();
        assert_eq!(counts("SPEC I1 bypass premise"), (1, 1, 1));
    }
    #[test]
    fn i2_global_domain_page_publication_and_psi_retention() {
        green();
    }
    #[test]
    fn i3_hierarchical_permissions_refuse_before_copy() {
        green();
        assert_eq!(counts("SPEC I3 publish premise"), (1, 1, 1));
    }
    #[test]
    fn i4_detach_did_reuse_no_resurrection() {
        green();
    }
    #[test]
    fn i5_full_state_exact_prefix_determinism() {
        green();
        assert_eq!(counts("SPEC I5 omitted context"), (1, 1, 1));
    }
    #[test]
    fn i6_fault_remap_and_cross_page_atomic_copy() {
        green();
    }
    #[test]
    fn defect_m_iommu_1_absent_host_model_is_implemented() {
        green();
        let absent = Command::new("git")
            .args(["cat-file", "-e", &format!("{BASE}:vmm_smoke/src/iommu.rs")])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(
            !absent.status.success(),
            "baseline already contained the claimed new model"
        );
        assert!(source("vmm_smoke/src/main.rs").contains("mod iommu;"));
        assert!(source("vmm_smoke/src/iommu.rs").contains("Host control API only"));
    }
    /// Re-aim (w25-iommu2-fixes): F-IOMMU-2 is fixed -- the product
    /// now proves the requested W-only mask lands verbatim (leaf
    /// 0xa002, a device read faults ReadDenied, zero bytes copied), so
    /// the former shortest-widening witness is gone, not retained.
    #[test]
    fn f_iommu_2_fixed_w_only_request_never_widened() {
        identity();
        assert_eq!(counts("F-IOMMU-2 native write-only widening"), (3, 2, 0));
        assert!(
            !report().contains("WITNESS F-IOMMU-2"),
            "corrected state still emits a widening witness"
        );
        assert!(report().contains("native W-only witness leaf=0xa002 DMA-read=Err("));
        assert!(report().contains("reason: ReadDenied"));
        assert!(report().contains("copied=0"));
    }
    /// Re-aim (w25-iommu2-fixes): the EXPECTED-RED corrected-state pin
    /// is now live -- `map_domain_page` encodes `perms.read` in place
    /// of the hardwired bit, and the corrected product reports zero
    /// violations.
    #[test]
    fn defect_m_iommu_2_write_only_never_adds_read() {
        identity();
        assert_eq!(counts("F-IOMMU-2 native write-only widening").2, 0);
    }
    #[test]
    fn production_body_identity_and_shared_engine() {
        green();
        assert!(source("kernel/tests/r01a-host/src/iommu_products.rs")
            .contains("products::{Trace, prefixes}"));
    }
    #[test]
    fn part_a_context_fault_capacity_and_overlap_contracts() {
        green();
    }
    #[test]
    fn honest_feature_absence_and_emit_after_check() {
        green();
        for name in ["blk", "net", "rng", "console"] {
            assert!(report().contains(&format!(
                "PRODUCTION CHECK {name} ACCESS_PLATFORM offered=0"
            )));
        }
        assert!(report().ends_with(
            "EMIT-AFTER-CHECK: IOMMU production products completed; guest marks not-run\n"
        ));
    }
    #[test]
    fn literal_scope_and_ascii() {
        let r = Command::new("git")
            .args([
                "diff",
                "--name-only",
                BASE,
                SOURCE_HEAD,
                "--",
                "kernel/src",
                "shared",
                "libveridian",
                "init/src",
            ])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(r.status.success() && r.stdout.is_empty());
        for path in [
            "vmm_smoke/src/iommu.rs",
            "kernel/tests/r01a-host/src/iommu_products.rs",
            "kernel/tests/r01a-host/src/r_ext_iommu_dma.rs",
        ] {
            assert!(source(path).is_ascii());
        }
    }
    #[test]
    fn bookkeeping_successor_prefix_and_carrier_bound() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_iommu_dma\","));
        assert!(lib.contains("\"| ext-iommu-dma |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        assert!(last == "pub mod r_ext_iommu_dma;" || crate::successor_admits(last));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        assert!(last.starts_with("| ext-iommu-dma |") || crate::successor_admits(last));
        for n in [
            "!kernel/logs/ext-iommu-dma/**/*.log",
            "!kernel/logs/ext-iommu-dma/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(n));
        }
        let sidecar = source("kernel/logs/ext-iommu-dma/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
        assert!(source("docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md").contains("F-IOMMU-2"));
    }
}
