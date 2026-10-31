//! Track U-rev (track-u/review): the structural assertions the
//! adversarial+fidelity review found missing — ruling pins, not new
//! geometry.
//!
//! What the pins prove without booting:
//!
//!   * the console wire is D3-patterned the way the architect's
//!     addendum rules — request ops contiguous from `0x60`, the reply
//!     alphabet disjoint and above it, the closed 7-code ERR space,
//!     `class | payload<<32` packing, VB1 version negotiation, the
//!     features mask that can never grant a bit;
//!   * the console and spawn bands are pairwise disjoint — two door
//!     alphabets never alias an op;
//!   * R-U-3 init-only spawn: `spawn_driver_domain` exists only in
//!     init sources — no userland crate can name it;
//!   * R-U-6: no `SYS_DEBUG` symbol anywhere on the landed userland
//!     surface — `ps`/`domains`/`mounts` answer from the registry and
//!     the proc table alone;
//!   * the RUN name field is traversal-safe AND manifest-bound: the
//!     door's charset guard admits `[a-zA-Z0-9_-]` only — no dots, no
//!     separators — and the member derivation is `user-<name>.elf`
//!     (M-U-1a: a service ELF name resolves to an absent member,
//!     never a spawn);
//!   * the pool's `release` serves exactly two paths — the
//!     failed-spawn rollback and the RUN-entry lazy sweep's dead-band
//!     reap (M-U-1b — the TCB liveness probe, never a SYS_DEBUG
//!     door: R-U-6 stands);
//!   * the spawned mints are narrowed — the registry EP copy is
//!     WRITE+badged (lookup-scoped, M-U-2a: REGISTER refuses a badged
//!     caller and the badge cannot be reminted without GRANT) and
//!     `grant_untyped` is off (M-U-2b: no bootstrap untyped at all);
//!   * cap-deposit revoke is hoisted ahead of dispatch on EVERY
//!     reply-bound door — spawn, console, vfs, assistant, and the
//!     registry's refusal paths (m-U-1 landed, now pinned);
//!   * `registry_door` and `service` are preflight-exclusive — the
//!     slot-96 mint can't double a service block's first arm;
//!   * the spec table's only `aux_tcb` user mints at its declared
//!     `reserved_slot` (34 = 34) and the loader enforces
//!     landing-equals-declared at preflight (m-U-3 landed, now
//!     pinned).

#[cfg(test)]
mod tests {
    use crate::console_contract as cc;
    use crate::spawn_contract as sc;

    // ── console contract: D3-patterned ─────────────────────────────

    #[test]
    fn urev_console_ops_band_closed() {
        // Five request ops, contiguous from HELLO, all below the reply
        // alphabet; four reply classes never legal as a request.
        assert_eq!(
            cc::CONSOLE_REQUEST_OPS_V1,
            [
                cc::CONSOLE_OP_HELLO,
                cc::CONSOLE_OP_WRITE,
                cc::CONSOLE_OP_READ,
                cc::CONSOLE_OP_FLUSH,
                cc::CONSOLE_OP_CLOSE,
            ]
        );
        for (i, op) in cc::CONSOLE_REQUEST_OPS_V1.iter().enumerate() {
            assert_eq!(*op, 0x60 + i as u64);
            assert!(cc::console_op_known(*op));
        }
        assert_eq!(cc::CONSOLE_REPLY_OPS_V1, [0x65, 0x66, 0x67, 0x68]);
        for op in cc::CONSOLE_REPLY_OPS_V1 {
            assert!(!cc::console_op_known(op));
        }
    }

    #[test]
    fn urev_console_err_alphabet_closed() {
        // Seven codes contiguous from 1, every code named, the space
        // closed on both bounds.
        assert_eq!(cc::CONSOLE_ERR_COUNT, 7);
        for code in 1..=cc::CONSOLE_ERR_COUNT {
            assert!(cc::console_err_known(code));
            assert_ne!(cc::console_err_name(code), "?");
        }
        assert!(!cc::console_err_known(0));
        assert!(!cc::console_err_known(cc::CONSOLE_ERR_COUNT + 1));
        // The refusal classes the door can raise are all bound.
        assert_eq!(cc::CONSOLE_ERR_NO_HELLO, 4);
        assert_eq!(cc::CONSOLE_ERR_BUSY, 5);
        assert_eq!(cc::CONSOLE_ERR_FAULT, 7);
    }

