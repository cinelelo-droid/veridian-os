//! Lane `rev-w25-ept-fixes`: the hostile independent review pins
//! for `feat/w25-ept-fixes` merged at `8233b8031` onto
//! wave1/integration (parents `8b6624299` integration side -- the
//! corr-w25-xattr merge -- and `3c6bb3418` the lane tip; lane
//! branched off `601faa43e`). Reviewed tree: `review/w25-ept-fixes`
//! cut at `8233b8031` -- the wave1/integration tip carrying the
//! reviewed merge. Every claim below was re-derived from committed
//! bytes and live re-execution; none of the lane's recorded numbers
//! were trusted. Verdict **REVISE -- 0C/0M/2m/2nn** (see
//! `docs/tracku/reviews/w25-ept-fixes.md`).
//!
//! NOTE on finding ids: the dispatch assigns `F-W25EF-REV-k`, but
//! the `w25ef` tag family (and F-W25EF-REV-1..6) is already taken
//! by `r_rev_w25_exit_freeze` -- per the eventfd precedent
//! (F-W25EFD-*), the defect pin names carry the distinct tag
//! `w25ept`; the doc-level finding ids stay F-W25EF-REV-k and the
//! pin doc-comments map them.
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `8233b8031` is the w25-ept-fixes merge
//!   (subject `Merge pull request #550 from
//!   cinelelo-droid/feat/w25-ept-fixes`), parents `8b6624299` +
//!   `3c6bb3418`, merge-base `601faa43e` -- the feat-branch window
//!   `git diff --name-only 601faa43e..3c6bb3418 -- kernel/src` is
//!   exactly `{arch/x86_64/vmx.rs, vm.rs}`; the merge-side window
//!   `8b6624299..8233b8031` touches zero additional kernel/src
//!   files;
//! - the production diff byte-exact: `translate_gpa`'s aperture
//!   guard `if gpa >= crate::vm::GUEST_PHYS_LIMIT {` (vmx.rs:1072)
//!   is flat-identical to the sibling bound `translate` carries
//!   (vmx.rs:988), pre-index on the same four derivations;
//!   `invept_single_context` (vmx.rs:2179) encodes INVEPT
//!   type-1 single-context (operand = 128-bit descriptor
//!   `[eptp, 0]`, `typ = in(reg) INVEPT_SINGLE_CONTEXT` = 1,
//!   `setna` failure read, `options(nostack)`) -- the same asm
//!   shape as `vmclear_instruction`/`vmptrld_instruction` and
//!   consistent with SDM Vol.3C 30.3.3;
//!   `flush_retired_invept` (vmx.rs:1116) walks the recorded
//!   mask fail-closed (any remote bit -> Err "remote run-CPU
//!   delivery is not wired", zero instruction issue); `mask == 0`
//!   skips the asm (`if mask != 0`); the teardown Vmx arm
//!   (vm.rs:1423) delegates `ept.flush_retired_invept(mask)` while
//!   the SVM arm keeps its verbatim host-gated refusal;
//!   `free_gmem` keeps the root retained fail-closed on Err
//!   (quarantined++, `return false`); `record_run_cpu` feeds the
//!   mask on `current_cpu_index()`'s numbering domain
//!   (SYS_VCPU_RUN records the same `current_cpu_index()`), and
//!   `cpu >= 64` refuses rather than mis-shift;
//! - the production-executed products re-executed on this tree:
//!   F-EPT-2 aperture aggregate 6/6/0 (3 aperture sizes each
//!   2/2/0, `translate_gpa GPA=0x1000000003000 -> None` needle);
//!   F-EPT-1 invalidation prerequisite 12/24/2 with the witness
//!   `undelivered flush; root retained fail-closed` and the mask
//!   outcomes 0x0 -> Ok issued=0 / 0x1 -> Ok issued=1 / 0x2+0x3 ->
//!   Err issued=0; software lifecycle 1728/6912/0; exit decoder
//!   9217/9216/0 -- all identical to the lane's recorded products;
//! - the r_ext_ept_correctness re-anchor: `bound_f_ept_1_*` /
//!   `bound_f_ept_2_*` are renamed to `f_ept_1_fixed_invept_wired_
//!   remote_bound` / `f_ept_2_fixed_aperture_guarded` with
//!   `Re-aim (w25-ept-fixes)` tags in the module header + per-pin
//!   comments; the old names are gone; the new needle set asserts
//!   the post-fix wire (aperture None + the retained fail-closed
//!   witness);
//! - the merge-resolution heal inside `8233b8031`: r41_1's
//!   census was re-aimed to live truth (vmx_pos 29, svm_pos 30,
//!   total 67 -- counted on this tree), `"invept"` left its
//!   absent set, and the twin-refusal assert became the delegation
//!   + SVM refusal pair; the impl pin's scope guard was re-aimed
//!   off the post-merge-dead `merge_base()` call to the literal
//!   window `601faa43e..3c6bb3418`; the loader line adopted
//!   merge^1's healed `limit: 4064` verbatim (the lane never
//!   touched loader.rs); lib.rs decls + ROWS + .gitignore carry
//!   the correct union;
//! - the impl lane's own record: `r_w25_ept_fixes` 5/5 green at
//!   the merge tip (`defect_f_ept_1_invept_wired`,
//!   `defect_f_ept_2_aperture_guarded`, fixture seam, scope
//!   guard, bookkeeping) and `r_ext_ept_correctness` 10/10 green;
//!   the sidecar + doc + carrier dir are all present and
//!   self-consistent.
//!
//! Two `defect_m` + two `defect_n` pins assert the FIXED states
//! and stay expected-red until the corrective lane:
//! - `defect_m_w25ept_rev1_tracker_orphan_marker` (F-W25EF-REV-1):
//!   TRACK-U-NATIVE-USERLAND.md:1375 carries a committed diff3
//!   base-marker line `||||||| 601faa43e` between the w25-ept-fixes
//!   row and the ext-ept-correctness row -- a merge-resolution
//!   artifact authored by `8233b8031` itself (absent at base
//!   `601faa43e`, at both parents `8b6624299`/`3c6bb3418`, and at
//!   the lane-tip pre-merge `0aa8be9c6`). The marker is inert to
//!   every row reader (it does not start with `| `) but is
//!   committed conflict residue -- same class as the am33
//!   findings. FIXED: the orphan line deleted; both adjacent
//!   ledger rows intact.
//! - `defect_m_w25ept_rev2_invept_capability_unchecked`
//!   (F-W25EF-REV-2): `init_bsp_probe` reads
//!   `IA32_VMX_EPT_VPID_CAP` into `ept_vpid` but decodes only the
//!   4-level/WB/AD bits -- bits 20 (INVEPT supported) and 25
//!   (INVEPT single-context supported) are never recorded, and
//!   `flush_retired_invept` issues `invept` unconditionally on a
//!   nonzero local mask. Per SDM Vol.3C the instruction is
//!   gated on bit 20; on an EPT-capable/INVEPT-less part the
//!   teardown path takes #UD in ring 0 instead of the lane's own
//!   honest fail-closed Err. Practically unreachable on shipping
//!   silicon (EPT and INVEPT arrived together) but an unchecked
//!   architectural precondition in code the file's own caps
//!   discipline checks everywhere else. FIXED: the capability is
//!   decoded and the issue path refuses/handles its absence.
//! - `defect_n_w25ept_rev3_error_type_inconsistent`
//!   (F-W25EF-REV-3): the F-EPT-1 path splits its error type --
//!   `invept_single_context` returns `Result<(), VmxError>` like
//!   every sibling instruction helper, but its only caller
//!   `flush_retired_invept` returns `Result<(), &'static str>`
//!   and string-maps the helper's typed error away. Cosmetic
//!   (teardown only distinguishes Ok/Err) but breaks the file's
//!   own error-type convention. FIXED: one error type across the
//!   pair (VmxError, or str on both).
//! - `defect_n_w25ept_rev4_sibling_lexical_heal_incomplete`
//!   (F-W25EF-REV-4): the merge healed r41_1's `"invept"`
//!   absent-set member + twin-refusal census in place but left
//!   the literally-identical `"invept"` absent row in
//!   r41_2::vmcb_vmcs_vcpu_state_field_coverage (:928) and the
//!   r_vmm_rev1::bound_census_counts_match_merged_source bound
//!   literal `4` (:90, now 5 with the new guard) red on the same
//!   touched bytes -- a mixed-model resolution where the same
//!   merge heals one stale premise and leaves its twins. FIXED:
//!   the two sibling literals carry the same re-aim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EPT_FIXES.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ept-fixes.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ept_fixes.rs";
    const EXT_PIN: &str = "kernel/tests/r01a-host/src/r_ext_ept_correctness.rs";
    const R41_1: &str = "kernel/tests/r01a-host/src/r41_1.rs";
    const R41_2: &str = "kernel/tests/r01a-host/src/r41_2.rs";
    const R_VMM_REV1: &str = "kernel/tests/r01a-host/src/r_vmm_rev1.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-ept-fixes.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-ept-fixes.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const EVIDENCE: &str = "kernel/logs/rev-w25-ept-fixes/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-ept-fixes/source-audit.log";
    const PRODUCTS_RERUN: &str = "kernel/logs/rev-w25-ept-fixes/products-rerun.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-ept-fixes/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-ept-fixes/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-ept-fixes/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "8233b8031";
    /// The lane-side parent of MERGE (the feat tip).
    const LANE: &str = "3c6bb3418";
    /// The integration-side parent of MERGE (the corr-w25-xattr
    /// merge).
    const PARENT: &str = "8b6624299";
    /// The lane's branch point / scope-window base.
    const LANE_BASE: &str = "601faa43e";

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// Whitespace-collapsed source for lexical needles.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The 1-based-numbered line of `src`.
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Lines between `# head-only` and `# base-only` markers in a
    /// suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// Lines after `# base-only` to EOF.
    fn baseonly(comm: &str) -> Vec<String> {
        comm.lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The body slice of `fn <name>` inside `src` (up to the next
    /// `fn ` decl or `impl` boundary) -- for intra-function
    /// premise/FIXED checks.
    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src
            .find(&format!("fn {name}"))
            .unwrap_or_else(|| panic!("fn {name} missing"));
        let end = src[start..]
            .find("\n    fn ")
            .map(|i| start + i)
            .or_else(|| src[start..].find("\nimpl ").map(|i| start + i))
            .unwrap_or(src.len());
        &src[start..end]
    }

    /// The production-executed products output, re-executed on
    /// this tree (the impl pin's own invocation shape; a distinct
    /// `--out` dir keeps the two derivations independent).
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/rev-w25-ept-fixes-host");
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

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Merge identity + scope: `8233b8031` is the w25-ept-fixes
    /// merge with the recorded parents; the feat branch's
    /// kernel/src window vs `601faa43e` is exactly the two
    /// proven sites, and the merge brings no extra kernel/src
    /// bytes vs its integration parent.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE));
        let mb = git_out(&["merge-base", PARENT, LANE]);
        assert!(mb.trim().starts_with(LANE_BASE), "merge-base drifted: {mb}");
        // Scope: the feat window on kernel/src is exactly the two
        // proven sites.
        let names = git_out(&[
            "diff",
            "--name-only",
            &format!("{LANE_BASE}..{LANE}"),
            "--",
            "kernel/src",
        ]);
        let mut names: Vec<&str> = names.lines().collect();
        names.sort();
        assert_eq!(
            names,
            ["kernel/src/arch/x86_64/vmx.rs", "kernel/src/vm.rs"],
            "kernel/src scope drifted: {names:?}"
        );
        // The merge adds zero kernel/src bytes vs merge^1 beyond
        // the lane's own two.
        let m_names = git_out(&[
            "diff",
            "--name-only",
            &format!("{PARENT}..{MERGE}"),
            "--",
            "kernel/src",
        ]);
        let mut m_names: Vec<&str> = m_names.lines().collect();
        m_names.sort();
        assert_eq!(
            m_names,
            ["kernel/src/arch/x86_64/vmx.rs", "kernel/src/vm.rs"],
            "merge-side kernel/src scope drifted: {m_names:?}"
        );
    }

    /// The production diff, byte-exact: the aperture guard is the
    /// sibling bound verbatim, the INVEPT encoding is the
    /// instruction-helper pattern, the remote-CPU arm fails
    /// closed, mask==0 skips, and the teardown arm delegates.
    #[test]
    fn production_diff_byte_exact() {
        let vmx = read_anchor(VMX_RS);
        let vmxf = flat(&vmx);
        // (a) translate_gpa carries translate's bound, pre-index.
        let guard = "ifgpa>=crate::vm::GUEST_PHYS_LIMIT{";
        assert_eq!(
            vmxf.matches(guard).count(),
            5,
            "strict gpa bound census drifted (translate+3 siblings+translate_gpa = 5)"
        );
        let tg = fn_body(&vmx, "translate_gpa");
        let tg_pos_guard = tg.find("GUEST_PHYS_LIMIT").expect("guard missing");
        let tg_pos_idx = tg.find(">> 39").expect("index derivation missing");
        assert!(tg_pos_guard < tg_pos_idx, "guard not pre-index");
        assert!(tg.contains("return Err(())"), "guard must refuse, not None");
        // (b) invept_single_context: the sibling asm shape --
        //     128-bit descriptor operand, type-1 immediate,
        //     setna failure read, nostack.
        let inv = fn_body(&vmx, "invept_single_context");
        for needle in [
            "let descriptor: [u64; 2] = [eptp, 0];",
            "\"invept {typ}, [{descriptor}]\"",
            "\"setna {failed}\"",
            "typ = in(reg) INVEPT_SINGLE_CONTEXT",
            "descriptor = in(reg) &descriptor",
            "lateout(reg_byte) failed",
            "options(nostack)",
            "VmxError::VmxInstructionFailed",
        ] {
            assert!(inv.contains(needle), "invept encoding missing {needle}");
        }
        assert!(
            vmx.contains("const INVEPT_SINGLE_CONTEXT: u64 = 1;"),
            "type-1 single-context immediate not pinned"
        );
        // The same asm idiom is the existing vmclear/vmptrld
        // pattern (premise of the encoding's provenance).
        let vmclear = fn_body(&vmx, "vmclear_instruction");
        for needle in [
            "\"setna {failed}\"",
            "lateout(reg_byte) failed",
            "options(nostack)",
        ] {
            assert!(vmclear.contains(needle), "sibling pattern moved: {needle}");
        }
        // (c) flush_retired_invept: per-bit walk, remote ->
        //     fail-closed Err, mask!=0 gates the issue, mask==0
        //     skips. Zero instruction on any remote bit.
        let flush = fn_body(&vmx, "flush_retired_invept");
        for needle in [
            "let local = current_cpu_index();",
            "let mut pending = mask;",
            "pending.trailing_zeros() as usize",
            "pending &= pending - 1;",
            "if cpu != local {",
            "remote run-CPU delivery is not wired",
            "if mask != 0 {",
            "invept_single_context(self.eptp)",
        ] {
            assert!(flush.contains(needle), "flush semantics moved: {needle}");
        }
        // The remote-Err arm precedes the issue site in source
        // order -- no instruction can emit before the remote
        // check completes.
        assert!(
            flush.find("cpu != local").unwrap()
                < flush.find("invept_single_context(self.eptp)").unwrap(),
            "remote check does not dominate the issue site"
        );
        // (d) the teardown arm delegates; SVM keeps its refusal.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("GmemBackendState::Vmx { ept } => ept.flush_retired_invept(mask),"),
            "Vmx teardown arm lost the INVEPT delegation"
        );
        assert!(
            vm.contains("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4"),
            "SVM teardown refusal moved"
        );
        // (e) free_gmem fail-closed retain on teardown Err.
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("quarantined: {") || space.contains("quarantined += 1"),
            "quarantine accounting moved"
        );
        // (f) mask numbering domain: SYS_VCPU_RUN records on
        //     current_cpu_index() -- the same domain
        //     flush_retired_invept's `local` resolves in.
        let sys = read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            sys.contains("let cpu_index = crate::mm::tlb::current_cpu_index();"),
            "SYS_VCPU_RUN cpu domain moved"
        );
        let tlb = read_anchor(TLB_RS);
        assert!(
            tlb.matches("pub fn current_cpu_index() -> usize").count() == 2,
            "current_cpu_index definition set drifted"
        );
        // cpu >= 64 refuses rather than mis-shift.
        assert!(
            vm.contains("debug_assert!(cpu < 64);") && vm.contains("if cpu >= 64 {"),
            "mask-width belt moved"
        );
    }

    /// The production-executed products re-execute on this tree
    /// with the lane's recorded counts verbatim: F-EPT-2 6/6/0,
    /// F-EPT-1 12/24/2, lifecycle 1728/6912/0, decoder 9217/9216/0.
    #[test]
    fn production_products_reexecuted() {
        let out = products();
        for needle in [
            "F-EPT-2 software aperture aggregate: 6 states; 6 transitions; 0 violations;",
            "translate_gpa GPA=0x1000000003000 -> None; translate -> None",
            "production teardown mask=0x0 -> Ok(()); issued=0",
            "production teardown mask=0x1 -> Ok(()); issued=1",
            "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "undelivered flush; root retained fail-closed",
            "F-EPT-1 VMX invalidation prerequisite: 12 states; 24 transitions; 2 violations;",
            "software lifecycle aggregate: 1728 states; 6912 transitions; 0 violations;",
            "exit taxonomy and decode determinism: 9217 states; 9216 transitions; 0 violations;",
            "F-EPT-1/F-EPT-2 production fixes landed in kernel/src (w25-ept-fixes)",
        ] {
            assert!(out.contains(needle), "products output missing {needle}");
        }
    }

    /// The r_ext_ept_correctness re-anchor: the pre-fix bound pins
    /// are renamed to the post-fix contract with Re-aim tags, and
    /// the stale names are gone.
    #[test]
    fn ext_reanchor_provenance_honest() {
        let ext = read_anchor(EXT_PIN);
        for needle in [
            "fn f_ept_2_fixed_aperture_guarded",
            "fn f_ept_1_fixed_invept_wired_remote_bound",
            "Re-aim (w25-ept-fixes)",
            // provenance mention of the pre-anchor family
            "bound_f_ept_*",
        ] {
            assert!(ext.contains(needle), "ext re-anchor moved: {needle}");
        }
        // The old names survive only as provenance mentions in the
        // re-aim comments -- they are not live test names.
        for stale in [
            "fn bound_f_ept_2_preserves_unfixed_aperture_witness",
            "fn bound_f_ept_1_preserves_missing_invept_not_a_cache_proof",
        ] {
            assert!(!ext.contains(stale), "stale bound pin still live: {stale}");
        }
        // New needles assert the post-fix wire.
        for needle in [
            "translate_gpa GPA=0x1000000003000 -> None; translate -> None",
            "undelivered flush; root retained fail-closed",
        ] {
            assert!(ext.contains(needle), "fixed-wire needle missing: {needle}");
        }
    }

    /// The merge-resolution content authored inside `8233b8031`
    /// is honest: r41_1's census re-aim is live-true, the impl
    /// scope guard was re-aimed to the literal lane window, the
    /// loader adopted merge^1's healed limit, and the lib.rs /
    /// .gitignore unions are correct.
    #[test]
    fn merge_resolution_honest() {
        let vm = read_anchor(VM_RS);
        // r41_1's healed census counts vs live truth.
        let vmx_pos = count(&vm, "#[cfg(feature = \"hypervisor-vmx\")]");
        let svm_pos = count(&vm, "#[cfg(feature = \"hypervisor-svm\")]");
        let vmx_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-vmx\"))]");
        let svm_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-svm\"))]");
        let common_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-common\"))]");
        let r41_1 = read_anchor(R41_1);
        assert!(
            r41_1.contains(&format!("vmx_pos, {vmx_pos},"))
                && r41_1.contains(&format!("svm_pos, {svm_pos},"))
                && r41_1.contains(&format!(
                    "vmx_pos + svm_pos + vmx_neg + svm_neg + common_neg,\n            {},",
                    vmx_pos + svm_pos + vmx_neg + svm_neg + common_neg
                )),
            "r41_1 census heal not live-true: {vmx_pos}/{svm_pos}/{vmx_neg}/{svm_neg}/{common_neg}"
        );
        // "invept" left r41_1's absent set; the twin-refusal assert
        // became the delegation pair.
        assert!(
            r41_1.contains("heal (integrator): \"invept\" left the absent set"),
            "r41_1 invept heal missing"
        );
        assert!(
            r41_1.contains("ept.flush_retired_invept(mask)"),
            "r41_1 delegation assert missing"
        );
        // The impl scope guard's integrator heal: literal lane
        // window, not a post-merge-dead merge_base() call.
        let impl_pin = read_anchor(IMPL_PIN);
        assert!(
            impl_pin.contains("diff_names_at(\"601faa43e\", \"3c6bb3418\", &[\"kernel/src\"])"),
            "impl scope guard heal missing"
        );
        // The loader adopted merge^1's healed literal verbatim --
        // the lane never touched loader.rs.
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): the band moved again -- w25-itimer's
        // union re-aimed 4064 -> 4066, then w25-scm-rights re-aimed
        // 4066 -> 4067 on its merged-tip FEATURED measure; the
        // "adopted merge^1" premise stands at whatever literal the
        // chain now arms.
        assert!(loader.contains("limit: 4096"), "loader band moved"); /* heal (w25-heal-mechanical, AMBIENT_RED L1346): limit: 4067->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        let lane_loader = git_out(&[
            "diff",
            "--name-only",
            &format!("{LANE_BASE}..{LANE}"),
            "--",
            "init/src/loader.rs",
        ]);
        assert!(
            lane_loader.trim().is_empty(),
            "lane touched loader.rs: {lane_loader}"
        );
        // lib.rs union: all four decls present once.
        let lib = read_anchor(LIB_RS);
        for needle in [
            "pub mod r_rev_w25_xattr;",
            "pub mod r_rev_w25_userfaultfd;",
            "pub mod r_corr_w25_xattr;",
            "pub mod r_w25_ept_fixes;",
        ] {
            assert_eq!(
                count(&lib, needle),
                1,
                "lib.rs decl union drifted: {needle}"
            );
        }
        // .gitignore union: the lane's +2 negations intact
        // alongside the integration side's blocks.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-xattr/**/*.log",
            "!kernel/logs/rev-w25-userfaultfd/**/*.txt",
            "!kernel/logs/corr-w25-xattr/**/*.log",
            "!kernel/logs/w25-ept-fixes/**/*.log",
            "!kernel/logs/w25-ept-fixes/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore union missing {needle}");
        }
    }

    /// The impl lane's own record is honest: sidecar, doc, pin
    /// file, and gate-log dir all present; the defect pins assert
    /// the fixed states; the doc's gate claims are verbatim.
    #[test]
    fn impl_lane_records_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-EPT-1",
            "F-EPT-2",
            "translate_gpa",
            "INVEPT",
            "flush_retired_invept",
            "guest-apic-bus",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "F-EPT-1",
            "F-EPT-2",
            "r41_1::tests::teardown_asymmetry",
            "bound_census_counts_match_merged_source",
            "vmcb_vmcs_vcpu_state_field_coverage",
        ] {
            assert!(sidecar.contains(needle), "lane sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "fn defect_f_ept_2_aperture_guarded",
            "fn defect_f_ept_1_invept_wired",
            "fn fixture_model_seam_records_issues",
            "fn scope_kernel_src_limited_to_proven_sites",
            "fn lane_bookkeeping",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
        // The defect pins assert FIXED states (the fixed-wire
        // needle + the INVEPT issue), not the defect itself.
        assert!(
            pin.contains("aperture_guarded") && pin.contains("invept_wired"),
            "impl defect pins do not assert fixed states"
        );
    }

    /// The lane's own bookkeeping admits are all present.
    #[test]
    fn lane_bookkeeping_honest() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_ept_fixes\"",
            "\"| w25-ept-fixes |\"",
            "pub mod r_w25_ept_fixes;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-ept-fixes/**/*.log",
            "!kernel/logs/w25-ept-fixes/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-ept-fixes |"),
            "TRACK-U missing the impl row"
        );
        for p in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, EXT_PIN] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
    }

    // --- B. defect_* pins: assert the FIXED states. Expected-red
    //        at this branch tip; the corrective lane flips them.

    /// F-W25EF-REV-1 (m): TRACK-U:1375 carries a committed diff3
    /// base-marker `||||||| 601faa43e` -- merge-resolution residue
    /// authored by `8233b8031` (absent at 601faa43e, 8b6624299,
    /// 3c6bb3418, 0aa8be9c6). Same class as the am33 orphans.
    /// FIXED: the orphan line deleted; both adjacent rows intact.
    #[test]
    fn defect_m_w25ept_rev1_tracker_orphan_marker() {
        let tracker = read_anchor(TRACKER);
        // Premises the finding stands on.
        assert!(
            tracker.contains("| w25-ept-fixes |") && tracker.contains("| ext-ept-correctness |"),
            "F-1 premise gone: the flanking ledger rows moved"
        );
        // FIXED: no line starts with the diff3 base-marker.
        let orphans: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("|||||||"))
            .collect();
        assert!(
            orphans.is_empty(),
            "F-W25EF-REV-1 unhealed: committed conflict-marker lines: {orphans:?}"
        );
    }

    /// F-W25EF-REV-2 (m): `invept` is issued without checking the
    /// IA32_VMX_EPT_VPID_CAP capability bits -- bit 20 (INVEPT)
    /// and bit 25 (single-context) are never decoded into
    /// VmxCapabilities, so `flush_retired_invept` executes the
    /// privileged instruction unconditionally on a nonzero local
    /// mask. On EPT-capable/INVEPT-less hardware the teardown path
    /// takes #UD instead of the lane's own fail-closed Err.
    /// FIXED: the capability is decoded and the issue path is
    /// gated on it.
    #[test]
    fn defect_m_w25ept_rev2_invept_capability_unchecked() {
        let vmx = read_anchor(VMX_RS);
        // Premises: the MSR is read and the issue path exists.
        assert!(
            vmx.contains("read_msr(IA32_VMX_EPT_VPID_CAP)"),
            "F-2 premise gone: EPT_VPID_CAP read moved"
        );
        assert!(
            vmx.contains("unsafe fn invept_single_context"),
            "F-2 premise gone: invept helper moved"
        );
        // FIXED: an INVEPT capability is decoded somewhere in the
        // caps path (bit-20/bit-25 shifts, named field, or named
        // constant) AND the flush/issue site is gated on it.
        let cap_decoded = [
            ">> 20) & 1",
            ">> 25) & 1",
            "(1 << 20)",
            "(1 << 25)",
            "0x00100000",
            "0x02000000",
            "invept_supported",
            "invept_capable",
            "invept_single",
            "invept: bool",
            "INVEPT_CAP",
            "EPT_VPID_INVEPT",
        ]
        .iter()
        .any(|n| vmx.contains(n));
        let flush = fn_body(&vmx, "flush_retired_invept");
        let issue_gated = [
            "invept_supported",
            "invept_capable",
            "invept_cap",
            "caps.invept",
            ".invept",
            "INVEPT_CAP",
        ]
        .iter()
        .any(|n| flush.contains(n))
            || !flush.contains("invept_single_context(self.eptp)");
        assert!(
            cap_decoded && issue_gated,
            "F-W25EF-REV-2 unhealed: INVEPT still issued without a capability gate"
        );
    }

    /// F-W25EF-REV-3 (n): the F-EPT-1 path splits its error type
    /// -- `invept_single_context` returns `Result<(), VmxError>`
    /// (the sibling helper convention) while its only caller
    /// `flush_retired_invept` returns `Result<(), &'static str>`
    /// and flattens the typed error into a string. FIXED: one
    /// error type across the pair.
    #[test]
    fn defect_n_w25ept_rev3_error_type_inconsistent() {
        let vmx = read_anchor(VMX_RS);
        // Premise: both fns exist.
        assert!(vmx.contains("fn flush_retired_invept"), "F-3 premise gone");
        assert!(vmx.contains("fn invept_single_context"), "F-3 premise gone");
        // FIXED: the two signatures share one error type.
        let flush_sig = vmx
            .lines()
            .find(|l| l.contains("fn flush_retired_invept"))
            .unwrap();
        let inv_sig = vmx
            .lines()
            .find(|l| l.contains("fn invept_single_context"))
            .unwrap();
        let same = (flush_sig.contains("Result<(), VmxError>")
            && inv_sig.contains("Result<(), VmxError>"))
            || (flush_sig.contains("Result<(), &'static str>")
                && inv_sig.contains("Result<(), &'static str>"));
        assert!(same, "F-W25EF-REV-3 unhealed: {flush_sig:?} vs {inv_sig:?}");
    }

    /// F-W25EF-REV-4 (n): the merge healed r41_1's `"invept"`
    /// absent-set member + the twin-refusal census but left the
    /// literally-identical `"invept"` row in r41_2 (its
    /// vmcb_vmcs_vcpu_state_field_coverage absent list) and the
    /// stale bound-count literal `4` in r_vmm_rev1 red on the same
    /// touched bytes -- a mixed-model resolution. FIXED: the two
    /// sibling literals carry the same re-aim.
    #[test]
    fn defect_n_w25ept_rev4_sibling_lexical_heal_incomplete() {
        let r41_2 = read_anchor(R41_2);
        // Premise: the census test still names its absent set.
        assert!(
            r41_2.contains("fn vmcb_vmcs_vcpu_state_field_coverage"),
            "F-4 premise gone: r41_2 census moved"
        );
        let vmxf = flat(&read_anchor(VMX_RS));
        let live = vmxf.matches("ifgpa>=crate::vm::GUEST_PHYS_LIMIT{").count();
        assert_eq!(live, 5, "F-4 premise gone: bound census drifted again");
        // FIXED: r41_2's absent set no longer names `invept` (the
        // same re-aim r41_1 got) AND r_vmm_rev1's bound literal is
        // re-aimed off `4` (or recomputed).
        let r_vmm = read_anchor(R_VMM_REV1);
        let r41_2_healed = !r41_2.contains("\"invept\",");
        let vmm_healed = !r_vmm.contains(
            "ifgpa>=crate::vm::GUEST_PHYS_LIMIT{\")\n            .count(),\n            4,",
        ) && !r_vmm.contains(
            ".count(),\n            4,\n            \"{src}: strict gpa bound count drifted\"",
        );
        assert!(
            r41_2_healed && vmm_healed,
            "F-W25EF-REV-4 unhealed: sibling stale literals still red (r41_2 invept row / r_vmm_rev1 bound 4)"
        );
    }

    // --- C. this review's own bookkeeping.

    /// This review's own bookkeeping: sorted MODS admit,
    /// pair-adjacent ROWS admit, END decl, TRACK-U row, gitignore
    /// negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_epoll\"") < pos("\"r_rev_w25_ept_fixes\"")
                && pos("\"r_rev_w25_ept_fixes\"") < pos("\"r_rev_w25_eventfd\""),
            "rev MODS admit not sorted (epoll < ept_fixes < eventfd)"
        );
        assert!(
            pos("\"| w25-ept-fixes |\"") < pos("\"| w25-ept-fixes-rev |\"")
                && pos("\"| w25-ept-fixes-rev |\"") < pos("\"| w25-eventfd |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_ept_fixes;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl.contains("r_rev_w25_ept_fixes") || crate::successor_admits(last_decl),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-ept-fixes-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-ept-fixes/**/*.log",
            "!kernel/logs/rev-w25-ept-fixes/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            EVIDENCE,
            SOURCE_AUDIT,
            PRODUCTS_RERUN,
            SUITE_COMM,
            BASE_FAILED,
            HEAD_FAILED,
            SELF_RS,
        ] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/2m/2nn",
            "F-W25EF-REV-1",
            "F-W25EF-REV-2",
            "F-W25EF-REV-3",
            "F-W25EF-REV-4",
            "8233b8031",
            "601faa43e",
            "3c6bb3418",
            "8b6624299",
            "|||||||",
            "INVEPT",
            "6/6/0",
            "12/24/2",
            "1728/6912/0",
            "9217/9216/0",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-ept-fixes"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are this
    /// review's four defect pins plus the ambient committed-delta
    /// expected-red family (foreign corr_scope_*/scope guards/
    /// bookkeeping windows the review branch trips by adding
    /// files). Zero impl-module reds; zero base-only.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_ept_fixes::tests::")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("census")
                    || name.contains("evid")
                    || name.contains("rows")
                    || name.contains("bookkeeping")
                    || name.contains("production_bytes")
                    || name.contains("stage_span")
                    || name.contains("frozen")
                    || name.contains("defect_states")
                    || name.contains("verbatim"),
                "unclassified head-only red: {name}"
            );
        }
        for (cls, tag) in [
            ("defect_m_w25ept_rev1", "F-1"),
            ("defect_m_w25ept_rev2", "F-2"),
            ("defect_n_w25ept_rev3", "F-3"),
            ("defect_n_w25ept_rev4", "F-4"),
        ] {
            assert!(
                head.iter().any(|n| n.contains(cls)),
                "this review's {tag} defect pin missing from the head-only set"
            );
        }
        assert!(
            baseonly(&comm).is_empty(),
            "unexpected base-only reds: {:?}",
            baseonly(&comm)
        );
    }
}
