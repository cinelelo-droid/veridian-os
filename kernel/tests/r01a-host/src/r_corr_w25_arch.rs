//! CORRECTIVE leg -- lane `corr-w25-arch` closing all five OPEN
//! findings of the deep hostile static audit `w25-audit-arch`
//! (verdict 0c/0M/3m/2n, doc `docs/tracku/AUDIT_ARCH.md`, ledger
//! rows `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-arch
//! findings`, PR #875 merge `b3ecdc7b8`) on `kernel/src/arch/`.
//! This lane branched off the `wave1-integration` tip `b3ecdc7b8`.
//! The five armed defect asserts in
//! `kernel/tests/r01a-host/src/r_audit_arch.rs` name the healed
//! shapes; this module re-derives each healed state host-side.
//! Zero edits inside the frozen lane window to any other pin file;
//! the paired audit pin's live-census + healed-site re-aims ride
//! the freeze commit above LANE_HEAD under `Re-aim
//! (corr-w25-arch)` tags; the audit doc's frozen content stays
//! byte-verbatim (append-only addendum). The five `| F-ARCH-* |`
//! ledger rows flip `| fix lane pending | OPEN |` ->
//! `| corr-w25-arch | MERGED |` (assignee + status cells only).
//!
//! Findings + closures:
//!
//!  F-ARCH-1 (m) -- `vpid_alloc` clamped the bump to `0xffff`, so
//!     allocation #65_536+ re-issued the same tag forever and a
//!     retired VMCS's VPID silently aliased a live one, voiding the
//!     no-INVVPID contract. CLOSED: `vpid_alloc() -> Option<u16>`
//!     refuses once the bump reaches past the tag space (`next >=
//!     0xffff` -> `None`); `Vmcs::new` maps the refusal to the new
//!     typed `VmxError::VpidTagSpaceExhausted`.
//!  F-ARCH-2 (m) -- the halt-swallow arm discarded
//!     `vmwrite_field(0x4824, ...)` (the file's only unchecked
//!     vmwrite) then cleared the `intst` shadow unconditionally; a
//!     refused write left the deliverability gate computing on a
//!     cleared shadow while the VMCS still blocked. CLOSED: the
//!     write propagates via `vmx_err_to_vmm` like every sibling
//!     vmwrite and the shadow clears only on success.
//!  F-ARCH-3 (m) -- `calibrate_lapic_timer` spun unbounded on PIT
//!     channel-2 OUT while the file's own `icr_wait_idle` bounds
//!     the same class of poll at `ICR_DELIVERY_SPIN_LIMIT`. CLOSED:
//!     the poll is bounded at the same limit; timeout increments
//!     `PIT_CH2_TIMEOUTS`, logs the drop, and keeps the
//!     `LAPIC_TICKS_10MS` 0 sentinel so `setup_local_timer`
//!     refuses observably.
//!  F-ARCH-4 (n) -- `pkru()` probed CPUID leaf 7 without the
//!     `max_leaf >= 7` gate sibling `init_fpu` applies; a
//!     sub-leaf-7 CPU's aliased leaf-0 vendor bytes (bit 3 SET)
//!     could false-positive the PKU-present check. CLOSED: the
//!     same leaf-boundary gate precedes the leaf-7 query.
//!  F-ARCH-5 (n) -- `let _ =` discards on the bounded
//!     `FakeHpetRegs` traces (`stores` Vec<_,8>, `timer_cfgs`
//!     Vec<_,32>) dropped tail entries uncounted. CLOSED:
//!     `stores_dropped` / `timer_cfgs_dropped` counters record
//!     every refused push; no bare discard remains.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_arch.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "b568cc506";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`b3ecdc7b8`, the
    /// w25-audit-arch merge / PR #875).
    const LANE_FORK: &str = "b3ecdc7b8";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const CONTEXT_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const HPET_RS: &str = "kernel/src/arch/x86_64/hpet_temp_enable.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_ARCH.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ARCH.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_arch.rs";
    /// The sanctioned `Re-aim (corr-w25-arch)` surface: the paired
    /// audit pin only -- its live-census record cells and the
    /// healed-site verbatim re-anchor. No third-party pin's needles
    /// named the pre-heal literals (checked: `vpid: vpid_alloc()`,
    /// `guest_intst & !0x7`, `vmwrite_field(0x4824, ...)`,
    /// `inb(0x61)`, `max_leaf`, `heapless` trace shapes all still
    /// stand), so the tag belongs nowhere else.
    const REAIMED_PINS: &[&str] = &[AUDIT_PIN];
    /// Frozen pins of the arch heal-surface needle family --
    /// byte-verbatim inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/r_audit_acpi_firmware.rs",
        "kernel/tests/r01a-host/src/r_audit_merge16_w1.rs",
        "kernel/tests/r01a-host/src/r_audit_merge17_w1.rs",
        "kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_corr_deep_audit2.rs",
        "kernel/tests/r01a-host/src/r_corr_w16_nohz_broadcast.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_irq_ipi_rev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs",
        "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_fault_entry.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_sched_smp.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_mtcore_audit1.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_vmx_ws.rs",
        "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs",
        "kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs",
        "kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs",
        "kernel/tests/r01a-host/src/r_w16_nohz_broadcast.rs",
        "kernel/tests/r01a-host/src/r_w16_pf_delivery.rs",
        "kernel/tests/r01a-host/src/r_w17_inject_starvation.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-arch.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-arch";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-arch";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-arch";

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
        let vmx = read_anchor(VMX_RS);
        let run = read_anchor(VMXRUN_RS);
        let smp = read_anchor(SMP_RS);
        let ctx = read_anchor(CONTEXT_RS);
        let hpet = read_anchor(HPET_RS);

        // F-ARCH-1: the bump refuses on tag-space exhaustion instead
        // of clamping -- Option return + the 0xffff boundary refusal
        // + the typed arm at Vmcs::new.
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(alloc.contains("fn vpid_alloc() -> Option<u16>"));
        assert!(alloc.contains("NEXT_VPID.fetch_add(1, Ordering::Relaxed)"));
        assert!(alloc.contains("if next >= 0xffff {"));
        assert!(alloc.contains("Some((next + 1) as u16)"));
        assert!(
            !alloc.contains(".min(0xffff)"),
            "F-ARCH-1 unhealed: the tag clamp still stands"
        );
        assert!(vmx.contains("VpidTagSpaceExhausted"));
        assert!(vmx.contains("vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,"));

        // F-ARCH-2: the 0x4824 write propagates typed (the sibling
        // convention); the shadow clear follows its success.
        let arm = region(
            &run,
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "let deliverable",
        );
        assert!(arm.contains("vmx::vmwrite_field(0x4824, guest_intst & !0x7)"));
        assert!(arm.contains("vmx_err_to_vmm(e, \"halt-swallow intst clear\")"));
        assert!(arm.contains("intst = guest_intst & !0x7;"));
        assert!(
            !arm.contains("let _ = vmx::vmwrite_field(0x4824"),
            "F-ARCH-2 unhealed: the discarded vmwrite Result remains"
        );

        // F-ARCH-3: the PIT-ch2 poll is bounded like icr_wait_idle
        // and the timeout is counted + logged, 0 sentinel kept.
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(cal.contains("while (inb(0x61) & 0x20) == 0 {"));
        assert!(cal.contains("core::hint::spin_loop();"));
        assert!(cal.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
        assert!(cal.contains("PIT_CH2_TIMEOUTS"));
        assert!(smp.contains("static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64"));

        // F-ARCH-4: the leaf-7 probe is gated on the basic max leaf
        // in pkru(); the sibling's gate still stands in init_fpu.
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(pk.contains("let max_leaf = core::arch::x86_64::__cpuid(0).eax;"));
        assert!(pk.contains("if max_leaf < 7 {"));
        assert!(pk.contains("__cpuid_count(7, 0)"));
        assert!(pk.contains("res7.ecx & (1 << 3)"));
        let fpu = region(&ctx, "fn init_fpu(", "pub unsafe fn pkru(");
        assert!(fpu.contains("max_leaf >= 7"));

        // F-ARCH-5: both bounded-trace pushes count refused entries
        // instead of discarding them.
        assert!(
            !hpet.contains("let _ = self.stores.push((offset, value));"),
            "F-ARCH-5 unhealed: the stores push still discards"
        );
        assert!(
            !hpet.contains("let _ = timer_cfgs.push(0);"),
            "F-ARCH-5 unhealed: the timer_cfgs push still discards"
        );
        assert!(hpet.contains("pub timer_cfgs_dropped: u64,"));
        assert!(hpet.contains("pub stores_dropped: u64,"));
        assert!(hpet.contains("self.stores_dropped += 1;"));
        assert!(hpet.contains("timer_cfgs_dropped += 1;"));

        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_arch1_vpid_clamp_reissues_tag",
            "defect_arch2_vmwrite_shadow_unconditional",
            "defect_arch3_pit_poll_unbounded",
            "defect_arch4_pkru_leaf7_ungated",
            "defect_arch5_hpet_trace_push_discard",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the NEXT_VPID
    /// atomic + the Vmcs::new vpid field + the VmxError variant
    /// set (plus the new typed refusal), the vmx_err_to_vmm
    /// convention + the halted arm + the deliverability gate below,
    /// the ICR bound + icr_wait_idle idiom + the LAPIC_TICKS_10MS
    /// sentinel + setup_local_timer's observable refusal, the
    /// init_fpu leaf gate + pkru's Option signature, and the
    /// bounded trace Vecs + their readers.
    #[test]
    fn healed_mechanism_rederivation() {
        let vmx = read_anchor(VMX_RS);
        let run = read_anchor(VMXRUN_RS);
        let smp = read_anchor(SMP_RS);
        let ctx = read_anchor(CONTEXT_RS);
        let hpet = read_anchor(HPET_RS);

        // F-ARCH-1: the allocator counter, the Vmcs::new field, and
        // the error enum's kept variants are verbatim.
        assert!(
            vmx.contains("static NEXT_VPID: AtomicU64 = AtomicU64::new(0);"),
            "NEXT_VPID mechanism moved"
        );
        for needle in [
            "GuestMemoryOutOfRange",
            "BadEptMapping",
            "BadRevisionReadback",
            "MissingEptCapability",
            "OutOfMemory",
        ] {
            assert!(vmx.contains(needle), "vmx mechanism moved: {needle}");
        }

        // F-ARCH-2: the sibling-convention helper and the halted arm
        // and the gate below are verbatim.
        assert!(
            run.contains("fn vmx_err_to_vmm(err: vmx::VmxError, step: &'static str) -> VmmError"),
            "vmx_err_to_vmm convention moved"
        );
        assert!(
            run.matches("vmx_err_to_vmm").count() >= 3,
            "vmx_err_to_vmm sibling uses shrank"
        );
        let arm = region(
            &run,
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "let deliverable",
        );
        assert!(arm.contains("intst"), "halted-arm shadow moved");

        // F-ARCH-3: the ICR bound, the icr_wait_idle idiom, the
        // sentinel static and the observable refusal are verbatim.
        assert!(
            smp.contains("const ICR_DELIVERY_SPIN_LIMIT: u32 = 1_000_000;"),
            "ICR bound moved"
        );
        assert!(
            smp.matches("spins >= ICR_DELIVERY_SPIN_LIMIT").count() >= 2,
            "bounded-spin idiom sites shrank"
        );
        assert!(
            smp.contains("static LAPIC_TICKS_10MS: AtomicU32 = AtomicU32::new(0);"),
            "calibration sentinel moved"
        );
        let setup = region(
            &smp,
            "pub fn setup_local_timer()",
            "pub fn lapic_set_oneshot",
        );
        assert!(
            setup.contains("if ticks == 0 {") && setup.contains("panic!("),
            "setup_local_timer's 0-sentinel refusal moved"
        );

        // F-ARCH-4: init_fpu's gate and pkru's signature stay.
        let fpu = region(&ctx, "fn init_fpu(", "pub unsafe fn pkru(");
        assert!(
            fpu.contains("max_leaf") && fpu.contains(">= 7"),
            "init_fpu leaf gate moved"
        );
        assert!(
            ctx.contains("pub unsafe fn pkru() -> Option<u32>"),
            "pkru signature moved"
        );

        // F-ARCH-5: the bounded Vecs, the trace readers and the
        // constructor are verbatim.
        for needle in [
            "stores: heapless::Vec<(u64, u64), 8>",
            "timer_cfgs: heapless::Vec<u64, 32>",
            "pub fn store_trace(&self) -> &[(u64, u64)]",
            "pub fn new_disabled(width: CounterWidth, timer_count: u8, config: u64) -> Self",
            "pub fn write_u64(&mut self, offset: u64, value: u64)",
        ] {
            assert!(hpet.contains(needle), "hpet mechanism moved: {needle}");
        }
    }

    /// The kernel/src delta is exactly the five heal files and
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
            [CONTEXT_RS, HPET_RS, SMP_RS, VMX_RS, VMXRUN_RS],
            "kernel/src delta outside the five heal files"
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
                || t.starts_with("if ")
                || t.starts_with("return")
                || t.starts_with("static ")
                || t.starts_with("pub ")
                || t.starts_with("fn ")
                || t.starts_with("vpid:")
                || t.starts_with("vmx::")
                || t.starts_with("VpidTagSpaceExhausted")
                || t.starts_with("Some(")
                || t.starts_with("self.")
                || t.starts_with("timer_cfgs_dropped")
                || t.starts_with("stores_dropped")
                || t.starts_with("spins")
                || t.starts_with("PIT_CH2_TIMEOUTS")
                || t.starts_with("crate::")
                || t.starts_with("core::")
                || t.starts_with('"')
                || t.starts_with('.')
                || t == "{"
                || t == "}"
                || t == ")"
                || t == ");"
                || t == "},"
                || t == "});"
                || t == "};"
        };
        let mut moved = 0usize;
        for file in [CONTEXT_RS, HPET_RS, SMP_RS, VMX_RS, VMXRUN_RS] {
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
    /// file, this lane's `Re-aim (corr-w25-arch)` tag appears in no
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
            "defect_arch1_vpid_clamp_reissues_tag",
            "defect_arch2_vmwrite_shadow_unconditional",
            "defect_arch3_pit_poll_unbounded",
            "defect_arch4_pkru_leaf7_ungated",
            "defect_arch5_hpet_trace_push_discard",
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

    /// The five `| F-ARCH-* |` ledger rows carry this lane's
    /// assignee cell and flip to `MERGED` at the corrective leg's
    /// land; the row ids are exactly F-ARCH-1..5.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger
            .find("### w25-audit-arch findings")
            .expect("lane section")..];
        let farch_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.starts_with("| F-ARCH-"))
            .collect();
        assert_eq!(farch_rows.len(), 5, "exactly F-ARCH-1..5 ledger rows");
        for (i, r) in farch_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-ARCH-{}", i + 1), "F-ARCH row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-ARCH row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-ARCH row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-ARCH row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-ARCH-1..5 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the five row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-arch)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=5 {
            assert!(
                add.contains(&format!("F-ARCH-{id} | CLOSED")),
                "addendum missing F-ARCH-{id} CLOSED"
            );
        }
        for needle in [
            "Option<u16>",
            "vmx_err_to_vmm",
            "ICR_DELIVERY_SPIN_LIMIT",
            "max_leaf",
            "stores_dropped",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=5 {
            assert!(
                doc.contains(&format!("F-ARCH-{id}")),
                "audit doc lost F-ARCH-{id}"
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
            "ledger delta beyond the five F-ARCH row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src +
    /// kernel/src/arch -- all re-derived at the lane head (this
    /// lane adds one row, one decl, zero defect sites of its own
    /// (the needle is assembled), and +64 heal lines inside
    /// kernel/src and arch).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (integrator, PR #877 merge): +1 w25-audit-cap2 END row
    // landed between this lane's fork and its merge.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_287 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-arch): +1 this lane's END row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_501 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-arch): +1 r_corr_w25_arch END decl; Re-aim (integrator, PR #877 merge): +1 r_audit_cap2 decl; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch decl */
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
        assert_eq!(sites, 1_694 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-arch): live 1_688 at lane head -- the needle is built indirectly so this pin adds zero occurrences; Re-aim (integrator, PR #877 merge): +2 defect_cap2* sites */
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-arch): live 175_890 at lane head (+64 heals) */
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_725,
            "kernel/src/arch dir_loc drifted"
        ); /* Re-aim (corr-w25-arch): live 21_725 at lane head (+64 heals) */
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
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-arch |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_arch;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_arch;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_arch\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_acrev < r_corr_w25_arch <
        // r_corr_w25_audit_mega2.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_arch\"");
        let prev = line_idx(&lib, "\"r_corr_w25_acrev\"");
        let next = line_idx(&lib, "\"r_corr_w25_audit_mega2\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-arch |.
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-arch |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        // Re-aim (integrator, PR #877 merge): the parallel w25-audit-cap2
        // lane landed its sorted row between the audit and corr seats
        // before this merge; the corr row now follows the cap2 row.
        let next_row = &lib.lines().nth(audit_row_idx).expect("row after audit");
        let ok = my_row == audit_row_idx + 1
            || (next_row.contains("| w25-audit-cap2 |") && my_row == audit_row_idx + 2);
        assert!(ok, "corr row not pair-adjacent to the audit row");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-ARCH-1",
            "F-ARCH-5",
            "CLOSED",
            "VpidTagSpaceExhausted",
            "PIT_CH2_TIMEOUTS",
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
            .filter(|l| l.contains("r_corr_w25_arch") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-ARCH-") && l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII F-ARCH row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-arch/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-arch/suite.txt",
            "kernel/logs/corr-w25-arch/defect-flip.txt",
            "kernel/logs/corr-w25-arch/abi-freeze.txt",
            "kernel/logs/corr-w25-arch/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-arch/**/*.{log,txt}",
            "!kernel/logs/corr-w25-arch/**/*.log",
            "!kernel/logs/corr-w25-arch/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-arch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