    #[test]
    fn urev_console_reply_codec_d3_packing() {
        // `class | payload<<32` — the same packing the D3 and SPAWN
        // doors carry; cross-check identical inputs produce identical
        // words on both codecs.
        for class in [cc::CONSOLE_OP_ACK, cc::CONSOLE_OP_ERR, cc::CONSOLE_OP_BYTE] {
            for payload in [0u32, 1, 7, u32::MAX] {
                let word = cc::console_reply(class, payload);
                assert_eq!(cc::console_reply_split(word), (class, payload));
                assert_eq!(word, sc::spawn_reply(class, payload as u64));
            }
        }
        // READ's byte-or-none classes are payload-bearing replies, not
        // request ops.
        assert_eq!(
            cc::console_reply_split(cc::console_reply(cc::CONSOLE_OP_BYTE, 0x7e)),
            (cc::CONSOLE_OP_BYTE, 0x7e)
        );
        assert_eq!(cc::console_reply(cc::CONSOLE_OP_NONE, 0), cc::CONSOLE_OP_NONE);
    }

    #[test]
    fn urev_console_version_and_features_vb1() {
        // Version window [1,1]: negotiation is max-of-intersection and
        // never falls back silently; the features mask is AND-ruled so
        // an all-ones offer grants nothing.
        assert_eq!(cc::CONSOLE_VERSION_MIN, 1);
        assert_eq!(cc::CONSOLE_VERSION_MAX, 1);
        assert_eq!(cc::console_negotiate_version(1, 1), Some(1));
        assert_eq!(cc::console_negotiate_version(0, 9), Some(1));
        assert_eq!(cc::console_negotiate_version(2, 9), None);
        assert_eq!(cc::console_negotiate_features(u32::MAX), cc::CONSOLE_FEATURES_V1);
        // WRITE's payload bound is the request's own tail geometry.
        assert_eq!(cc::CONSOLE_CHUNK_BYTES, 48);
        assert_eq!(cc::CONSOLE_CHUNK_WORDS, cc::CONSOLE_REQUEST_WORDS - 2);
    }

    #[test]
    fn urev_console_and_spawn_bands_disjoint() {
        // 0x60..0x68 and 0x70..0x7A — the two U-track door alphabets
        // never alias an op in either direction (v2 appends past the
        // reply alphabet under the contract's own amendment rule).
        for c in cc::CONSOLE_REQUEST_OPS_V1
            .iter()
            .chain(cc::CONSOLE_REPLY_OPS_V1.iter())
        {
            assert!(*c >= 0x60 && *c <= 0x68);
            assert!(!sc::SPAWN_REQUEST_OPS_V1.contains(c));
            assert!(!sc::SPAWN_REPLY_OPS_V1.contains(c));
        }
        for s in sc::SPAWN_REQUEST_OPS_V1
            .iter()
            .chain(sc::SPAWN_REPLY_OPS_V1.iter())
        {
            assert!(*s >= 0x70 && *s <= 0x78);
            assert!(!cc::CONSOLE_REQUEST_OPS_V1.contains(s));
            assert!(!cc::CONSOLE_REPLY_OPS_V1.contains(s));
        }
        // U8: the v2 ops continue the sequence past the reply
        // alphabet — still disjoint from the console band.
        for s in sc::SPAWN_REQUEST_OPS_V2 {
            assert!(s == 0x79 || s == 0x7A);
            assert!(!cc::CONSOLE_REQUEST_OPS_V1.contains(&s));
            assert!(!cc::CONSOLE_REPLY_OPS_V1.contains(&s));
        }
    }

    // ── R-U-3 / R-U-6 ruling surfaces ──────────────────────────────

