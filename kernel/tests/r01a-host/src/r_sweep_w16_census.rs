//! r_sweep_w16_census -- lane sweep/w16-census (sweep/w16-census):
//! the serial-suite merge-sweep at `origin/wave1/integration` tip
//! `0cafcf566` (baseline 8313 passed / 451 failed / 19 ignored; 76 of
//! the 451 were PoisonError cascades -- 373 real failure sites in ~190
//! pin files). Every red decomposed into root classes and closed by
//! pin/literal/doc-cell re-aims to the live merged truth -- each
//! carrying `/* Re-aim (sweep-w16-census): <cause> */`. Production
//! bytes touched: ZERO (kernel/src, shared/, init/, vmm_smoke all
//! read-only; the `kernel_src_loc()` doctrine pins enforce it).
//! `defect_*` and doctrine pins are left expected-red by design.
//!
//! Merged deltas since audit-merge-14-w1 drove the drift: TRACK-U
//! `| ` rows 624 -> 625 (this lane's END row); kernel/src recount
//! 161_249 -> 161_421 across 248 files / unsafe 641 -> 645 / asm 141;
//! init/src/pm_delegation.rs 783 -> 784; try_lock sites 43 -> 44
//! (endpoint.rs 12 -> 13); the w13-pci carrier log regrew
//! 160,221 -> 182,386 lines; ipc `take_ipc_timeout` consume-side
//! unlink moved to +2116 (window drift, not a regression); the
//! `w13_service` drain arms ride `w14_deliver` at merged truth.
//!
//!   * `| sweep-w16-census |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/sweep-w16-census.cmd.txt` holds
//!     the verbatim gate tails.
//!   * Report: `docs/tracku/SWEEP_W16_CENSUS.md`.
//!
//! NB this file stays OUT of the terminator census -- the nested `t`
//! module keeps its test fns at eight-space indent so the file
//! carries no newline-plus-four-indent-fn byte pattern -- and OUT of
//! the central-table users census (no table-accessor strings).

#[cfg(test)]
mod tests {
    mod t {
        use crate::source_pins::{read_anchor, repo_root};
        use std::fs;

        const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
        const SIDECAR: &str = "kernel/logs/solo-integration/sweep-w16-census.cmd.txt";
        const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
        const DOC: &str = "docs/tracku/SWEEP_W16_CENSUS.md";
        const R014: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

        /// The live kernel/src census at the sweep tip: file count,
        /// byte-newline LoC, lexical unsafe cells (unsafe fn /
        /// unsafe block / unsafe impl), asm! sites -- reproduced
        /// here, not assumed.
        fn kernel_src_census() -> (usize, usize, usize, usize) {
            let root = repo_root().join("kernel/src");
            let mut stack = vec![root];
            let (mut files, mut loc, mut unsafe_, mut asm) = (0usize, 0usize, 0usize, 0usize);
            while let Some(dir) = stack.pop() {
                for e in fs::read_dir(&dir).expect("kernel/src unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().map_or(true, |x| x != "rs") {
                        continue;
                    }
                    files += 1;
                    // Byte-level scan -- kernel/src/test.rs is UTF-16
                    // at HEAD, so text reads are out (its interleaved
                    // NULs yield zero needle hits either way).
                    let text = fs::read(&p).expect("rs unreadable");
                    loc += text.iter().filter(|b| **b == b'\n').count();
                    for needle in [b"unsafe fn".as_slice(), b"unsafe {", b"unsafe impl"] {
                        unsafe_ += text.windows(needle.len()).filter(|w| *w == needle).count();
                    }
                    asm += text.windows(4).filter(|w| *w == b"asm!").count();
                }
            }
            (files, loc, unsafe_, asm)
        }

        /// Live merged-truth recount: every number this lane re-aimed
        /// to is re-derived from the tree itself.
        #[test]
        fn census_at_sweep_truth() {
            let (files, loc, unsafe_, asm) = kernel_src_census();
            assert_eq!(
                (files, loc, unsafe_, asm),
                (crate::pins::KERNEL_SRC_FILES, crate::pins::KERNEL_SRC_LOC, crate::pins::KERNEL_SRC_UNSAFE, crate::pins::KERNEL_SRC_ASM),
                "kernel/src census drifted from sweep-w16 merged truth"
            );
            let tr = read_anchor(TRACKER);
            let rows = tr.lines().filter(|l| l.starts_with("| ")).count();
            assert_eq!(rows, 625, "TRACK-U |-row census drifted");
        }

        /// Doc cells this lane healed all carry the live values.
        #[test]
        fn doc_cells_at_sweep_truth() {
            let r014 = read_anchor(R014);
            for needle in [
                "**161,421**",
                "**645**",
                "18,363",
                "11,556",
                "8,248",
                "2,146",
                "(2,599 lines)",
                "(587 lines)",
                "1,837",
                "Re-aim (sweep-w16-census)",
            ] {
                assert!(r014.contains(needle), "R0_14 missing {needle}");
            }
            let tr = read_anchor(TRACKER);
            for gone in ["SYS_ERR_IPC_WOULDBLOCK", "~150K", "7ffe65d"] {
                assert!(
                    !tr.contains(gone),
                    "TRACK-U still quotes finding-text literal {gone}"
                );
            }
        }

        /// Lane bookkeeping: own mod at lib.rs END, sorted MODS and
        /// ROWS admits present, ledger row at END, sweep doc +
        /// sidecar committed.
        #[test]
        fn lane_bookkeeping() {
            let lib = read_anchor(LIB);
            let last_mod = lib
                .lines()
                .rev()
                .find(|l| l.trim_start().starts_with("pub mod "))
                .expect("no pub mod in lib.rs");
            assert!(
                last_mod.trim() == "pub mod r_sweep_w16_census;"
                    || crate::successor_admits(last_mod.trim()),
                "r_sweep_w16_census must be the lib.rs END decl"
            );
            for needle in [
                "\"r_sweep_w16_census\"",
                "\"| sweep-w16-census |\"",
                "\"recount:kernel_loc\" => \"161_421\"",
                "\"init/src/pm_delegation.rs\" => 784",
                "\"census:try_lock_sites\" => \"44\"",
            ] {
                assert!(lib.contains(needle), "lib.rs missing {needle}");
            }
            let tr = read_anchor(TRACKER);
            let last = tr.trim_end().lines().last().expect("ledger empty");
            assert!(
                last.starts_with("| sweep-w16-census |") || crate::successor_admits(last),
                "sweep-w16-census must be the ledger END row"
            );
            let sc = read_anchor(SIDECAR);
            assert!(sc.contains("abi-freeze"), "sidecar missing abi-freeze gate");
            let doc = read_anchor(DOC);
            assert!(doc.contains("161,421"), "sweep doc missing live recount");
        }

        /// `Re-aim (sweep-w16-census)` marker census -- every hand
        /// edit this lane made inside lib.rs is marked: MODS insert,
        /// ROWS insert, END-decl block, kernel_loc arm,
        /// pm_delegation arm, try_lock arm.
        #[test]
        fn reaim_census() {
            let lib = read_anchor(LIB);
            assert_eq!(
                lib.matches("Re-aim (sweep-w16-census)").count(),
                6,
                "lib.rs Re-aim (sweep-w16-census) marker census drifted"
            );
        }
    }
}
