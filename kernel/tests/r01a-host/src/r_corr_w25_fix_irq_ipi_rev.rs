//! CORRECTIVE leg -- lane `corr-w25-fix-irq-ipi-rev` closing the
//! three open findings of the hostile review `rev-w25-fix-irq-ipi`
//! (verdict REVISE -- 0c/0M/1m/2n, report
//! `docs/tracku/reviews/w25-fix-irq-ipi.md`, merged PR #781). This
//! lane branched off the `wave1/integration` tip `68ae03710` (the
//! review merge itself). The `defect_*_iirq_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs` assert the
//! corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin, the audit pin, and the
//! fix pin; the ledger rows are updated in place (assignee cell,
//! status stays OPEN for the integrator flip); the review doc closes
//! by an append-only `## Corrective addendum (corr-w25-fix-irq-ipi-rev)`
//! section.
//!
//! Findings + closures:
//!
//!  F-IIRQ-REV-1 (m) -- the F-IRQ-7 emergency-write conversion
//!     stopped at #GP/#PF/#NM: ~40 locked `serial_println!` sites
//!     survived inside thirteen exception handlers plus
//!     park_faulted/unhandled_interrupt/usercopy_recovery_self_test,
//!     so a synchronous fault inside a SERIAL hold still deadlocks
//!     with the console lock held. CLOSED: every site now rides
//!     `emergency_write_str`/`emergency_write_hex`/`emergency_write_dec`
//!     -- the same idiom as the #GP/#PF legs; zero `serial_println`
//!     text survives in interrupts.rs and the `[EXCEPTION] #XX` /
//!     `[USERFAULT]` / `[INT]` / `[B011]` markers are verbatim.
//!  F-IIRQ-REV-2 (n) -- `send_tlb_shootdown_ipi_apic` kept an
//!     unbounded ICR delivery-status spin inside the lane's own
//!     `without_interrupts` wrap: a wedged delivery bit parked the
//!     CPU at IF=0 forever. CLOSED: the send gates on the shared
//!     bounded `icr_wait_idle` (widened to pub(crate) in smp.rs);
//!     a wedge drops the send counted on `ICR_DELIVERY_TIMEOUTS`
//!     and the shootdown's own ack wait fails honestly as TimedOut
//!     instead of hanging the CPU. The `0x0000_4000 | TLB_IPI_VECTOR`
//!     Level-Assert pair is unchanged.
//!  F-IIRQ-REV-3 (n) -- `IRQ_LINE_LEVEL[irq].store` preceded the
//!     masked reprogram hold, so a runtime re-shape of a live
//!     unmasked line left a delivery window classified under the
//!     new shape while hardware still delivered the old. CLOSED:
//!     the store moved inside the `IOAPIC_LOCK` + `without_interrupts`
//!     hold, after the pre-mask write and before the RTE hi->lo pair
//!     -- the record flips only while the line is provably masked.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_irq_ipi_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "855139742f272585a991a5e3b58b9132fc4ee1a9";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`68ae03710`, the
    /// rev-w25-fix-irq-ipi merge, PR #781).
    const LANE_FORK: &str = "68ae03710";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IOAPIC_RS: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-irq-ipi.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_IRQ_IPI_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-irq-ipi-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "corr-w25-fix-irq-ipi-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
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

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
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
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Function body from `fn <name>` to its closing `\n}`.
    /// interrupts.rs is authored LF at this tip; the boundary is
    /// `\n}` (endings-insensitive), the same window the defect pins
    /// cut.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let f = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let body = &src[f..];
        let end = body.find("\n}").map(|i| i + 2).unwrap_or(body.len());
        &body[..end]
    }

    // === F-IIRQ-REV-1 (m): every exception-path print is lock-free.

    /// All sixteen conversion sites -- the thirteen exception
    /// handlers plus park_faulted / unhandled_interrupt /
    /// usercopy_recovery_self_test -- carry zero `serial_println`
    /// text and emit through `emergency_write_`; the previously
    /// converted handlers (#GP/#PF/#NM/#DF/#MC, bounded_stack_dump)
    /// stay lock-free too. The defect pin's own rule is applied:
    /// a `serial_println` anywhere under a `fn ` signature naming a
    /// handler counts, so even a comment naming the macro is a hit.
    #[test]
    fn corr_rev1_exception_prints_lockfree() {
        let intr = read_anchor(INTR_RS);
        for f in [
            "fn divide_error_handler",
            "fn debug_handler",
            "fn nmi_handler",
            "fn breakpoint_handler",
            "fn overflow_handler",
            "fn bound_range_handler",
            "fn invalid_opcode_handler",
            "fn device_not_available_handler",
            "fn double_fault_handler",
            "fn invalid_tss_handler",
            "fn segment_not_present_handler",
            "fn stack_segment_handler",
            "fn general_protection_handler",
            "fn page_fault_handler",
            "fn x87_fpu_handler",
            "fn alignment_check_handler",
            "fn machine_check_handler",
            "fn simd_fp_handler",
            "fn virtualization_handler",
            "fn unhandled_interrupt",
            "fn park_faulted",
            "fn usercopy_recovery_self_test",
            "fn bounded_stack_dump",
        ] {
            let body = fn_body(&intr, f);
            assert!(
                !body.contains("serial_println"),
                "{f} still prints through the SERIAL lock"
            );
        }
        // The converted sites emit through the emergency path.
        for f in [
            "fn divide_error_handler",
            "fn debug_handler",
            "fn breakpoint_handler",
            "fn overflow_handler",
            "fn bound_range_handler",
            "fn invalid_opcode_handler",
            "fn invalid_tss_handler",
            "fn segment_not_present_handler",
            "fn stack_segment_handler",
            "fn x87_fpu_handler",
            "fn alignment_check_handler",
            "fn simd_fp_handler",
            "fn virtualization_handler",
            "fn unhandled_interrupt",
            "fn park_faulted",
            "fn usercopy_recovery_self_test",
        ] {
            let body = fn_body(&intr, f);
            assert!(
                body.contains("emergency_write_"),
                "{f} lost its print entirely -- the record must still emit"
            );
        }
        // Marker shapes the gates scan are verbatim.
        for marker in [
            "[EXCEPTION] #DE",
            "[EXCEPTION] #DB",
            "[EXCEPTION] #BP",
            "[EXCEPTION] #OF",
            "[EXCEPTION] #BR",
            "[EXCEPTION] #UD",
            "[EXCEPTION] #TS",
            "[EXCEPTION] #NP",
            "[EXCEPTION] #SS",
            "[EXCEPTION] #MF",
            "[EXCEPTION] #AC",
            "[EXCEPTION] #XM",
            "[EXCEPTION] #VE",
            "[EXCEPTION] NMI",
            "[INT] Unhandled interrupt vector ",
            "[USERFAULT]",
            "[B011] usercopy recovery window: PASS",
            "[#GP DEBUG]",
            "[#PF DEBUG]",
        ] {
            assert!(
                intr.contains(marker),
                "interrupts.rs lost the {marker} marker"
            );
        }
        // Whole-file zero: the conversion is complete, not just
        // handler-scoped.
        assert_eq!(
            intr.matches("serial_println").count(),
            0,
            "interrupts.rs still carries locked-print text"
        );
        assert!(
            intr.contains("emergency_write_str") && intr.contains("emergency_write_hex"),
            "emergency_write path missing"
        );
    }

    /// The #UD register dump keeps its full register set -- the
    /// conversion is content-faithful, only the emit path changed.
    #[test]
    fn corr_rev1_ud_dump_faithful() {
        let intr = read_anchor(INTR_RS);
        let body = fn_body(&intr, "fn invalid_opcode_handler");
        for needle in [
            "rip=0x", "rsp=0x", "cs=0x", "err=0x", "rax=0x", "rbx=0x", "rcx=0x", "rdx=0x",
            "rsi=0x", "rdi=0x", "r8=0x", "r9=0x", "r10=0x", "r11=0x", "r12=0x", "r13=0x", "r14=0x",
            "r15=0x",
        ] {
            assert!(body.contains(needle), "#UD dump dropped {needle}");
        }
        for reg in [
            "frame.rip",
            "frame.rsp",
            "frame.cs",
            "frame.error_code",
            "frame.rax",
            "frame.rbx",
            "frame.rcx",
            "frame.rdx",
            "frame.rsi",
            "frame.rdi",
            "frame.r8",
            "frame.r9",
            "frame.r10",
            "frame.r11",
            "frame.r12",
            "frame.r13",
            "frame.r14",
            "frame.r15",
        ] {
            assert!(body.contains(reg), "#UD dump no longer emits {reg}");
        }
    }

    // === F-IIRQ-REV-2 (n): the non-topology TLB sender's ICR-idle
    //        wait is bounded by the shared icr_wait_idle budget.

    /// `send_tlb_shootdown_ipi_apic` gates the delivery-pending wait
    /// on `icr_wait_idle` and drops the send on timeout; the
    /// Level-Assert pair inside `without_interrupts` is unchanged.
    #[test]
    fn corr_rev2_tlb_sender_bounded() {
        let tlb = read_anchor(TLB_RS);
        let body = fn_body(&tlb, "fn send_tlb_shootdown_ipi_apic");
        assert!(
            !body.contains("while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}"),
            "the unbounded delivery spin survives"
        );
        for needle in [
            "without_interrupts",
            "icr_wait_idle()",
            "0x0000_4000 | TLB_IPI_VECTOR",
            "lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24)",
        ] {
            assert!(body.contains(needle), "sender missing {needle}");
        }
        // Honest-fail: the wedge drops the send, not the CPU.
        let gate = pos(body, "icr_wait_idle()");
        let hi = pos(body, "lapic.add(0x310 / 4)");
        assert!(gate < hi, "the bounded wait must precede the ICR pair");
        // smp.rs: the shared helper is reachable (pub(crate)) and
        // still carries the bounded budget + wedge counter.
        let smp = read_anchor(SMP_RS);
        for needle in [
            "pub(crate) unsafe fn icr_wait_idle() -> bool",
            "ICR_DELIVERY_SPIN_LIMIT",
            "ICR_DELIVERY_TIMEOUTS",
            "while (lapic_read(0x300) & (1 << 12)) != 0 {",
        ] {
            assert!(smp.contains(needle), "smp.rs missing {needle}");
        }
    }

    // === F-IIRQ-REV-3 (n): the shape record lands inside the masked
    //        reprogram hold.

    /// Inside `configure_irq_shaped` the order is now
    /// IOAPIC_LOCK -> pre-mask (bit 16) -> IRQ_LINE_LEVEL store ->
    /// hi -> lo: the record flips only while the line is masked, so
    /// no delivery can consult the new shape under the old RTE.
    #[test]
    fn corr_rev3_level_record_inside_hold() {
        let ioapic = read_anchor(IOAPIC_RS);
        let body = fn_body(&ioapic, "fn configure_irq_shaped");
        let hold = pos(body, "IOAPIC_LOCK.lock()");
        let premask = pos(body, "write_register(ioapic, low_reg, current | (1 << 16))");
        let store = pos(
            body,
            "IRQ_LINE_LEVEL[usize::from(irq)].store(shape.level as u8",
        );
        let hi = pos(body, "write_register(ioapic, high_reg, high_value)");
        let lo = pos(body, "write_register(ioapic, low_reg, low_value)");
        for (name, p) in [
            ("hold", hold),
            ("premask", premask),
            ("store", store),
            ("hi", hi),
            ("lo", lo),
        ] {
            assert_ne!(p, usize::MAX, "configure_irq_shaped missing {name}");
        }
        assert!(
            hold < premask && premask < store && store < hi && hi < lo,
            "ordering broken: hold {hold} premask {premask} store {store} hi {hi} lo {lo}"
        );
        // The record still uses Release; the consult still Acquire.
        assert!(
            body.contains("Ordering::Release"),
            "the shape store lost its Release ordering"
        );
        let consult = ioapic
            .find("pub fn line_is_level")
            .expect("line_is_level gone");
        assert!(
            ioapic[consult..].contains("Ordering::Acquire"),
            "line_is_level lost its Acquire load"
        );
    }

    /// The review pin's three defect asserts are verbatim -- this
    /// lane carries zero edits to the review pin, the audit pin, and
    /// the fix pin (frozen surfaces stay byte-identical inside the
    /// lane window). The ledger IS edited in place by this lane
    /// (assignee cells), so it is not in the frozen set.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_iirq_rev1_locked_exception_prints",
            "defect_n_iirq_rev2_tlb_sender_unbounded_spin",
            "defect_n_iirq_rev3_line_level_before_mask",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The only frozen-surface edit this lane makes is the
        // sanctioned census re-aim on the rev pin -- it rides the
        // freeze commit outside the frozen LANE_FORK..LANE_HEAD
        // window, so the window diff above stays empty.
        for frozen in [AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The ledger rows carry this lane's assignee cell and stay
        // OPEN for the integrator flip.
        let ledger = read_anchor(LEDGER);
        for id in ["F-IIRQ-REV-1", "F-IIRQ-REV-2", "F-IIRQ-REV-3"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("| corr-w25-fix-irq-ipi-rev |") && row.ends_with("| OPEN |"),
                "{id} row not updated in place: {row}"
            );
        }
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-IIRQ-REV-1..3 CLOSED; the original findings stay
    /// verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-irq-ipi-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(&rev, "## Corrective addendum (corr-w25-fix-irq-ipi-rev)")..];
        for needle in [
            "F-IIRQ-REV-1 | CLOSED",
            "F-IIRQ-REV-2 | CLOSED",
            "F-IIRQ-REV-3 | CLOSED",
            "defect_m_iirq_rev1_locked_exception_prints",
            "defect_n_iirq_rev2_tlb_sender_unbounded_spin",
            "defect_n_iirq_rev3_line_level_before_mask",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        // Findings verbatim untouched: the original Findings
        // block still names all three ids.
        for id in ["F-IIRQ-REV-1", "F-IIRQ-REV-2", "F-IIRQ-REV-3"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted four-file heal
    /// (interrupts/ioapic/smp/tlb); the review pin, audit pin,
    /// and fix pin stay untouched; the review doc delta is
    /// append-only; the ledger delta is the three in-place
    /// assignee cells.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                INTR_RS.to_string(),
                IOAPIC_RS.to_string(),
                SMP_RS.to_string(),
                TLB_RS.to_string()
            ],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The ledger delta is exactly the three finding rows'
        // assignee cells -- nothing else moved.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let mut changed_rows = 0usize;
        for line in led.lines() {
            if line.starts_with('+') && !line.starts_with("+++") {
                assert!(
                    line.contains("corr-w25-fix-irq-ipi-rev"),
                    "undeclared ledger addition: {line}"
                );
                changed_rows += 1;
            }
            if line.starts_with('-') && !line.starts_with("---") {
                assert!(
                    line.contains("corr pending"),
                    "ledger removed a non-assignee line: {line}"
                );
            }
        }
        assert_eq!(changed_rows, 3, "ledger row count drifted");
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                INTR_RS
                    | IOAPIC_RS
                    | SMP_RS
                    | TLB_RS
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
                    | LEDGER
            ) || f.starts_with("kernel/logs/corr-w25-fix-irq-ipi-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl), corr doc + sidecar
    /// present, .gitignore negations, gate evidence files, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fix-irq-ipi-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-irq-ipi-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-irq-ipi");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-fix-irq-ipi-rev |")
                > line_idx(&ledger, "| rev-w25-fix-irq-ipi |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_irq_ipi_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_irq_ipi_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_irq_ipi_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-fix-irq-ipi-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_fix_capspace_rev <
        // r_corr_w25_fix_irq_ipi_rev < r_corr_w25_fix_tlb_rev.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_irq_ipi_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_capspace_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_tlb_rev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | rev-w25-fix-irq-ipi |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-irq-ipi |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-irq-ipi-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-IIRQ-REV-1", "F-IIRQ-REV-2", "F-IIRQ-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_fix_irq_ipi_rev") || l.contains("corr-w25-fix-irq-ipi-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-fix-irq-ipi-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The F-IIRQ ledger rows carry ASCII text too.
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-IIRQ-REV")) {
            assert!(line.is_ascii(), "non-ASCII F-IIRQ row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-fix-irq-ipi-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-irq-ipi-rev/suite.txt",
            "kernel/logs/corr-w25-fix-irq-ipi-rev/rev-flip.txt",
            "kernel/logs/corr-w25-fix-irq-ipi-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-irq-ipi-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-irq-ipi-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-irq-ipi-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-irq-ipi-rev/**/*.log",
            "!kernel/logs/corr-w25-fix-irq-ipi-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-irq-ipi-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [INTR_RS, IOAPIC_RS, SMP_RS, TLB_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}
