//! CORRECTIVE leg -- lane `corr-w25-mm` closing all five OPEN
//! findings of the deep hostile static audit `w25-audit-mm`
//! (verdict 0c/0M/3m/2n, doc `docs/tracku/AUDIT_MM.md`, ledger
//! rows `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-mm
//! findings`, PR #882 merge `6182be939`) on `kernel/src/mm/`.
//! This lane branched off the `wave1-integration` tip `6182be939`.
//! The five armed defect asserts in
//! `kernel/tests/r01a-host/src/r_audit_mm.rs` name the healed
//! shapes; this module re-derives each healed state host-side.
//! Zero edits inside the frozen lane window to any other pin file;
//! the paired audit pin's live-census + healed-site re-aims ride
//! the freeze commit above LANE_HEAD under `Re-aim
//! (corr-w25-mm)` tags; the audit doc's frozen content stays
//! byte-verbatim (append-only addendum). The five `| F-MM-* |`
//! ledger rows flip `| fix lane pending | OPEN |` ->
//! `| corr-w25-mm | MERGED |` (assignee + status cells only).
//!
//! Findings + closures:
//!
//!  F-MM-1 (m) -- `PhysFrame::from_number` wrapped the frame-number
//!     multiply, and `PhysAddr::new`'s 52-bit mask then turned the
//!     wrap into a plausible low physical page: a huge `n` silently
//!     aliased memory it never named. CLOSED: `n.checked_mul
//!     (PAGE_SIZE)` gated on the 52-bit physical space -- an
//!     unnameable frame number panics instead of aliasing.
//!  F-MM-2 (m) -- the direct-map conversions added/subtracted
//!     `DIRECT_MAP_OFFSET` unchecked: `VirtAddr::to_phys`
//!     underflowed for any VA below the direct-map base and
//!     `PhysAddr::to_virt` overflowed past u64::MAX, so the
//!     documented "Panics" never fired. CLOSED: both reuse the
//!     file's own `checked_to_phys`/`checked_to_virt` and panic
//!     honestly on refusal.
//!  F-MM-3 (m) -- the non-topology `send_tlb_shootdown_ipi_apic`
//!     swallowed an `icr_wait_idle` timeout via a bare `return;`:
//!     the caller proceeded to `WaitingForAcks`, so a healthy
//!     remote that was never IPI'd burned the ack deadline and was
//!     quarantined as if dead. CLOSED: the drop propagates
//!     `Err(TlbShootdownError::UnsupportedCpu)` like the topology
//!     arm and the caller faults the request.
//!  F-MM-4 (n) -- `unquarantine_tlb_cpu` cleared the quarantine
//!     bit unconditionally after setting ONLINE before the flush:
//!     a concurrent `mark_tlb_cpu_offline` inside the window had
//!     its terminal eviction record silently erased. CLOSED: the
//!     clear is gated on the CPU still being ONLINE, and a post-clear
//!     re-check re-arms the record for a mark observed mid-window.
//!  F-MM-5 (n) -- `PhysAddr::align_up`/`align_up_to` and
//!     `VirtAddr::align_up` added the round-up bias unchecked,
//!     wrapping to 0 for addresses near u64::MAX. CLOSED: each
//!     site runs `self.0.checked_add(...)` and panics honestly on
//!     refusal -- the R-INIT-REV-1-1 class closed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mm.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "8847dd807";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`6182be939`, the
    /// w25-audit-mm merge / PR #882).
    const LANE_FORK: &str = "6182be939";
    const ADDRESS_RS: &str = "kernel/src/mm/address.rs";
    const FRAME_RS: &str = "kernel/src/mm/frame.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_MM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MM.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_mm.rs";
    /// The sanctioned `Re-aim (corr-w25-mm)` surface: the paired
    /// audit pin only -- its live-census record cells and the
    /// healed-site verbatim re-anchor. No third-party pin's
    /// needles named the pre-heal literals (checked: the
    /// `send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu]...)` call
    /// literal, `QUARANTINED_TLB_CPUS.fetch_and`, `mark`'s
    /// rec-then-clr order, `icr_wait_idle`, the `0x0000_4000 |
    /// TLB_IPI_VECTOR` pair and the ONLINE-then-flush ordering all
    /// still stand), so the tag belongs nowhere else.
    const REAIMED_PINS: &[&str] = &[AUDIT_PIN];
    /// Frozen pins of the mm heal-surface needle family --
    /// byte-verbatim inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/g6_migrator.rs",
        "kernel/tests/r01a-host/src/r26_9.rs",
        "kernel/tests/r01a-host/src/r_audit_arch.rs",
        "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_audit_loader2.rs",
        "kernel/tests/r01a-host/src/r_audit_tlb_liveness.rs",
        "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_boot_audit1.rs",
        "kernel/tests/r01a-host/src/r_boot_corr.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_arch.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_corr_vu.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_irq_ipi_rev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_tlb_rev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs",
        "kernel/tests/r01a-host/src/r_fix_vmm_destroy.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_sched_smp.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_tlb_liveness.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_lo_audit1.rs",
        "kernel/tests/r01a-host/src/r_lo_corr.rs",
        "kernel/tests/r01a-host/src/r_lo_rev1.rs",
        "kernel/tests/r01a-host/src/r_mem_audit1.rs",
        "kernel/tests/r01a-host/src/r_mem_corr.rs",
        "kernel/tests/r01a-host/src/r_mem_rev1.rs",
        "kernel/tests/r01a-host/src/r_pdpt_corr.rs",
        "kernel/tests/r01a-host/src/r_pdpt_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_audit_arch.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_ld2_bootinfo.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_tlb_liveness.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_memory.rs",
        "kernel/tests/r01a-host/src/r_virt_audit1.rs",
        "kernel/tests/r01a-host/src/r_vmm_audit1.rs",
        "kernel/tests/r01a-host/src/r_vmm_corr.rs",
        "kernel/tests/r01a-host/src/r_vmm_rev1.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mm.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-mm";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-mm";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-mm";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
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

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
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

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    /// All five healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let frame = read_anchor(FRAME_RS);
        let addr = read_anchor(ADDRESS_RS);
        let tlb = read_anchor(TLB_RS);

        // F-MM-1: the frame-number multiply is checked against the
        // 52-bit space and refused before PhysAddr::new.
        assert!(frame.contains("n.checked_mul(PAGE_SIZE)"));
        assert!(frame.contains("Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v"));
        assert!(frame.contains("start: PhysAddr::new(start),"));
        assert!(
            !frame.contains("n * PAGE_SIZE"),
            "F-MM-1 unhealed: the wrapping multiply still stands"
        );

        // F-MM-2: both direct-map conversions reuse the checked
        // forms and refuse honestly.
        assert!(addr.contains("match self.checked_to_phys() {"));
        assert!(addr.contains("match self.checked_to_virt() {"));
        assert!(
            !addr.contains("self.0 - DIRECT_MAP_OFFSET"),
            "F-MM-2 unhealed: the unchecked subtract still stands"
        );
        assert!(
            !addr.contains("self.0 + DIRECT_MAP_OFFSET"),
            "F-MM-2 unhealed: the unchecked add still stands"
        );

        // F-MM-3: the non-topology send propagates the ICR timeout
        // typed, and the call site faults the request on a dropped
        // send -- the topology arm's contract, mirrored.
        let arm = region(
            &tlb,
            "unsafe fn send_tlb_shootdown_ipi_apic",
            "lapic.add(0x310 / 4)",
        );
        assert!(arm.contains("if !crate::arch::x86_64::smp::icr_wait_idle() {"));
        assert!(arm.contains("return Err(TlbShootdownError::UnsupportedCpu);"));
        assert!(
            !arm.contains("return;"),
            "F-MM-3 unhealed: the bare-return swallow still stands"
        );
        assert!(tlb.contains(
            "unsafe fn send_tlb_shootdown_ipi_apic(apic_id: u8) -> Result<(), TlbShootdownError>"
        ));
        assert!(tlb.contains(
            "pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) -> Result<(), TlbShootdownError>"
        ));
        assert!(
            tlb.contains("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))")
        );

        // F-MM-4: the quarantine clear is gated on the CPU still
        // being ONLINE after the flush, with a post-clear re-check
        // re-arming a mark observed mid-window.
        let u = region(
            &tlb,
            "pub fn unquarantine_tlb_cpu",
            "pub fn maybe_reonboard_tlb_cpu",
        );
        assert!(u.contains("ONLINE_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"));
        assert!(u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);"));
        assert_eq!(
            u.matches("if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {")
                .count(),
            2,
            "the online gate must guard the clear AND re-check after it"
        );
        assert!(u.contains("QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"));
        assert!(
            !u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    true"),
            "F-MM-4 unhealed: the unconditional clear still stands"
        );

        // F-MM-5: all three align-up sites add the bias checked and
        // refuse the wrap.
        assert_eq!(
            addr.matches("self.0.checked_add(PAGE_SIZE - 1)").count(),
            2,
            "both align_up sites must add the bias checked"
        );
        assert!(addr.contains("self.0.checked_add(align - 1)"));
        assert!(addr.contains("Some(v) => Self(v & !(PAGE_SIZE - 1))"));
        assert!(addr.contains("Some(v) => Self::new(v & !(PAGE_SIZE - 1))"));
        assert!(addr.contains("Some(v) => Self(v & !(align - 1))"));
        assert!(
            !addr.contains("self.0 + PAGE_SIZE - 1"),
            "F-MM-5 unhealed: an unchecked align-up add still stands"
        );
        assert!(
            !addr.contains("self.0 + align - 1"),
            "F-MM-5 unhealed: an unchecked align_up_to add still stands"
        );

        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_mm1_frame_number_mul_wraps",
            "defect_mm2_dm_convert_unchecked_arith",
            "defect_mm3_ipi_send_drop_swallowed",
            "defect_mm4_unquarantine_neutralizes_eviction",
            "defect_mm5_align_up_wraps_to_zero",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the
    /// QUARANTINED/ONLINE atomics and mark's record-then-clear
    /// order, the LAPIC window send literal and the
    /// Level-Assert|vector pair, `TLB_INDEX_TO_APIC`, the
    /// TlbShootdownError typed arm and ShootdownState::Faulted
    /// path, `without_interrupts`'s generic return, and the
    /// file's own checked_add/checked_to_* conventions.
    #[test]
    fn healed_mechanism_rederivation() {
        let addr = read_anchor(ADDRESS_RS);
        let tlb = read_anchor(TLB_RS);

        // F-MM-1/F-MM-5/F-MM-2 machinery: PAGE_SIZE, the 52-bit
        // mask and the checked_* conventions the heals reuse.
        assert!(addr.contains("pub const PAGE_SIZE: u64 = 4096"));
        assert!(addr.contains("DIRECT_MAP_OFFSET"));
        assert!(addr.contains("checked_add(DIRECT_MAP_OFFSET)"));
        assert!(addr.contains("checked_sub(DIRECT_MAP_OFFSET)"));

        // F-MM-3 machinery: the typed error, the send literal, the
        // Level-Assert pair and the Faulted path are all verbatim.
        assert!(tlb.contains("pub enum TlbShootdownError"));
        assert!(tlb.contains("UnsupportedCpu"));
        assert!(tlb.contains("const TLB_IPI_VECTOR: u32 = 251;"));
        assert!(tlb.contains("pub const LAPIC_BASE: u64 = 0xFEE00000;"));
        assert!(tlb.contains("lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24);"));
        assert!(tlb.contains("lapic.add(0x300 / 4).write_volatile(0x0000_4000 | TLB_IPI_VECTOR);"));
        assert!(
            tlb.matches("REQUEST_STATE.store(ShootdownState::Faulted as u8, Ordering::Release);")
                .count()
                >= 2,
            "the fault path must now serve both send arms"
        );
        assert!(
            tlb.matches("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))")
                .count()
                >= 1,
            "the TLB_INDEX_TO_APIC call literal moved"
        );

        // F-MM-4 machinery: the atomics, mark's record-then-clear
        // order and the re-onboard pulse are all verbatim.
        assert!(tlb.contains("pub static ONLINE_TLB_CPUS: AtomicU64 = AtomicU64::new(0);"));
        assert!(tlb.contains("static QUARANTINED_TLB_CPUS: AtomicU64 = AtomicU64::new(0);"));
        let m = region(
            &tlb,
            "pub fn mark_tlb_cpu_offline",
            "pub fn unquarantine_tlb_cpu",
        );
        let rec = pos(&m, "QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel)");
        let clr = pos(&m, "ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)");
        assert!(rec < clr, "mark_tlb_cpu_offline order lost");
        assert!(tlb.contains("unquarantine_tlb_cpu(current_cpu_index())"));
    }

    /// The kernel/src delta is exactly the three heal files and
    /// kernel/tests carries only the lib.rs admits + this pin
    /// inside the frozen lane window (the audit pin's sanctioned
    /// re-aims ride above LANE_HEAD); every added non-comment line
    /// is a heal literal.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            [ADDRESS_RS, FRAME_RS, TLB_RS],
            "kernel/src delta outside the three heal files"
        );
        let mut tsrc = diff_names(LANE_FORK, &["kernel/tests"]);
        tsrc.sort();
        assert_eq!(
            tsrc,
            [LIB_RS, SELF_RS],
            "kernel/tests delta outside admits + this pin"
        );
        // Every added non-comment line must be heal-family: a named
        // literal, a structural token of the restructured blocks, or a
        // continuation fragment of those same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("let ")
                || t.starts_with("match ")
                || t.starts_with("if ")
                || t.starts_with("return")
                || t.starts_with("pub ")
                || t.starts_with("unsafe")
                || t.starts_with("Some(")
                || t.starts_with("None")
                || t.starts_with("_ =>")
                || t.starts_with("Self")
                || t.starts_with("start:")
                || t.starts_with("send_tlb_shootdown_ipi")
                || t.starts_with("QUARANTINED_TLB_CPUS")
                || t.starts_with("ONLINE_TLB_CPUS")
                || t.starts_with("REQUEST_STATE")
                || t.starts_with("r01d_trace")
                || t.starts_with("Ok(")
                || t.starts_with("crate::")
                || t.starts_with("core::")
                || t.starts_with('.')
                || t == "{"
                || t == "}"
                || t == ")"
                || t == "}"
                || t == ");"
                || t == "})"
                || t == "},"
                || t == "});"
                || t == "};"
                || t == "} {"
        };
        let mut moved = 0usize;
        for file in [ADDRESS_RS, FRAME_RS, TLB_RS] {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                    (&l[1..], true)
                } else if l.starts_with('-') && !l.starts_with("---") {
                    (&l[1..], false)
                } else {
                    continue;
                };
                let t = body.trim();
                if added && !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                    assert!(heal_line(t), "added non-heal line in {file}: {t}");
                }
                if !added {
                    moved += 1;
                }
            }
        }
        assert!(moved > 0, "window diff carried no lines");
    }

    /// The frozen lane window: zero edits to every frozen needle
    /// file, this lane's `Re-aim (corr-w25-mm)` tag appears in no
    /// pin but the paired audit pin, every defect fn body stays
    /// byte-verbatim against the LANE_FORK blob, and all five
    /// defect asserts stay armed.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edits this lane makes are the
        // sanctioned re-aims -- the paired audit pin's live-census +
        // healed-site record cells. They ride commits above
        // LANE_HEAD, so the window diff above stays empty and the
        // tag stays off every other pin.
        for &frozen in FROZEN_PINS.iter().filter(|p| !REAIMED_PINS.contains(p)) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The sanctioned re-aim target actually carries the tag.
        for &target in REAIMED_PINS {
            let body = read_anchor(target);
            assert!(
                body.contains(&format!("Re-aim ({MARK})")),
                "{target} lost this lane's sanctioned re-aim tag"
            );
        }
        // The audit pin still arms all five defect asserts, each
        // fn body byte-verbatim against the LANE_FORK blob -- the
        // pins were re-anchored, never weakened.
        let ap = read_anchor(AUDIT_PIN);
        let old_ap = git(&["show", &format!("{LANE_FORK}:{AUDIT_PIN}")]);
        for pin in [
            "defect_mm1_frame_number_mul_wraps",
            "defect_mm2_dm_convert_unchecked_arith",
            "defect_mm3_ipi_send_drop_swallowed",
            "defect_mm4_unquarantine_neutralizes_eviction",
            "defect_mm5_align_up_wraps_to_zero",
        ] {
            let sig = format!("fn {pin}");
            assert!(ap.contains(&sig), "defect assert moved: {pin}");
            assert_eq!(
                region(&ap, &sig, "#[test]"),
                region(&old_ap, &sig, "#[test]"),
                "defect fn body drifted from the armed pin: {pin}"
            );
        }
    }

    /// The five `| F-MM-* |` ledger rows carry this lane's
    /// assignee cell and flip to `MERGED` at the corrective leg's
    /// land; the row ids are exactly F-MM-1..5.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger
            .find("### w25-audit-mm findings")
            .expect("lane section")..];
        let fmm_rows: Vec<&str> = section
            .lines()
            .filter(|l| {
                l.starts_with("| F-MM-")
                    && l.as_bytes()
                        .get(7)
                        .map(|c| c.is_ascii_digit())
                        .unwrap_or(false)
                    && l.as_bytes().get(8).map(|c| *c == b' ').unwrap_or(false)
            })
            .collect();
        assert_eq!(fmm_rows.len(), 5, "exactly F-MM-1..5 ledger rows");
        for (i, r) in fmm_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-MM-{}", i + 1), "F-MM row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-MM row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-MM row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-MM row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-MM-1..5 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the five row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-mm)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=5 {
            assert!(
                add.contains(&format!("F-MM-{id} | CLOSED")),
                "addendum missing F-MM-{id} CLOSED"
            );
        }
        for needle in [
            "checked_mul",
            "checked_to_phys",
            "TlbShootdownError",
            "ONLINE_TLB_CPUS",
            "checked_add",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=5 {
            assert!(
                doc.contains(&format!("F-MM-{id}")),
                "audit doc lost F-MM-{id}"
            );
        }
        // Append-only: the frozen base content survives
        // byte-identical except on lines carrying a sanctioned
        // integrator re-aim marker.
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            assert!(
                o == n || n.contains("Re-aim (integrator") || n.contains("Re-aim (merge-"),
                "audit doc base line mutated without a re-aim marker: {n}"
            );
        }
        // The ledger delta is the five row flips, nothing else.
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
            (5, 5),
            "ledger delta beyond the five F-MM row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src +
    /// kernel/src/mm -- all re-derived at the lane head (this
    /// lane adds one row, one decl, zero defect sites of its own
    /// (the needle is assembled), and +68 heal lines inside
    /// kernel/src and mm).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_290 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-mm): +1 this lane's END row; Re-aim (integrator, PR #884 merge): +1 rev-corr-cap2 successor row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_504 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-mm): +1 r_corr_w25_mm END decl; Re-aim (integrator, PR #884 merge): +1 rev-corr-cap2 END decl */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body)
                        .matches(concat!("fn ", "defect_"))
                        .count();
                }
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(concat!("fn ", "defect_"))
            .count();
        assert_eq!(sites, 1_702 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-mm): live 1_699 at lane head -- the needle is built indirectly so this pin adds zero occurrences; Re-aim (integrator, PR #884 merge): +3 defect_n_c2rrev* fused by rev-corr-cap2 */
        assert_eq!(dir_loc("kernel/src"), 176_073, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-mm): live 176_073 at lane head (+68 heals) */
        assert_eq!(
            dir_loc("kernel/src/mm"),
            8_267,
            "kernel/src/mm dir_loc drifted"
        ); /* Re-aim (corr-w25-mm): live 8_267 at lane head (+68 heals) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit row, END decl + successor_admits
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
        // the audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-mm |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mm;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_mm;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_mm\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_mempolicy_home < r_corr_w25_mm
        // < r_corr_w25_mmap_fault.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_mm\"");
        let prev = line_idx(&lib, "\"r_corr_w25_mempolicy_home\"");
        let next = line_idx(&lib, "\"r_corr_w25_mmap_fault\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-mm |
        // (interleaved post-chain rows admitted).
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-mm |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert!(
            my_row > audit_row_idx,
            "corr row not seated after the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-MM-1",
            "F-MM-5",
            "CLOSED",
            "TlbShootdownError",
            "checked_mul",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_mm") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-MM-") && l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII F-MM row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-mm/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-mm/suite.txt",
            "kernel/logs/corr-w25-mm/defect-flip.txt",
            "kernel/logs/corr-w25-mm/abi-freeze.txt",
            "kernel/logs/corr-w25-mm/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mm/**/*.{log,txt}",
            "!kernel/logs/corr-w25-mm/**/*.log",
            "!kernel/logs/corr-w25-mm/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-mm.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