    #[test]
    fn urev_spawn_init_only() {
        // R-U-3: the domain-spawn path lives inside init alone — no
        // userland crate may name `spawn_driver_domain` (the pm door
        // is the only cross-domain spawn service).
        let userland: &[&str] = &[
            include_str!("../../../../shell/src/main.rs"),
            include_str!("../../../../console/src/main.rs"),
            include_str!("../../../../userland_rt/src/lib.rs"),
            include_str!("../../../../user/hello/src/main.rs"),
            include_str!("../../../../user/bye/src/main.rs"),
            include_str!("../../../../vfs_server/src/main.rs"),
            include_str!("../../../../assistant/src/main.rs"),
        ];
        for src in userland {
            assert!(!src.contains("spawn_driver_domain"));
        }
        // Init-side it is called exactly twice — the static
        // DRIVER_DOMAINS loop and the pm door's RUN arm.
        let main = include_str!("../../../../init/src/main.rs");
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        let calls = main.matches("spawn_driver_domain(").count()
            + door.matches("spawn_driver_domain(").count();
        assert_eq!(calls, 2);
    }

    #[test]
    fn urev_no_sys_debug_surface() {
        // R-U-6: `ps`/`domains`/`mounts` answer from the registry and
        // the proc table — no SYS_DEBUG_* door exists anywhere on the
        // landed userland surface.
        let surface: &[&str] = &[
            include_str!("../../../../init/src/main.rs"),
            include_str!("../../../../pm/src/spawn_door.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../pm/src/proc_table.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../init/src/loader.rs"),
            include_str!("../../../../pm/src/spawn_pool.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../shell/src/main.rs"),
            include_str!("../../../../console/src/main.rs"),
            include_str!("../../../../userland_rt/src/lib.rs"),
            include_str!("../../../../user/hello/src/main.rs"),
            include_str!("../../../../user/bye/src/main.rs"),
            include_str!("../../../../vfs_server/src/main.rs"),
            include_str!("../../../../shared/src/spawn_contract.rs"),
            include_str!("../../../../shared/src/console_contract.rs"),
        ];
        for src in surface {
            assert!(!src.contains("SYS_DEBUG"));
        }
    }

    // ── pm door structural invariants ──────────────────────────────

    #[test]
    fn urev_run_name_traversal_guard() {
        // The RUN name field admits `[a-zA-Z0-9_-]` only — no dots and
        // no separators, so the door-built `user-<name>.elf` tar
        // member can never walk the archive. The guard's presence is
        // the pin, and the `user-` prefix derivation is M-U-1a's
        // manifest bound: a service ELF name can never resolve.
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        assert!(door.contains("b.is_ascii_alphanumeric() || b == b'_' || b == b'-'"));
        assert!(door.contains("b\"user-\""));
        assert!(door.contains("b\".elf\""));
    }

    #[test]
    fn urev_pool_release_bounded_paths() {
        // `release` serves exactly four paths — the failed-spawn
        // rollback, the sweep's dead-band reap (M-U-1b), U8's
        // KILL live teardown (TCB_DELETE checked first), and
        // m-U2-6's proc-table-full rollback (a pid-less domain
        // could never be KILLed, so the spawn rolls back); a live
        // program's band is still never released without a proof.
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        assert_eq!(door.matches("pool.release(").count(), 4);
        // The sweep's liveness probe is the same-priority
        // SYS_TCB_SET_PRIORITY no-op on the band TCB — an honest
        // signal (R-U-6 stands: no SYS_DEBUG door).
        assert!(door.contains("tcb_set_priority(band.tcb_slot"));
        assert!(!door.contains("SYS_DEBUG"));
    }

