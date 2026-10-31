//! r_registry_tidpin_r2 — doc-only corrective pins for
//! corr/registry-tidpin-r2, closing the two minors of
//! docs/audits/REV-REGISTRY-TIDPIN.md (rev/registry-tidpin-1,
//! verdict REVISE — 0c/0M/2m/4n). Zero production bytes: the
//! mechanism verified clean; only docs/tracku/REGISTRY-TIDPIN.md
//! carried the defects.
//!
//! M-RT-1 — the consumer audit missed a real badge-0 resolve path:
//! `userland_rt::toolcall` `exec_lookup` (the
//! `[[tool:lookup <name>]]` verb) probes arbitrary names through
//! the boot shell's badge-0 DOMAIN_SERVICE_REGISTRY_SLOT. The doc
//! now records the reader regression (membered rows report
//! `absent` — by-design non-oracle) and routes shell tooling to the
//! row owner's own path.
//!
//! M-RT-2 — the "squatting strictly worse" framing inverted the
//! residual: the member name's first-wins claim IS the attack path
//! (a member-less tombstone reclaim is member-unconstrained). The
//! doc now states name-claim ordering as the pin's trust root.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LANE_DOC: &str = "docs/tracku/REGISTRY-TIDPIN.md";
    const AUDIT: &str = "docs/audits/REV-REGISTRY-TIDPIN.md";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-tidpin-r2.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// M-RT-1 closed: the doc names the generic probe surface,
    /// records the membered-row `absent` regression as a documented
    /// behavior change, routes shell tooling to the owner's own
    /// path, and scopes the regression to the boot-domain shell (the
    /// pm-spawned variant's badged client mint never resolved scoped
    /// rows). The overstated "only in-tree resolve" claim is gone.
    #[test]
    fn m_rt_1_reader_regression_documented() {
        let d = read_anchor(LANE_DOC);
        for needle in [
            "exec_lookup",
            "[[tool:lookup <name>]]",
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE",
            "documented behavior change",
            "the row owner's own path",
        ] {
            assert!(d.contains(needle), "REGISTRY-TIDPIN.md missing {needle}");
        }
        assert!(
            !d.contains("the only in-tree resolve"),
            "M-RT-1: overstated sole-resolve claim still present"
        );
        assert!(
            !d.contains("sole legitimate *resolver*"),
            "M-RT-1: 'sole legitimate resolver' framing still present"
        );
        // The probe path itself still stands in source — the doc
        // records a real reader, not a hypothetical one.
        let tc = read_anchor(TOOLCALL);
        assert!(tc.contains("fn exec_lookup(name: &str, out: &mut [u8]) -> ExecOut {"));
        assert!(tc.contains("tc::ToolCall::Lookup(name) => exec_lookup(name, out)"));
    }

    /// M-RT-2 closed: the residual is stated as the member name's
    /// first-wins claim with name-claim ordering as the trust root;
    /// the inverted "strictly worse for an attacker" payoff claim is
    /// gone entirely.
    #[test]
    fn m_rt_2_residual_stated_correctly() {
        let d = read_anchor(LANE_DOC);
        for needle in [
            "first-wins claim IS the",
            "trust root is name-claim ordering",
            "REGISTER_DENIED",
        ] {
            assert!(d.contains(needle), "REGISTRY-TIDPIN.md missing {needle}");
        }
        assert!(
            !d.contains("strictly"),
            "M-RT-2: inverted 'strictly worse' framing still present"
        );
        // The audit it answers to still carries both finding IDs.
        let a = read_anchor(AUDIT);
        assert!(a.contains("M-RT-1") && a.contains("M-RT-2"));
    }

    /// Sweep: the review-note facts are recorded (self-member no-op,
    /// >16-byte member names unencodable, pin binds threads not
    /// domains).
    #[test]
    fn review_notes_recorded() {
        let d = read_anchor(LANE_DOC);
        for needle in [
            "self-member",
            "member_words` returns\n`None`",
            "binds *threads*, not domains",
        ] {
            assert!(d.contains(needle), "REGISTRY-TIDPIN.md missing {needle}");
        }
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-tidpin-r2 |") || successor_admits(last),
            "registry-tidpin-r2 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_registry_tidpin_r2;").count(),
            1,
            "r_registry_tidpin_r2 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_registry_tidpin_r2;"
                || successor_admits(last_mod.trim()),
            "r_registry_tidpin_r2 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_registry_tidpin_r2"),
            "MODS missing r_registry_tidpin_r2"
        );
        assert!(
            successor_admits("| registry-tidpin-r2 |"),
            "ROWS missing | registry-tidpin-r2 |"
        );
    }
}
