//! Lane `audit/least-privilege` (r_least_privilege): tree-wide census
//! + narrowing sweep of `CapRights::ALL` mints
//! (`docs/audits/LEAST-PRIVILEGE.md`). Thirteen mints narrowed
//! in-place where the recipient's verb set is enumerable; every
//! surviving ALL site is a documented residual.
//!
//!   * init/src/loader.rs — 10 narrowings: spawn_agent scratch frame
//!     `0xFFFF_FFFF` → `W|G|V`; vfs ready/req notifs `ALL→WRITE`, rsp
//!     notif `ALL→READ`, mailbox frame `ALL→RW`; spawn_domain
//!     self-CNode and bootstrap Untyped `ALL→WRITE`; domain-service
//!     req/rsp/irq doorbells `ALL→RW`.
//!   * pm/src/pm_loader.rs — the same minimal-root pair `ALL→WRITE`
//!     (Re-aim (pm-register-r1): the slot-1 bootstrap untyped is
//!     re-derived to `R|W|G` — created_cap_rights inheritance ceiling,
//!     R-PMREG-1; the slot-0 self CNode stays WRITE).
//!   * kernel/src/cap/space.rs — `interrupt_msi_bind`'s minted
//!     Interrupt `ALL→READ` (cap-graph machinery — the cap arrives
//!     bound; SYS_IRQ_ACK gates Interrupt+READ).
//!   * Residuals bound: init's root-CSpace authority mints,
//!     `family_mask`'s default arm, bootcheck's exerciser
//!     provisioning, and the dead `cap_transfer[].rights` metadata
//!     literals (SEND deposits the resident cap verbatim; REPLY
//!     narrows channels to ∩WRITE).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const DOC: &str = "docs/audits/LEAST-PRIVILEGE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/least-privilege.cmd.txt";

    /// The ten loader narrowings at their sites — each mint's rights
    /// literal pinned inside a window keyed on the inject arm.
    #[test]
    fn loader_narrowed_mints_pinned() {
        let loader = read_anchor(LOADER);

        // Scratch frame: W|G|V, the 0xFFFF_FFFF mask gone.
        let frame = loader
            .find("Failed to inject Scratch Frame")
            .expect("scratch frame arm gone");
        let w = &loader[frame - 700..frame];
        assert!(
            w.contains(
                "libveridian::types::CapRights::WRITE.0\n            | libveridian::types::CapRights::GRANT.0\n            | libveridian::types::CapRights::REVOKE.0,"
            ),
            "scratch frame mint drifted off W|G|V"
        );
        assert!(
            !w.contains("0xFFFF_FFFF"),
            "wildcard mask back on the scratch frame mint"
        );

        // vfs-server arm: ready WRITE, mbx frame RW, req WRITE, rsp READ.
        for (anchor, rights) in [
            ("CHILD_CSPACE_READY_NOTIF_SLOT", "CapRights::WRITE.0"),
            ("CHILD_CSPACE_MBX_FRAME_SLOT", "CapRights::RW.0"),
            ("CHILD_CSPACE_MBX_REQ_NOTIF_SLOT", "CapRights::WRITE.0"),
            ("CHILD_CSPACE_MBX_RSP_NOTIF_SLOT", "CapRights::READ.0"),
        ] {
            let at = loader
                .find(anchor)
                .unwrap_or_else(|| panic!("{anchor} mint arm gone"));
            let w = &loader[at..at + 400];
            assert!(
                w.contains(&format!("libveridian::types::{rights}")),
                "{anchor} mint drifted off {rights}"
            );
        }

        // Minimal-root pair (spawn_domain): self cnode WRITE, untyped WRITE.
        let cn = loader
            .find("Failed to inject self CNode cap")
            .expect("domain self-cnode arm gone");
        let w = &loader[cn - 500..cn];
        assert!(
            w.contains("libveridian::types::CapRights::WRITE.0,"),
            "domain self-cnode mint drifted off WRITE"
        );
        // Re-aim (pm-register): the untyped's R/W/G bits are the
        // created_cap_rights inheritance ceiling — WRITE-only made
        // every retyped IPC object rights-crippled (SYS_RECV needs
        // READ, IPC deposit needs GRANT). The cell re-derives to
        // R|W|G; the window widens past the provenance comment.
        let ut = loader
            .find("Failed to inject bootstrap Untyped")
            .expect("domain untyped arm gone");
        let w = &loader[ut - 900..ut];
        assert!(
            w.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
            ),
            "domain bootstrap-untyped mint drifted off R|W|G"
        );

        // Domain-service doorbells: req/rsp/irq all RW.
        for anchor in [
            "veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT",
            "veridian_shared::slot_layout::DOMAIN_SERVICE_RSP_NOTIF_SLOT",
            "veridian_shared::slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT",
        ] {
            let at = loader
                .find(anchor)
                .unwrap_or_else(|| panic!("{anchor} mint arm gone"));
            let w = &loader[at..at + 400];
            assert!(
                w.contains("libveridian::types::CapRights::RW.0"),
                "{anchor} doorbell drifted off RW"
            );
        }
    }

    /// Zero `CapRights::ALL` mints remain in the loader — every
    /// delivered edge there is now a narrowed mint (the census cells
    /// live in the central table).
    #[test]
    fn loader_all_mint_census_closed() {
        let loader = read_anchor(LOADER);
        assert_eq!(
            loader
                .matches("libveridian::types::CapRights::ALL.0")
                .count(),
            0,
            "an ALL-rights mint survives in init/src/loader.rs"
        );
        assert!(
            !loader.contains("0xFFFF_FFFF,\n        0,\n    ) == u64::MAX"),
            "a wildcard-rights mint survives in the loader"
        );
    }

    /// pm_loader's minimal-root pair: the self CNode stays WRITE —
    /// programs use slot 0 only as a mint/copy destination. The
    /// bootstrap untyped is re-derived to R|W|G (Re-aim
    /// (pm-register-r1), closing R-PMREG-1): its R/W/G bits are the
    /// `created_cap_rights` inheritance ceiling for whatever the
    /// program retypes from it, identical to the init-side D-PMREG-1
    /// fix — grant_untyped stays false on the only program spec, but
    /// the armed WRITE-only copy no longer pins the wedge shape.
    #[test]
    fn pm_loader_minimal_root_narrowed() {
        let pm = read_anchor(PM_LOADER);
        let cn = pm
            .find("Failed to inject self CNode cap")
            .expect("pm self-cnode arm gone");
        let w = &pm[cn - 500..cn];
        assert!(
            w.contains("libveridian::types::CapRights::WRITE.0,"),
            "pm self-cnode mint drifted off WRITE"
        );
        let ut = pm
            .find("Failed to inject bootstrap Untyped")
            .expect("pm untyped arm gone");
        // Re-aim (pm-register-r1): R|W|G literal + the window widens
        // past the provenance comment (the self-cnode WRITE literal
        // sits 1082 chars back — outside the window).
        let w = &pm[ut - 900..ut];
        assert!(
            w.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
            ),
            "pm bootstrap-untyped mint drifted off R|W|G"
        );
        assert!(
            !w.contains("libveridian::types::CapRights::WRITE.0,"),
            "pm bootstrap-untyped mint regressed to WRITE-only"
        );
        assert_eq!(
            pm.matches("libveridian::types::CapRights::ALL.0").count(),
            0,
            "an ALL-rights mint survives in pm/src/pm_loader.rs"
        );
    }

    /// The one cap-graph-machinery narrowing: interrupt_msi_bind mints
    /// its bound Interrupt cap at READ (bound-on-mint — the holder's
    /// only verb is SYS_IRQ_ACK, gated Interrupt+READ at both the bind
    /// and ack doors).
    #[test]
    fn msi_mint_read_only() {
        let space = read_anchor(CAP_SPACE);
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        let mint = space[msi..]
            .find("singleton encoding")
            .expect("msi mint comment gone");
        let w = &space[msi + mint..msi + mint + 800];
        assert!(
            w.contains("CapRights::READ,"),
            "MSI interrupt mint drifted off READ"
        );
        assert!(
            !w.contains("CapRights::ALL"),
            "MSI interrupt mint is ALL again"
        );
    }

    /// Residuals bound: init's root-CSpace mints stay ALL (source of
    /// authority — every downstream mint intersects against them), the
    /// family_mask default stays ALL, bootcheck's exerciser
    /// provisioning stays ALL, and the cap_transfer `rights` literals
    /// stay ALL as wire-dead metadata (the kernel resolves the
    /// resident cap at deposit).
    #[test]
    fn residuals_documented_and_present() {
        let space = read_anchor(CAP_SPACE);
        for needle in [
            "Capability::for_object(CapType::CNode, CapRights::ALL, root_handle)",
            "Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF0000u64)",
            "Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000u64)",
            "Capability::new(CapType::Policy, CapRights::ALL, 0)",
        ] {
            assert!(
                space.contains(needle),
                "root-cspace residual gone: {needle}"
            );
        }
        let caps = read_anchor("kernel/src/cap/capability.rs");
        assert!(
            caps.contains("CapRights::ALL"),
            "family_mask creation-rights default gone"
        );
        let main = read_anchor(INIT_MAIN);
        assert_eq!(
            main.matches("CapRights::ALL.0").count(),
            3,
            "bootcheck exerciser provisioning narrowed — charter drift"
        );
        let urt = read_anchor(URT);
        assert!(
            urt.contains("rights: CapRights::ALL"),
            "urt cap_transfer metadata literal gone — re-audit the wire model"
        );
    }

    /// The narrowed set's authority claim: no narrowed mint's new mask
    /// carries GRANT (except the scratch frame, where GRANT is the
    /// delegation itself) — so no narrowed edge can mint onward or be
    /// IPC-deposited by its holder.
    #[test]
    fn narrowed_mints_drop_grant() {
        let loader = read_anchor(LOADER);
        let space = read_anchor(CAP_SPACE);
        // Loader GRANT census: the four pre-existing RW|GRANT mints
        // (r01b3 EP + self EP + both service EPs) plus the scratch
        // frame's delegation GRANT — the only narrowed mint that
        // retains it, because GRANT is the vision→llm deposit itself.
        // Re-aim (pm-register): +1 — the grant_untyped bootstrap
        // untyped is R|W|G (its GRANT is the created_cap_rights
        // inheritance ceiling, not a verb on the untyped itself).
        assert_eq!(
            loader
                .matches("libveridian::types::CapRights::GRANT.0")
                .count(),
            6,
            "GRANT-bearing mint census in the loader drifted"
        );
        let msi = space.find("fn interrupt_msi_bind").expect("msi bind gone");
        let mint = space[msi..]
            .find("singleton encoding")
            .expect("msi mint gone");
        let w = &space[msi + mint..msi + mint + 800];
        assert!(
            !w.contains("CapRights::GRANT") && !w.contains("CapRights::RWG"),
            "MSI mint regained a delegation right"
        );
    }

    /// Deliverables present: the census doc, this pin's ledger row,
    /// the sidecar, and the admit-table entries.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(DOC);
        for needle in [
            "narrowed in-place",
            "residual",
            "cap-graph machinery",
            "provable need",
        ] {
            assert!(
                doc.contains(needle),
                "LEAST-PRIVILEGE.md missing `{needle}`"
            );
        }
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| least-privilege |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_least_privilege;"),
            "MODS missing"
        );
        assert!(successor_admits("| least-privilege |"), "ROWS missing");
    }
}