    #[test]
    fn urev_deposit_revoke_every_arm() {
        // m-U-1 landed: the deposit revoke is hoisted ahead of
        // dispatch on every reply-bound door — a refusal or a
        // non-HELLO arm can no longer leak a receiver root slot.
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        assert!(door.contains("revoke_deposits(&out)"));
        assert!(door.contains("cnode_revoke(out.cap_slots"));
        for src in [
            include_str!("../../../../console/src/main.rs"),
            include_str!("../../../../vfs_server/src/main.rs"),
        ] {
            assert!(src.contains("cnode_revoke(out[13])"));
            assert!(src.contains("cnode_revoke(out[13 + i as usize])"));
        }
        // Re-aim (userland-rt-r1): assistant's deposit revoke rides
        // the shared helper — same loop-top leg, owned centrally.
        assert!(
            include_str!("../../../../assistant/src/main.rs")
                .contains("userland_rt::door_revoke_deposits(&out)")
        );
        // The registry keeps a successful REGISTER's cap_slots[0] but
        // revokes every refusal path's deposits.
        let registry = include_str!("../../../../registry/src/main.rs");
        assert!(registry.contains("cnode_revoke(out.cap_slots"));
    }

    #[test]
    fn urev_registry_door_service_exclusive() {
        // `registry_door` and `service` mint into the same child slot
        // (DOMAIN_SERVICE_REGISTRY_SLOT) — the preflight refusal is
        // the only thing keeping a spec from doubling the arm.
        let loader = include_str!("../../../../init/src/loader.rs");
        assert!(loader.contains("spec.registry_door && spec.service.is_some()"));
    }

    #[test]
    fn urev_aux_tcb_lands_on_declared_reserved() {
        // The spec table's only aux_tcb user declares reserved_slot 34
        // and mints child_slot 34 — and the loader now ENFORCES
        // landing-equals-declared at preflight (m-U-3 landed).
        let loader = include_str!("../../../../init/src/loader.rs");
        assert!(loader.contains("reserved_slot: Some(34)"));
        assert!(loader.contains("child_slot: 34"));
        assert!(loader.contains("spec.reserved_slot != Some(aux.child_slot)"));
    }

    #[test]
    fn urev_spawned_mints_narrowed() {
        // M-U-2 landed: the spawned registry EP copy is WRITE+badged
        // (badge = DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE — the mint
        // lacks GRANT so the badge is unforgeable in-domain), and the
        // spawned spec holds no bootstrap untyped at all.
        let loader = include_str!("../../../../init/src/loader.rs");
        assert!(loader.contains("DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE"));
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        assert!(door.contains("grant_untyped: false"));
        // The registry refuses OP_REGISTER from a badged caller —
        // lookup stays open to both badge classes.
        let registry = include_str!("../../../../registry/src/main.rs");
        assert!(registry.contains("out.badge != 0"));
    }

    #[test]
    fn urev_rx_ack_window_closed() {
        // m-U-2 landed: the rx worker drains once more AFTER
        // irq_ack — a byte landing between the drain and the ACK on
        // the edge line is picked up even if its edge was swallowed.
        let console = include_str!("../../../../console/src/main.rs");
        assert!(console.contains("irq_ack(CPTR_UART_IRQ)"));
        assert!(console.contains("let late = uart_drain_rx()"));
    }

    #[test]
    fn urev_vfs_epoch_scoped_staging() {
        // m-U-6/m-U-7 landed: the staged read bytes die at the epoch
        // boundary and D3_VFS_CLOSE replies a real ACK-class word.
        // Under the U6 multi-requester table the invariant moved: the
        // pull cursor dies with the released session slot and the
        // slot's 512B stage is zeroed, so no staged bytes survive the
        // boundary (the U6 draft's RD_LEN/RD_OFF statics are gone).
        let vfs = include_str!("../../../../vfs_server/src/main.rs");
        assert!(vfs.contains("m-U-6"));
        assert!(vfs.contains(".fill(0)"));
        let close_arm = vfs.find("D3_VFS_CLOSE =>").expect("close arm");
        let tail = &vfs[close_arm..];
        assert!(tail.contains("D3_OP_ACK"));
    }

    #[test]
    fn urev_con_read_err_distinct() {
        // m-U-5 landed: the shell's READ leg returns a three-way
        // ConRead — a busy/error reply can never fold into "no byte".
        let shell = include_str!("../../../../shell/src/main.rs");
        assert!(shell.contains("enum ConRead"));
        assert!(shell.contains("ConRead::Err"));
    }
}
