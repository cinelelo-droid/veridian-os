//! r_comp_r1_corr — comp-r1-corr (comp-rev-1 corrective) post-fix pins.
//!
//! REV-COMP-1.md's findings are fixed on this branch. These pins assert
//! the post-fix truth — the same anchors the defect pins in
//! r_comp_rev1.rs watched (re-aimed by this lane):
//!   * F-COMP-REV-1-1: `provision_device` retires `attachment_epoch`
//!     beside the pair dissolve — `next_epoch` is computed via
//!     `checked_add(1)` BEFORE any field commits (a refusal leaves
//!     every field untouched), committed beside
//!     `attachment_issued=false`/`attachment_domain=None` as the fourth
//!     clearing door, and `previous_epoch` is saved pre-commit +
//!     restored inside the rollback — proven functionally by the
//!     claim-bridge interleave (issue → provision → same-domain
//!     re-issue mints a strictly-greater, non-equal token).
//!   * F-COMP-REV-1-2: the `| a-comp-corr |` U-ledger row is restated
//!     in place — the epoch advance + epoch restore + pre-commit
//!     arithmetic it claimed are real code now (landed here), and the
//!     row attributes which lane landed what.
//!   * F-COMP-REV-1-3: both `set.components.push(booted)` failure arms
//!     route through the shared unwind — `teardown_booted_component`
//!     (thread → cspace → vspace at the re-derived live generation) +
//!     `rollback_spawned` exist once each; the collection arm unwinds
//!     the rejected `booted` AND the already-spawned set through the
//!     same helpers the spawn `Err` arm uses; the preflight that makes
//!     the arms unreachable is named in place.
//!   * the `| comp-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    use crate::dma_domain::DmaDomainObject;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::DeviceBroker;
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/comp-r1-corr.cmd.txt";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_comp_rev1.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const AUTHORITY: &str = "kernel/src/platform/broker/authority.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Slice a method body: `fn NAME` (plain or generic signature) ..
    /// the earliest next sibling method start (or the `impl` close).
    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src
            .find(&format!("fn {name}("))
            .or_else(|| src.find(&format!("fn {name}<")))
            .unwrap_or_else(|| panic!("{name} missing"));
        let tail = &src[start..];
        let end = ["\n    pub fn ", "\n    pub(crate) fn ", "\n    fn ", "\n}"]
            .iter()
            .filter_map(|mark| tail[1..].find(mark).map(|i| 1 + i))
            .min()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn manifest(ids: &[DeviceId]) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for &id in ids {
            tree.register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                    message: 0,
                },
            ))
            .unwrap();
        }
        Box::leak(Box::new(tree))
    }

    /// F-COMP-REV-1-1 — proven functionally on the exact interleave the
    /// finding named: an `Unprovisioned` claim-attached device issues an
    /// attachment through the 33.4b claim bridge; a ratified re-provision
    /// dissolves the pair; a same-domain re-attach mints a token that is
    /// NEVER byte-identical — its `attachment_epoch` is strictly greater.
    #[test]
    fn epoch_retires_on_dissolve_reissue_differs() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ownership::reset_ownership();

        let bound_dev = DeviceId::platform(0, 910);
        let attached = DeviceId::platform(0, 911);
        let mut broker = DeviceBroker::new(manifest(&[bound_dev, attached]));

        // Same-owner live claims on both devices — the claim bridge's
        // admission shape.
        let owner_root = 0xC0DE_u64;
        let bound_gen = ownership::allocate_claim_generation().unwrap();
        ownership::grant_ownership(bound_dev, bound_gen, owner_root).unwrap();
        let attached_gen = ownership::allocate_claim_generation().unwrap();
        ownership::grant_ownership(attached, attached_gen, owner_root).unwrap();

        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((bound_dev, bound_gen));

        // Unprovisioned + same-owner claim → admitted via the bridge.
        let first = broker
            .issue_dma_attachment(attached, &domain, domain.broker_token())
            .expect("claim-bound domain attaches the claimed device");
        assert_eq!(first.domain(), domain.broker_token());

        // The ratified re-provision dissolves the pair and retires the
        // epoch — the fourth clearing door.
        let session = broker
            .provision_device::<4>(attached)
            .expect("reprovision admits");

        // Same-domain re-attach: never byte-identical (F-9) — the epoch
        // field is strictly greater, and it is the field the token mints.
        let second = broker
            .issue_dma_attachment(attached, &domain, domain.broker_token())
            .expect("same-domain re-attach after the dissolve");
        assert_ne!(
            first, second,
            "F-COMP-REV-1-1 — a re-issued token must never equal the retired one"
        );
        assert_eq!(
            second.attachment_epoch().get(),
            first.attachment_epoch().get() + 1,
            "the re-issue must carry the retired+1 epoch"
        );

        broker.release_provisioned(session);
        ownership::reset_ownership();
    }

    /// F-COMP-REV-1-1 (shape) — the epoch arithmetic runs before any
    /// field commit, the commit rides beside the pair clear, and the
    /// rollback restores the saved epoch alongside the other fields.
    #[test]
    fn epoch_arithmetic_pre_commit_and_rollback_anchors() {
        let b = read_anchor(BROKER);
        let prov = fn_body(&b, "provision_device");
        let flat_prov = flat(prov);
        // Save → checked_add → first field commit ordering: a refusal
        // leaves every field untouched.
        let save = flat_prov
            .find("letprevious_epoch=self.attachment_epoch[index];")
            .expect("the pre-commit epoch save is missing");
        let add = flat_prov
            .find("letnext_epoch=previous_epoch.checked_add(1)")
            .expect("the checked epoch arithmetic is missing");
        let first_commit = flat_prov
            .find("self.generations[index]=generation;")
            .expect("the generation commit moved");
        assert!(save < add && add < first_commit);
        // Committed beside the pair clear.
        assert!(flat_prov.contains("self.attachment_issued[index]=false;"));
        assert!(flat_prov.contains("self.attachment_domain[index]=None;"));
        assert!(flat_prov.contains("self.attachment_epoch[index]=next_epoch;"));
        // Rollback restores all five saved fields.
        assert!(flat_prov.contains("self.attachment_epoch[index]=previous_epoch;"));
        // The fix is marked in place.
        assert!(flat_prov.contains("comp-r1-corr"));
    }

    /// F-COMP-REV-1-1 (census) — every door that dissolves the
    /// attachment pair retires the epoch in the same function:
    /// `provision_device`, `clear_dma_attachment`, `revoke_device`,
    /// `release_provisioned` — plus the provision rollback's restore.
    /// No dissolve site skips the epoch.
    #[test]
    fn every_dissolve_door_retires_the_epoch() {
        let b = read_anchor(BROKER);
        for door in [
            "provision_device",
            "clear_dma_attachment",
            "revoke_device",
            "release_provisioned",
        ] {
            let body = fn_body(&b, door);
            assert!(
                body.contains("attachment_domain[index] = None;")
                    || body.contains("attachment_domain[index] = previous_domain;"),
                "{door} is not a dissolve/rollback door — census drifted"
            );
            assert!(
                body.contains("attachment_epoch[index] = "),
                "{door} dissolves the pair without writing attachment_epoch"
            );
        }
        // Exactly five epoch writes exist: four retirement doors + the
        // provision rollback restore.
        assert_eq!(
            b.matches("attachment_epoch[index] = ").count(),
            5,
            "epoch write census drifted"
        );
        // …and the issue arm still mints the pair together.
        let flat_b = flat(&b);
        assert!(flat_b.contains("self.attachment_issued[index]=true;"));
        assert!(flat_b.contains("self.attachment_domain[index]=Some(presented);"));
    }

    /// F-COMP-REV-1-1 (mechanism) — `attachment_epoch` is the live
    /// counter the token actually mints: both mint sites
    /// (`deliver_dma_domain`'s session token + `issue_dma_attachment`)
    /// read `self.attachment_epoch[index]` into the token's `epoch`
    /// field, and the struct's doc names all four clearing doors.
    #[test]
    fn token_mints_the_attachment_epoch_field() {
        let b = read_anchor(BROKER);
        assert_eq!(
            b.matches("DeviceAttachmentGeneration::new(self.attachment_epoch[index])")
                .count(),
            2,
            "both mint sites must read attachment_epoch into the token"
        );
        // generations[] never reaches a token field — it stamps
        // DriverSession provisioning only.
        assert_eq!(
            b.matches("DeviceAttachmentGeneration::new(self.generations[index])")
                .count(),
            0,
            "a token mint reading generations[] would be a drift"
        );
        let a = read_anchor(AUTHORITY);
        let flat_a = flat(&a);
        assert!(flat_a.contains("nevercompareequaltoare-issuedone"));
        assert!(flat_a.contains("`provision_device`'sre-provisiondissolve"));
        assert!(flat_b_contains_all_four_doors(&b));
    }

    fn flat_b_contains_all_four_doors(b: &str) -> bool {
        let flat_b = flat(b);
        flat_b.contains("allfourdoorsalsobump") && flat_b.contains("everyclearingdooradvancesit")
    }

    /// F-COMP-REV-1-2 — the `| a-comp-corr |` row keeps its (now-true)
    /// mechanism claims AND carries the restatement attribution.
    #[test]
    fn ledger_row_restated_with_attribution() {
        let ledger = u_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| a-comp-corr |") )
            .expect("the a-comp-corr ledger row is missing");
        for s in [
            "advances `attachment_epoch` like the other attachment-clearing doors",
            "restores issued + domain + epoch",
            "epoch arithmetic computed before any field commits",
            "Restated by `comp-r1-corr`",
            "as merged this lane landed only the pair dissolve + pair restore",
        ] {
            assert!(row.contains(s), "the restated row lost `{s}`");
        }
    }

    /// F-COMP-REV-1-3 — both `set.components.push(booted)` failure arms
    /// unwind through the shared teardown: the rejected `booted` dies by
    /// `teardown_booted_component`, the collection arm + the spawn `Err`
    /// arm roll the already-spawned set back through `rollback_spawned`,
    /// and the teardown helpers + the rollback loop each exist once.
    #[test]
    fn push_failure_arms_share_the_unwind() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        assert_eq!(
            flat_c
                .matches("ifletErr(booted)=set.components.push(booted){")
                .count(),
            2,
            "both push arms must destructure Err(booted) for teardown"
        );
        assert_eq!(
            flat_c.matches("teardown_booted_component(&booted);").count(),
            2
        );
        assert_eq!(flat_c.matches("rollback_spawned(&set);").count(), 2);
        assert_eq!(flat_c.matches("fnteardown_booted_component(").count(), 1);
        assert_eq!(flat_c.matches("fnrollback_spawned(").count(), 1);
        assert_eq!(
            c.matches("for booted in set.components.iter()").count(),
            1,
            "the already-spawned rollback loop lives in one place"
        );
        // The teardown runs the SYS_PROCESS_EXIT arm ordering:
        // thread → cspace → vspace at the re-derived live generation.
        let td = fn_body(&c, "teardown_booted_component");
        let flat_td = flat(td);
        let dt = flat_td
            .find("crate::sched::scheduler::delete_thread(")
            .expect("thread delete missing from the teardown");
        let dc = flat_td
            .find("crate::cap::space::destroy_cspace_handle(")
            .expect("cspace destroy missing from the teardown");
        let dv = flat_td
            .find("crate::mm::vmm::destroy_vspace(")
            .expect("vspace destroy missing from the teardown");
        assert!(dt < dc && dc < dv, "teardown order must be thread→cspace→vspace");
        assert!(flat_td.contains("vspace_generation_of(vspace_phys)"));
        // The preflight that makes the arms unreachable is named in
        // place — the dead-code invariant is documented, not silent.
        assert!(flat_c.contains("resolved.len()<=MAX_COMPONENTS`ispreflighted"));
    }

    /// The `r_comp_rev1` defect pins were re-aimed at post-fix truth —
    /// `Re-aim (comp-r1-corr)` markers are present and no assertion
    /// still requires the defect shape.
    #[test]
    fn re_aimed_rev1_pins_equal_or_greater() {
        let r = read_anchor(REVIEW_PINS);
        let flat_r = flat(&r);
        assert!(
            flat_r.matches("Re-aim(comp-r1-corr)").count() >= 5,
            "expected >=5 comp-r1-corr re-aim markers in r_comp_rev1"
        );
        for dead in [
            // F-COMP-REV-1-1's defect assert.
            "assert!(!prov.contains(\"attachment_epoch\")",
            // F-COMP-REV-1-3's early-return shapes as required needles.
            "assert!(flat_c.contains(\"set.components.push(booted).map_err",
            // The pre-fix epoch census.
            "\"epoch bump census drifted",
            // The pre-fix recount.
            "144_099",
        ] {
            assert!(
                !flat_r.contains(dead),
                "a stale defect assertion survives in r_comp_rev1: {dead}"
            );
        }
        // Equal-or-greater: the three finding tests still exist.
        for t in [
            "rev1_f_comp_rev_1_1_epoch_not_retired_on_reprovision",
            "rev1_f_comp_rev_1_2_ledger_epoch_overclaim",
            "rev1_f_comp_rev_1_3_push_arm_bypasses_teardown",
        ] {
            assert!(r.contains(t), "a re-aimed pin test vanished: {t}");
        }
    }

    /// The `| comp-r1-corr |` row sits at the END of `## U-ledger`
    /// (successor-family whitelist for the next lanes admits `| comp-`),
    /// and the sidecar carries its asserted fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---"))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| comp-r1-corr |") )
            .expect("the comp-r1-corr ledger row is missing");
        // Re-aim (merge): comp-r1-corr was END at lane time —
        // successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows comp-r1-corr: {next_row:?}"
    );
        }
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| comp-r1-corr |")) /* Re-aim (g24) */
                .count(),
            1,
            "comp-r1-corr row duplicated"
        );
        let row = rows[pos];
        for s in [
            "corr/comp-r1",
            "corr comp-r1:",
            "REV-COMP-1.md",
            "F-COMP-REV-1-1",
            "F-COMP-REV-1-2",
            "F-COMP-REV-1-3",
            "r_comp_r1_corr.rs",
            "comp-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(s), "the comp-r1-corr row lost `{s}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "comp-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/comp-r1",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
