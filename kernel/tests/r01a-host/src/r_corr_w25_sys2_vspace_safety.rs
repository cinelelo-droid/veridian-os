//! Corrective lane for F-SYS2-3, F-SYS2-4 and F-SYS2-6.
//! Runtime tests compile the actual creation, journal, mapping and
//! anonymous-map refusal bodies with host allocation/CR3/TLB adapters.
//! This proves finite fault handling, not execution on remote CPUs.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;
    use std::sync::OnceLock;

    const VMM: &str = "kernel/src/mm/vmm.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const FIXTURE: &str = "kernel/tests/r01a-host/fixtures/sys2-vspace-safety.rs.in";

    // Item bodies in this file end at their opening indentation. This
    // preserves production expressions and control flow byte-for-byte.
    fn item<'a>(src: &'a str, signature: &str) -> &'a str {
        let start = src
            .find(signature)
            .unwrap_or_else(|| panic!("missing {signature}"));
        let indent = signature.chars().take_while(|c| *c == ' ').count();
        let end_marker = format!("\n{}}}", " ".repeat(indent));
        let end = src[start..].find(&end_marker).expect("item closing brace");
        &src[start..start + end + end_marker.len()]
    }

    fn injected_run() -> &'static str {
        static RUN: OnceLock<String> = OnceLock::new();
        RUN.get_or_init(|| {
            let vmm = read_anchor(VMM);
            let sys = read_anchor(SYSCALL);
            let mut source = read_anchor(FIXTURE);
            let flags_start = vmm.find("#[derive(Clone, Copy, PartialEq, Eq)]\npub struct PageFlags").unwrap();
            let flags_end = vmm.find("impl core::fmt::Debug for PageFlags").unwrap()
                + item(&vmm, "impl core::fmt::Debug for PageFlags").len();
            let journal_start = vmm.find("#[derive(Clone, Copy)]\nstruct TableCreate").unwrap();
            let journal_end = vmm[journal_start..].find("/// F-VMM-4:").unwrap() + journal_start;
            let error_start = vmm.find("#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum MapError").unwrap();
            let error_end = vmm[error_start..].find("/// F-MEM-1-1:").unwrap() + error_start;
            let anon_start = sys.find("                    if let Err(error) = vmm.map_page(VirtAddr::new(v), phys, pte_flags)").unwrap();
            let anon_end = sys[anon_start..].find("                    mapped += 1;").unwrap() + anon_start;
            let methods = [
                "    pub fn new_for_process(",
                "    pub fn with_color(",
                "    unsafe fn table_at(",
                "    fn map_page_install<",
                "    pub fn map_page_no_flush(",
                "    pub fn map_page(",
                "    fn rollback_install<",
                "    fn restore_install<",
                "    fn reclaim_install_tables<",
                "    fn alloc_table_journaled<",
                "    fn alloc_zeroed_table(",
            ].into_iter().map(|sig| item(&vmm, sig)).collect::<Vec<_>>().join("\n");
            for (placeholder, body) in [
                ("@@FLAGS@@", vmm[flags_start..flags_end].to_string()),
                ("@@TABLE@@", format!("#[repr(C, align(4096))]\n{}", item(&vmm, "pub struct PageTable {"))),
                ("@@TABLE_IMPL@@", item(&vmm, "impl PageTable {").to_string()),
                // Capacity and push-before-publish semantics are retained;
                // only the bounded container's allocation backing is std.
                ("@@JOURNAL@@", vmm[journal_start..journal_end].replace("heapless::Vec", "BoundedVec")),
                ("@@MAP_ERROR@@", vmm[error_start..error_end].to_string()),
                ("@@MANAGER@@", item(&vmm, "pub struct PageTableManager {").to_string()),
                ("@@METHODS@@", methods),
                ("@@RECORD@@", item(&vmm, "pub struct VSpaceRecord {").to_string()),
                ("@@HANDLE@@", format!("#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n{}", item(&vmm, "pub struct VSpaceHandle {"))),
                ("@@GENERATION@@", item(&vmm, "fn next_vspace_generation(").to_string()),
                ("@@CREATE@@", item(&vmm, "pub fn create_new_vspace(").to_string()),
                ("@@CREATE_REGISTERED@@", item(&vmm, "pub fn create_registered_vspace(").to_string()),
                ("@@CREATE_PRIVATE@@", item(&vmm, "fn create_new_vspace_unpublished(").to_string()),
                ("@@ANON_FAILURE@@", sys[anon_start..anon_end].to_string()),
            ] {
                assert_eq!(source.matches(placeholder).count(), 1, "fixture seat {placeholder}");
                source = source.replace(placeholder, &body);
            }
            assert!(!source.contains("@@"), "unfilled fixture placeholder");
            let dir = repo_root().join("target/sys2-vspace-safety-host");
            std::fs::create_dir_all(&dir).unwrap();
            let src = dir.join("injected.rs");
            let bin = dir.join("injected-tests");
            std::fs::write(&src, source).unwrap();
            let build = Command::new("rustc")
                .args(["--edition=2024", "--test", "-O"])
                .arg(&src).arg("-o").arg(&bin)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output().unwrap();
            assert!(build.status.success(), "host splice failed: {}", String::from_utf8_lossy(&build.stderr));
            let run = Command::new(&bin).args(["--test-threads=1", "--nocapture"]).output().unwrap();
            let output = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
            assert!(run.status.success(), "injected production drive failed:\n{output}");
            std::fs::write(dir.join("result.log"), &output).unwrap();
            output
        })
    }

    #[test]
    fn creation_faults_registry_saturation_and_concurrent_admission() {
        let run = injected_run();
        for test in [
            "registry_full_performs_no_allocation",
            "every_creation_allocation_failure_conserves_frames",
            "successful_creation_preserves_kernel_and_telemetry_permissions",
            "concurrent_creators_compete_for_one_slot_without_leaks",
            "creation_without_telemetry_needs_only_pml4",
        ] {
            assert!(
                run.contains(&format!("::{test} ... ok")),
                "scenario {test} did not pass"
            );
        }
    }

    #[test]
    fn anonymous_map_reclaim_is_acknowledgment_bound() {
        let run = injected_run();
        for test in [
            "anonymous_install_oom_reclaims_data_and_partial_tables",
            "successful_map_keeps_data_and_tables",
            "partial_table_oom_with_unproven_invalidation_retains_allocations",
            "acknowledged_rollback_precedes_table_and_data_reclaim",
            "unproven_rollback_retains_data_and_detached_tables",
            "failed_overwrite_restores_original_leaf_without_freeing_either_data_frame",
        ] {
            assert!(
                run.contains(&format!("::{test} ... ok")),
                "scenario {test} did not pass"
            );
        }
    }

    #[test]
    fn create_dispatch_uses_atomic_registry_admission() {
        let syscall = read_anchor(SYSCALL);
        let start = syscall.find("        SYS_VSPACE_CREATE => {").unwrap();
        let end = syscall[start..]
            .find("        SYS_VSPACE_MAP_FRAME => {")
            .unwrap()
            + start;
        let arm = &syscall[start..end];
        assert!(arm.contains("create_registered_vspace(color, caller_root)"));
        assert!(!arm.contains("register_created_vspace("));
        assert!(arm.contains("Ok(handle) => handle.root.as_u64()"));
        assert!(arm.contains("u64::MAX"));
    }

    #[test]
    fn corrective_records_preserve_open_successor_work() {
        let doc = read_anchor("docs/tracku/W25_SYS2_VSPACE_SAFETY.md");
        for id in [
            "F-SYS2-3", "F-SYS2-4", "F-SYS2-6", "F-SYS2-1", "F-SYS2-2", "F-SYS2-5",
        ] {
            assert!(doc.contains(id), "missing disposition {id}");
        }
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|l| l.starts_with("| w25-sys2-vspace-safety |"))
                .count(),
            1
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/w25-sys2-vspace-safety.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "missing sidecar {field}");
        }
    }
}
