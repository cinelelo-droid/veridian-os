//! Phase 24.8b — adversarial pins on the IRQ lifecycle surface
//! (merged audit `REVIEW-EXTERNAL-PHASE24-ADVERSARIAL-2026-09-19.md`):
//!
//! - **F-1 line identity**: `LegacyIsaLine.line` is u16 and must never
//!   truncate through a u8. `push_irq_source` rejects a line the IRQ
//!   path cannot program (the IOAPIC's register-select index
//!   `IOREDTBL_BASE + 2*irq` is a u8 — `MAX_BINDABLE_IRQ_LINE`/`MAX_IRQ_LINE`
//!   = 120), BIND/ACK re-check the bound, and no `irq as u8` remains on
//!   the path.
//! - **F-2 unbind lifecycle**: `BOUND_INTERRUPTS` is not immortal —
//!   `kill_claim_edges` drops every line the dying claim bound
//!   (`unbind_irq_lines_for_claim`), a binding whose Notification cap
//!   is dead is reclaimed (`reap_dead_bound_interrupts` on bind +
//!   evict in `trigger_hardware_interrupt`), a freed line re-binds,
//!   and the 16-slot table's exhaustion stays a typed error.
//! - **IRQ_ACK ownership**: `irq_ack_allowed` admits only a cap still
//!   bound to the recorded claim (claim-bound lines) or a live-edge
//!   Interrupt singleton (non-claim lines); dead edges, foreign claims
//!   and unbound edges fail.
//!
//! The production dispatch arms are not host-compiled, so arm-level
//! behaviour is pinned at source level; the registry/lifecycle helpers
//! are exercised behaviorally.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::platform::device_tree::{
        DeviceId, DeviceResources, MAX_BINDABLE_IRQ_LINE,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;
    use crate::platform::PlatformError;
    use crate::source_pins::read_anchor;
    use crate::syscall::{
        irq_ack_allowed, reap_dead_bound_interrupts, unbind_irq_lines_for_claim,
        BoundInterrupt, BOUND_INTERRUPTS,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures ──────────────────────────────────────────────────────
    // `cap_still_live`/`reap_dead_bound_interrupts` read the GLOBAL
    // `CAP_SPACE` — fixtures drive that instance directly (TEST_LOCK
    // serializes the suite's shared-state tests) and reset it on exit.

    /// A fresh global state slice: reset CDT + claim tables + the IRQ
    /// registry + CAP_SPACE so each pin owns the surface it mutates.
    /// Returns the root CNode's object id.
    fn fresh_irq_state() -> u64 {
        CDT.lock().init(2048);
        ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        let mut space = crate::cap::space::CAP_SPACE.lock();
        *space = CapabilitySpace::new();
        space.test_create_cnode(6).expect("root CNode")
    }

    /// Leave the global state slices empty for the next pin.
    fn teardown_irq_state() {
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        *crate::cap::space::CAP_SPACE.lock() = CapabilitySpace::new();
    }

    /// Install a `Notification` object + cap in `root` at `slot` and
    /// return the stamped capability (live edge, registry-backed).
    fn install_notification(root: u64, slot: usize) -> Capability {
        let mut space = crate::cap::space::CAP_SPACE.lock();
        space
            .test_create_notification(root, slot)
            .expect("notification install");
        space
            .test_slot_cap(root, slot)
            .expect("notification cap present")
    }

    /// Install an `Interrupt` singleton cap for `line` — stamped with a
    /// real CDT edge by the insert funnel — and return it.
    fn install_interrupt_cap(root: u64, slot: usize, line: u16) -> Capability {
        let encoded = (line as u64) << 16 | line as u64;
        let mut space = crate::cap::space::CAP_SPACE.lock();
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(CapType::Interrupt, CapRights::ALL, encoded),
            )
            .expect("interrupt cap install");
        space
            .test_slot_cap(root, slot)
            .expect("interrupt cap present")
    }

    fn bound_entry(
        irq: u16,
        notification: &Capability,
        claim: Option<(DeviceId, u32)>,
    ) -> BoundInterrupt {
        BoundInterrupt {
            irq,
            notification: notification.clone(),
            badge: 0xAA55,
            handler: None,
            claim,
                msi: None,
        }
    }

    fn registry_has(irq: u16) -> bool {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .any(|bound| bound.irq == irq)
    }

    const DEV_A: DeviceId = DeviceId::platform(1, 0xA0);
    const DEV_B: DeviceId = DeviceId::platform(1, 0xB0);

    // ── F-1: declare-time bound ──────────────────────────────────────

    #[test]
    fn r24_8b_push_irq_source_rejects_unprogrammable_lines() {
        let _guard = TEST_LOCK.lock().unwrap();
        let mut resources = DeviceResources::empty();
        // The last line the IOAPIC's u8 register-select index can
        // express is accepted.
        resources
            .push_irq_source(InterruptSource::LegacyIsaLine {
                line: MAX_BINDABLE_IRQ_LINE - 1,
            })
            .expect("line 119 is programmable");
        // The boundary line fails closed — and so does any wider u16
        // line (0x0100 would alias line 0 under a u8 truncation).
        for line in [MAX_BINDABLE_IRQ_LINE, 0x0100u16, u16::MAX] {
            assert_eq!(
                resources.push_irq_source(InterruptSource::LegacyIsaLine { line }),
                Err(PlatformError::InvalidProperty),
                "LegacyIsaLine {{ line: {line} }} must be rejected"
            );
        }
        // Rejections consumed no slot: the declared line can be re-pushed
        // (dedup still sees it) and a second in-range line still lands.
        assert_eq!(
            resources.push_irq_source(InterruptSource::LegacyIsaLine {
                line: MAX_BINDABLE_IRQ_LINE - 1,
            }),
            Err(PlatformError::InvalidProperty),
            "dedup still applies to in-range lines"
        );
        resources
            .push_irq_source(InterruptSource::LegacyIsaLine { line: 5 })
            .expect("in-range line lands after rejections");
        // A third source exceeds the 2-slot bound — capacity check intact.
        assert_eq!(
            resources.push_irq_source(InterruptSource::LegacyIsaLine { line: 6 }),
            Err(PlatformError::DeviceCapacityExceeded)
        );

        // MSI/MSI-X sources are message-signalled — the line bound does
        // not gate them.
        let bdf = PciBdf::new(0, 0, 4, 0).expect("valid BDF");
        let mut resources = DeviceResources::empty();
        resources
            .push_irq_source(InterruptSource::PciMsi {
                bdf,
                message: u16::MAX,
            })
            .expect("MSI message selectors are not line-bounded");
        resources
            .push_irq_source(InterruptSource::PciMsiX {
                bdf,
                table_entry: u16::MAX,
            })
            .expect("MSI-X table entries are not line-bounded");
    }

    // ── F-2: unbind lifecycle ────────────────────────────────────────

    #[test]
    fn r24_8b_claim_death_unbinds_every_bound_line() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let notif = install_notification(root, 1);

        // Two lines claimed by DEV_A gen 1, one by DEV_B gen 1, one
        // stale generation of DEV_A, one bound outside any claim.
        let entries = [
            (3u16, Some((DEV_A, 1u32))),
            (7, Some((DEV_A, 1))),
            (9, Some((DEV_B, 1))),
            (11, Some((DEV_A, 2))),
            (13, None),
        ];
        {
            let mut registry = BOUND_INTERRUPTS.lock();
            for (slot, (irq, claim)) in registry.iter_mut().zip(entries.iter()) {
                *slot = Some(bound_entry(*irq, &notif, *claim));
            }
        }

        // Claim death (DEV_A, gen 1): both of its lines unbind, and
        // only its lines.
        let mut evicted = unbind_irq_lines_for_claim(DEV_A, 1);
        evicted.sort_unstable();
        assert_eq!(evicted.as_slice(), &[3, 7]);
        assert!(!registry_has(3) && !registry_has(7));
        assert!(registry_has(9), "other device's claim untouched");
        assert!(registry_has(11), "a different generation survives");
        assert!(registry_has(13), "non-claim binding survives");

        // A freed line re-binds — the slot is genuinely back in
        // circulation, not tombstoned.
        {
            let mut registry = BOUND_INTERRUPTS.lock();
            let empty = registry
                .iter_mut()
                .find(|slot| slot.is_none())
                .expect("evicted slots are reusable");
            *empty = Some(bound_entry(3, &notif, Some((DEV_B, 1))));
        }
        assert!(registry_has(3));

        // Unbinding a claim with no lines is a no-op.
        assert!(unbind_irq_lines_for_claim(DEV_A, 9).is_empty());
        assert!(registry_has(9) && registry_has(11) && registry_has(13) && registry_has(3));
        teardown_irq_state();
    }

    #[test]
    fn r24_8b_dead_notification_cap_is_reclaimed() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let live = install_notification(root, 1);
        let dying = install_notification(root, 2);

        {
            let mut registry = BOUND_INTERRUPTS.lock();
            registry[0] = Some(bound_entry(4, &live, None));
            registry[1] = Some(bound_entry(8, &dying, Some((DEV_A, 1))));
        }

        // Kill the second notification's CDT edge — its cap is now a
        // corpse: dead edge means cap_usable fails even though the cap
        // bits still sit in the slot.
        CDT.lock().revoke(dying.cdt_node);
        assert!(crate::cap::space::cap_still_live(&live));
        assert!(!crate::cap::space::cap_still_live(&dying));

        let evicted = reap_dead_bound_interrupts();
        assert_eq!(evicted.as_slice(), &[8]);
        assert!(!registry_has(8), "dead-notification binding evicted");
        assert!(registry_has(4), "live-notification binding survives");

        // Idempotent: a second reap finds nothing.
        assert!(reap_dead_bound_interrupts().is_empty());
        teardown_irq_state();
    }

    // ── IRQ_ACK ownership ────────────────────────────────────────────

    #[test]
    fn r24_8b_irq_ack_requires_live_binding_authority() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let notif = install_notification(root, 1);

        // Three Interrupt singleton caps for the same line — one bound
        // to (DEV_A, 1), one bound to (DEV_B, 1), one unbound.
        let cap_a = install_interrupt_cap(root, 2, 11);
        let cap_b = install_interrupt_cap(root, 3, 11);
        let cap_free = install_interrupt_cap(root, 4, 11);
        ownership::bind_cap(cap_a.cdt_node, cap_a.cdt_gen, DEV_A, 1)
            .expect("bind cap_a to claim A");
        ownership::bind_cap(cap_b.cdt_node, cap_b.cdt_gen, DEV_B, 1)
            .expect("bind cap_b to claim B");

        let bound = bound_entry(11, &notif, Some((DEV_A, 1)));

        // Same-claim cap acks; a foreign claim's cap and an unbound cap
        // do not — the binding key, not the cap bits, is the authority.
        assert!(irq_ack_allowed(&bound, &cap_a));
        assert!(!irq_ack_allowed(&bound, &cap_b));
        assert!(!irq_ack_allowed(&bound, &cap_free));

        // A dead edge can never ack — revoke cap_a's edge and the same
        // claim's authority dies with it.
        CDT.lock().revoke(cap_a.cdt_node);
        assert!(!irq_ack_allowed(&bound, &cap_a));

        // A non-claim binding accepts any live-edge singleton for the
        // line (the syscall arm already pinned `irq` to this line) but
        // still fails on a dead edge.
        let unclaimed = bound_entry(11, &notif, None);
        assert!(irq_ack_allowed(&unclaimed, &cap_b));
        CDT.lock().revoke(cap_b.cdt_node);
        assert!(!irq_ack_allowed(&unclaimed, &cap_b));
        // An edgeless cap (never installed — still CDT_NODE_NONE) fails
        // closed too.
        let edgeless = Capability::new(CapType::Interrupt, CapRights::ALL, (11u64 << 16) | 11);
        assert_eq!(edgeless.cdt_node, CDT_NODE_NONE);
        assert!(!irq_ack_allowed(&unclaimed, &edgeless));
        teardown_irq_state();
    }

    // ── source-shape pins ────────────────────────────────────────────

    /// Slice out the `name => {` match-arm body (up to the next arm).
    fn dispatch_arm(src: &str, name: &str, next: &str) -> String {
        let start = src
            .find(&format!("{name} => {{"))
            .unwrap_or_else(|| panic!("dispatch arm {name} not found"));
        let tail = &src[start..];
        let end = tail
            .find(&format!("{next} => {{"))
            .unwrap_or_else(|| panic!("dispatch arm {next} not found after {name}"));
        tail[..end].to_string()
    }

    #[test]
    fn r24_8b_no_u8_truncation_on_the_irq_path() {
        let dispatch = read_anchor("kernel/src/syscall/mod.rs");
        let ioapic = read_anchor("kernel/src/arch/x86_64/ioapic.rs");
        let device_tree = read_anchor("kernel/src/platform/device_tree.rs");

        // The singleton line stays u16 across BIND and ACK — no
        // `irq as u8` anywhere on either arm.
        for (name, next) in [
            ("SYS_INTERRUPT_BIND", "SYS_CALL"),
            ("SYS_IRQ_ACK", "SYS_TCB_MIGRATE"),
        ] {
            let arm = dispatch_arm(&dispatch, name, next);
            assert!(
                !arm.contains("irq as u8"),
                "{name}: u16→u8 truncation of the IRQ line is banned"
            );
            assert!(
                arm.contains("MAX_IRQ_LINE"),
                "{name}: the line bound is re-checked fail-closed"
            );
        }

        // The IOAPIC programs u16 lines and fails closed at the same
        // bound — the RTE register index stays inside u8.
        assert!(ioapic.contains("pub const MAX_IRQ_LINE: u16"));
        assert!(ioapic.contains("fn configure_irq(irq: u16"));
        assert!(ioapic.contains("fn mask(irq: u16"));
        assert!(ioapic.contains("fn unmask(irq: u16"));
        assert!(
            ioapic.matches("irq >= MAX_IRQ_LINE").count() >= 3,
            "every IOAPIC entry point bounds the line"
        );
        assert!(
            !ioapic.contains("irq as u8"),
            "ioapic must not truncate the line"
        );

        // The declare-time gate exists and is the same number as the
        // register-time bound (asserted in the syscall layer).
        assert!(device_tree.contains("pub const MAX_BINDABLE_IRQ_LINE: u16"));
        let push_start = device_tree
            .find("fn push_irq_source")
            .expect("push_irq_source present");
        let push_tail = &device_tree[push_start..];
        let push_end = push_tail.find("\n    }").expect("push_irq_source end");
        let push_body = &push_tail[..push_end];
        assert!(push_body.contains("line >= MAX_BINDABLE_IRQ_LINE"));
        assert!(dispatch.contains(
            "device_tree::MAX_BINDABLE_IRQ_LINE\n        == crate::arch::x86_64::ioapic::MAX_IRQ_LINE"
        ));
    }

    #[test]
    fn r24_8b_unbind_is_lifecycle_driven_not_a_new_syscall() {
        let shared_abi = read_anchor("shared/src/syscall_abi.rs");
        let kernel_abi = read_anchor("kernel/src/syscall/abi.rs");
        let dispatch = read_anchor("kernel/src/syscall/mod.rs");
        let space = read_anchor("kernel/src/cap/space.rs");

        // The contract has no SYS_INTERRUPT_UNBIND row and none was
        // invented — unbind rides the claim-revoke sweep.
        for src in [&shared_abi, &kernel_abi, &dispatch] {
            assert!(
                !src.contains("SYS_INTERRUPT_UNBIND"),
                "no dedicated unbind syscall row exists or was invented"
            );
        }

        // Claim death reaches the registry through the sweep.
        let kill = space
            .find("fn kill_claim_edges")
            .expect("kill_claim_edges present");
        let kill_body = &space[kill..kill + 2000.min(space.len() - kill)];
        assert!(
            kill_body.contains("claim_binding_keys"),
            "kill_claim_edges revokes the claim's bound edges"
        );
        assert!(
            kill_body.contains("unbind_irq_lines_for_claim"),
            "kill_claim_edges unbinds the claim's IRQ lines"
        );

        // The delivery path reclaims dead-notification bindings instead
        // of silently dropping.
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the delivery
        // leg to `drain_pending_irq_deliveries` in abi.rs.
        let trigger_src = read_anchor("kernel/src/syscall/abi.rs");
        let trigger = trigger_src
            .find("pub fn drain_pending_irq_deliveries")
            .expect("drain_pending_irq_deliveries present");
        let trigger_body = &trigger_src[trigger..];
        assert!(
            trigger_body.contains("notification cap is dead"),
            "dead-notification delivery evicts the binding"
        );

        // The registry stays 16 slots and exhaustion remains a typed
        // error, not a panic.
        // Re-aim (class2-r3-corr): the 16 is now the named const.
        assert!(kernel_abi.contains("BOUND_INTERRUPTS: Mutex<[Option<BoundInterrupt>; BOUND_INTERRUPTS_MAX]>"));
        let bind_arm = dispatch_arm(&dispatch, "SYS_INTERRUPT_BIND", "SYS_CALL");
        assert!(bind_arm.contains("BOUND_INTERRUPTS registry full"));
        assert!(bind_arm.contains("return u64::MAX"));
        assert!(
            !bind_arm.contains("unwrap()") && !bind_arm.contains("expect("),
            "BIND arm must not panic on registry exhaustion"
        );
        // A bind reaps dead slots first — exhaustion is not permanent.
        assert!(bind_arm.contains("reap_dead_bound_interrupts"));
        // And the bound entry records its claim key so the sweep can
        // find it.
        assert!(bind_arm.contains("ownership::binding_of"));
    }
}
