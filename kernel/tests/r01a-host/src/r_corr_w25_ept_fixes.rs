//! CORRECTIVE leg -- lane `corr-w25-ept-fixes` closing
//! the four findings of the hostile review
//! `rev-w25-ept-fixes` (verdict REVISE -- 0C/0M/2m/2nn,
//! report `docs/tracku/reviews/w25-ept-fixes.md`; this
//! lane branched off `origin/wave1/integration` tip
//! `b0484eaf2` -- the review's own merge). The
//! `defect_*_w25ept_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs`
//! assert the corrected states; this module re-derives
//! the healed states host-side. Zero edits to the
//! review pin file and zero edits to the review doc's
//! findings (an append-only `## Corrective addendum
//! (corr-w25-ept-fixes)` section closes the report).
//!
//! Findings + closures:
//!  F-W25EF-REV-1 (m) -- TRACK-U carried committed
//!      diff3 base-marker residue authored by the merge.
//!      CLOSED integrator-side on the review merge:
//!      no `|||||||`-leading line stands anywhere in the
//!      document; verified at this base, not re-edited.
//!  F-W25EF-REV-2 (m) -- `invept` issued without an
//!      INVEPT capability gate: `init_bsp_probe` read
//!      `IA32_VMX_EPT_VPID_CAP` (MSR 0x48C) but decoded
//!      only the 4-level/WB/AD bits; SDM Vol.3C A.10
//!      bit 20 (INVEPT supported) and bit 25 (type-1
//!      single-context, informational) went unrecorded,
//!      so `flush_retired_invept` executed the
//!      privileged instruction unconditionally --
//!      EPT-capable/INVEPT-less silicon would #UD at
//!      teardown rather than fail closed. CLOSED: the
//!      probe decodes bits 20/25 into
//!      `VmxCapabilities::{invept_supported,
//!      invept_single_context}`, `Ept` carries the flag
//!      from the probe, and the issue site gates on
//!      `self.invept_supported` -- unsupported takes the
//!      existing fail-closed `Err` path, never the
//!      instruction.
//!  F-W25EF-REV-3 (n) -- the F-EPT-1 path split its
//!      error type: `invept_single_context` returned
//!      `Result<(), VmxError>` (the helper convention)
//!      while `flush_retired_invept` returned
//!      `Result<(), &'static str>` and string-mapped
//!      the typed error away. CLOSED: the pair shares
//!      `Result<(), VmxError>` -- the remote-CPU
//!      refusal carries `VmxError::InveptUndeliverable`,
//!      the capability refusal
//!      `VmxError::MissingEptCapability`, the helper's
//!      typed error propagates via `?`, and the whole
//!      thing flattens once at the vm.rs
//!      `&'static str` teardown boundary via
//!      `invept_err_reason`; the SVM arm and every
//!      quarantine reason string stand verbatim.
//!  F-W25EF-REV-4 (n) -- merge-resolution heal
//!      asymmetry: r41_1's `invept` absent row + bound
//!      census healed in-merge while r41_2:928's
//!      literally-identical `invept` row and
//!      r_vmm_rev1:90's stale bound literal `4` stayed
//!      red on the same touched bytes. CLOSED
//!      integrator-side on the review merge: r41_2:928
//!      carries `heal (integrator, rev-w25-ept-fixes
//!      F-W25EF-REV-4)` with `invept` removed from the
//!      absent set and r_vmm_rev1's census asserts the
//!      merged `5usize`; verified at this base.
//!
//! kernel/src grant: ONLY the two defect sites --
//! vmx.rs (consts + enum arm + caps fields + probe
//! decode + Ept field + issue gate + the boundary
//! mapper) and vm.rs (the Vmx teardown arm). Zero
//! other production bytes; vmm_smoke/init/tools/
//! shared/libveridian/pm untouched. The record
//! surface `docs/verification/ept-products.rs` gains
//! the two new caps fields (the extraction demands
//! them); the fixture models a part supporting both
//! so every product count and issue tally stands.
//!
//! Corr doc `docs/tracku/CORR_W25_EPT_FIXES.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-ept-fixes.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ept_fixes.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `b0484eaf2..LANE_HEAD`, never a
    /// moving HEAD or a merge-base.
    const LANE_HEAD: &str = "4081a7553";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ept_fixes.rs";
    const EXT_PIN: &str = "kernel/tests/r01a-host/src/r_ext_ept_correctness.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-ept-fixes.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_EPT_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ept-fixes.cmd.txt";
    const IMPL_DOC: &str = "docs/tracku/W25_EPT_FIXES.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-ept-fixes.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-ept-fixes.cmd.txt";
    const FIXTURE_RS: &str = "docs/verification/ept-products.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w25-ept-fixes";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// The body slice of `fn <name>` inside `src` (up to the
    /// next `fn ` decl or `impl` boundary) -- the same shape
    /// the review pin uses for intra-function checks.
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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The production-executed products output, re-executed on
    /// this tree (the review pin's own invocation shape; a
    /// distinct `--out` dir keeps the derivations independent).
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-ept-fixes-host");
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

    // === F-W25EF-REV-1 (m): the committed diff3 base-marker
    //        residue is gone from the ledger -- integrator
    //        heal verified at this base, not re-edited.

    /// Re-derived from `TRACK-U-NATIVE-USERLAND.md`: no
    /// `|||||||`-leading line stands anywhere in the document;
    /// the lane pair (`w25-ept-fixes`, `w25-ept-fixes-rev`)
    /// and this lane's corr row all sit as ordinary rows.
    #[test]
    fn corr_rev1_tracker_orphan_marker_closed() {
        let tracker = read_anchor(TRACKER);
        let orphans: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("|||||||"))
            .collect();
        assert!(
            orphans.is_empty(),
            "diff3 base-marker rows remain: {orphans:?}"
        );
        assert!(
            !tracker_row(&tracker, "w25-ept-fixes").is_empty(),
            "impl row missing"
        );
        assert!(
            !tracker_row(&tracker, "w25-ept-fixes-rev").is_empty(),
            "rev row missing"
        );
    }

    // === F-W25EF-REV-2 (m): the probe records the INVEPT
    //        capability bits and the issue site gates on the
    //        bit-20 flag -- unsupported fails closed.

    /// Re-derived from `kernel/src/arch/x86_64/vmx.rs`: the
    /// `IA32_VMX_EPT_VPID_CAP` decode gains bit 20 (INVEPT)
    /// and bit 25 (type-1 single-context, informational),
    /// `VmxCapabilities` records both, `Ept` carries the flag
    /// from the probe, and `flush_retired_invept` refuses
    /// `MissingEptCapability` before the `invept_single_context`
    /// issue site when the capability is absent.
    #[test]
    fn corr_rev2_invept_capability_gated() {
        let vmx = read_anchor(VMX_RS);
        // The bit-20/bit-25 decode lands next to the existing
        // 4-level/WB/AD decodes, in bit order.
        assert!(
            vmx.contains("const EPT_CAP_INVEPT: u64 = 1 << 20;"),
            "INVEPT capability const absent"
        );
        assert!(
            vmx.contains("const EPT_CAP_INVEPT_SINGLE_CONTEXT: u64 = 1 << 25;"),
            "single-context capability const absent"
        );
        // The new consts sit inside the EPT_VPID_CAP const
        // block, in bit order (14 < 20 < 21 < 25).
        let wb = line_idx(&vmx, "const EPT_CAP_MEMORY_TYPE_WB: u64 = 1 << 14;");
        let inv = line_idx(&vmx, "const EPT_CAP_INVEPT: u64 = 1 << 20;");
        let ad = line_idx(&vmx, "const EPT_CAP_AD_BITS: u64 = 1 << 21;");
        let sc = line_idx(&vmx, "const EPT_CAP_INVEPT_SINGLE_CONTEXT: u64 = 1 << 25;");
        assert!(
            wb < inv && inv < ad && ad < sc,
            "capability consts not recorded in bit order"
        );
        // `init_bsp_probe` records both bits into the caps
        // struct (bit 20 gated, bit 25 informational).
        let probe = fn_body(&vmx, "init_bsp_probe");
        assert!(
            probe.contains("invept_supported: (ept_vpid & EPT_CAP_INVEPT) != 0,"),
            "bit-20 decode absent from the probe"
        );
        assert!(
            probe.contains(
                "invept_single_context: (ept_vpid & EPT_CAP_INVEPT_SINGLE_CONTEXT) != 0,"
            ),
            "bit-25 decode absent from the probe"
        );
        assert!(
            vmx.contains("pub invept_supported: bool,")
                && vmx.contains("pub invept_single_context: bool,"),
            "VmxCapabilities does not record the decode"
        );
        // `Ept` carries the flag from the probed caps.
        assert!(
            vmx.contains("invept_supported: caps.invept_supported,"),
            "Ept::new does not carry the capability"
        );
        // The issue site is gated: inside
        // `flush_retired_invept` the remote-CPU refusal still
        // dominates, then `if !self.invept_supported` refuses
        // fail-closed BEFORE `invept_single_context` can run.
        let flush = fn_body(&vmx, "flush_retired_invept");
        let remote = flush.find("cpu != local").expect("remote arm missing");
        let gate = flush
            .find("if !self.invept_supported {")
            .expect("capability gate missing");
        let refuse = flush
            .find("Err(VmxError::MissingEptCapability(")
            .expect("fail-closed refusal missing");
        let issue = flush
            .find("invept_single_context(self.eptp)")
            .expect("issue site missing");
        assert!(
            remote < gate && gate < refuse && refuse < issue,
            "gate order wrong: remote arm -> capability gate -> refusal -> issue"
        );
        // The gate sits inside the `mask != 0` arm: `mask == 0`
        // still returns Ok with zero issue work.
        let mask_arm = flush.find("if mask != 0 {").expect("mask arm missing");
        assert!(mask_arm < gate, "capability gate precedes the mask arm");
        // The fixture models a part that supports the
        // capability: the re-executed products keep the
        // recorded wire verbatim (mask=0x1 issues 1; the
        // remote arm refuses with its pinned reason).
        let fx = read_anchor(FIXTURE_RS);
        assert!(
            fx.contains("invept_supported: true,") && fx.contains("invept_single_context: true,"),
            "fixture caps literal does not model a supported part"
        );
        assert!(
            products().contains("production teardown mask=0x1 -> Ok(()); issued=1"),
            "supported-part issue tally changed"
        );
        assert!(
            products().contains(
                "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0"
            ),
            "remote-bound fail-closed wire changed"
        );
    }

    // === F-W25EF-REV-3 (n): the pair shares
    //        `Result<(), VmxError>` and the typed error
    //        flattens once at the vm.rs `&'static str`
    //        teardown boundary.

    /// Re-derived from `kernel/src/arch/x86_64/vmx.rs` +
    /// `kernel/src/vm.rs`: `invept_single_context` and
    /// `flush_retired_invept` both return
    /// `Result<(), VmxError>`; the helper's typed error
    /// propagates via `?` (no mid-path string map inside the
    /// flush); the remote-CPU refusal carries
    /// `VmxError::InveptUndeliverable`; and the single
    /// flatten happens at the Vmx teardown arm via
    /// `ept.invept_err_reason`, leaving `teardown`'s
    /// `Result<(), &'static str>` signature, the SVM arm,
    /// and every quarantine reason string verbatim.
    #[test]
    fn corr_rev3_error_type_unified() {
        let vmx = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        // One error type on the pair.
        let flush_sig = vmx
            .lines()
            .find(|l| l.contains("fn flush_retired_invept"))
            .expect("flush signature missing");
        let inv_sig = vmx
            .lines()
            .find(|l| l.contains("fn invept_single_context"))
            .expect("helper signature missing");
        assert!(
            flush_sig.contains("Result<(), VmxError>") && inv_sig.contains("Result<(), VmxError>"),
            "the pair no longer shares VmxError"
        );
        // The typed error propagates: `?` at the issue site,
        // zero `.map_err` inside the flush body, the remote
        // refusal carries the new enum arm verbatim.
        let flush = fn_body(&vmx, "flush_retired_invept");
        assert!(
            flush.contains("unsafe { invept_single_context(self.eptp) }?;"),
            "typed propagation missing at the issue site"
        );
        assert!(
            !flush.contains(".map_err("),
            "a mid-path flatten still lives inside the flush"
        );
        assert!(
            flush.contains("Err(VmxError::InveptUndeliverable("),
            "remote refusal not typed"
        );
        assert!(
            vmx.contains("InveptUndeliverable(&'static str),"),
            "enum arm absent from VmxError"
        );
        // The single flatten: `invept_err_reason` inside
        // `impl Ept` returns the payload strings verbatim and
        // keeps the instruction failure's original string.
        let reason = fn_body(&vmx, "invept_err_reason");
        assert!(
            reason.contains(
                "VmxError::InveptUndeliverable(reason) | VmxError::MissingEptCapability(reason) => reason,"
            ),
            "payload strings not passed through verbatim"
        );
        assert!(
            reason.contains("_ => \"VMX EPT flush (INVEPT) instruction failed\","),
            "instruction-failure string rewritten"
        );
        // The vm.rs boundary: the Vmx arm maps the typed
        // error once; teardown keeps `Result<(), &'static
        // str>`; the SVM arm and the no-backend arm stand.
        assert!(
            vm.contains(
                "GmemBackendState::Vmx { ept } => ept.flush_retired_invept(mask)\n                .map_err(|err| ept.invept_err_reason(err)),"
            ),
            "Vmx arm does not flatten at the boundary"
        );
        assert!(
            vm.contains("pub fn teardown(&self) -> Result<(), &'static str>"),
            "teardown signature moved"
        );
        assert!(
            vm.contains("Err(\"SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4\")"),
            "SVM arm touched"
        );
        assert!(
            vm.contains("Err(\"no gmem backend compiled\")"),
            "no-backend arm touched"
        );
        // The re-executed products keep every reason string
        // verbatim on the recorded wire.
        for needle in [
            "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "production teardown mask=0x3 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "undelivered flush; root retained fail-closed",
            "F-EPT-1 VMX invalidation prerequisite: 12 states; 24 transitions; 2 violations",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
    }

    // === F-W25EF-REV-4 (n): the sibling lexical heals --
    //        r41_2:928's `invept` absent row and
    //        r_vmm_rev1's stale bound literal -- closed
    //        integrator-side on the review merge.

    /// Re-derived from the sibling pin files: r41_2's
    /// `invept` absent-set row carries the
    /// `heal (integrator, rev-w25-ept-fixes F-W25EF-REV-4)`
    /// comment with `invept` removed, and r_vmm_rev1's
    /// strict-gpa bound census asserts the merged `5usize`.
    #[test]
    fn corr_rev4_sibling_heals_closed() {
        let r41_2 = read_anchor("kernel/tests/r01a-host/src/r41_2.rs");
        assert!(
            r41_2.contains("heal (integrator, rev-w25-ept-fixes F-W25EF-REV-4)"),
            "r41_2 heal clause missing"
        );
        let rvmm = read_anchor("kernel/tests/r01a-host/src/r_vmm_rev1.rs");
        assert!(
            rvmm.contains("5usize"),
            "r_vmm_rev1 bound census not re-aimed to merged truth"
        );
    }

    // === Production products re-executed on this tree --
    //        the extracted `impl Ept` + `teardown` compile
    //        against the updated caps literal and reproduce
    //        the recorded wire verbatim.

    /// The ept-products machinery re-executes
    /// `docs/verification/ept-products.rs` against THIS
    /// tree's vmx.rs/vm.rs extraction: `impl Ept` and
    /// `pub fn teardown(&self)` are byte-extracted, the
    /// fixture literal models an INVEPT-capable part, and
    /// every state-graph count + issue tally stands.
    #[test]
    fn corr_products_reexecuted() {
        for needle in [
            "production teardown mask=0x0 -> Ok(()); issued=0",
            "production teardown mask=0x1 -> Ok(()); issued=1",
            "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "production teardown mask=0x3 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "F-EPT-1 VMX invalidation prerequisite: 12 states; 24 transitions; 2 violations",
            "F-EPT-2 software aperture aggregate: 6 states; 6 transitions; 0 violations",
            "software lifecycle aggregate: 1728 states; 6912 transitions; 0 violations",
            "exit taxonomy and decode determinism: 9217 states; 9216 transitions; 0 violations",
            "undelivered flush; root retained fail-closed",
            "F-EPT-1/F-EPT-2 production fixes landed in kernel/src (w25-ept-fixes); residual bound: remote run-CPU delivery unwired",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
    }

    // === The defect pins stand byte-identical; the review
    //        doc findings stand verbatim with the addendum
    //        appended.

    /// The frozen review pin file still names both defect
    /// pins this lane flips green (untouched), every finding
    /// id stands in the review doc, and the corrective
    /// addendum carries exactly the four CLOSED rows.
    #[test]
    fn corr_defect_pins_verbatim() {
        let pins = read_anchor(REV_PIN);
        for needle in [
            "defect_m_w25ept_rev2_invept_capability_unchecked",
            "defect_n_w25ept_rev3_error_type_inconsistent",
            "defect_m_w25ept_rev1_tracker_orphan_marker",
            "defect_n_w25ept_rev4_sibling_lexical_heal_incomplete",
        ] {
            assert!(pins.contains(needle), "frozen pin renamed: {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W25EF-REV-1",
            "F-W25EF-REV-2",
            "F-W25EF-REV-3",
            "F-W25EF-REV-4",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        assert!(
            review.contains("## Corrective addendum (corr-w25-ept-fixes)"),
            "corrective addendum missing"
        );
        let tail = review
            .split("## Corrective addendum (corr-w25-ept-fixes)")
            .nth(1)
            .expect("addendum tail");
        assert_eq!(
            tail.matches("| CLOSED |").count(),
            4,
            "addendum does not close all four findings"
        );
    }

    // === Scope: the kernel/src delta is exactly the two
    //        defect sites (vmx.rs + vm.rs); every other
    //        authored byte sits on declared record surfaces;
    //        frozen surfaces are untouched and the review
    //        doc delta is append-only.

    /// Literal-window scope guard over `b0484eaf2..LANE_HEAD`.
    #[test]
    fn corr_scope_defect_sites_only() {
        let base = "b0484eaf2";
        // kernel/src grant: ONLY the two defect sites.
        let mut ksrc = diff_names(&base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![VMX_RS.to_string(), VM_RS.to_string()],
            "kernel/src delta beyond the two defect sites: {ksrc:?}"
        );
        // Zero production-side bytes outside kernel/src.
        for dir in ["shared", "libveridian", "vmm_smoke", "init", "pm", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            EXT_PIN,
            "kernel/tests/r01a-host/src/r41_1.rs",
            "kernel/tests/r01a-host/src/r41_2.rs",
            "kernel/tests/r01a-host/src/r_vmm_rev1.rs",
            IMPL_DOC,
            IMPL_SIDECAR,
            REV_SIDECAR,
            "kernel/logs/ext-ept-correctness",
            "kernel/logs/w25-ept-fixes",
            "kernel/logs/rev-w25-ept-fixes",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(&base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-ept-fixes |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // MODS + ROWS admits (the END decl rides the pin
        // commit, outside this literal window).
        for l in diff_text(&base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_ept_fixes") || b.contains("corr-w25-ept-fixes"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // The fixture delta is add-only (the two caps fields
        // land inside the literal; no byte is removed).
        for l in diff_text(&base, FIXTURE_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("fixture delta removed a line: {l:?}");
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VMX_RS, VM_RS, FIXTURE_RS, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
        // The stage_span band is unchanged by this lane (the
        // kernel/src diff cannot reach the vmm_smoke ELF);
        // heal (integrator): w25-scm-rights union re-aimed the
        // armed literal 4066 -> 4067 on its merged-tip measure.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "stage_span literal drifted"); /* heal (w25-heal-mechanical, AMBIENT_RED L934): limit: 4067->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ept-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-ept-fixes");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii()
                && tracker_row(&ledger, "w25-ept-fixes").is_ascii()
                && tracker_row(&ledger, "w25-ept-fixes-rev").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ept_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ept_fixes;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_ept_fixes\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-ept-fixes |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_epoll <
        // r_corr_w25_ept_fixes < r_corr_w25_eventfd.
        let mine = line_idx(&lib, "\"r_corr_w25_ept_fixes\"");
        let prev = line_idx(&lib, "\"r_corr_w25_epoll\"");
        let next = line_idx(&lib, "\"r_corr_w25_eventfd\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-ept-fixes-rev |.
        let rev_row = line_idx(&lib, "\"| w25-ept-fixes-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-ept-fixes |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25EF-REV-1",
            "F-W25EF-REV-2",
            "F-W25EF-REV-3",
            "F-W25EF-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there; vmx.rs/vm.rs carry pre-existing bytes
        // too -- line-level on the lane's own touched
        // lines).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, FIXTURE_RS] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_ept_fixes") || l.contains("corr-w25-ept-fixes"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
