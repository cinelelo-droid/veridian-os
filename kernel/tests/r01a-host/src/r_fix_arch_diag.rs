//! KERNEL-FIX LANE -- `w25-arch-diag` (branched off
//! `origin/wave1/integration` tip `b02ff4228`): closes audit
//! findings F-ARCH-A2 + F-ARCH-A3 (+ F-INT-03, the same-class
//! NMI-site duplicate) inside `kernel/src/arch/x86_64/interrupts.rs`.
//!
//! F-ARCH-A2 (P2) -- the #GP diagnostic stack dump ran
//! `*(addr as *const u64)` on rsp-derived addresses under a bare
//! `addr >= 0xffff_8000_0000_0000` numeric check: a higher-half
//! hole is a #PF inside the #GP handler = double fault, every
//! diagnostic lost. FIX: new `bounded_stack_dump` helper walks
//! only bytes sharing the live InterruptFrame's own stack page
//! -- the page the CPU provably mapped pushing the frame. The
//! identical copy of the loop in #UD and #PF rode the same
//! hazard and now calls the same helper (same class, same file,
//! inside the grant). Residual risk class documented in-source:
//! no exported helper names the current kernel stack's full
//! bounds (KERNEL_STACKS / CORE_IST_STACKS / CORE_KERNEL_STACKS
//! are module-private), so the bound is the frame's page, not
//! the stack -- a boundary-hugging rsp truncates the dump, an
//! rsp naming a different page yields zero rows; both lose
//! diagnostics, never a second fault.
//!
//! F-ARCH-A3 (P2, = F-INT-03) -- `nmi_handler`,
//! `double_fault_handler` and `machine_check_handler` called
//! `serial_println!`, which takes the SERIAL mutex: an IST-
//! delivered exception preempting a serial critical section
//! deadlocked with no record. FIX: all three handlers emit
//! end-to-end through the existing lock-free `emergency_write_*`
//! path (the #PF/#DF preamble idiom) -- no new serial surface,
//! zero bytes outside interrupts.rs.
//!
//! Evidence: `kernel/logs/w25-arch-diag/` (paired-suite logs +
//! gate transcripts). kernel/src grant: `interrupts.rs` + the
//! bounded-read helper it carries ONLY. Lane doc
//! `docs/tracku/W25_ARCH_DIAG.md`; sidecar
//! `kernel/logs/solo-integration/w25-arch-diag.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_arch_diag.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "f9c14064e";
    const BASE: &str = "b02ff4228";
    const LANE: &str = "w25-arch-diag";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ARCH_DIAG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-arch-diag.cmd.txt";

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

    // === F-ARCH-A2: the stack walk is bounded to the live
    //        InterruptFrame's own (provably-mapped) page.

    /// `bounded_stack_dump` exists, carries the frame-page bound,
    /// and keeps the lane marker -- the read gate is the page the
    /// CPU just pushed the InterruptFrame onto.
    #[test]
    fn fix_a2_bounded_read_present() {
        let src = read_anchor(INT_RS);
        let body = fn_body(
            &src,
            "fn bounded_stack_dump(",
            "pub extern \"C\" fn divide_error_handler(",
        );
        assert!(
            body.contains("letframe_page=(frameas*constInterruptFrameasu64)&!0xfff"),
            "the frame-page anchor moved"
        );
        assert!(
            body.contains("addr>=0xffff_8000_0000_0000&&(addr&!0xfff)==frame_page"),
            "the bounded read lost the frame-page clause"
        );
        assert!(
            body.contains("unsafe{*(addras*constu64)}"),
            "the bounded read's deref is absent"
        );
        let (start, _end) = fn_window(
            &src,
            "fn bounded_stack_dump(",
            "pub extern \"C\" fn divide_error_handler(",
        );
        let header = src.lines().take(start).collect::<Vec<_>>().join("\n");
        assert!(
            header.contains("w25-arch-diag"),
            "lane marker absent at the helper"
        );
    }

    /// Every former raw-deref dump site (#UD, #GP, #PF) delegates
    /// to the helper, and the raw `*(addr as *const u64)` read of
    /// an rsp-derived address exists nowhere outside it -- the
    /// file carries exactly one such deref, inside the bounded
    /// window.
    #[test]
    fn fix_a2_all_dumps_bounded() {
        let src = read_anchor(INT_RS);
        for (open, next) in [
            (
                "pub extern \"C\" fn invalid_opcode_handler(",
                "pub extern \"C\" fn device_not_available_handler(",
            ),
            (
                "pub extern \"C\" fn general_protection_handler(",
                "pub extern \"C\" fn page_fault_handler(",
            ),
            (
                "pub extern \"C\" fn page_fault_handler(",
                "pub extern \"C\" fn x87_fpu_handler(",
            ),
        ] {
            let body = fn_body(&src, open, next);
            assert!(
                body.contains("bounded_stack_dump(frame)"),
                "{open} lost the bounded dump call"
            );
            assert!(
                !body.contains("unsafe{*(addras*constu64)}"),
                "{open} still derefs an rsp-derived address raw"
            );
        }
        // Exactly one raw deref survives, inside the helper --
        // prose may quote the literal, the unsafe{} form is the call.
        assert_eq!(
            flat(&src).matches("unsafe{*(addras*constu64)}").count(),
            1,
            "the raw rsp-derived deref is no longer confined to the helper"
        );
    }

    // === F-ARCH-A3 (+ F-INT-03): NMI/#DF/#MC never take the
    //        SERIAL mutex -- the whole record rides the lock-free
    //        emergency_write_* path.

    /// All three IST-delivered handler bodies are free of the
    /// locked `crate::serial_println!`/`crate::serial_print!`
    /// call path and carry `emergency_write_*` calls instead.
    #[test]
    fn fix_a3_ist_handlers_lockfree() {
        let src = read_anchor(INT_RS);
        for (open, next) in [
            (
                "pub extern \"C\" fn nmi_handler(",
                "pub extern \"C\" fn breakpoint_handler(",
            ),
            (
                "pub extern \"C\" fn double_fault_handler(",
                "pub extern \"C\" fn invalid_tss_handler(",
            ),
            (
                "pub extern \"C\" fn machine_check_handler(",
                "pub extern \"C\" fn simd_fp_handler(",
            ),
        ] {
            let body = fn_body(&src, open, next);
            assert!(
                !body.contains("crate::serial_println") && !body.contains("crate::serial_print"),
                "{open} still calls the locked serial path"
            );
            assert!(
                body.contains("emergency_write_str"),
                "{open} lost the lock-free diagnostic"
            );
        }
    }

    /// The lock-free records still carry the diagnostic fields
    /// the locked prints did: NMI/#MC emit rip; #DF emits
    /// rip+rsp+cs+rflags+error_code.
    #[test]
    fn fix_a3_records_keep_fields() {
        let src = read_anchor(INT_RS);
        let nmi = fn_body(
            &src,
            "pub extern \"C\" fn nmi_handler(",
            "pub extern \"C\" fn breakpoint_handler(",
        );
        assert!(
            nmi.contains("emergency_write_hex(frame.rip)"),
            "NMI lost the rip field"
        );
        let df = fn_body(
            &src,
            "pub extern \"C\" fn double_fault_handler(",
            "pub extern \"C\" fn invalid_tss_handler(",
        );
        for field in [
            "frame.rip",
            "frame.rsp",
            "frame.cs",
            "frame.rflags",
            "frame.error_code",
        ] {
            assert!(
                df.contains(&format!("emergency_write_hex({field})")),
                "#DF lost the {field} field"
            );
        }
        let mc = fn_body(
            &src,
            "pub extern \"C\" fn machine_check_handler(",
            "pub extern \"C\" fn simd_fp_handler(",
        );
        assert!(
            mc.contains("emergency_write_hex(frame.rip)"),
            "#MC lost the rip field"
        );
    }

    // === Findings + bookkeeping: the ledger, the tracker row,
    //        the sorted admits, the doc, and the grant scope.

    /// The audit ledger names F-ARCH-A2/F-ARCH-A3/F-INT-03 ->
    /// w25-arch-diag; the lane doc dispositions all three;
    /// TRACK-U lands the lane row.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor("docs/tracku/AUDIT_FINDINGS.md");
        for id in ["F-ARCH-A2", "F-ARCH-A3", "F-INT-03"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("w25-arch-diag"), "{id} row lost the lane");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-ARCH-A2", "F-ARCH-A3", "F-INT-03"] {
            assert!(doc.contains(id), "lane doc lost {id}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-arch-diag |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-arch-diag"), "row lost the branch");
        assert!(row.contains("F-ARCH"), "row lost the findings");
    }

    /// kernel/src delta == [arch/x86_64/interrupts.rs] -- the
    /// grant is this file plus the bounded-read helper it carries,
    /// nothing else.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let src = diff_names(&["kernel/src"]);
        assert_eq!(
            src,
            vec!["kernel/src/arch/x86_64/interrupts.rs".to_string()],
            "kernel/src touched outside interrupts.rs: {src:?}"
        );
    }

    /// The declared file set inside the lane window: kernel/src
    /// only -- the pin/bookkeeping/evidence commits sit above
    /// LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == INT_RS
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == ".gitignore"
                || p.starts_with("kernel/logs/w25-arch-diag/")
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + pair-adjacent ROWS + END
    /// decl with the successor_admits hatch), the TRACK-U END
    /// row, doc/sidecar presence, and US-ASCII on every
    /// authored surface.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-arch-diag |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-arch-diag |"))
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
            last_mod == "pub mod r_fix_arch_diag;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_fix_arch_diag;"), "lane decl absent");
        assert!(lib.contains("\"r_fix_arch_diag\""), "MODS admit");
        assert!(lib.contains("\"| w25-arch-diag |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_arch_diag" < "r_fix_w25_dma_record".
        let mine = line_idx(&lib, "\"r_fix_arch_diag\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fix_w25_dma_record\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-acpi-poweroff-rev |" <
        // "| w25-arch-diag |" < "| w25-aio |".
        let my_row = line_idx(&lib, "\"| w25-arch-diag |\"");
        let prev_row = line_idx(&lib, "\"| w25-acpi-poweroff-rev |\"");
        let next_row = line_idx(&lib, "\"| w25-aio |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-ARCH-A2", "F-ARCH-A3", "F-INT-03", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_arch_diag") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
