//! Phase 29.7 (29-rev corrective lane): host pins for the findings
//! closed by `phase29 29.7a/b/c` — this module grows one section per
//! corrective commit.
//!
//! F-29-01 — `set_guest_boot_real_mode` wrote guest `EFER = 0`, so
//! VMRUN's APM §15.5.1 consistency check would fail with
//! `VMEXIT_INVALID` on the AMD box before the first guest instruction
//! (`svm.rs` is not host-mountable — these are source pins plus a
//! sweep of every `set_guest_efer` call site, the review's "audit
//! EVERY guest-state writer" made mechanical).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    // ── F-29-01: cold-boot guest EFER arms SVME ───────────────────

    /// The F-29-01 fix: `set_guest_boot_real_mode` must arm
    /// `EFER.SVME` — the VMRUN consistency check rejects a VMCB whose
    /// guest EFER has it clear. Pinned at the source since svm.rs does
    /// not mount on the host harness.
    #[test]
    fn cold_boot_arms_svme_source_pin() {
        let svm = read_anchor(SVM);
        let body = between(&svm, "fn set_guest_boot_real_mode", "pub fn set_guest_cr2");
        let body = flat(&body);
        assert!(
            body.contains("set_guest_efer(EFER_SVME)"),
            "cold-boot init must set EFER_SVME — EFER=0 fails the \
             VMRUN consistency check (VMEXIT_INVALID) on real hardware"
        );
        assert!(
            !body.contains("set_guest_efer(0)"),
            "the F-29-01 regression — cold-boot EFER=0 — is back"
        );
    }

    /// The audit the review asked for, mechanized: EVERY
    /// `set_guest_efer` call site in svm.rs either writes `EFER_SVME`
    /// outright, ORs it in, or inherits the host's EFER (armed by
    /// `ensure_bsp_host_svm`). `set_guest_efer(0)` must not appear
    /// anywhere in the file.
    #[test]
    fn every_guest_efer_writer_keeps_svme_pin() {
        let svm = flat(&read_anchor(SVM));
        assert!(
            !svm.contains("set_guest_efer(0)"),
            "a guest-EFER writer dropped SVME — the F-29-01 class"
        );
        // Count the call sites (the `.` prefix excludes the setter's
        // own `fn set_guest_efer(&mut self, …)` definition): the review
        // found 4 correct + 1 wrong; the fix leaves 5 known shapes and
        // no others.
        let callsites = svm.matches(".set_guest_efer(").count();
        let armed = svm.matches(".set_guest_efer(EFER_SVME)").count()
            + svm.matches(".set_guest_efer(self.msrs.efer|EFER_SVME)").count()
            + svm.matches(".set_guest_efer(guest_efer)").count(); // host-inherited
        assert_eq!(
            callsites, armed,
            "a new `set_guest_efer` call site appeared — audit it for \
             the SVME class (expected every writer to arm or inherit it)"
        );
    }
}
