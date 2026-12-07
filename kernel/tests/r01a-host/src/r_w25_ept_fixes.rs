//! W25-EPT-FIXES lane -- the kernel-src grant implementing the two
//! defects the ext-ept-correctness formal lane proved with
//! production-executed witnesses (docs/tracku/EXT_EPT_CORRECTNESS.md;
//! products docs/verification/run-ept-products.py over
//! ept-products.rs):
//!
//!   F-EPT-2 (translate_gpa aperture aliasing) -- Ept::translate_gpa
//!     now carries the same `gpa >= crate::vm::GUEST_PHYS_LIMIT`
//!     pre-index bound `translate` carries (vm.rs:88 names the 48-bit
//!     guest-physical aperture; the index derivation names only the
//!     low bits). An out-of-aperture gpa refuses instead of aliasing
//!     a low-space leaf -- the report's own minimal correction.
//!   F-EPT-1 (invalidation unwired at teardown) -- the teardown Vmx
//!     arm delegates to Ept::flush_retired_invept, which issues the
//!     retired EPTP's single-context invalidation (the new
//!     invept_single_context helper, type 1) in place on the issuing
//!     CPU when every recorded run-CPU is the issuing CPU. A mask of
//!     0 ran nowhere: Ok. A recorded remote CPU has no delivery
//!     machinery yet: the set is then undeliverable and the root
//!     stays retained fail-closed under free_gmem's quarantine --
//!     the honest residual bound, never a fabricated broadcast.
//!     Real instruction execution stays host-bound: the instruction
//!     only executes on a CPU in VMX operation, which is exactly the
//!     recorded run-CPU set; the software products execute the
//!     production bodies and record each issued invalidation.
//!
//! Scope: kernel/src bytes limited to vmx.rs + vm.rs (the two proven
//! defect sites) -- the dispatch grant. Everything else is
//! records/test-domain: this pin file, the ext-ept bound-pin
//! re-anchors (Re-aim (w25-ept-fixes) tags), the products fixture's
//! model seam (issuing-CPU stub + issued-invalidations ledger inside
//! `mod fixture`), lib.rs x3 admits, TRACK-U row, lane doc, sidecar,
//! .gitignore negations.
//!
//! Collateral expected-red (integrator-owned): r41_1's teardown
//! asymmetry check asserts the pre-fix twin-refusal literal in vm.rs
//! -- stale-lexical class, the integrator's re-aim owns it.
//!
//! Lane doc `docs/tracku/W25_EPT_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-ept-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-ept-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_ept_fixes.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const PRODUCTS_RS: &str = "docs/verification/ept-products.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_EPT_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ept-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies, runs them on the memory fixture,
    /// returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-ept-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/run-ept-products.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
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

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// `git diff --name-only <base>..<head> -- <paths>`.
    fn diff_names_at(base: &str, head: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{head}");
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

    /// F-EPT-2 FIXED: `Ept::translate_gpa` carries the same pre-index
    /// bound `translate` carries; the aperture witness now refuses
    /// instead of aliasing a low-space leaf.
    #[test]
    fn defect_f_ept_2_aperture_guarded() {
        let flat_vmx = flat(&read_anchor(VMX_RS));
        // The guard in translate_gpa's own Err(()) shape -- distinct
        // from the walkers' GuestMemoryOutOfRange shape and from
        // translate's `return None`, so this literal names exactly the
        // new site.
        assert!(
            flat_vmx.contains("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{returnErr(());}"),
            "translate_gpa lost the pre-index aperture bound"
        );
        // The sibling bounds still stand (F-VMM-1-1 must not regress).
        assert!(flat_vmx.contains(
            "ifgpa>=crate::vm::GUEST_PHYS_LIMIT{returnErr(VmxError::GuestMemoryOutOfRange);}"
        ));
        // Behavioral: the products graph re-derived at head shows the
        // refusal and zero violations.
        assert!(products().contains("translate_gpa GPA=0x1000000003000 -> None; translate -> None"));
        assert!(products().contains(
            "F-EPT-2 software aperture aggregate: 6 states; 6 transitions; 0 violations;"
        ));
    }

    /// F-EPT-1 FIXED: teardown's Vmx arm delivers the retired EPTP's
    /// single-context invalidation in place on the issuing CPU;
    /// recorded remote CPUs stay retained fail-closed.
    #[test]
    fn defect_f_ept_1_invept_wired() {
        let vm = flat(&read_anchor(VM_RS));
        assert!(
            vm.contains("GmemBackendState::Vmx{ept}=>ept.flush_retired_invept(mask),"),
            "teardown's Vmx arm lost the invept delegation"
        );
        // The SVM arm's bound is untouched by this lane.
        assert!(read_anchor(VM_RS).contains("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4"));
        let flat_vmx = flat(&read_anchor(VMX_RS));
        for needle in [
            "fnflush_retired_invept(&self,mask:u64)->Result<(),&'staticstr>{",
            "unsafefninvept_single_context(eptp:u64)->Result<(),VmxError>{",
            "\"invept{typ},[{descriptor}]\"",
            "constINVEPT_SINGLE_CONTEXT:u64=1;",
        ] {
            assert!(flat_vmx.contains(needle), "vmx.rs missing `{needle}`");
        }
        // Behavioral: masks naming only the issuing CPU flush in place;
        // remote recorded masks stay retained fail-closed -- the
        // residual bound, counted honestly at 2.
        for needle in [
            "production teardown mask=0x0 -> Ok(()); issued=0",
            "production teardown mask=0x1 -> Ok(()); issued=1",
            "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "production teardown mask=0x3 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "F-EPT-1 VMX invalidation prerequisite: 12 states; 24 transitions; 2 violations;",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
    }

    /// The fixture models the fix honestly: one issuing CPU (index 0),
    /// a recorded issue ledger, and the post-fix contract -- mask 0/1
    /// deliver in place; remote bits stay retained fail-closed. The
    /// residual bound is emitted in the product text, not hidden.
    #[test]
    fn fixture_model_seam_records_issues() {
        let fixture = read_anchor(PRODUCTS_RS);
        for needle in [
            "pub fn current_cpu_index() -> usize",
            "pub unsafe fn invept_single_context(eptp: u64)",
            "pub fn invept_take()",
            "pub fn record_outcome(line: &str)",
            "assert_eq!(issued.len(), usize::from(result.is_ok() && s.3 != 0));",
            "assert_eq!(result.is_ok(), s.3 & !1 == 0);",
            "assert_eq!(flush.violations, 2);",
            "assert_eq!(c.violations, 0);",
        ] {
            assert!(fixture.contains(needle), "fixture missing `{needle}`");
        }
        assert!(products().contains("residual bound: remote run-CPU delivery unwired"));
    }

    /// The dispatch's kernel-src grant covers exactly the two proven
    /// defect sites: vmx.rs (the aperture guard, the mask-driven
    /// flush method, the instruction helper) and vm.rs (the teardown
    /// arm + doc). Nothing else under kernel/src may differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_sites() {
        // heal (integrator): head-relative merge-base window dies
        // post-merge -- literal window over the lane's own fuse
        // (base 601faa43e -> lane head 3c6bb3418).
        let mut names = diff_names_at("601faa43e", "3c6bb3418", &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec![
                "kernel/src/arch/x86_64/vmx.rs".to_string(),
                "kernel/src/vm.rs".to_string(),
            ],
            "kernel/src scope beyond the two defect sites: {names:?}"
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
            last_row.starts_with("| w25-ept-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-ept-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_ept_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_ept_fixes;"));
        assert!(lib.contains("\"r_w25_ept_fixes\""));
        assert!(lib.contains("\"| w25-ept-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-ept-fixes/**/*.log",
            "!kernel/logs/w25-ept-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
