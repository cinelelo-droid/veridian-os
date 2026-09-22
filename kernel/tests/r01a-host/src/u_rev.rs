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
//!   * the RUN name field is traversal-safe: the door's charset guard
//!     admits `[a-zA-Z0-9_-]` only — no dots, no separators, so the
//!     `<name>.elf` tar member can never escape the initramfs root;
//!   * the pool's `release` serves the failed-spawn rollback alone —
//!     exactly one callsite in the door;
//!   * the door's HELLO arm carries the deposit-revoke the contract
//!     claims (coverage ends at HELLO — the non-HELLO deposit gap is
//!     review finding m-U-1, recorded not pinned);
//!   * `registry_door` and `service` are preflight-exclusive — the
//!     slot-96 mint can't double a service block's first arm;
//!   * the spec table's only `aux_tcb` user mints at its declared
//!     `reserved_slot` (34 = 34) — the landing-equals-declared check
//!     itself is review finding m-U-3, recorded not pinned.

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
        // 0x60..0x68 and 0x70..0x78 — the two U-track door alphabets
        // never alias an op in either direction.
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
            include_str!("../../../../vfs_server/src/main.rs"),
            include_str!("../../../../assistant/src/main.rs"),
        ];
        for src in userland {
            assert!(!src.contains("spawn_driver_domain"));
        }
        // Init-side it is called exactly twice — the static
        // DRIVER_DOMAINS loop and the pm door's RUN arm.
        let main = include_str!("../../../../init/src/main.rs");
        let door = include_str!("../../../../init/src/spawn_door.rs");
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
            include_str!("../../../../init/src/spawn_door.rs"),
            include_str!("../../../../init/src/proc_table.rs"),
            include_str!("../../../../init/src/loader.rs"),
            include_str!("../../../../init/src/loader/spawn_pool.rs"),
            include_str!("../../../../shell/src/main.rs"),
            include_str!("../../../../console/src/main.rs"),
            include_str!("../../../../userland_rt/src/lib.rs"),
            include_str!("../../../../user/hello/src/main.rs"),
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
        // no separators, so the door-built `<name>.elf` tar member can
        // never walk the archive. The guard's presence is the pin.
        let door = include_str!("../../../../init/src/spawn_door.rs");
        assert!(door.contains("b.is_ascii_alphanumeric() || b == b'_' || b == b'-'"));
        assert!(door.contains("b\".elf\""));
    }

    #[test]
    fn urev_pool_release_rollback_only() {
        // `release` serves the failed-spawn rollback alone — a band is
        // freed only when `spawn_driver_domain` refuses, never on a
        // running domain (no reap exists — review carry).
        let door = include_str!("../../../../init/src/spawn_door.rs");
        assert_eq!(door.matches("pool.release(").count(), 1);
    }

    #[test]
    fn urev_hello_arm_revokes_deposit() {
        // The contract's deposit-revoke claim is present in both
        // doors' HELLO arms (coverage ends at HELLO — the non-HELLO
        // deposit gap is review finding m-U-1, recorded not pinned).
        let door = include_str!("../../../../init/src/spawn_door.rs");
        assert!(door.contains("cnode_revoke(out.cap_slots"));
        let console = include_str!("../../../../console/src/main.rs");
        assert!(console.contains("cnode_revoke(out[13])"));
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
        // and mints child_slot 34 — landing equals declared territory.
        // The co-occurrence check itself (review finding m-U-3) is
        // not enforced door-side; this pins the table's consistency.
        let loader = include_str!("../../../../init/src/loader.rs");
        assert!(loader.contains("reserved_slot: Some(34)"));
        assert!(loader.contains("child_slot: 34"));
    }
}
