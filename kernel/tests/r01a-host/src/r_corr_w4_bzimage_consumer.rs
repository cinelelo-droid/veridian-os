//! Corrective pins closing rev/w4-bzimage-consumer's six findings
//! (docs/reviews/REVIEW_W4_BZIMAGE_CONSUMER.md — REVISE 0c/0M/1m/5n)
//! on `corr/w4-bzimage-consumer`, PR into `wave1/integration`:
//!
//!   F-W4BZ-REV-1 (m): `revoke()`'s u16 worklists truncate CDT node
//!       ids — the `MAX_CDT_NODES <= 65536` bound they rely on was
//!       comment-asserted only. Fixed: a compile-time const-assert
//!       enforces the bound, so a raise past 65,536 fails the build
//!       rather than silently aliasing node ids into wrong-subtree
//!       revokes.
//!   F-W4BZ-REV-2 (n): `parse_info_page` trusted the member payload's
//!       grant list against its own `page_count` without bounding the
//!       staged cursor, and init's `PayloadSkip::BzSetupSects` arm
//!       computed `(sects+1)*512` on the raw byte — a zero setup_sects
//!       skipped 512 bytes too few (boot.rst note (1): 0 means 4).
//!       Fixed: checked_add on the grant band, `skip > byte_len`
//!       refuses an over-running member, and the staging arm applies
//!       the same 0->4 normalization `BzImage::parse` does.
//!   F-W4BZ-REV-3 (n): lane-doc register claims drifted from the code
//!       (GDTR limit 0x1F vs the authored 0x27 5-entry GDT, IDTR limit
//!       0xFFFF vs the authored 0). Fixed: doc re-derived to code —
//!       GDTR 0x9000/0x27, IDTR 0/0.
//!   F-W4BZ-REV-4 (n): the vmxrun CR-access arm discarded
//!       `emulate_cr0_write`'s Result and unwrapped the guest CR3
//!       vmread to 0. Fixed: both propagate as VmmError.
//!   F-W4BZ-REV-5 (n): the in-memory PDPT[0] repair wrote slot 0 of
//!       the CR3 page unconditionally — PAE-correct, a PML4[0] clobber
//!       on an ia32e carrier. Fixed: the write is gated on the authored
//!       guest EFER's LMA bit (VMCS_GUEST_EFER) and the site records
//!       the PAE-only precondition.
//!   F-W4BZ-REV-6 (n): `plan_layout` double-counted the staged spans
//!       against `free_bytes` and never bound the header's declared
//!       load address — `code32_start`/`xloadflags` unread. Fixed: the
//!       committed RAM span alone is priced, and a header asking for a
//!       non-KERNEL_GPA / non-64-bit entry refuses.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LANE_DOC_IMPL: &str = "docs/tracku/W4_BZIMAGE_CONSUMER.md";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w4_bzimage_consumer.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W4_BZIMAGE_CONSUMER.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W4_BZIMAGE_CONSUMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w4-bzimage-consumer.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Recount `kernel/src/**/*.rs` LoC exactly the way R0_14 §1's
    /// `find | cat | wc -l` convention defines it (newline census per
    /// file, recursion via directory walk).
    fn kernel_src_loc() -> usize {
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        loc
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC
    /// (recursive — `arch/` carries `x86_64/` + `x86_64/hypervisor/`).
    fn dir_loc(rel_dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![anchor_path(rel_dir)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(&dir).unwrap_or_else(|_| panic!("{rel_dir} unreadable")) {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().map_or(false, |e| e == "rs") {
                    total += std::fs::read(&path)
                        .unwrap_or_else(|_| panic!("{path:?} unreadable"))
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        total
    }

    /// The numeric LoC cell (third `|`-field) of an R0_14 cluster row.
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .unwrap_or_else(|| panic!("no LoC cell in {row}"))
            .trim()
            .replace(&['*', '`', ','][..], "")
            .parse()
            .unwrap_or_else(|_| panic!("LoC cell not numeric in {row}"))
    }

    /// Flattened source — whitespace stripped so pins bind shapes, not
    /// formatting.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// A `pub fn`'s flat body text, braces-aware.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let at = src.find(sig).unwrap_or_else(|| panic!("{sig} lost"));
        let body = &src[at..];
        let open = body.find('{').unwrap_or_else(|| panic!("{sig} unopened"));
        let mut depth = 0usize;
        for (i, ch) in body[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &body[..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("{sig} unclosed")
    }

    /// F-W4BZ-REV-1: the u16 bound the revoke worklists truncate into
    /// is compile-time enforced, not comment-asserted.
    #[test]
    fn f1_cdt_u16_bound_const_assert() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cdt = flat(&read_anchor(CDT_RS));
        assert!(
            cdt.contains("assert!(MAX_CDT_NODES<=65536"),
            "F-W4BZ-REV-1: u16 worklist bound not compile-enforced"
        );
    }

    /// F-W4BZ-REV-2: info-page grants are bound-checked against the
    /// member's own bytes with checked_add, and the staging arm
    /// normalizes a zero setup_sects to 4 exactly like BzImage::parse.
    #[test]
    fn f2_info_page_bounds_and_setup_sects_normalized() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cons = read_anchor(CONSUMER_RS);
        let body = flat(fn_body(&cons, "pub fn parse_info_page("));
        assert!(
            body.contains("checked_add"),
            "F-W4BZ-REV-2: grant band arithmetic not checked"
        );
        assert!(
            body.contains("skip>byte_len"),
            "F-W4BZ-REV-2: member skip not bounded to payload bytes"
        );
        let loader = flat(&read_anchor(LOADER_RS));
        assert!(
            loader.contains("(ifsects==0{4}else{sects}+1)*512"),
            "F-W4BZ-REV-2: BzSetupSects arm lost the 0->4 normalization"
        );
    }

    /// F-W4BZ-REV-3: the lane doc's register claims match the code
    /// (GDTR 0x9000/0x27, IDTR 0/0) — the drifted pair is gone.
    #[test]
    fn f3_lane_doc_register_values() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(LANE_DOC_IMPL);
        assert!(
            !doc.contains("GDTR 0x9000/0x1F") && !doc.contains("IDTR 0/0xFFFF"),
            "F-W4BZ-REV-3: lane doc still carries the drifted GDTR/IDTR pair"
        );
        for needle in ["0x9000/0x27", "IDTR 0/0"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
    }

    /// F-W4BZ-REV-4: the CR-access arm propagates — the emulate result,
    /// the guest CR3 vmread, and the PDPTR vmwrite chain all map to
    /// VmmError instead of being discarded.
    #[test]
    fn f4_cr_access_arm_propagates() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vmxrun = flat(&read_anchor(VMXRUN_RS));
        for needle in [
            "emulate_cr0_write(value).map_err",
            "vmread_field(vmx::VMCS_GUEST_CR3)",
            "\"guestcr3readfailed\"",
            "\"pdptrvmwritefailed\"",
        ] {
            assert!(vmxrun.contains(needle), "vmxrun.rs lost `{needle}`");
        }
    }

    /// F-W4BZ-REV-5: the PDPT[0] repair is gated on the authored guest
    /// EFER's LMA bit — a PAE-only write, with the precondition named
    /// at the site.
    #[test]
    fn f5_pdpt_repair_pae_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let vmxrun = flat(&read_anchor(VMXRUN_RS));
        assert!(
            vmxrun.contains("vmread_field(vmx::VMCS_GUEST_EFER)"),
            "F-W4BZ-REV-5: guest EFER not consulted"
        );
        assert!(
            vmxrun.contains("guest_efer&vmx::EFER_LMA==0{"),
            "F-W4BZ-REV-5: PDPT[0] write not LMA-gated"
        );
        // The EFER constants the gate reads are crate-visible.
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "pub(crate) const VMCS_GUEST_EFER",
            "pub(crate) const EFER_LMA",
        ] {
            assert!(vmx.contains(needle), "vmx.rs lost `{needle}`");
        }
    }

    /// F-W4BZ-REV-6: plan_layout prices only the committed RAM span and
    /// binds code32_start/XLF_KERNEL_64 to KERNEL_GPA before staging.
    #[test]
    fn f6_plan_layout_budget_bound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cons = read_anchor(CONSUMER_RS);
        let body = flat(fn_body(&cons, "pub fn plan_layout("));
        for needle in [
            "bz.code32_start()!=KERNEL_GPA",
            "bz.xloadflags()&XLF_KERNEL_64==0",
            "ram_size>free_bytes",
        ] {
            assert!(body.contains(needle), "plan_layout lost `{needle}`");
        }
    }

    /// The six expected-red defect pins in the review's pin file self-
    /// flip green at this head — the fixed shapes hold, so they PASS.
    #[test]
    fn defect_pins_flip_green() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_m_w4bz_rev1_u16_worklist_bound_unenforced",
            "defect_n_w4bz_rev2_info_bounds_incomplete",
            "defect_n_w4bz_rev3_doc_state_drift",
            "defect_n_w4bz_rev4_emulate_errors_discarded",
            "defect_n_w4bz_rev5_pdpt_repair_unconditional",
            "defect_n_w4bz_rev6_plan_over_counts",
        ] {
            assert!(rev.contains(needle), "rev file lost {needle}");
        }
        // Re-derive the defect assertions' fixed shapes at this head.
        let cdt = flat(&read_anchor(CDT_RS));
        assert!(
            cdt.contains("assert!(MAX_CDT_NODES<=65536"),
            "F-W4BZ-REV-1 defect still live"
        );
        let cons = read_anchor(CONSUMER_RS);
        let pi = flat(fn_body(&cons, "pub fn parse_info_page("));
        assert!(
            pi.contains("checked_add") && pi.contains("skip>byte_len"),
            "F-W4BZ-REV-2 defect still live"
        );
        let vmxrun = flat(&read_anchor(VMXRUN_RS));
        assert!(
            !vmxrun.contains("let_=vmx::emulate_cr0_write(value);"),
            "F-W4BZ-REV-4 defect still live"
        );
        // The lane pin file is untouched in kind — the parse bounds
        // and pinned-image decoders it asserts still hold.
        assert!(read_anchor(LANE_PINS).contains("w4_lane_grammar"));
    }

    /// Corrective addendum on the review doc names all six findings
    /// and this lane.
    #[test]
    fn review_addendum_records_closure() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w4-bzimage-consumer",
            "F-W4BZ-REV-1",
            "F-W4BZ-REV-2",
            "F-W4BZ-REV-3",
            "F-W4BZ-REV-4",
            "F-W4BZ-REV-5",
            "F-W4BZ-REV-6",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// named lane doc, TRACK-U census, and the merged-head recount
    /// cells (R0_14 `cap/`/`arch/` + `**total**` at live recount; the
    /// kernel_loc provenance arm appended).
    #[test]
    fn evidence_and_bookkeeping() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w4-bzimage-consumer |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w4-bzimage-consumer |"))
            .expect("corr row");
        assert!(
            own_row.contains("158,670" /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip total */) /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ && own_row.contains("corr/w4-bzimage-consumer"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w4-bzimage-consumer |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w4-bzimage-consumer |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w4-bzimage-consumer")
                && rev_row.contains("corr-w4-bzimage-consumer"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w4_bzimage_consumer\","));
        assert!(lib.contains("\"| corr-w4-bzimage-consumer |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w4_bzimage_consumer;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w4_bzimage_consumer;"));
        assert!(successor_admits("| corr-w4-bzimage-consumer |"));
        // Merged-head census: kernel/src LoC recount cells carry the
        // corr arm as provenance (the tip's live arm stays first per
        // merge convention — corr's arm follows it).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"160_188 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */\"" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */),
            "kernel_loc corr arm missing"
        );
        let doc = read_anchor(R0_14_MD);
        let total = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .last()
            .expect("R0_14 total row");
        assert_eq!(
            loc_cell(total) as usize,
            kernel_src_loc(),
            "R0_14 total row != live recount"
        );
        assert!(
            total.contains("corr-w4-bzimage-consumer"),
            "total row lost the corr Re-aim marker"
        );
        let cap_row = doc
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            dir_loc("kernel/src/cap"),
            "R0_14 `cap/` LoC cell != live recount"
        );
        let arch_row = doc
            .lines()
            .find(|l| l.starts_with("| `arch/`"))
            .expect("R0_14 arch/ cluster row");
        assert_eq!(
            loc_cell(arch_row),
            dir_loc("kernel/src/arch"),
            "R0_14 `arch/` LoC cell != live recount"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-W4BZ-REV-1",
            "F-W4BZ-REV-6",
            "REVISE",
            "corr-w4-bzimage-consumer",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w4-bzimage-consumer", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): merged tip */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
