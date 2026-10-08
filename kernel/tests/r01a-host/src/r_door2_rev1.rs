//! Lane `rev/door-2` (r_door2_rev1): independent hostile REVIEW of the
//! merged `corr/door-2` corrective (`ca6bc3ce` `door2-corr: ×1`, landing
//! range `b63aaae7..ca6bc3ce` on `hoplite/parion-f1e092d0`; merge
//! `cb3b918c`). Review lane — zero production bytes; the pins bind the
//! verified-sound mechanisms AND the filed findings, so a corrective
//! that actually resolves a finding flips its pin.
//! Report `docs/reviews/REVIEW-DOOR2.md`; commit `door2-rev-1: ×N`.
//!
//! Verdict REVISE — 0c/0M/1m/4n:
//!   * F-DOOR-4 CLOSED — tombstone predicate `!e.used && e.generation
//!     != u32::MAX` verified: distinguishable encoding, no resurrection
//!     path (DELETE never writes generation; the sole post-init assign
//!     is the CREATE bump), no cheap park (each increment is a real
//!     recycle — ~2^32 ops), aliasing impossible under the two-conjunct
//!     `used && generation == tf.generation` fd gate.
//!   * F-DOOR-5 mechanism verified — full overwrite per delivery,
//!     revocation complete on every exit path, budget bounded — but
//!     R-DOOR2-REV1-1 (m): the accepted "shape" is the public contract
//!     and the registry LOOKUP that hands out the endpoint cap is
//!     unauthenticated, so sender-bounding narrows malformedness, not
//!     who may win the handshake. R-DOOR2-REV1-2..5 (n): ignored
//!     `ipc_receive` return burns strikes on non-delivery errors;
//!     copyout-failure orphans committed deposits; the accepted
//!     frame's SHARED_VADDR mapping outlives its revoked cap; budget
//!     bounds delivered refusals, not silence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const TMPFS: &str = "tmpfs/src/main.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door2-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-DOOR2.md";

    /// F-DOOR-4 verified: the tombstone predicate gates the CREATE
    /// free-slot scan before the saturating bump, the bump remains the
    /// ONLY post-init generation write, and the DELETE arm — the other
    /// lifecycle edge — carries no generation reset (a reset would
    /// resurrect tombstoned slots). Census re-derived at merged truth.
    #[test]
    fn f_door4_tombstone_hold() {
        let s = read_anchor(TMPFS);
        assert!(
            s.contains("!e.used && e.generation != u32::MAX"),
            "tombstone predicate missing or drifted"
        );
        let gate_at = s.find("e.generation != u32::MAX").unwrap();
        let bump_at = s.find("files[f].generation.saturating_add(1)").unwrap();
        assert!(gate_at < bump_at, "gate must precede the bump");
        // Sole generation assign: the CREATE bump. A second write site
        // (e.g. a DELETE reset) is exactly the resurrection path.
        assert_eq!(
            s.matches("files[f].generation =").count(),
            1,
            "a second generation write site appeared — re-audit resurrection"
        );
        // DELETE arm slice carries no generation write.
        let del_at = s.find("D3_VFS_DELETE =>").expect("DELETE arm missing");
        let tail = &s[del_at..];
        let arm_end = tail.find("_ =>").expect("catch-all arm missing");
        assert!(
            !tail[..arm_end].contains("generation"),
            "DELETE arm writes generation — tombstone resurrection path"
        );
        assert_eq!(
            s.matches("saturating_add").count(),
            2,
            "generation arithmetic census drifted (bump + SEEK cursor)"
        );
        assert_eq!(
            s.matches("u32::MAX").count(),
            3,
            "u32::MAX census drifted (2 doc cites + predicate)"
        );
    }

    /// F-DOOR-4 verified: the fd gate is the two-conjunct
    /// `used && generation == tf.generation` — a stale fd can only
    /// re-match through a recycle without a bump, which the tombstone
    /// removes at the ceiling.
    #[test]
    fn f_door4_fd_gate() {
        let s = read_anchor(TMPFS);
        assert!(
            s.contains("file.used && file.generation == tf.generation"),
            "fd gate weakened — a stale fd could re-match"
        );
    }

    /// F-DOOR-5 verified: all eight shape conjuncts gate the map, the
    /// refusal sweep is window-clamped, sweep<strike<budget ordering,
    /// and the accept leg reads before releasing.
    #[test]
    fn f_door5_shape_and_sweep() {
        let s = read_anchor(LLM);
        for needle in [
            "recv_out.sender_tid != 0",
            "recv_out.sender_tid != self_tid",
            "recv_out.label == 0",
            "recv_out.badge == 0",
            "recv_out.length == 1",
            "recv_out.words[0] == OP_PROCESS",
            "recv_out.words[1..].iter().all(|&w| w == 0)",
            "recv_out.extra_caps_count == 1",
            "extra_caps_count.min(MAX_EXTRA_CAPS as u64)",
        ] {
            assert!(s.contains(needle), "shape/sweep conjunct missing: {needle}");
        }
        // Re-aim (door2-r1-corr): +1 — nondeliveries shares the budget.
        assert_eq!(s.matches("VISION_RECV_BUDGET").count(), 4, "budget census");
        assert_eq!(s.matches("cnode_revoke").count(), 3, "revoke census");
        let refuse_at = s.find("if !mapped").unwrap();
        let strike_at = s.find("strikes += 1").unwrap();
        let budget_at = s.find("strikes >= VISION_RECV_BUDGET").unwrap();
        assert!(refuse_at < strike_at && strike_at < budget_at);
        let read_at = s
            .find("from_raw_parts(SHARED_VADDR as *const u8, 32)")
            .unwrap();
        let release_at = s.rfind("cnode_revoke(recv_out.cap_slots[0])").unwrap();
        assert!(read_at < release_at, "release precedes the frame read");
    }

    /// F-DOOR-5 verified at the kernel boundary: `write_recv_output`
    /// (both variants) copies the sender's FULL 8-word array, the
    /// kernel's own deposited count, and the whole cap_slots window —
    /// every delivery fully overwrites `recv_out`, so the zero-tail
    /// conjunct is enforced against padded payloads and
    /// `extra_caps_count` is deposited truth (≤3), not sender-claimed.
    #[test]
    fn f_door5_recv_full_overwrite() {
        let s = read_anchor(HELPERS);
        assert_eq!(
            s.matches("words: message.words").count(),
            2,
            "copyout stopped writing the full word array — zero-tail check becomes stale-read"
        );
        assert_eq!(
            s.matches("extra_caps_count: deposited_count as u64")
                .count(),
            2,
            "extra_caps_count no longer the kernel deposited count"
        );
        assert_eq!(
            s.matches("cap_slots: *deposited_slots").count(),
            2,
            "cap_slots window no longer fully written"
        );
    }

    /// R-DOOR2-REV1-1 (m) — Re-aim (door2-r1-corr): CLOSED to the
    /// reachable bound. The mint is now caller-class authenticated:
    /// REGISTER's optional words[5] declares the row's resolve scope
    /// and the OP_LOOKUP arm refuses the SEND mint to badged callers
    /// (`out.badge` is kernel-written on delivery — spawned programs
    /// always arrive badged and cannot remint it away without GRANT).
    /// llm_agent registers `REGISTER_SCOPE_BOOT_CLASS`, so a spawned
    /// program can no longer mint the cap a forged handshake needs.
    /// Residual: the class is boot-image-wide — any badge-0 domain
    /// still resolves; a tid-pinned per-name allowlist needs a
    /// tid→name binding no in-band mechanism reaches (Wave C).
    #[test]
    fn r1_shape_is_not_authentication() {
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("fn lookup(&mut self, name: &ServiceName, probe_armed: bool)"),
            "registry lookup signature drifted — re-review R-DOOR2-REV1-1"
        );
        assert!(
            reg.contains("registry.lookup(&req.name, probe_armed)"),
            "LOOKUP dispatch moved — re-review R-DOOR2-REV1-1"
        );
        for needle in [
            // Re-aim (registry-tidpin): +member field — the row is a
            // 5-tuple; the LOOKUP gate adds the member-pin disjunct
            // under the badge-0 class bound.
            "services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES]", // Re-aim (corr-registry-2-r1): +member_tid field,
            "msg.info.length >= 6 && msg.words[5] != 0",
            "if !boot_class_only",
            "|| (out.badge == 0",
        ] {
            assert!(reg.contains(needle), "scope gate missing: {needle}");
        }
        let l = read_anchor(LLM);
        // Re-aim (userland-rt-r1): the scoped claim moved onto the
        // shared `register_service_boot_class` helper — words[5] and
        // the length-8 member pair land inside it.
        for needle in [
            "userland_rt::register_service_boot_class(",
            "Some(\"vision_agent\")",
        ] {
            assert!(
                l.contains(needle),
                "llm REGISTER scope claim missing: {needle}"
            );
        }
        let i = read_anchor("libveridian/src/ipc.rs");
        assert!(
            i.contains("pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;"),
            "wire scope alphabet missing"
        );
        let v = read_anchor(VISION);
        assert!(
            v.contains("ServiceName::from_str(\"llm_agent\")"),
            "vision_agent no longer resolves llm_agent by name"
        );
    }

    /// R-DOOR2-REV1-2 (n) — Re-aim (door2-r1-corr): CLOSED. The
    /// receive loop distinguishes delivery classes through a
    /// kernel-written discriminator: `sender_tid` is re-poisoned to
    /// u64::MAX before every receive and only a real delivery clears
    /// it — every non-delivery class (timeout / destroyed / cancelled
    /// / copyout / preserved-rax resume) re-arms on `nondeliveries`,
    /// not on the refusal `strikes`. (The raw return value alone
    /// cannot classify: a delivered words[0] can carry the error
    /// band.)
    #[test]
    fn r2_nondelivery_burns_strikes() {
        let s = read_anchor(LLM);
        assert!(
            s.contains("        ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut recv_out);"),
            "ipc_receive call site moved — re-review R-DOOR2-REV1-2"
        );
        for needle in [
            "recv_out.sender_tid = u64::MAX;",
            "let mut nondeliveries: u32 = 0;",
            "nondeliveries += 1;",
            "nondeliveries >= VISION_RECV_BUDGET",
        ] {
            assert!(s.contains(needle), "nondelivery class missing: {needle}");
        }
        let k = read_anchor(SYSCALL_MOD);
        for needle in [
            "SYS_ERR_IPC_TIMEOUT",
            "SYS_ERR_OBJECT_DESTROYED",
            "SYS_ERR_IPC_CANCELLED",
            "SYS_ERR_IPC_COPYOUT",
            "resumed without current thread",
        ] {
            assert!(
                k.contains(needle),
                "SYS_RECV non-delivery arm gone: {needle}"
            );
        }
    }

    /// Wire unchanged at merged truth: vision_agent's handshake bytes
    /// and line census intact, llm gained no reply channel and no
    /// recv-surface growth.
    #[test]
    fn wire_unchanged() {
        let v = read_anchor(VISION);
        assert!(v.contains("msg.words[0] = OP_PROCESS;"));
        assert!(v.contains("msg.info.extra_caps = 1;"));
        assert_eq!(v.lines().count(), 150, "vision_agent source drifted"); // Re-aim (userland-rt-r1): -18 — self-REGISTER migrated to the shared scoped helper // Re-aim (registry-tidpin): +41 — the member-binding self-REGISTER
        let s = read_anchor(LLM);
        assert_eq!(s.matches("SYS_REPLY").count(), 0, "reply channel added");
        assert_eq!(s.matches("ipc_receive").count(), 2, "recv surface grew");
        assert_eq!(
            s.matches("tcb_bind_thread").count(),
            0,
            "probe-TCB identity landed half-done"
        );
    }

    /// Report exists and names the verdict, both closures, the
    /// finding ids, and the residual class.
    #[test]
    fn report_sections() {
        let p = anchor_path(REPORT);
        assert!(p.exists(), "docs/reviews/REVIEW-DOOR2.md missing");
        let r = read_anchor(REPORT);
        for needle in [
            "REVISE",
            "F-DOOR-4",
            "F-DOOR-5",
            "R-DOOR2-REV1-1",
            "R-DOOR2-REV1-2",
            "R-DOOR2-REV1-3",
            "R-DOOR2-REV1-4",
            "R-DOOR2-REV1-5",
            "unauthenticated",
            "tombstone",
        ] {
            assert!(r.contains(needle), "REVIEW-DOOR2.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod declared once at lib.rs END,
    /// successor_admits MODS/ROWS members present, ledger row at END,
    /// sidecar tails present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_door2_rev1;").count(),
            1,
            "r_door2_rev1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door2_rev1;" || successor_admits(last_mod.trim()),
            "r_door2_rev1 must be the lib.rs END decl"
        );
        for needle in ["\"r_door2_rev1\"", "\"| door2-rev-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        assert!(successor_admits("pub mod r_door2_rev1"), "MODS missing");
        assert!(successor_admits("| door2-rev-1 |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door2-rev-1 |") || successor_admits(last),
            "door2-rev-1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door2-rev-1)` marker census — this lane's own sorted
    /// inserts in lib.rs: MODS entry + ROWS entry + END decl block.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door2-rev-1)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
