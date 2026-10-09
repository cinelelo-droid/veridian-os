//! KERNEL-FIX LANE -- `w25-ucv-aliasing` (branched off
//! `origin/wave1/integration` tip `1f5e79d42`): closes audit
//! findings F-PU-2 + F-PU-3 + F-PU-4, the usercopy / fault-recovery
//! / page-table boundary unsafe-invariant violations.
//!
//! F-PU-2 (P1) -- `general_protection_handler` /
//! `page_fault_handler` rewrote `InterruptFrame.rip` through
//! `frame as *const InterruptFrame as *mut InterruptFrame` on a
//! LIVE shared reference -- a stacked-borrows violation. FIX: the
//! handlers take `&mut InterruptFrame`; `interrupt_dispatch` in
//! idt.rs is the asm boundary where exclusive ownership enters
//! (the stub hands the pushed frame's stack slot to dispatch
//! exactly once via rdi). Both casts are gone; `frame.rip` is
//! written through real mutability. `handle_user_fault` /
//! `bounded_stack_dump` / `r01e_note_page_fault` keep `&` (the
//! &mut auto-reborrows).
//!
//! F-PU-3 (P1) -- `usercopy_redirect_target` scanned all four
//! CPUs' `usercopy_recover_rip`/`_start_rip`/`_end_rip` plain-u64
//! fields while remote CPUs published them as three separate GS
//! stores: a data race plus a torn record (recover!=0 with stale
//! bounds). FIX: the triple is `UsercopyRecoveryCell`
//! (repr(transparent) over `AtomicU64`; `offset_of!`-asserted
//! byte-identical at 16/96/104); the copy paths' asm publishes
//! bounds FIRST and `recover_rip` LAST (x86_64 `mov` is an atomic
//! machine store, TSO release); the reader `load(Acquire)`s
//! recover first, then bounds. Scan-all-CPUs is unchanged
//! (F-ARCH-1-6). `PartialEq<u64>`/`Debug` keep the sibling-owned
//! bringup-self-tests asserts in syscall/mod.rs compiling -- they
//! now read atomically (Relaxed).
//!
//! F-PU-4 (P1) -- `table_at(phys) -> &'static mut PageTable`
//! served read-only walks on `&self` (`inspect_page`, `translate`,
//! `audit_active_tables_vs_free_list`): concurrent walks produced
//! overlapping `&mut` to the same table. FIX: `table_at` returns
//! `&'static PageTable` (readers); `table_at_mut` returns
//! `&'static mut PageTable` (writers under PAGE_TABLE_EDIT_LOCK).
//! Call-site census: 17 shared + 21 mut = 38 sites.
//!
//! Evidence: `kernel/logs/fix-w25-ucv-aliasing/` (paired-suite
//! base/head tails + gate transcripts). Lane doc
//! `docs/tracku/FIX_W25_UCV_ALIASING.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-ucv-aliasing.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_ucv_aliasing.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "3c18cb23c";
    const BASE: &str = "1f5e79d42";
    const LANE: &str = "w25-ucv-aliasing";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const SC_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const UC_RS: &str = "kernel/src/mm/usercopy.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_UCV_ALIASING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ucv-aliasing.cmd.txt";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// `(start, end)` line numbers of the fn whose signature line
    /// contains `open` .. the line before the fn whose signature
    /// line contains `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "fn window inverted: {open} .. {next}");
        (start, end)
    }

    /// The flattened body of the window.
    fn fn_body(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        flat(
            &text
                .lines()
                .skip(start - 1)
                .take(end - start)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    // === F-PU-2: no `*const InterruptFrame as *mut` survives; the
    //        #GP/#PF handlers and the dispatch boundary take `&mut`.

    /// Zero shared-ref-to-*mut casts on InterruptFrame in
    /// interrupts.rs; both handlers carry `&mut InterruptFrame`
    /// signatures and write `frame.rip` directly.
    #[test]
    fn fix_pu2_casts_eliminated() {
        let src = read_anchor(INT_RS);
        let f = flat(&src);
        assert!(
            !f.contains("*constInterruptFrameas*mutInterruptFrame"),
            "a *const InterruptFrame as *mut cast survives"
        );
        assert!(
            !f.contains("mutable_frame"),
            "the mutable_frame re-derivation survives"
        );
        for open in [
            "pub extern \"C\" fn general_protection_handler(frame: &mut InterruptFrame)",
            "pub extern \"C\" fn page_fault_handler(frame: &mut InterruptFrame)",
        ] {
            assert!(src.contains(open), "signature lost: {open}");
        }
        assert_eq!(
            f.matches("frame.rip=recover_rip;").count(),
            2,
            "the two redirect writes are not direct &mut writes"
        );
    }

    /// The dispatch contract: idt.rs's `interrupt_dispatch` takes
    /// `&mut InterruptFrame` (exclusive provenance enters at the
    /// asm boundary, never re-derived) and still routes vectors
    /// 13/14 to the two handlers by name.
    #[test]
    fn fix_pu2_dispatch_contract() {
        let src = read_anchor(IDT_RS);
        assert!(
            src.contains("fn interrupt_dispatch(frame: &mut super::interrupts::InterruptFrame)"),
            "interrupt_dispatch did not take &mut InterruptFrame"
        );
        let f = flat(&src);
        for needle in [
            "13=>general_protection_handler(frame)",
            "14=>page_fault_handler(frame)",
        ] {
            assert!(f.contains(needle), "dispatch lost {needle}");
        }
        // The shared-ref read-only callees keep their `&`
        // signatures (pins and callers rely on them).
        let intr = read_anchor(INT_RS);
        let fi = flat(&intr);
        for keep in [
            "fnhandle_user_fault(frame:&InterruptFrame",
            "fnbounded_stack_dump(frame:&InterruptFrame)",
        ] {
            assert!(fi.contains(keep), "{keep} lost its & signature");
        }
    }

    // === F-PU-3: the recovery triple is atomic-typed and is
    //        published bounds-first / recover-last; the reader
    //        Acquires recover first.

    /// CpuLocal's usercopy triple is `UsercopyRecoveryCell`
    /// (repr(transparent) over AtomicU64) with the `offset_of!`
    /// layout proof pinning offsets 16/96/104 byte-identical.
    #[test]
    fn fix_pu3_atomic_cells_and_layout() {
        let src = read_anchor(SC_RS);
        let f = flat(&src);
        assert!(
            f.contains("structUsercopyRecoveryCell(AtomicU64)"),
            "UsercopyRecoveryCell is not an AtomicU64 newtype"
        );
        for field in [
            "pub usercopy_recover_rip: UsercopyRecoveryCell,",
            "pub usercopy_start_rip: UsercopyRecoveryCell,",
            "pub usercopy_end_rip: UsercopyRecoveryCell,",
        ] {
            assert!(src.contains(field), "CpuLocal lost `{field}`");
        }
        // No plain-u64 recovery field survives.
        assert!(
            !f.contains("usercopy_recover_rip:u64"),
            "a plain-u64 recover field survives"
        );
        for off in [
            "offset_of!(CpuLocal,usercopy_recover_rip)==16",
            "offset_of!(CpuLocal,usercopy_start_rip)==96",
            "offset_of!(CpuLocal,usercopy_end_rip)==104",
        ] {
            assert!(f.contains(off), "layout assert lost: {off}");
        }
    }

    /// The reader: `load(Ordering::Acquire)` on recover_rip first,
    /// then the bounds -- inside `usercopy_redirect_target`, and
    /// the all-CPU scan (`locals.iter()`) is preserved (F-ARCH-1-6).
    #[test]
    fn fix_pu3_reader_acquire_first() {
        let src = read_anchor(INT_RS);
        let f = src
            .find("fn usercopy_redirect_target(")
            .expect("usercopy_redirect_target moved");
        let body = &src[f..(f + 2600).min(src.len())];
        assert!(
            body.contains("for cl in locals.iter()"),
            "the all-CPU slot scan is gone"
        );
        let rec = body
            .find("usercopy_recover_rip.load(Ordering::Acquire)")
            .expect("recover_rip Acquire load gone");
        let start = body
            .find("usercopy_start_rip.load(Ordering::Acquire)")
            .expect("start_rip Acquire load gone");
        let end = body
            .find("usercopy_end_rip.load(Ordering::Acquire)")
            .expect("end_rip Acquire load gone");
        assert!(
            rec < start && rec < end,
            "recover_rip no longer Acquires before the bounds"
        );
        // The disarmed sentinel shape survives.
        assert!(body.contains("recover_rip != 0"), "sentinel check gone");
    }

    /// The publishers: in each copy routine's arm block the bounds
    /// stores (gs:[96], gs:[104]) come textually BEFORE the recover
    /// store (gs:[16]); disarm still clears gs:[16] first. Two arm
    /// sites (copy_from_user + copy_to_user).
    #[test]
    fn fix_pu3_publish_bounds_then_recover() {
        let src = read_anchor(UC_RS);
        let f = flat(&src);
        assert_eq!(
            f.matches("\"movgs:[96],r8\"").count(),
            2,
            "start-bound store missing in a copy path"
        );
        assert_eq!(
            f.matches("\"movgs:[104],r9\"").count(),
            2,
            "end-bound store missing in a copy path"
        );
        assert_eq!(
            f.matches("\"movgs:[16],rdx\"").count(),
            2,
            "recover store missing in a copy path"
        );
        // Order within each asm arm block: bounds before recover.
        let mut pos = 0usize;
        for n in 0..2 {
            let b96 = f[pos..]
                .find("\"movgs:[96],r8\"")
                .map(|i| pos + i)
                .expect("gs:[96] store gone");
            let b104 = f[b96..]
                .find("\"movgs:[104],r9\"")
                .map(|i| b96 + i)
                .expect("gs:[104] store gone");
            let rec = f[b104..]
                .find("\"movgs:[16],rdx\"")
                .map(|i| b104 + i)
                .expect("gs:[16] store gone after bounds");
            assert!(b96 < b104 && b104 < rec, "arm order violated (site {n})");
            pos = rec;
        }
    }

    // === F-PU-4: table_at is the shared reader variant;
    //        table_at_mut serves writers under the edit lock.

    /// Both helpers exist with the right signatures; every
    /// `table_at_mut` call is a write site under
    /// PAGE_TABLE_EDIT_LOCK (the SAFETY line says so).
    #[test]
    fn fix_pu4_table_at_split() {
        let src = read_anchor(VMM_RS);
        let f = flat(&src);
        assert!(
            f.contains("unsafefntable_at(phys:PhysAddr)->&'staticPageTable"),
            "shared-reader table_at signature missing"
        );
        assert!(
            f.contains("unsafefntable_at_mut(phys:PhysAddr)->&'staticmutPageTable"),
            "writer table_at_mut signature missing"
        );
        assert!(
            f.contains("PAGE_TABLE_EDIT_LOCK"),
            "the edit-lock exclusivity justification is gone"
        );
        // Census: 17 shared-reader sites + 21 writer sites = 38.
        assert_eq!(
            f.matches("Self::table_at_mut(").count(),
            21,
            "writer-site census drifted"
        );
        assert_eq!(
            f.matches("Self::table_at(").count(),
            17,
            "reader-site census drifted"
        );
    }

    /// `inspect_page` -- the cited read-only caller -- uses ONLY
    /// the shared variant: four `Self::table_at(` walks, zero
    /// `table_at_mut` inside its window.
    #[test]
    fn fix_pu4_inspect_page_shared() {
        let src = read_anchor(VMM_RS);
        let body = fn_body(
            &src,
            "pub fn inspect_page(",
            "pub fn audit_active_tables_vs_free_list(",
        );
        assert_eq!(
            body.matches("Self::table_at(").count(),
            4,
            "inspect_page no longer walks four shared tables"
        );
        assert!(
            !body.contains("table_at_mut("),
            "inspect_page took the mut variant"
        );
    }

    // === Findings + bookkeeping: the ledger, the tracker row,
    //        the sorted admits, the doc, and the grant scope.

    /// The audit ledger names F-PU-2/F-PU-3/F-PU-4 ->
    /// w25-ucv-aliasing; the lane doc dispositions all three;
    /// TRACK-U lands the lane row.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor("docs/tracku/AUDIT_FINDINGS.md");
        for id in ["F-PU-2", "F-PU-3", "F-PU-4"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("w25-ucv-aliasing"), "{id} row lost the lane");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-PU-2", "F-PU-3", "F-PU-4"] {
            assert!(doc.contains(id), "lane doc lost {id}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-ucv-aliasing |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-ucv-aliasing"), "row lost the branch");
        assert!(row.contains("F-PU"), "row lost the findings");
    }

    /// kernel/src delta == the grant files + idt.rs (the dispatch
    /// contract -- the asm boundary edit F-PU-2 prescribes).
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let src = diff_names(&["kernel/src"]);
        let mut sorted = src.clone();
        sorted.sort();
        let mut want: Vec<String> = [INT_RS, IDT_RS, SC_RS, UC_RS, VMM_RS]
            .iter()
            .map(|s| s.to_string())
            .collect();
        want.sort();
        assert_eq!(
            sorted, want,
            "kernel/src touched outside the grant: {src:?}"
        );
    }

    /// The declared file set inside the lane window: kernel/src
    /// grant + the dispatch-contract idt.rs edit only -- the
    /// pin/bookkeeping/evidence commits sit above LANE_HEAD by
    /// convention.
    #[test]
    fn fix_declared_files_only() {
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == INT_RS
                || p == IDT_RS
                || p == SC_RS
                || p == UC_RS
                || p == VMM_RS
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == ".gitignore"
                || p == "docs/tracku/AUDIT_FINDINGS.md"
                || p.starts_with("kernel/logs/fix-w25-ucv-aliasing/")
                // Re-aimed sibling pins whose frozen needles
                // pointed at pre-fix shapes.
                || p.starts_with("kernel/tests/r01a-host/src/")
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row,
    /// doc/sidecar presence, and US-ASCII on every authored
    /// surface.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-ucv-aliasing |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-ucv-aliasing |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_ucv_aliasing;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_ucv_aliasing;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_ucv_aliasing\""), "MODS admit");
        assert!(lib.contains("\"| w25-ucv-aliasing |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_vfs_mock" <
        // "r_fix_w25_ucv_aliasing" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_w25_ucv_aliasing\"");
        let prev = line_idx(&lib, "\"r_fix_vfs_mock\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-tmr6-fixes |" <
        // "| w25-ucv-aliasing |" < "| w25-udp-datagram |".
        let my_row = line_idx(&lib, "\"| w25-ucv-aliasing |\"");
        let prev_row = line_idx(&lib, "\"| w25-tmr6-fixes |\"");
        let next_row = line_idx(&lib, "\"| w25-udp-datagram |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-PU-2", "F-PU-3", "F-PU-4", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_ucv_aliasing") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
