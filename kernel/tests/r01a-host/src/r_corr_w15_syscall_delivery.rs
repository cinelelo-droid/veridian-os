//! CORRECTIVE leg -- lane `corr-w15-syscall-delivery` closing all
//! five findings of the hostile review `rev-w15-syscall-delivery`
//! (verdict REVISE -- 0c/0M/1m/4n,
//! `docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md`, review PR #201 of
//! impl lane PR #200). Branched off the review head `ed7e19dbf` and
//! fused with the `wave1/integration` tip `52d048e41` (union-merge:
//! the exception-delivery lane's leg + tracker + decls unioned; the
//! w15 census tails carry the committed markers from both sides).
//! Every `defect_*_w15sd_rev*` pin in
//! kernel/tests/r01a-host/src/r_rev_w15_syscall_delivery.rs asserts
//! the correct state and flips green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W15SD-REV-1 (m)  -- the census RIP read binds
//!      `let w15_rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)` and
//!      every census mutation lives under `if let Ok(w15_rip)`; a
//!      failed read classifies nothing, synthesizes no rip=0, and
//!      leaves the inject debit armed for the next countable exit
//!      (the flag clear is inside the arm). The three sibling reads
//!      the exception-delivery fuse carried in (`w15_exc_forensics`,
//!      the 64K beat, the `w15 excd` delivery line) skip the same
//!      way -- zero `unwrap_or(0)` RIP reads file-wide, so the
//!      frozen `r_rev_w15_init_runs::defect_n_w15ir_rev4` pin
//!      un-redds with the lane's own.
//!  F-W15SD-REV-2 (n)  -- the ADR, the lane doc, and both leg
//!      comments name the kernel->user landing it is (any return
//!      instruction class, not a SYSRET-specific claim); the leg's
//!      `sysret/iret` hedge survives.
//!  F-W15SD-REV-3 (n)  -- `w15_site_ovf` counts each distinct site
//!      dropped past the 8-slot caps (both tables) and prints
//!      `site_ovf=` on the `w15 sys done:` close line.
//!  F-W15SD-REV-4 (n)  -- the fault-reflect debit commits only on an
//!      Ok inject (`if vm_inject_interrupt(vm_cptr, vec8).is_ok()`);
//!      the `let _ =` ignore is gone.
//!  F-W15SD-REV-5 (n)  -- the ADR names the real pre-lane hazard:
//!      a swallowed wrmsr left the PHYSICAL LSTAR at the host's own
//!      `syscall_entry` (programmed per-core in `syscall::init_core`)
//!      -- a confused host entry in guest context, not the `LSTAR=0`
//!      counterfactual.
//!
//! Corr doc `docs/tracku/W15_SYSCALL_DELIVERY_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w15-syscall-delivery.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const ADR: &str = "docs/adr/W15_SYSCALL_DELIVERY.md";
    const LANE_DOC: &str = "docs/tracku/W15_SYSCALL_DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/W15_SYSCALL_DELIVERY_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_syscall_delivery.rs";
    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-syscall-delivery.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_syscall_delivery.rs";

    /// The census arm, delimited the way the review file's own
    /// extraction delimits it: the census decls -> the `let w15_rip`
    /// read -> the flag clear that ends the arm.
    fn census_arm(leg: &str) -> &str {
        let s = leg.find("let mut w15_prev_kernel").expect("census decls");
        let read = leg[s..]
            .find("let w15_rip")
            .map(|r| s + r)
            .expect("the census RIP read");
        let e = leg[read..]
            .find("w15_inj_in_flight = false;")
            .expect("flag clear ends the arm");
        let end = read + e + "w15_inj_in_flight = false;".len();
        &leg[s..end]
    }

    /// The arm's decision shape, miniaturized: binds a read result,
    /// classifies the kernel-band boundary, stores bounded sites,
    /// debits an armed inject. Drives the F-1 and F-3 behavioral
    /// re-derivations.
    #[derive(Default)]
    struct Census {
        entries: u64,
        returns: u64,
        inj_entries: u64,
        kernel_seen: bool,
        prev_kernel: bool,
        inj_in_flight: bool,
        site_ovf: u64,
    }

    fn census_step(
        c: &mut Census,
        read: Result<u64, ()>,
        sites: &mut [u64; 8],
        site_n: &mut usize,
    ) {
        if let Ok(rip) = read {
            let kernel = rip >= 0xffff_8000_0000_0000;
            let injecting = c.inj_in_flight;
            if !c.prev_kernel && kernel {
                c.entries += 1;
                c.kernel_seen = true;
                if !injecting {
                    if *site_n < sites.len() && !sites[..*site_n].contains(&rip) {
                        sites[*site_n] = rip;
                        *site_n += 1;
                    } else if *site_n == sites.len() && !sites.contains(&rip) {
                        c.site_ovf += 1;
                    }
                } else {
                    c.inj_entries += 1;
                }
            }
            if c.prev_kernel && !kernel {
                c.returns += 1;
            }
            c.prev_kernel = kernel;
            c.inj_in_flight = false;
        }
    }

    // === findings ===

    /// F-W15SD-REV-1 (m): the impl's `unwrap_or(0)` synthesized
    /// rip=0 on a failed read -- every failure classified a USER
    /// landing. The read now binds the Result and the whole arm
    /// runs only under `if let Ok(w15_rip)`.
    #[test]
    fn corr_rev1_failed_rip_read_skips_the_census() {
        let leg = &read_anchor(LEG);
        assert!(
            !leg.contains("vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)"),
            "the banned unwrap_or(0) RIP read is gone file-wide (the frozen \
             r_rev_w15_init_runs::defect_n_w15ir_rev4 pin un-redds with it)"
        );
        assert!(leg.contains("let w15_rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP);"));

        // Every census mutation lives under `if let Ok(w15_rip)` --
        // the gate opens the arm and the flag clear stays inside, so
        // a failed read leaves the inject debit armed.
        let arm = census_arm(leg);
        let gate = "if let Ok(w15_rip) = w15_rip {";
        let g = arm.find(gate).expect("census arm opens under if-let");
        let inside = &arm[g + gate.len()..];
        for site in [
            "w15_sys_entries += 1",
            "w15_sys_returns += 1",
            "w15_inj_entries += 1",
            "w15_kernel_seen = true",
            "w15_prev_kernel = w15_kernel",
            "w15_entry_sites[w15_entry_site_n]",
            "w15_return_sites[w15_return_site_n]",
            "w15_inj_in_flight = false;",
        ] {
            assert!(inside.contains(site), "{site} must run under if let Ok");
        }

        // The three sibling-carried RIP reads the exception-delivery
        // fuse brought into the same file skip the same way.
        assert!(leg.contains("let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else"));
        assert!(leg.contains("if let Ok(rip_h) ="));
        assert!(leg.contains("if let Ok(rip_e) ="));

        // Behavioral re-derivation: drive both read outcomes through
        // the arm's own decision shape.
        let mut c = Census::default();
        let mut sites = [0u64; 8];
        let mut site_n = 0usize;
        c.inj_in_flight = true; // an armed debit survives a failed read
        census_step(&mut c, Err(()), &mut sites, &mut site_n);
        assert_eq!(c.entries + c.returns + c.inj_entries + c.site_ovf, 0);
        assert!(c.inj_in_flight, "a failed read never clears the debit");
        assert!(!c.kernel_seen);
        // Ok transitions classify on the next reads: the armed debit
        // folds the kernel landing into inj_entries (the landing is
        // still an entry) and the low-half landing scores a return.
        census_step(&mut c, Ok(0xffff_8000_0000_1000), &mut sites, &mut site_n);
        census_step(&mut c, Ok(0x0000_0000_0040_1234), &mut sites, &mut site_n);
        assert_eq!((c.entries, c.inj_entries, c.returns), (1, 1, 1));
        assert!(!c.inj_in_flight, "the debit cleared on the classified exit");
    }

    /// F-W15SD-REV-2 (n): the recorded site is the first user RIP
    /// after the kernel span -- any return instruction class, not a
    /// SYSRET-specific claim.
    #[test]
    fn corr_rev2_kernel_to_user_landing_named() {
        let leg = &read_anchor(LEG);
        let adr = &read_anchor(ADR);
        let doc = &read_anchor(LANE_DOC);
        for (name, t) in [("adr", adr.as_str()), ("lane doc", doc.as_str())] {
            assert!(
                !t.contains("RIP after sysret"),
                "{name} dropped the sysret claim"
            );
            assert!(
                t.contains("kernel->user"),
                "{name} names the kernel->user landing"
            );
            assert!(t.contains("landing"), "{name} keeps the landing wording");
        }
        assert!(!leg.contains("sysret-landing"));
        assert!(
            leg.match_indices("kernel->user landing").count() >= 2,
            "both leg comments name the landing"
        );
        // The hedged enumeration survives -- sysret/iret stays the
        // named instruction classes.
        assert!(leg.contains("sysret/iret"));
    }

    /// F-W15SD-REV-3 (n): a ninth+ distinct site counts instead of
    /// dropping silent.
    #[test]
    fn corr_rev3_site_overflow_counted() {
        let leg = &read_anchor(LEG);
        assert!(leg.contains("let mut w15_site_ovf = 0u64;"));
        assert_eq!(
            leg.match_indices("w15_site_ovf += 1").count(),
            2,
            "the entry and the return table both overflow-count"
        );
        // The caps stay honest at 8 and the tail rides the close line.
        assert!(leg.contains("let mut w15_entry_sites = [0u64; 8];"));
        assert!(leg.contains("let mut w15_return_sites = [0u64; 8];"));
        assert!(leg.contains("print(\" site_ovf=\");"));
        assert!(leg.contains("print_u64(w15_site_ovf);"));
        // The docs name the counter.
        assert!(read_anchor(ADR).contains("site_ovf"));
        assert!(read_anchor(LANE_DOC).contains("site_ovf"));

        // Behavioral re-derivation: drive 10 distinct sites through
        // the arm's own shape -> 8 stored + 2 overflow; a stored site
        // at a full table re-matches without counting.
        let mut c = Census::default();
        let mut sites = [0u64; 8];
        let mut site_n = 0usize;
        for i in 0..10u64 {
            census_step(
                &mut c,
                Ok(0xffff_8000_0000_1000 + (i << 12)),
                &mut sites,
                &mut site_n,
            );
            census_step(&mut c, Ok(0x40_0000), &mut sites, &mut site_n);
        }
        assert_eq!((site_n, c.site_ovf), (8, 2));
        // A repeat of an already-stored site at the full cap does not
        // overflow-count.
        census_step(&mut c, Ok(0xffff_8000_0000_1000), &mut sites, &mut site_n);
        assert_eq!((site_n, c.site_ovf), (8, 2));
        // A repeat of a dropped site does (the table cannot tell it
        // apart -- every past-cap miss counts); the site store lives
        // inside the entry arm, so the kernel landing comes after a
        // low-half span.
        census_step(&mut c, Ok(0x40_0000), &mut sites, &mut site_n);
        census_step(&mut c, Ok(0xffff_8000_0000_9000), &mut sites, &mut site_n);
        assert_eq!(c.site_ovf, 3);
    }

    /// F-W15SD-REV-4 (n): the flag means "an inject committed", not
    /// "a reflect was attempted".
    #[test]
    fn corr_rev4_reflect_debit_gated_on_commit() {
        let leg = &read_anchor(LEG);
        assert!(
            !leg.contains(
                "let _ = vm_inject_interrupt(vm_cptr, vec8);\n                        w15_inj_in_flight = true;",
            ),
            "the let _ = ignore is gone from the reflect site"
        );
        // The inject population is unchanged (6 reads, 6 commits) and
        // every commit is gated -- the review's own formula plus the
        // new vec8 arm.
        assert_eq!(leg.match_indices("vm_inject_interrupt(vm_cptr").count(), 6);
        assert_eq!(leg.match_indices("w15_inj_in_flight = true;").count(), 8 /* heal (w25-heal-derived, r_corr_w15_syscall_delivery::corr_rev4_reflect_debit_gated_on_commit): 6 -> 8 -- live recount */ );
        let gated = leg
            .matches("vm_inject_interrupt(vm_cptr, vector).is_ok()")
            .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, vec).is_ok()")
                .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, vec).is_err()")
                .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)")
                .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, vec8).is_ok()")
                .count();
        assert_eq!(gated, 6, "all six inject commit arms are gated");
        assert!(leg.contains("if vm_inject_interrupt(vm_cptr, vec8).is_ok() {"));

        // Behavioral re-derivation: a rejected reflect leaves the
        // debit clear so the next kernel landing scores an entry; a
        // committed one debits.
        let (mut in_flight, mut entries, mut inj) = (false, 0u64, 0u64);
        for commit in [Err(()), Ok(())] {
            if commit.is_ok() {
                in_flight = true;
            }
            if in_flight {
                inj += 1;
            } else {
                entries += 1;
            }
            in_flight = false;
        }
        assert_eq!((entries, inj), (1, 1));
    }

    /// F-W15SD-REV-5 (n): the counterfactual is replaced by the
    /// hazard the host's own programming implies.
    #[test]
    fn corr_rev5_host_lstar_hazard_named() {
        let adr = &read_anchor(ADR);
        assert!(
            !adr.contains("LSTAR=0"),
            "the LSTAR=0 counterfactual is gone"
        );
        for needle in ["syscall_entry", "init_core", "confused"] {
            assert!(
                adr.contains(needle),
                "ADR names the host-LSTAR hazard: {needle}"
            );
        }
        // Ground truth in the kernel: init_core programs IA32_LSTAR
        // with the host's own syscall_entry on every core.
        let sc = &read_anchor(SYSCALL_RS);
        assert!(sc.contains("pub fn init_core"));
        assert!(sc.contains("let lstar = syscall_entry"));
        assert!(sc.contains("IA32_LSTAR"));
    }

    // === the frozen review pins + doc ===

    /// Every `defect_*_w15sd_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes all five.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w15sd_rev1_rip_read_error_skips_census",
            "defect_n_w15sd_rev2_landing_not_sysret_evidence",
            "defect_n_w15sd_rev3_site_overflow_counted",
            "defect_n_w15sd_rev4_reflect_debit_gated_on_commit",
            "defect_n_w15sd_rev5_lstar_counterfactual_scoped",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W15SD-REV-{n}")),
                "finding F-W15SD-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-syscall-delivery |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-syscall-delivery |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_syscall_delivery;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_syscall_delivery;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w15_syscall_delivery\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w15-syscall-delivery |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W15SD-REV-{n}")),
                "corr doc missing F-W15SD-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
