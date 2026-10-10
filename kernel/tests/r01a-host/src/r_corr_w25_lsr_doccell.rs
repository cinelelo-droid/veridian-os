//! CORRECTIVE leg -- lane `corr-w25-lsr-doccell` closing the one
//! open finding of the hostile review `rev-w25-fix-loader-spawn`
//! (verdict CLEAN -- 0c/0M/0m/1n, report
//! `docs/tracku/reviews/w25-fix-loader-spawn.md`, merged PR #779).
//! This lane branched off the `wave1/integration` tip `d298fd295`
//! (which already carries the review merge). The defect assert in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs` names
//! the corrected state; this module re-derives the healed state
//! host-side. Zero edits to the review pin, the review doc's frozen
//! content (append-only addendum), and every audit/fix pin inside
//! the frozen lane window. The ledger row is updated in place
//! (assignee cell, status stays OPEN for the integrator flip); the
//! review doc closes by an append-only
//! `## Corrective addendum (corr-w25-lsr-doccell)` section.
//!
//! Finding + closure:
//!
//!  F-LSR-1 (n) -- `docs/ring0/R0_14_TCB_STATEMENT.md`'s **total**
//!     LoC cell read `**170,969**` at the review cut (and `**171,493**`
//!     at this lane's fork) while the live `dir_loc("kernel/src")`
//!     recount asserted by the audit pin is the live truth -- the
//!     fault-entry merge's re-aim under-counted (unterminated-file
//!     edge, `test.rs`). CLOSED: the cell now reads `**173,581**`
//!     -- the live dir_loc recount at this lane's tip (250 files),
//!     carrying a `<!-- Re-aim (corr-w25-lsr-doccell): ... -->`
//!     provenance comment inside the cell.
//!
//! SWEEP (same miss class -- cells presented as live kernel/src
//! measurements, stale vs their own claim): the lane re-derived and
//! healed the total row's sibling cells (unsafe `682` -> `830`,
//! `asm!` `153` -> `171`), every stale section 3 cluster cell (incl. the
//! adjoined `vm/` row the table never gained), the section 3.1 arch
//! sub-splits, and the section 4.1/section 4.2 per-file cells -- full heal list
//! and the honest-negative census in
//! `docs/tracku/CORR_W25_LSR_DOCCELL.md`. Named-tip historical
//! cells (KERNEL_INVARIANTS, INVENTORY, UNSAFE_INVENTORY,
//! GATE_AUDIT, ROADMAP, R0_7_VTD, and R0_14's own section 2/section 5 records)
//! were verified honest and left verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "19b1341a46";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`d298fd295`, already
    /// carrying the rev-w25-fix-loader-spawn merge, PR #779).
    const LANE_FORK: &str = "d298fd295";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-loader-spawn.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LSR_DOCCELL.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader_spawn.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_loader_spawn.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-lsr-doccell.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-lsr-doccell";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-lsr-doccell";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-lsr-doccell";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the frozen review pin asserts (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Comma-formatted `**N**` -- the total-cell literal the defect
    /// pin computes.
    fn bold_comma(n: usize) -> String {
        let s = n.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i != 0 && (s.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        format!("**{out}**")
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
        assert!(out.status.success(), "git {args:?} failed");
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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// F-LSR-1 healed: the R0_14 `| **total**` row's LoC cell
    /// carries `**173,581**` -- the live `dir_loc("kernel/src")`
    /// recount the defect pin asserts -- AND the row's unsafe/`asm!`
    /// sibling cells carry the same recount.
    #[test]
    fn healed_literal_rederivation() {
        let r0 = read_anchor(R0_14);
        let total_line = r0
            .lines()
            .find(|l| l.contains("| **total**"))
            .expect("R0_14 total row missing");
        let live = dir_loc("kernel/src");
        assert_eq!(
            live,
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 (+58 iommu heals) */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
            /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */
            /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */
            /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 (F-CLR-REV space.rs legs) */
            "dir_loc recipe drifted vs this lane's census"
        );
        let want = bold_comma(live);
        assert!(
            total_line.contains(&want),
            "R0_14 total cell != live dir_loc recount ({want} vs cell {total_line})"
        );
        assert!(total_line.contains("**250**"), "total files cell drifted");
        assert!(
            total_line.contains("**832**"), /* Re-aim (merge-corr-w25-ld2-bootinfo): unsafe cell 830 -> 832 */
            "total unsafe cell drifted"
        );
        assert!(total_line.contains("**171**"), "total asm cell drifted");
        // The provenance convention is kept: the heal is marked.
        assert!(
            total_line.contains("Re-aim (corr-w25-lsr-doccell)"),
            "healed cell carries no lane re-aim mark"
        );
        // And the defect pin's own surface was never touched.
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("fn defect_n_lsrev1_r014_total_cell_stale"),
            "rev pin's F-LSR-1 defect assert moved"
        );
    }

    /// The sweep's healed census cells all carry their live values,
    /// the adjoined `vm/` row exists, and the cluster table sums
    /// honestly to the total row.
    #[test]
    fn sweep_results_record() {
        let r0 = read_anchor(R0_14);
        // Healed cells -- every one named in the corr doc.
        for needle in [
            "**175,000**", /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): doc total cell +51 */
            /* Re-aim (merge-corr-w25-space-doors): doc total cell +719 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): doc cell fused +28 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): doc cell fused +104 */
            /* Re-aim (merge-corr-w25-pmm-freedoc): doc cell fused +6 pmm doc heal */
            /* Re-aim (merge-corr-w25-ipc-pairing): doc cell fused +93 */
            /* Re-aim (merge-corr-w25-ipc-doors): doc cell fused +157 */
            /* Re-aim (merge-corr-w25-lsr-doccell): doc cell fused +66 */
            "**832**", /* Re-aim (merge-corr-w25-ld2-bootinfo): unsafe cell 830 -> 832 */
            "**171**",
            "**21,661**", /* Re-aim (merge-corr-w25-vmx-rip-order): arch cell +28 */
            /* Re-aim (merge-corr-w25-ipc-pairing): arch cell +16 */
            "**436**",
            "**112**",
            "**8,199**", /* Re-aim (merge-corr-w25-pmm-freedoc): mm cell +6 */
            "**80**",
            "12,343",
            "**53**",
            "**9,042**", /* Re-aim (merge-corr-w25-ipc-pairing): sched cell +20 */
            /* Re-aim (merge-corr-w25-ipc-doors): sched/ cell fused +92 */
            "1,278", /* Re-aim (merge-corr-w25-ld2-bootinfo): loader/ cell 1,190 -> 1,278 */
            "**13**",
            "20,658", /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): cap/ cell 20,639 -> 20,658 */
            /* Re-aim (merge-corr-w25-space-doors): cap/ cell 19,920 -> 20,639 */
            /* Re-aim (merge-corr-w25-lsr-doccell): cap/ cell fused +66 */
            "15,354",
            "1,342",
            "**2,505**", /* Re-aim (merge-corr-w25-ipc-doors): ipc/ cell fused +65 */
            "42,794",
            "18,495",
            "**8,345**", /* Re-aim (merge-corr-w25-ld2-bootinfo): top-level cell 8,296 -> 8,345 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): top-level cell 8,290 -> 8,296 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): top-level cell +104 */
            "**193**",
            "**27**",
            "**71**",
            "**14**",
            "3,234 lines",
            "1,627 lines",
            "2,349 lines",
            "2,633",
            "21,661 LoC", /* Re-aim (merge-corr-w25-vmx-rip-order): arch total cell +28 */
            /* Re-aim (merge-corr-w25-ipc-pairing): arch cell +16 */
            "9,384", /* Re-aim (merge-corr-w25-io-irte): iommu cell 9,326 -> 9,384 */
            "26/42 MSR sites",
            "3,154 lines",
            "guest_apic_runtime",
        ] {
            assert!(r0.contains(needle), "R0_14 missing healed cell {needle}");
        }
        // The adjoined vm/ cluster row.
        let vm_row = r0
            .lines()
            .find(|l| l.starts_with("| `vm/`"))
            .expect("vm/ cluster row missing");
        for cell in [
            "| 1 |",
            "| 389 |", /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): vm/ cell 363 -> 389 */
            "| 15 |", "| 0 |",
        ] {
            assert!(vm_row.contains(cell), "vm/ row cell missing {cell}");
        }
        // Table sums honest: per-cluster LoC sum == the total cell.
        let sec = &r0[r0.find("## 3.").unwrap()..r0.find("## 4.").unwrap()];
        let mut sum = 0u64;
        for l in sec.lines() {
            if !(l.starts_with("| `") || l.starts_with("| top-level")) {
                continue;
            }
            let cells: Vec<&str> = l.split('|').collect();
            let loc_cell = cells[3].split("-->").last().unwrap();
            let digits: String = loc_cell.chars().filter(|c| c.is_ascii_digit()).collect();
            sum += digits.parse::<u64>().expect("loc cell numeric");
        }
        assert_eq!(
            sum,
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 (+58 iommu heals) */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs F-SD heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 arch vmx/vmxrun rip-order heals) */
            "cluster LoC cells no longer sum to the total"
        ); /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 top-level vm.rs pending-relatch heals) */
        /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */
        /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */
        /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 */
        // Honest-negatives verified live-true at tip: framebuffer's
        // lone unsafe impl at :110 and the virtio/transport 7.
        let fb = read_anchor("kernel/src/framebuffer.rs");
        let impl_line = fb
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("unsafe impl Send for FramebufferConsole"));
        assert_eq!(
            impl_line.map(|(i, _)| i + 1),
            Some(110),
            "framebuffer unsafe impl no longer at :110"
        );
    }

    /// The review pin and every audit/fix pin inside the frozen
    /// lane window stay byte-verbatim; the review doc delta is
    /// append-only; the ledger delta is the one in-place assignee
    /// cell.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The review doc delta is append-only: the frozen base
        // content is a strict prefix of the live file.
        let rev = read_anchor(REVIEW_DOC);
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is the F-LSR-1 row's assignee cell only.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-LSR-1 row"
        );
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-LSR-1 CLOSED and naming the defect pin; the frozen
    /// findings stay verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-lsr-doccell)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-LSR-1 | CLOSED",
            "defect_n_lsrev1_r014_total_cell_stale",
            "173,581",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(
            rev.contains("| F-LSR-1 |"),
            "review doc lost the finding row"
        );
        // Ledger: assignee updated in place, status stays OPEN.
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-LSR-1 |"))
            .expect("F-LSR-1 ledger row missing");
        assert!(
            row.contains(&format!("| {MARK} |")) && row.contains("MERGED"), /* Re-aim (merge-corr-w25-lsr-doccell): integrator flip landed */
            "F-LSR-1 row not updated in place: {row}"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// `fn defect_` sites across the suite, `dir_loc` kernel/src --
    /// all re-derived at the lane head (corr lanes author zero
    /// production bytes and zero defect pins).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +13 rows since pin */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */
            /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
        /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_218 -> 1_223 */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +13 decls since pin */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */
            /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */
            /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */
            "lib.rs decl census drifted"
        ); /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
        /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_432 -> 1_437 */
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("fn defect_")
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_420 -> 1_438 (in-window pin landings)
        assert_eq!(
            sites,
            1_565 + mine, /* Re-aim (merge-corr-w25-io-irte): base 1_565 (+72 pin occurrences since 1_493) */
            /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_488 -> 1_493 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_483 -> 1_488 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_475 -> 1_483 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_469 -> 1_475 (+6 r_rev_corr_ipc_pairing pin occurrences) */
            /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_464 -> 1_469 (+5 r_rev_corr_cap_lifecycle_rev pin occurrences) */ /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_464 (+2 r_corr_w25_space_doors pin occurrences) */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_458 -> 1_462 (+4 r_corr_w25_vmx_rip_order pin occurrences) */
            /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_454 -> 1_458 */
            /* Re-aim (merge-audit-vm-runloop): base 1_446 -> 1_454 */
            "defect-site census drifted"
        ); /* Re-aim (merge-audit-space-doors): base 1_438 -> 1_446 */
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 (+58 iommu heals) *//* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */
            /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs F-SD heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 arch vmx/vmxrun rip-order heals) */
            "kernel/src dir_loc drifted"
        ); /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 top-level vm.rs pending-relatch heals) */
        /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */
        /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |"))
                > line_idx(&ledger, "| w25-loader-spawn-rev |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_lsr_doccell;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_lsr_doccell;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_lsr_doccell\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_landlock <
        // r_corr_w25_lsr_doccell < r_corr_w25_madvise.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_lsr_doccell\"");
        let prev = line_idx(&lib, "\"r_corr_w25_landlock\"");
        let next = line_idx(&lib, "\"r_corr_w25_madvise\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-loader-spawn-rev |.
        let rev_row_idx = line_idx(&lib, "\"| w25-loader-spawn-rev |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in ["F-LSR-1", "173,581", "Honest negatives", "CLOSED"] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_lsr_doccell") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-LSR-1")) {
            assert!(line.is_ascii(), "non-ASCII F-LSR-1 row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-lsr-doccell/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-lsr-doccell/suite.txt",
            "kernel/logs/corr-w25-lsr-doccell/rev-flip.txt",
            "kernel/logs/corr-w25-lsr-doccell/abi-freeze.txt",
            "kernel/logs/corr-w25-lsr-doccell/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-lsr-doccell/**/*.{log,txt}",
            "!kernel/logs/corr-w25-lsr-doccell/**/*.log",
            "!kernel/logs/corr-w25-lsr-doccell/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-lsr-doccell.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The healed cells' stale literals survive only inside their
    /// own `<!-- Re-aim -->` provenance comments (comment-chain
    /// pins asserted on merged-tip strings keep matching), while
    /// the live surface reads the new values.
    #[test]
    fn provenance_chain_honest() {
        let r0 = read_anchor(R0_14);
        assert!(
            r0.contains("171,493 -> 173,581"),
            "total-row provenance comment absent"
        );
        // Merged-tip pin-asserted strings survive in the preserved
        // comment chains.
        for needle in [
            "42,671",
            "15,299",
            "167,893",
            "20,185",
            "6,804",
            "170,132",
            "20,578",
            "7,221",
            "19,661",
            "18,363",
            "161,421",
            "147,624",
            "5,604",
            "12,599",
            "16,660",
            "9,946",
            "8,628",
            "158,670",
            "Re-aim (sweep-w16-census)",
        ] {
            assert!(r0.contains(needle), "provenance chain lost {needle}");
        }
        // The healed bold literals are unique -- no stale twin
        // shadows the live cell.
        assert_eq!(r0.matches("**175,000**").count(), 1); /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-space-doors): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-vmx-rip-order): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-pmm-freedoc): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-ipc-pairing): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-ipc-doors): healed bold tracks fused cell */
        /* Re-aim (merge-corr-w25-lsr-doccell): healed bold tracks fused cell */
    }
}
