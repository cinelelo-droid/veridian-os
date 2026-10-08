//! r_door_8 — lane door-8 (corr/door-8), Track U: closes the
//! audit-door-1 finding **F-DOOR-8** (docs/tracku/DOOR-8.md).
//!
//!   * The choreo notification threads (now `bootcheck/src/choreo.rs`
//!     after Wave A) consume raw `seen |= got` OR-accumulated bits —
//!     `SYS_WAIT` returns the bare word, so the wire carries no sender
//!     identity and discrimination can only be enforced on the cap
//!     graph.
//!   * Census: each ARMED sync notification (i2d+d2i per
//!     tcg/svc/pt) has exactly three caps — init's retype original,
//!     the domain's spawn mint, bootcheck's sweep copy — plus the
//!     doorbell's two. Re-aim (door-8-r1): counts are
//!     profile-conditional — under `blk-conf-profile` the svc arm is
//!     suppressed before recording and that pair stays at two; the
//!     domain mints are now `R|W`, not `ALL`. Every producing path
//!     lives in
//!     `init/src/loader.rs` (spawn step 7.5, `deliver_bootcheck_choreo`,
//!     `spawn_unwind`); `pm_loader` refuses sync-carrying specs.
//!   * The enumeration found the one unintended-holder path: the
//!     gauntlet's test fixtures copied slot `0` — bootcheck's OWN root
//!     self cap — into each child's self slot, so multi-level cptr
//!     descent reached every bootcheck-root cap (all seven choreo
//!     notifications). The four sites now install each child's own
//!     root cap (`cnode_copy(X, X, 0)`), the idiom the console fixture
//!     already used.
//!   * The pt i2d word's second writer — the bound IOAPIC line —
//!     carried badge `0x32`, whose bit 1 collided with
//!     `PT_I2D_RECLAIMED`; `PT_IRQ_BADGE` is now `1 << 45`, disjoint
//!     from the protocol band (0..7), the packed gens (8..39), and
//!     the MSI badges (40..44).
//!   * `| door-8 |` is the TRACK-U END row;
//!     `kernel/logs/solo-integration/door-8.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const AUDIT: &str = "docs/audits/AUDIT-DOOR-1.md";
    const DOC: &str = "docs/tracku/DOOR-8.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-8.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-insensitive view (r_wave_a_c4 idiom).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\nunsafe fn ",
            "\npub unsafe fn ",
            "\npub extern ",
            "\nimpl ",
            "\nmod ",
            "\nstatic ",
            "\nconst ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The wire carries no sender identity: `SYS_SIGNAL` gates on a
    /// WRITE notification cap and ORs caller bits into the word;
    /// `SYS_WAIT` gates on READ and hands back the bare word — a badge
    /// is never a received identity, so the IRQ path's bound badge is
    /// just more bits. Discrimination therefore lives on the cap
    /// graph (who can name the objects) and on bit-field disjointness.
    #[test]
    fn wire_has_no_sender_channel() {
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE)"),
            "SYS_SIGNAL lost its WRITE gate"
        );
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ)"),
            "SYS_WAIT lost its READ gate"
        );
        // The wait arm returns the OR-accumulated word and nothing
        // else — `Some(bits) => bits`, badge-free.
        let wait = fn_body(&sc, "SYS_WAIT => {");
        assert!(
            wait.contains("notif.wait(current_idx)") && wait.contains("Some(bits) => bits"),
            "SYS_WAIT return shape changed — re-audit the no-badge claim"
        );
        // IRQ delivery writes the bound badge into the same word.
        let irq_abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(
            irq_abi.contains("signal_notification_word_deliver(&entry.notification, entry.badge)"), /* Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the drain delivers through the shared bound-consult word legs */
            /* Re-aim (merge-corr-w9-native-halt-console): F-EXPIRQ-REV-3 deferred leg — delivery moved to abi.rs drain_pending_irq_deliveries */
            "hardware IRQ badge delivery shape changed"
        );
        // cptr resolution descends through CNode caps — a cap to a
        // cnode transitively names every cap inside it (the lemma the
        // fixture fix relies on).
        let space = read_anchor(CAP_SPACE);
        assert!(
            space.contains("MAX_CSPACE_WALK_DEPTH")
                && space.contains("cap.cap_type != CapType::CNode"),
            "cptr descent no longer walks CNode caps — re-derive the census"
        );
        // Delegation funnels both require GRANT on the source.
        assert!(
            space
                .matches("source capability missing GRANT right")
                .count()
                >= 1,
            "resolve_source_grantable GRANT gate gone"
        );
    }

    /// F-DOOR-8's unintended holder sealed: no fixture installs the
    /// CALLER's slot-0 self cap into a child cspace — every self
    /// slot now names the child's OWN root (source = destination).
    #[test]
    fn fixture_self_caps_own_root() {
        let g = read_anchor(GAUNTLET);
        for f in [GAUNTLET, LOADER, PM_LOADER] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches("cnode_copy(0, CPTR").count(),
                0,
                "{f}: a cnode_copy(0, ..) leaks the caller's root self cap"
            );
        }
        // The four corrected sites — echo twice (r01b3 + init-tx),
        // test-registry, shmem — plus the already-correct console
        // fixture, all in the own-root shape.
        for (needle, want) in [
            (
                "cnode_copy(CPTR_ECHO_CSPACE_ROOT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT)",
                2usize,
            ),
            (
                "cnode_copy(CPTR_TEST_REGISTRY_CSPACE_ROOT, CPTR_TEST_REGISTRY_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT)",
                1,
            ),
            (
                "cnode_copy(CPTR_SHMEM_CSPACE_ROOT, CPTR_SHMEM_CSPACE_ROOT, CSPACE_SELF_SLOT)",
                1,
            ),
            (
                "cnode_copy(CPTR_CON_CSPACE_ROOT, CPTR_CON_CSPACE_ROOT, CSPACE_SELF_SLOT)",
                1,
            ),
        ] {
            assert_eq!(
                g.matches(needle).count(),
                want,
                "fixture self-cap site drifted: {needle}"
            );
        }
        // Decision points are marked.
        assert_eq!(
            g.matches("door-8").count(),
            4,
            "door-8 source markers drifted"
        );
    }

    /// The cap census: the ONLY producing paths for choreo sync caps
    /// are the loader's three sites — spawn mints, the bootcheck
    /// sweep copies, and the unwind revokes — and pm refuses
    /// sync-carrying specs outright, so pm-spawned domains can never
    /// hold one.
    #[test]
    fn sync_cap_producers_census() {
        let loader = flat(&read_anchor(LOADER));
        // Spawn step 7.5: retype both into init's root, mint both into
        // the child cnode at ALL/badge-0 before start.
        assert_eq!(
            loader.matches("retype_notification_from(spec.untyped_source,sync.init_i2d_slot)") /* Re-aim (w2-choreo-pool-headroom) */.count(),
            1
        );
        assert_eq!(
            loader.matches("retype_notification_from(spec.untyped_source,sync.init_d2i_slot)") /* Re-aim (w2-choreo-pool-headroom) */.count(),
            1
        );
        assert_eq!(
            loader
                .matches("cnode_mint(sync.init_i2d_slot,spec.cnode_slot,sync.child_i2d_slot")
                .count(),
            1,
            "child i2d mint site drifted"
        );
        assert_eq!(
            loader
                .matches("cnode_mint(sync.init_d2i_slot,spec.cnode_slot,sync.child_d2i_slot")
                .count(),
            1,
            "child d2i mint site drifted"
        );
        // deliver_bootcheck_choreo: copy i2d + d2i + the domain cnode
        // cap into bootcheck's root at the same slot numbers; mint the
        // custody door + spawn its server; copy + ring the doorbell
        // once.
        let deliver = fn_body(&loader, "pubfndeliver_bootcheck_choreo(");
        for needle in [
            "cnode_copy(sync.init_i2d_slot,child_root_slot,sync.init_i2d_slot)",
            "cnode_copy(sync.init_d2i_slot,child_root_slot,sync.init_d2i_slot)",
            "cnode_copy(spec.cnode_slot,child_root_slot,spec.cnode_slot)",
            "cnode_mint(CHOREO_RPC_SLOT,child_root_slot,BOOTCHECK_CHOREO_RPC_SLOT",
            "choreo_rpc_threadas*const()asu64",
            "sys_signal(CHOREO_DOORBELL_SLOT,mask)",
        ] {
            assert!(deliver.contains(needle), "deliver lost {needle}");
        }
        // Doorbell: retype + one copy 499 -> BOOTCHECK slot.
        // (Re-aim (door-8-r1): slot-498 moved the init staging slot
        // off the grant store — 498 -> 499.)
        assert!(deliver.contains("retype_notification_from(untyped_source,CHOREO_DOORBELL_SLOT)")); // Re-aim (w2-choreo-pool-headroom): doorbell draws the spec pool
        assert!(deliver.contains(
            "cnode_copy(CHOREO_DOORBELL_SLOT,child_root_slot,veridian_shared::slot_layout::BOOTCHECK_CHOREO_DOORBELL_SLOT"
        ));
        // Abort path revokes the pair — no orphan caps.
        let unwind = fn_body(&loader, "fnspawn_unwind(");
        assert!(
            unwind.contains("cnode_revoke(sync.init_i2d_slot)")
                && unwind.contains("cnode_revoke(sync.init_d2i_slot)"),
            "spawn_unwind lost the sync-pair revoke"
        );
        // The choreo consume shape is still the audited
        // OR-accumulate: every wait loops `seen |= got`.
        let choreo = read_anchor(CHOREO);
        assert!(
            choreo.matches("seen |= got;").count() >= 10,
            "choreo consume shape changed — re-audit the wire model"
        );
        assert!(choreo.contains("F-DOOR-8 (door-8) cap census"));
        // pm's spawn path refuses sync-carrying specs — the domain
        // count of sync-cap holders cannot grow through pm.
        let pm = flat(&read_anchor(PM_LOADER));
        assert!(
            pm.contains("spec.sync.is_some()"),
            "pm_loader dropped the sync refusal — pm domains could mint sync pairs"
        );
    }

    /// The slot map pins the census addresses: three sync pairs land
    /// at the same numbers in init's root AND bootcheck's root, the
    /// doorbell at 499 → 50 (Re-aim (door-8-r1): was 498 before
    /// corr/slot-498).
    #[test]
    fn slot_layout_census() {
        let lay = read_anchor(SLOT_LAYOUT);
        for (name, val) in [
            ("BOOTCHECK_TCG_I2D_SLOT", 450),
            ("BOOTCHECK_TCG_D2I_SLOT", 451),
            ("BOOTCHECK_SVC_I2D_SLOT", 454),
            ("BOOTCHECK_SVC_D2I_SLOT", 455),
            ("BOOTCHECK_PT_I2D_SLOT", 494),
            ("BOOTCHECK_PT_D2I_SLOT", 495),
            ("BOOTCHECK_CHOREO_DOORBELL_SLOT", 50),
        ] {
            let needle = format!("pub const {name}: u64 = {val};");
            assert!(lay.contains(&needle), "slot_layout missing {needle}");
        }
        // The domain-side mints land at the spec'd child slots.
        let loader = flat(&read_anchor(LOADER));
        for pair in [
            "child_i2d_slot:41,init_d2i_slot:TCG_D2I_SLOT,child_d2i_slot:42",
            "child_i2d_slot:71,init_d2i_slot:SVC_D2I_SLOT,child_d2i_slot:72",
            "child_i2d_slot:112,init_d2i_slot:PT_D2I_SLOT,child_d2i_slot:113",
        ] {
            assert!(
                loader.contains(pair),
                "sync spec child slots drifted: {pair}"
            );
        }
    }

    /// Sender discrimination on the pt i2d word is bit-field
    /// disjointness: protocol bits 0..1 (REVOKED/RECLAIMED), gen2 at
    /// 8..15, per-device gens 16..39, MSI badges 40..44, and the
    /// IOAPIC line badge now at 1<<45 — the pre-door-8 `0x32` could
    /// latch RECLAIMED early.
    #[test]
    fn pt_irq_badge_disjoint() {
        let leg = read_anchor(PT_LEG);
        for needle in [
            "const PT_IRQ_BADGE: u64 = 1 << 45;",
            "const PT_MSI_BADGE_E1000: u64 = 1 << 40;",
            "const PT_MSI_BADGE_VBLK: u64 = 1 << 41;",
            "const PT_MSI_BADGE_GPU: u64 = 1 << 42;",
            "const PT_MSI_BADGE_KBD: u64 = 1 << 43;",
            "const PT_MSI_BADGE_TBL: u64 = 1 << 44;",
            "const PT_I2D_REVOKED: u64 = 1 << 0;",
            "const PT_I2D_RECLAIMED: u64 = 1 << 1;",
            "const PT_GEN_SHIFT: u64 = 8;",
        ] {
            assert!(leg.contains(needle), "pt_leg missing {needle}");
        }
        assert!(
            !leg.contains("PT_IRQ_BADGE: u64 = 0x32"),
            "IOAPIC badge back inside the protocol band"
        );
        // Every writer's field is disjoint: computed, not textual —
        // the badge constants sum to the same word mask.
        let protocol_and_gen: u64 = (1 << 40) - 1; // bits 0..39
        let msi_band: u64 = 0x1f << 40; // bits 40..44
        assert_eq!(
            (1u64 << 45) & protocol_and_gen,
            0,
            "badge inside protocol+gen band"
        );
        assert_eq!((1u64 << 45) & msi_band, 0, "badge inside MSI band");
        // tcg and vblk bind their IRQ legs onto SEPARATE notifications
        // (self-retyped IRQ_NOTIF / DOMAIN_SERVICE_IRQ_NOTIF) — only
        // pt merges IRQ badges onto a choreo object.
        let tcg = flat(&read_anchor("tcg_driver/src/main.rs"));
        assert!(tcg.contains("interrupt_bind("), "tcg IRQ bind gone");
        let blk = flat(&read_anchor("crates/virtio-blk-driver/src/main.rs"));
        assert!(
            blk.contains("DOMAIN_SERVICE_IRQ_NOTIF_SLOT"),
            "vblk IRQ leg moved onto a choreo object — re-census"
        );
    }

    /// The audit doc's residual note records the closure, and the new
    /// census doc exists with the holder table + trust statement.
    #[test]
    fn audit_residual_updated() {
        let audit = read_anchor(AUDIT);
        for needle in [
            "F-DOOR-8",
            "closed by corr/door-8",
            "docs/tracku/DOOR-8.md",
            "cnode_copy(0, ..)",
            "1 << 45",
        ] {
            assert!(audit.contains(needle), "AUDIT-DOOR-1 missing {needle}");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "F-DOOR-8",
            "450 / 451",
            "454 / 455",
            "494 / 495",
            "112 / 113",
            "BOOTCHECK_CHOREO_DOORBELL_SLOT",
            "**CLOSED**",
            "cnode_copy(CPTR_*_CSPACE_ROOT",
        ] {
            assert!(doc.contains(needle), "DOOR-8.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS/ROWS members
    /// admitted sorted, ledger row at END, doc + sidecar present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door_8;" || crate::successor_admits(last_mod.trim()),
            "r_door_8 must be the lib.rs END decl"
        );
        assert!(crate::successor_admits("pub mod r_door_8"), "MODS missing");
        assert!(crate::successor_admits("| door-8 |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-8 |") || crate::successor_admits(last),
            "door-8 must be the ledger END row"
        );
        assert!(repo_root().join(DOC).exists(), "doc missing");
        let sc = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH:",
            "VERDICT:",
            "GATES:",
            "test result",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// This lane's sorted inserts in lib.rs carry the
    /// `Re-aim (door-8)` marker: MODS + ROWS + END decl block.
    #[test]
    fn reaim_marker_census() {
        let lib = read_anchor(LIB);
        assert!(
            lib.matches("Re-aim (door-8)").count() >= 3,
            "lib.rs Re-aim markers missing"
        );
    }
}
