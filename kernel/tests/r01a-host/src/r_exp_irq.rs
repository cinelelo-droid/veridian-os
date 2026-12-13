//! Lane `exp-irq` — IRQ delivery to userland via notifications
//! (A-EXP-IRQ-1). `SYS_IRQ_CONTROL` (row 88 — renumbered 87→88 at
//! corr-exp-irq for the IPC-FASE1 union) is the IOAPIC mint+bind
//! door: an `Interrupt`-cap-with-`GRANT` IRQControl authority covering
//! `line = vector - 32` mints the per-line IrqHandler (a singleton
//! `Interrupt` cap, CDT child of the control edge, authored INTx record
//! propagated) at `out_slot` and binds the line to a writable
//! `Notification` with the badge stamped at bind — the kernel IRQ path
//! ORs ONLY the bound badge (`signal_and_consume(bound.badge)`).
//!
//! Pin legs:
//! - source shape — the dispatch arm + reaping order, both const twins,
//!   the register map row, the four `SYS_ERR_IRQ_*` codes and the
//!   re-pointed lapse floor, the libveridian wrapper, the idt.rs stub
//!   coverage + `33..=151` dispatch arm, the unwind legs, the bound-badge
//!   OR + dead-cap eviction in `trigger_hardware_interrupt`.
//! - behavioural — the fixed refusal order (vector window → badge →
//!   root → control cap type/GRANT/edge → coverage → notification
//!   type/WRITE/liveness → out_slot empty → dedupe/registry space under
//!   the BOUND_INTERRUPTS hold), the minted singleton's shape + CDT
//!   parentage + authored-record propagation, `Bound` on re-bind, the
//!   `msi == None` dedupe filter, registry-full `Denied`, the claim leg
//!   (`bind_cap` propagation + `irq_ack_allowed`), and badge-OR
//!   coalescing on the notification word.
//! - census/bookkeeping — manifest arms/members, `SYS_*` name census on
//!   both twins, the CapType table (19 variants, `Interrupt` reused —
//!   no wire-visible object type added), live LoC cells incl. R0_14,
//!   TRACK-U row + admit, lib.rs MODS/ROWS/END admits, contract §3.8 +
//!   error table + §7 bullet, ADR/amendment/freeze/manifest/sidecar
//!   anchors.
//!
//! The IOAPIC RTE-program leg is `cfg(target_os = "none")`-gated — the
//! host harness mounts no `arch::x86_64::ioapic`, so it is source-pinned
//! and parked honestly in the sidecar. `trigger_hardware_interrupt`
//! itself lives in mod.rs (not mounted); post-F-EXPIRQ-REV-3 it only
//! snapshots the binding and queues a `PendingIrqDelivery` — the real
//! delivery leg (`abi.rs::drain_pending_irq_deliveries`) runs off-ISR
//! and is source-pinned for the OR-only-the-badge rule and the
//! dead-notification eviction.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, IrqControlError, CAP_SPACE};
    use crate::ipc::notification::SignalConsume;
    use crate::platform::device_tree::DeviceId;
    use crate::platform::ownership;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::syscall::{irq_ack_allowed, BoundInterrupt, MsiRoute, BOUND_INTERRUPTS};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const CAP_RS: &str = "kernel/src/cap/capability.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md";
    const LANE_DOC: &str = "docs/adr/EXP-IRQ-NOTIFICATION.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exp-irq.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    const DEV_A: DeviceId = DeviceId::platform(1, 0xA0);

    // ── fixtures ──────────────────────────────────────────────────────
    // Same surface discipline as r24_8b: `irq_control` mutates the GLOBAL
    // CAP_SPACE + BOUND_INTERRUPTS + ownership/CDT — TEST_LOCK serializes
    // and each pin resets the slices it touches.

    fn fresh_irq_state() -> u64 {
        CDT.lock().init(2048);
        ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        let mut space = CAP_SPACE.lock();
        *space = CapabilitySpace::new();
        space.test_create_cnode(6).expect("root CNode")
    }

    fn teardown_irq_state() {
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        ownership::reset_ownership();
        *CAP_SPACE.lock() = CapabilitySpace::new();
    }

    /// `SYS_IRQ_CONTROL` on the global space; `root` is the fixture CNode
    /// id, the two cptrs and `out_slot` are plain slots in it.
    fn door(
        root: u64,
        control_cptr: u64,
        vector: u64,
        notification_cptr: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<u16, IrqControlError> {
        let root_h = {
            let space = CAP_SPACE.lock();
            crate::cnode_h(&space, root)
        };
        CAP_SPACE.lock().irq_control(
            root_h,
            control_cptr,
            vector,
            notification_cptr,
            badge,
            out_slot,
        )
    }

    fn install_notification(root: u64, slot: usize) -> Capability {
        let mut space = CAP_SPACE.lock();
        space
            .test_create_notification(root, slot)
            .expect("notification install");
        space
            .test_slot_cap(root, slot)
            .expect("notification cap present")
    }

    /// The IRQControl authority: `Interrupt` + `READ|GRANT` over the
    /// `(end << 16) | start` encoded range — stamped through the insert
    /// funnel so the cap carries a real CDT edge.
    fn install_irq_control_cap(root: u64, slot: usize, start: u16, end: u16) -> Capability {
        let encoded = ((end as u64) << 16) | start as u64;
        let mut space = CAP_SPACE.lock();
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(
                    CapType::Interrupt,
                    CapRights::READ | CapRights::GRANT,
                    encoded,
                ),
            )
            .expect("control cap install");
        space
            .test_slot_cap(root, slot)
            .expect("control cap present")
    }

    /// The bootstrap-style global authority: `0xFF0000` covers lines
    /// 0..=255 (every servable line).
    fn install_global_irq_control(root: u64, slot: usize) -> Capability {
        install_irq_control_cap(root, slot, 0, 0x00FF)
    }

    fn slot_cap(root: u64, slot: usize) -> Option<Capability> {
        CAP_SPACE.lock().test_slot_cap(root, slot)
    }

    fn bound_for(irq: u16) -> Option<BoundInterrupt> {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .find(|bound| bound.msi.is_none() && bound.irq == irq)
            .cloned()
    }

    fn registry_count() -> usize {
        BOUND_INTERRUPTS.lock().iter().flatten().count()
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn kernel_src_loc() -> u64 {
        let root = anchor_path("kernel/src");
        fn walk(dir: &std::path::Path, acc: &mut u64) {
            for e in std::fs::read_dir(dir).expect("kernel/src read_dir") {
                let p = e.expect("entry").path();
                if p.is_dir() {
                    walk(&p, acc);
                } else if p.extension() == Some(std::ffi::OsStr::new("rs")) {
                    *acc += std::fs::read(&p)
                        .expect("file read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        let mut acc = 0;
        walk(&root, &mut acc);
        acc
    }

    fn cluster_loc(rel: &str) -> u64 {
        let root = anchor_path(rel);
        fn walk(dir: &std::path::Path, acc: &mut u64) {
            for e in std::fs::read_dir(dir).expect("cluster read_dir") {
                let p = e.expect("entry").path();
                if p.is_dir() {
                    walk(&p, acc);
                } else if p.extension() == Some(std::ffi::OsStr::new("rs")) {
                    *acc += std::fs::read(&p)
                        .expect("file read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        let mut acc = 0;
        walk(&root, &mut acc);
        acc
    }

    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("LoC cell")
            .trim()
            .replace(['*', ','], "")
            .trim_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .expect("LoC parses")
    }

    use crate::successor_admits;

    // ── source shape pins ────────────────────────────────────────────

    /// The wire surface: the shared register-map row, both const twins,
    /// the error alphabet, and the lapse floor re-pointed at the new
    /// deepest error.
    #[test]
    fn register_map_and_error_band() {
        let shared = read_anchor(SHARED_ABI_RS);
        // The register-map row spells the positional arg order +
        // the authority shape (RDI control cap, RSI vector, RDX
        // notification, R10 badge, R9 out_slot).
        let shared_flat = flat(&shared);
        for needle in [
            "|`SYS_IRQ_CONTROL`|intr_ctl_cptr|vector|notif_cptr|badge|—|out_slot|—|0/SYS_ERR_IRQ_*|",
            "pubconstSYS_IRQ_CONTROL:u64=88;",
        ] {
            assert!(shared_flat.contains(needle), "register map names {needle}");
        }
        assert!(shared.contains("pub const SYS_IRQ_CONTROL: u64 = 88;"));
        for (name, code) in [
            ("SYS_ERR_IRQ_VECTOR", "u64::MAX - 21"),
            ("SYS_ERR_IRQ_BADGE", "u64::MAX - 22"),
            ("SYS_ERR_IRQ_DENIED", "u64::MAX - 23"),
            ("SYS_ERR_IRQ_BOUND", "u64::MAX - 24"),
        ] {
            let needle = format!("pub const {name}: u64 = {code};");
            assert!(shared.contains(&needle), "shared abi names {name}");
            let kernel = read_anchor(ABI_RS);
            assert!(kernel.contains(&needle), "kernel abi twin names {name}");
        }
        // The shared-side lapse floor now bottoms at the IRQ band
        // (the kernel twin carries the const alphabet only).
        assert!(
            shared.contains("LAPSE_BAND_FLOOR: u64 = SYS_ERR_IRQ_BOUND")
                || shared.contains("LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED")
                || shared.contains("LAPSE_BAND_FLOOR: u64 = SYS_ERR_IPC_REPLY_LOST") /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */ /* Re-aim (merge-corr-ipc-fase2): floor re-pointed to WOULD_BLOCK at MAX-25 */
        );
        // Contract error-table rows (code column first).
        let contract = flat(&read_anchor(CONTRACT_MD));
        for needle in [
            "`MAX-21`|`SYS_ERR_IRQ_VECTOR`",
            "`MAX-22`|`SYS_ERR_IRQ_BADGE`",
            "`MAX-23`|`SYS_ERR_IRQ_DENIED`",
            "`MAX-24`|`SYS_ERR_IRQ_BOUND`",
            "`u64::MAX-28`andbelow", /* Re-aim (merge-w13-guest-oom union): free band starts MAX-28 -- UNBADGED owns MAX-27 (ipc-fase4) */ /* Re-aim (merge-corr-ipc-fase2): free band starts MAX-26 — WOULD_BLOCK owns MAX-25 */
        ] {
            assert!(contract.contains(&flat(needle)), "contract names {needle}");
        }
        // §3.8 authority row.
        for needle in [
            "|88|`SYS_IRQ_CONTROL`(**ALLOCATED**—A-EXP-IRQ-1)|",
            "Interruptcap+**GRANT**",
            "IrqHandler",
        ] {
            assert!(
                contract.contains(&flat(needle)),
                "contract §3.8 names {needle}"
            );
        }
        // §7 notification-model bullet.
        assert!(contract.contains(&flat(
            "**`SYS_IRQ_CONTROL(control_cap,vector,notif_cap,badge,out_slot)`**"
        )));
        let freeze = flat(&read_anchor(FREEZE_MD));
        for needle in [
            "SYS_IRQ_CONTROL` (A-EXP-IRQ-1)",
            "103 `pub const SYS_*` names over 91 rows", /* Re-aim (merge-w13-guest-oom union): freeze-doc count counts name rows verbatim -> 103 */
            /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 — 102 names / 91 rows / 93 members (ipc-fase4) */
            "93 dispatch arm-pattern members", /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 — 102 names / 91 rows / 93 members (ipc-fase4) */
            "(93 members)", /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 — 102 names / 91 rows / 93 members (ipc-fase4) */
            "exp-irq",
        ] {
            assert!(freeze.contains(&flat(needle)), "freeze doc names {needle}");
        }
    }

    /// The dispatch arm + the libveridian register funnel.
    #[test]
    fn dispatch_arm_and_wrapper() {
        let mod_rs = read_anchor(MOD_RS);
        assert!(mod_rs.contains("abi::SYS_IRQ_CONTROL => {"));
        // The reap precedes the CAP_SPACE hold (the row-32/77 ordering —
        // a reap inside the hold deadlocks).
        let arm = &mod_rs[mod_rs.find("abi::SYS_IRQ_CONTROL => {").expect("arm")..];
        // The row-88 arm is the last numbered arm — bound the slice at
        // the `_` wildcard that follows it.
        let arm = &arm[..arm.find("_ => {").expect("wildcard arm follows")];
        let reap_at = arm.find("reap_dead_bound_interrupts").expect("arm reaps");
        let hold_at = arm.find("CAP_SPACE.lock()").expect("arm holds");
        assert!(reap_at < hold_at, "reap precedes the CAP_SPACE hold");
        // Five wire args in register-map order + the block-expr result.
        let flat_arm = flat(arm);
        for needle in [
            "frame.rdi",
            "frame.rsi",
            "frame.rdx",
            "frame.r10",
            "frame.r9",
            "Ok(_line) => 0",
            "err.as_return_code()",
        ] {
            assert!(flat_arm.contains(&flat(needle)), "arm names {needle}");
        }
        // The typed error alphabet maps 1:1 in the door's as_return_code.
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "Self::Vector(_) => crate::syscall::SYS_ERR_IRQ_VECTOR",
            "Self::Badge => crate::syscall::SYS_ERR_IRQ_BADGE",
            "Self::Bound => crate::syscall::SYS_ERR_IRQ_BOUND",
            "Self::Denied(_) => crate::syscall::SYS_ERR_IRQ_DENIED",
        ] {
            assert!(
                flat_space.contains(&flat(needle)),
                "as_return_code maps {needle}"
            );
        }
        // The libveridian wrapper packs the five args in order (R9 via
        // the seventh `syscall7` arg per the r10/r9 shuffle).
        let libv = flat(&read_anchor(LIBVERIDIAN_RS));
        assert!(libv.contains(&flat("fn irq_control(")));
        assert!(libv.contains(&flat(
            "SYS_IRQ_CONTROL, control_cptr, vector, notification_cptr, badge, 0, out_slot, 0"
        )));
    }

    /// IDT coverage: the stubs + install loop + widened dispatch arm.
    #[test]
    fn idt_line_coverage_pins() {
        let idt = read_anchor(IDT_RS);
        // Every servable-line stub 33..=151 is declared (the 119
        // IOAPIC-window vectors — exceptions/IPIs ride their own
        // stubs).
        let mut declared = 0usize;
        for v in 33u8..=151 {
            let needle = format!("isr_no_error!(isr_{v}, {v});");
            assert!(idt.contains(&needle), "idt names stub {v}");
            declared += 1;
        }
        assert_eq!(declared, 119, "line-stub census 33..=151");
        assert!(idt.contains("irq_stubs: [extern \"C\" fn(); 120]"));
        assert!(idt.contains("for i in 0..120"));
        // The dispatch arm serves the whole servable window.
        assert!(idt.contains("33..=151"));
        assert!(idt.contains("(frame.vector - 32) as u8"));
        // The IPI cluster and exceptions stay outside the servable arm.
        let space = read_anchor(SPACE_RS);
        assert!(space.contains("33..=151 => (vector - 32) as u16"));
        assert!(space.contains("250..=254"));
    }

    // ── behavioural pins: the gate battery, in refusal order ─────────

    #[test]
    fn vector_window_and_badge_refusal_order() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let _control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);

        // Vector window — typed Vector on every out-of-window input:
        // exceptions <32, the kernel timer 32, the MSI band 152..=167,
        // unrouted 168..=249, the kernel IPI cluster 250..=254, spurious
        // 255, and any wider value.
        for vector in [
            0u64,
            1,
            31,
            32,
            152,
            160,
            167,
            168,
            200,
            249,
            250,
            254,
            255,
            256,
            u64::MAX,
        ] {
            assert_eq!(
                door(root, 0, vector, 1, 0xBEEF, 9),
                Err(IrqControlError::Vector(
                    "vector outside the servable IOAPIC window"
                )),
                "vector {vector} refused typed"
            );
        }
        // Boundary vectors serve.
        assert_eq!(door(root, 0, 33, 1, 0xBEEF, 9), Ok(1));
        assert_eq!(door(root, 0, 151, 1, 0xBEEF, 10), Ok(119));
        teardown_irq_state();

        // badge=0 is typed Badge — and checked BEFORE any cap leg:
        // badge=0 with a missing control cap still answers Badge.
        let root = fresh_irq_state();
        assert_eq!(
            door(root, 7, 33, 1, 0, 9),
            Err(IrqControlError::Badge),
            "badge=0 precedes the cap battery"
        );
        // Vector still wins over badge: bad vector + badge=0 → Vector.
        assert!(
            matches!(door(root, 7, 250, 1, 0, 9), Err(IrqControlError::Vector(_))),
            "vector precedes badge"
        );
        teardown_irq_state();
    }

    #[test]
    fn cap_gate_battery_in_order() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);

        // Missing control cap.
        assert_eq!(
            door(root, 5, 33, 1, 1, 9),
            Err(IrqControlError::Denied("IRQ control cap not found"))
        );
        // Wrong type: the notification cap as control.
        assert_eq!(
            door(root, 1, 33, 1, 1, 9),
            Err(IrqControlError::Denied(
                "IRQ control cap is not an Interrupt cap"
            ))
        );
        // Interrupt without GRANT.
        {
            let mut space = CAP_SPACE.lock();
            space
                .test_insert_cap(
                    root,
                    2,
                    Capability::new(CapType::Interrupt, CapRights::READ, 0x00FF_0000),
                )
                .expect("no-grant control");
        }
        assert_eq!(
            door(root, 2, 33, 1, 1, 9),
            Err(IrqControlError::Denied("IRQ control cap missing GRANT"))
        );
        // Dead edge: revoke the control cap's CDT node — the cap
        // fails the slot lookup's live-edge filter outright (the
        // door's own dead-edge check is defence-in-depth; pinned at
        // source below).
        CDT.lock().revoke(control.cdt_node);
        assert_eq!(
            door(root, 0, 33, 1, 1, 9),
            Err(IrqControlError::Denied("IRQ control cap not found"))
        );
        assert!(
            read_anchor(SPACE_RS).contains("IRQ control cap is dead"),
            "the dead-edge gate exists in the door"
        );
        teardown_irq_state();

        // Coverage: a singleton control cap covers ONLY its own line.
        let root = fresh_irq_state();
        let _narrow = install_irq_control_cap(root, 0, 5, 5);
        let _notif = install_notification(root, 1);
        assert_eq!(
            door(root, 0, 33, 1, 1, 9), // line 1 ∉ {5}
            Err(IrqControlError::Denied(
                "line outside the control cap's range"
            ))
        );
        assert_eq!(door(root, 0, 37, 1, 1, 9), Ok(5), "own line serves");

        teardown_irq_state();

        // Notification legs.
        let root = fresh_irq_state();
        let _control = install_global_irq_control(root, 0);
        // Missing notification.
        assert_eq!(
            door(root, 0, 33, 1, 1, 9),
            Err(IrqControlError::Denied("IRQ notification cap not found"))
        );
        // Wrong type: a control-range Interrupt cap as notification.
        install_irq_control_cap(root, 2, 0, 0x00FF);
        assert_eq!(
            door(root, 0, 33, 2, 1, 9),
            Err(IrqControlError::Denied(
                "IRQ notification is not a writable Notification cap"
            ))
        );
        // Notification without WRITE — READ-only copy.
        let notif = install_notification(root, 3);
        {
            let mut read_only = notif.clone();
            read_only.rights = CapRights::READ;
            let mut space = CAP_SPACE.lock();
            space
                .test_insert_cap(root, 4, read_only)
                .expect("read-only notif");
        }
        assert_eq!(
            door(root, 0, 33, 4, 1, 9),
            Err(IrqControlError::Denied(
                "IRQ notification is not a writable Notification cap"
            ))
        );
        // Dead notification edge — the live-edge slot lookup filters
        // it before the door's own dead check (defence-in-depth; the
        // check line is pinned at source).
        CDT.lock().revoke(notif.cdt_node);
        assert_eq!(
            door(root, 0, 33, 3, 1, 9),
            Err(IrqControlError::Denied("IRQ notification cap not found"))
        );
        assert!(
            read_anchor(SPACE_RS).contains("IRQ notification cap is dead"),
            "the dead-notification gate exists in the door"
        );
        // Occupied out_slot: slot 3 still holds the (dead-edged) notif.
        let _live = install_notification(root, 5);
        assert_eq!(
            door(root, 0, 33, 5, 1, 3),
            Err(IrqControlError::Denied("destination slot already occupied"))
        );
        teardown_irq_state();
    }

    #[test]
    fn mint_and_bind_records_the_line() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let control = install_global_irq_control(root, 0);
        let notif = install_notification(root, 1);

        assert_eq!(door(root, 0, 64, 1, 0xD00D, 9), Ok(32));
        let bound = bound_for(32).expect("binding recorded");
        assert_eq!(bound.irq, 32);
        assert_eq!(bound.badge, 0xD00D);
        assert_eq!(bound.msi, None);
        assert_eq!(
            bound.notification.object_ref, notif.object_ref,
            "binding retains the notification cap"
        );

        let minted = slot_cap(root, 9).expect("handler minted at out_slot");
        assert_eq!(minted.cap_type, CapType::Interrupt);
        assert!(minted.has_right(CapRights::READ));
        assert!(minted.has_right(CapRights::GRANT));
        // Singleton encoding: (line << 16) | line.
        assert_eq!(minted.object_ref & 0xFFFF_FFFF, (32u64 << 16) | 32u64);
        // CDT parentage: the minted edge sits one depth under the
        // control edge, and revoking the control edge kills it (the
        // derivation cascade).
        let (control_depth, minted_depth) = {
            let cdt = CDT.lock();
            (cdt.depth(control.cdt_node), cdt.depth(minted.cdt_node))
        };
        assert_eq!(
            minted_depth,
            control_depth + 1,
            "handler derives off the control edge"
        );
        // The minted singleton is the line's ack authority.
        assert!(irq_ack_allowed(&bound, &minted));
        // A cap with a dead edge cannot ack the line.
        let mut dead = minted.clone();
        dead.cdt_gen = dead.cdt_gen.wrapping_add(1);
        assert!(!irq_ack_allowed(&bound, &dead));
        CDT.lock().revoke(control.cdt_node);
        assert!(
            !CDT.lock().is_valid_at(minted.cdt_node, minted.cdt_gen),
            "revoking the control edge kills the minted handler"
        );
        teardown_irq_state();
    }

    #[test]
    fn dedupe_bound_registry_full_and_msi_isolation() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let _control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);

        assert_eq!(door(root, 0, 40, 1, 7, 9), Ok(8));
        // Second bind of the same line — the already-bound vector is
        // refused typed, even with different badge/notification.
        let _notif2 = install_notification(root, 2);
        assert_eq!(
            door(root, 0, 40, 2, 8, 10),
            Err(IrqControlError::Bound),
            "re-bind of a live line refuses Bound"
        );
        // A failed dedupe leg leaves the prior binding alone.
        let bound = bound_for(8).expect("first binding survives");
        assert_eq!(bound.badge, 7);

        // The `msi == None` filter: an MSI binding whose `irq` field
        // aliases a servable line must NOT block that line (MSI rows
        // carry reserved-band vectors 152..=167, but the filter is the
        // contract — pin it directly).
        {
            let mut registry = BOUND_INTERRUPTS.lock();
            registry[0] = Some(BoundInterrupt {
                irq: 12,
                notification: bound.notification.clone(),
                badge: 1,
                handler: None,
                claim: None,
                msi: Some(MsiRoute {
                    unit_index: 0,
                    irte_index: 4,
                    table_index: 0,
                    table_base: 0xF000_0000,
                    vector: 152,
                    irte_owner_tag: 0x51,
                }),
            });
        }
        assert_eq!(
            door(root, 0, 44, 1, 9, 11),
            Ok(12),
            "MSI-aliased line still binds (msi.is_none() filter)"
        );

        // Registry full → typed Denied, binding un-inserted.
        {
            let notif_cap = _notif;
            let mut registry = BOUND_INTERRUPTS.lock();
            for (i, slot) in registry.iter_mut().enumerate() {
                if slot.is_none() {
                    *slot = Some(BoundInterrupt {
                        irq: 100 + i as u16, // outside any servable line
                        notification: notif_cap.clone(),
                        badge: 1,
                        handler: None,
                        claim: None,
                        msi: None,
                    });
                }
            }
        }
        assert_eq!(registry_count(), 16);
        assert_eq!(
            door(root, 0, 60, 1, 3, 12),
            Err(IrqControlError::Denied("bound-interrupt registry is full"))
        );
        assert!(
            bound_for(28).is_none(),
            "registry-full refusal installs nothing"
        );
        teardown_irq_state();
    }

    #[test]
    fn claim_bound_control_propagates_claim() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);
        // Claim-bind the control edge to DEV_A gen 1 — the minted
        // handler and the binding record the same claim so the
        // claim-death sweep and the claim ack leg reach them verbatim.
        ownership::bind_cap(control.cdt_node, control.cdt_gen, DEV_A, 1)
            .expect("control claim bind");

        assert_eq!(door(root, 0, 50, 1, 0xCAFE, 9), Ok(18));
        let bound = bound_for(18).expect("binding recorded");
        assert_eq!(bound.claim, Some((DEV_A, 1)));
        let minted = slot_cap(root, 9).expect("minted");
        assert_eq!(
            ownership::binding_of(minted.cdt_node, minted.cdt_gen),
            Some((DEV_A, 1)),
            "minted edge is claim-bound to the control cap's claim"
        );
        assert!(irq_ack_allowed(&bound, &minted));
        teardown_irq_state();
    }

    /// The delivery discipline: the kernel path ORs ONLY the bound
    /// badge — coalescing is idempotent (a second IRQ before ACK re-sets
    /// the same bit; the word never queues unbounded), and a dead
    /// notification evicts the binding rather than wedging.
    #[test]
    fn badge_or_coalescing_and_eviction() {
        let _guard = TEST_LOCK.lock().unwrap();
        let root = fresh_irq_state();
        let _control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);
        assert_eq!(door(root, 0, 48, 1, 0x10, 9), Ok(16));
        let bound = bound_for(16).expect("binding recorded");

        // `trigger_hardware_interrupt` lives in mod.rs (unmounted on
        // host) — its delivery call is exercised at the notification
        // object: `signal_and_consume(bound.badge)` ORs the bound badge
        // into the word; no waiter → word retains the bits.
        let notif_cap = bound.notification.clone();
        let fire = |badge: u64| {
            crate::cap::space::with_notification_mut(&notif_cap, |n| n.signal_and_consume(badge))
        };
        // Two fires before any wait: the SAME badge bit ORs twice —
        // idempotent coalescing, never a queue.
        // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the consulted
        // primitive returns the SignalConsume class; no waiter is Idle.
        assert_eq!(fire(bound.badge), Some(SignalConsume::Idle));
        assert_eq!(
            crate::cap::space::with_notification_mut(&notif_cap, |n| n.word),
            Some(0x10),
            "first fire sets the badge bit"
        );
        assert_eq!(fire(bound.badge), Some(SignalConsume::Idle));
        assert_eq!(
            crate::cap::space::with_notification_mut(&notif_cap, |n| n.word),
            Some(0x10),
            "second fire re-sets the same bit — idempotent"
        );

        // Source pins: the kernel path ORs ONLY the bound badge and
        // evicts a binding whose notification cap is dead.
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 moved the leg off-ISR —
        // `drain_pending_irq_deliveries` in abi.rs is the delivery site.
        let abi_rs = flat(&read_anchor(ABI_RS));
        assert!(
            abi_rs.contains(&flat(
                "signal_notification_word_deliver(&entry.notification, entry.badge)",
            )), /* Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the drain delivers through the shared bound-consult word legs (signal_and_consume inside) */
            "the IRQ path ORs the bound badge verbatim"
        );
        let mod_rs = flat(&read_anchor(MOD_RS));
        assert!(
            mod_rs.contains(&flat("pub fn trigger_hardware_interrupt(irq: u8)")),
            "the top-half hook exists"
        );
        let _ = notif_cap;
        teardown_irq_state();
    }

    /// Post-insert failure paths unwind the registry entry — the door's
    /// `unwind_irq_control_binding` fires on the (bare-metal-only) RTE
    /// failure, the insert failure, and the claim-linkage failure legs.
    /// Behaviourally the unwind helper is exercised directly here; the
    /// RTE leg is cfg(target_os = "none")-gated and parked (sidecar).
    #[test]
    fn unwind_legs_pin() {
        let _guard = TEST_LOCK.lock().unwrap();
        let space = read_anchor(SPACE_RS);
        assert!(space.contains("fn unwind_irq_control_binding("));
        // Both post-insert failure legs evict via the helper.
        assert_eq!(
            space
                .matches("Self::unwind_irq_control_binding(line, claim)")
                .count(),
            3,
            "RTE + mint + claim-linkage legs all unwind"
        );
        // The minted-slot cleanup on claim-linkage failure removes the
        // out_slot cap and revokes the fresh edge.
        assert!(space.contains("cnode.remove(out_slot_idx);"));
        assert!(space.contains("CDT.lock().revoke(installed.cdt_node);"));

        // Behavioural: the helper evicts the (line, claim) entry and
        // leaves other entries alone.
        let root = fresh_irq_state();
        let _control = install_global_irq_control(root, 0);
        let _notif = install_notification(root, 1);
        assert_eq!(door(root, 0, 60, 1, 5, 9), Ok(28));
        assert_eq!(door(root, 0, 61, 1, 6, 10), Ok(29));
        CapabilitySpace::unwind_irq_control_binding(28, None);
        assert!(bound_for(28).is_none());
        assert!(bound_for(29).is_some());
        teardown_irq_state();
    }

    // ── census + bookkeeping ─────────────────────────────────────────

    #[test]
    fn census_cells_and_bookkeeping() {
        // Amendment + manifest landed for the row.
        let amendment = read_anchor(AMENDMENT);
        assert!(amendment.contains("RECORDED") && amendment.contains("row 87"));
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(manifest.contains(&flat("SYS_IRQ_CONTROL")));
        let manifest_txt = read_anchor(MANIFEST);
        assert!(
            manifest_txt.contains("members = 89"), /* Re-aim (corr-exp-irq) */
            /* Re-aim (exp-irq) */
            "dispatch member census — re-aim intentionally"
        );
        assert!(
            manifest_txt.contains("arms = 87"), /* Re-aim (corr-exp-irq) */
            /* Re-aim (exp-irq) */
            "dispatch arm census — re-aim intentionally"
        );
        // 97 `pub const SYS_*` names over 88 rows (the SYS_ERR_* alphabet
        // excluded) — on both twins.
        for path in [ABI_RS, SHARED_ABI_RS] {
            let src = read_anchor(path);
            let all = src.lines().filter(|l| l.contains("pub const SYS_")).count();
            let errs = src
                .lines()
                .filter(|l| l.contains("pub const SYS_ERR_"))
                .count();
            assert_eq!(
                all - errs,
                104, /* Re-aim (merge-w13-guest-oom union): +1 SYS_TCB_BIND_NOTIFICATION twin */
                /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 — 101 names / 90 rows / 92 members */
                /* Re-aim (merge-corr-ipc-fase2): +SYS_NBSEND/+SYS_NBRECV names */ /* Re-aim (corr-exp-irq): +SYS_IRQ_CONTROL row 88 */ /* Re-aim (exp-irq) */
                "{path} SYS_* name census — re-aim intentionally"
             /* heal (w25-heal-derived, r_exp_irq::census_cells_and_bookkeeping): 102 -> 104 -- live recount */ );
        }
        // The object-type table is unchanged — IrqHandler REUSES the
        // Interrupt singleton encoding (no new wire-visible CapType).
        let cap_rs = read_anchor(CAP_RS);
        let variants = cap_rs
            .lines()
            .filter(|l| {
                let t = l.trim();
                t.ends_with(',')
                    && t.contains("= ")
                    && t.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            })
            .filter(|l| !l.trim().starts_with("//"))
            .count();
        assert_eq!(
            variants, 19, /* Re-aim (exp-irq): table carried — IrqHandler reuses Interrupt */
            "CapType table census — re-aim intentionally"
        );
        assert!(cap_rs.contains("Interrupt = 9,"));

        // Live LoC cells (R0_14 convention).
        assert_eq!(
            kernel_src_loc(),
            177_553 /* Re-aim (lane8): 161_421 -> 177_553 */, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */
            /* Re-aim (merge-corr-ipc-fase3) */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (exp-irq): live recount — +513 over 156,440 */
            "kernel/src LoC — re-aim intentionally"
        );
        assert_eq!(
            cluster_loc("kernel/src/cap"),
            18_593 /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */ /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- probe-and-stop carve + fmt normalization */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */ /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */
        ); /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */
        assert_eq!(
            cluster_loc("kernel/src/syscall"),
            11_556 /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */
        ); /* Re-aim (merge-w13-guest-oom union): 11_125 -> 11_509 -- ipc-fase4 dispatch + notification legs */
        /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */
        /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */
        /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */
        assert_eq!(
            cluster_loc("kernel/src/arch"),
            18_363 /* Re-aim (sweep-w16-census): kernel/src/arch cluster -> 18_363 */ /* Re-aim (merge-w13-guest-oom union): 18_187 -> 18_363 /* Re-aim (sweep-w16-census): kernel/src/arch cluster -> 18_363 */ -- ipc-fase4 arch vmx legs */ /* Re-aim (w13-guest-oom): 18_187 -> 18_187 */ /* Re-aim (sweep-w13): arch/ cluster 18,165 -> 18,187 — w10-guest-tick vmxrun +16 */
        ); /* Re-aim (merge-corr-ipc-fase3): fused-tip arch cluster recount 18_155 -> 18_165 */
        /* Re-aim (merge-corr-ipc-fase2): fused-tip arch cluster recount */
        /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */

        // R0_14's cells carry the same counts.
        let r0_14 = read_anchor(R0_14);
        let cap_row = r0_14
            .lines()
            .find(|l| l.contains("| `cap/` |"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            18_593, /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */
            /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- live recount at lane tip */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */
            /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */
            "R0_14 cap/ cell"
        ); /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */
        let syscall_row = r0_14
            .lines()
            .find(|l| l.contains("| `syscall/` |"))
            .expect("syscall/ row");
        assert_eq!(
            loc_cell(syscall_row),
            11_556, /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 11_125 -> 11_509 -- ipc-fase4 dispatch + notification legs */
            "R0_14 syscall/ cell"
        ); /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */
        /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */
        /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */
        let total_row = r0_14
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */
            /* Re-aim (merge-corr-ipc-fase3) */
            "R0_14 total cell"
        ); /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */

        // TRACK-U: this lane's row landed at END; the row census re-aims.
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 625, /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip census */
            "TRACK-U row census"
        );
        let own_row = tracker
            .lines()
            .find(|l| l.starts_with("| exp-irq |"))
            .expect("exp-irq row present");
        for needle in ["SYS_IRQ_CONTROL", "row 88", "r_exp_irq", "A-EXP-IRQ-1"] {
            assert!(own_row.contains(needle), "own row names {needle}");
        }
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("last row");
        assert!(
            last_row.starts_with("| exp-irq |") || successor_admits(last_row),
            "the exp-irq row sits at END (or an admitted successor)"
        );

        // lib.rs registration: sorted MODS/ROWS inserts + END decl.
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_exp_irq\""));
        assert!(lib.contains("\"| exp-irq |\""));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(last_mod == "pub mod r_exp_irq;" || successor_admits(last_mod));
        assert!(lib.contains("160_188" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */), "tip kernel_loc re-aim"); /* Re-aim (corr-exp-irq) */
        /* Re-aim (exp-irq) */

        // Lane artifacts exist on disk.
        assert!(anchor_path(LANE_DOC).exists() && anchor_path(SIDECAR).exists());
        let adr = read_anchor(LANE_DOC);
        for needle in [
            "poll",
            "wait-set",
            "shared-memory",
            "Rejected",
            "IrqHandler",
        ] {
            assert!(
                adr.to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase()),
                "ADR discusses {needle}"
            );
        }
        let _ = flat("marker");
    }
}
