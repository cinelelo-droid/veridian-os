//! Lane `rev/door2-r1` (r_door2_r1_rev1): independent hostile REVIEW of
//! the merged `corr/door2-r1` corrective (`cf4f9660`
//! `door2-r1-corr: ×1`, landing range `9f41da74..cf4f9660` on
//! `hoplite/parion-f1e092d0`; merges `deff71b2`/`980f3c9f`). Review
//! lane — zero production bytes; the pins bind the verified-sound
//! mechanisms AND the filed notes, so a corrective that resolves a note
//! flips its pin.
//! Report `docs/reviews/REVIEW-DOOR2-R1.md`; commit
//! `door2-r1-rev-1: ×N`.
//!
//! Verdict SOUND — 0c/0M/0m/4n:
//!   * F-R-DOOR2-REV1-1 CLOSED to the stated bound — every attack line
//!     verified: `out.badge` is kernel-written end-to-end (stamped from
//!     `endpoint_cap.badge` at the send door, copied verbatim by
//!     `write_recv_output`); spawned programs are pinned to badge-1
//!     (the only program-visible mint is WRITE-only at
//!     DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE, and `cnode_mint` requires
//!     GRANT which no registry copy carries); the scope word is read
//!     only under kernel-stamped `length >= 6` (the kernel sets
//!     `info.length = 1 + extra_words` after refusing extra_words > 7,
//!     so the declared length cannot lie); the REGISTER badge gate
//!     precedes the scope decode (badged callers insert nothing — no
//!     write-side scope poisoning); scoped rows answer NOT_FOUND to
//!     badged callers — no scope oracle.
//!   * R-DOOR2-REV1-2 CLOSED — `sender_tid` re-poisoned to u64::MAX per
//!     round; the kernel writes it only on a successful copyout, so
//!     every non-delivery arm (timeout/cancel/destroy/copyout/
//!     preserved-rax resume) leaves the sentinel and spends
//!     `nondeliveries`, never `strikes`; a real tid is sequential and
//!     can never equal the sentinel.
//!   * R-DOOR2-REV1-3 CLOSED — read → frame_unmap → cnode_revoke on the
//!     only map-success path; send-leg deposits are verbatim
//!     (`IpcDepositLeg::Send => cap.clone()`) so the copy carries
//!     WRITE|REVOKE and llm is the mapper — frame_unmap's gate admits.
//!   * Deferred residual VERIFIED accurate — the bound is the
//!     boot-image class: badge-0 registry caps held by init (+ its
//!     pm-door leg), the four spawn_agent kinds, and all six
//!     domain-service specs (blk, assistant, vfs, console, tmpfs,
//!     shell) — wider than a casual "llm+init" read but exactly the
//!     documented class; no GRANT registry mint exists anywhere, so no
//!     holder can IPC-deposit a badge-0 copy onward.
//!   * R-DOOR2-R1REV-1..4 (n): `words[5] != 0` collapses every nonzero
//!     scope into boot-class (no unknown-scope refusal); the badge-0
//!     census above is filed for precision; `let _ = frame_unmap(..)`
//!     is silent on failure (unreachable at merged truth, latent);
//!     registry `out` persists across loop iterations — a non-MAX
//!     reply_recv error would replay the previous message (inert:
//!     NAME_TAKEN dedupe + reply-less LOOKUP replay + init-held wake
//!     knobs).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LLM: &str = "llm_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door2-r1-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-DOOR2-R1.md";

    /// Badge provenance: `out.badge` is kernel-written from the invoked
    /// endpoint cap on every delivered path, lands via one contiguous
    /// write_recv_output copyout, and cannot be caller-supplied. The
    /// only program-visible registry mint is WRITE-only at
    /// DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE; `cnode_mint` resolves the
    /// source through `resolve_source_grantable` (GRANT required), and
    /// no registry mint anywhere carries GRANT — so the badge-1
    /// classification is inescapable for spawned programs in both
    /// directions (no remint, no IPC re-deposit of a badge-0 copy).
    #[test]
    fn badge_provenance() {
        let k = read_anchor(SYSCALL_MOD);
        for needle in [
            "delivered.badge = endpoint_cap.badge",
            "tcb.ipc_badge = endpoint_cap.badge",
            "badge: tcb.ipc_badge",
            "ep.send(sender_idx, msg, endpoint_cap.badge)",
        ] {
            assert!(k.contains(needle), "badge stamp needle missing: {needle}");
        }
        let h = read_anchor(HELPERS);
        assert!(
            h.contains("badge: message.badge"),
            "write_recv_output no longer copies the kernel-stamped badge"
        );
        let sp = read_anchor(SPACE);
        for needle in [
            "fn resolve_source_grantable(",
            "if !source_cap.has_right(CapRights::GRANT)",
        ] {
            assert!(sp.contains(needle), "GRANT mint gate missing: {needle}");
        }
        let l = read_anchor(LOADER);
        assert_eq!(
            l.matches("veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE")
                .count(),
            1,
            "the program-side registry mint must remain the single badged site"
        );
        // Every registry mint is WRITE (RW for registry itself) — never
        // GRANT — so no holder can delegate a badge-0 copy onward.
        assert!(
            l.contains("let registry_rights = if agent_kind == AgentKind::Registry"),
            "agent registry-rights fork moved — re-audit GRANT absence"
        );
    }

    /// Scope-word parsing is bounds-safe: `words[5]` is consulted only
    /// under the `length >= 6` short-circuit, and the delivered length
    /// is kernel-stamped (`info.length = 1 + extra_words`, refused past
    /// MAX_MSG_WORDS - 1) — it cannot lie about which wire words were
    /// copied. REGISTER's badge gate precedes the scope decode, so a
    /// badged caller cannot insert scoped (or any) rows — there is no
    /// write-side scope poisoning; the decode only narrows the
    /// registrar's own row.
    #[test]
    fn scope_decode_bounds() {
        let reg = read_anchor(REGISTRY);
        let badge_gate = reg
            .find("if out.badge != 0")
            .expect("REGISTER badge gate missing");
        let scope = reg
            .find("msg.info.length >= 6 && msg.words[5] != 0")
            .expect("scope decode missing");
        assert!(
            badge_gate < scope,
            "the badge gate must precede the scope decode — a badged \
             caller must never reach words[5] semantics"
        );
        // Re-aim (registry-tidpin): the class gate keeps its badge-0
        // bound — now heading the member-pin disjunct; the find lands
        // on the gate's sole `out.badge == 0` occurrence.
        let lookup_gate = reg
            .find("out.badge == 0")
            .expect("LOOKUP class gate missing");
        let mint = reg.find("reply_cap = Some(cap)").unwrap();
        assert!(lookup_gate < mint, "the class gate must precede the mint");
        let k = read_anchor(SYSCALL_MOD);
        for needle in [
            "extra_words > crate::ipc::message::MAX_MSG_WORDS - 1",
            "msg.info.length = 1 + extra_words",
        ] {
            assert!(k.contains(needle), "kernel length stamp missing: {needle}");
        }
        let i = read_anchor(IPC);
        assert!(
            i.contains("pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;"),
            "wire scope alphabet missing"
        );
    }

    /// Sentinel classification: llm re-poisons `sender_tid` to u64::MAX
    /// per round, the sentinel check precedes the shape gate, and
    /// `nondeliveries` is separately budgeted — a non-delivery can
    /// never burn a refusal strike and a real tid can never equal the
    /// sentinel. The kernel-side non-delivery arms (timeout / cancel /
    /// destroy / copyout / preserved-rax resume) all return without
    /// writing sender_tid.
    #[test]
    fn sentinel_classification() {
        let s = read_anchor(LLM);
        for needle in [
            "recv_out = RecvOutput::new();",
            "recv_out.sender_tid = u64::MAX;",
            "if recv_out.sender_tid == u64::MAX",
            "nondeliveries += 1;",
            "nondeliveries >= VISION_RECV_BUDGET",
        ] {
            assert!(s.contains(needle), "sentinel needle missing: {needle}");
        }
        let poison = s.find("recv_out.sender_tid = u64::MAX;").unwrap();
        let recv = s
            .find("ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT")
            .unwrap();
        let check = s.find("if recv_out.sender_tid == u64::MAX").unwrap();
        let shape = s.find("let shape_ok").unwrap();
        assert!(
            poison < recv && recv < check && check < shape,
            "poison → receive → sentinel → shape ordering drifted"
        );
        let k = read_anchor(SYSCALL_MOD);
        for needle in [
            "SYS_ERR_IPC_TIMEOUT",
            "SYS_ERR_OBJECT_DESTROYED",
            "SYS_ERR_IPC_CANCELLED",
            "SYS_ERR_IPC_COPYOUT",
        ] {
            assert!(
                k.contains(needle),
                "SYS_RECV non-delivery arm gone: {needle}"
            );
        }
    }

    /// Consume order on the accept leg is read → unmap → revoke, and
    /// the unmap is reachable: send-leg deposits are verbatim
    /// (`IpcDepositLeg::Send => cap.clone()` — reply-leg ∩{WRITE}
    /// narrowing does not apply), so the delivered copy carries
    /// vision's WRITE|REVOKE with llm as mapper — exactly what
    /// frame_unmap's gate admits. Every other loop exit (refusal,
    /// budget, nondelivery) returns without having mapped.
    #[test]
    fn unmap_before_revoke() {
        let s = read_anchor(LLM);
        let read = s
            .find("from_raw_parts(SHARED_VADDR as *const u8, 32)")
            .expect("frame read missing");
        let unmap = s
            .find("frame_unmap(recv_out.cap_slots[0])")
            .expect("frame_unmap missing");
        let revoke = s.rfind("cnode_revoke(recv_out.cap_slots[0])").unwrap();
        assert!(
            read < unmap && unmap < revoke,
            "consume order must be read → unmap → revoke"
        );
        // The refusal leg (the only other revoke site) stays inside the
        // loop, before the break that reaches the accept tail.
        let refuse_revoke = s
            .find("cnode_revoke(recv_out.cap_slots[i as usize])")
            .unwrap();
        let brk = refuse_revoke
            + s[refuse_revoke..]
                .find("break;")
                .expect("accept break missing");
        assert!(refuse_revoke < brk, "refusal sweep moved past the loop");
        let sp = read_anchor(SPACE);
        assert!(
            sp.contains("fn deposit_ipc_caps_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */),
            "send-leg deposit narrowed — the delivered frame copy could lose REVOKE"
        );
        let k = read_anchor(SYSCALL_MOD);
        assert!(
            k.contains("caller_root == owner_root"),
            "frame_unmap admission predicate drifted"
        );
    }

    /// The deferred residual's "boot-image class" bound, enumerated at
    /// merged truth: badge-0 registry mints reach init (root cap +
    /// pm-door leg), the spawn_agent kinds (registry, llm, vision,
    /// vfs_server), and exactly seven domain-service specs — blk,
    /// assistant, vfs, console, tmpfs, blkfs, shell. An eighth `service:` spec
    /// or a new badge-0 mint widens the bound and must re-open the
    /// review.
    #[test]
    fn badge_zero_census() {
        let l = read_anchor(LOADER);
        assert_eq!(
            l.matches("service: Some(DomainServiceSpec").count(),
            7, /* Re-aim (r01a-candidatos): 6 -> 7 — blkfs (L2 2.3, d98d83d77) is the 7th claims-free service spec, exactly like tmpfs; the badge-0 mint sites below are unchanged (still 2), so no new mint path */
            "domain-service census drifted — a new badge-0 registry cap holder"
        );
        for name in [
            "\"blk\"",
            "\"assistant\"",
            "\"vfs\"",
            "\"console\"",
            "\"tmpfs\"",
            "\"shell\"",
            "\"blkfs\"", /* Re-aim (r01a-candidatos): d98d83d77 */
        ] {
            assert!(l.contains(name), "service spec missing: {name}");
        }
        // Exactly two DOMAIN_SERVICE_REGISTRY_SLOT mint sites: the
        // badged program copy and the badge-0 domain-service copy.
        assert_eq!(
            l.matches("veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT,")
                .count(),
            2,
            "registry endpoint mint sites drifted"
        );
        assert_eq!(
            l.matches("libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,")
                .count(),
            2,
            "agent registry mint sites drifted"
        );
    }

    /// Census at merged tip — the corr lane's file-size cells
    /// re-measured through the central table.
    #[test]
    fn merged_tip_census() {
        assert_eq!(
            read_anchor(REGISTRY).lines().count(),
            crate::expected_count(REGISTRY),
            "registry/src/main.rs census drifted"
        );
        assert_eq!(
            read_anchor(LLM).lines().count(),
            crate::expected_count(LLM),
            "llm_agent/src/main.rs census drifted"
        );
        assert_eq!(
            read_anchor(IPC).lines().count(),
            crate::expected_count(IPC),
            "libveridian/src/ipc.rs census drifted"
        );
    }

    /// Report exists and names the verdict, every reviewed finding id,
    /// and the four filed notes.
    #[test]
    fn report_sections() {
        let p = anchor_path(REPORT);
        assert!(p.exists(), "docs/reviews/REVIEW-DOOR2-R1.md missing");
        let r = read_anchor(REPORT);
        for needle in [
            "SOUND",
            "F-R-DOOR2-REV1-1",
            "R-DOOR2-REV1-2",
            "R-DOOR2-REV1-3",
            "R-DOOR2-R1REV-1",
            "R-DOOR2-R1REV-2",
            "R-DOOR2-R1REV-3",
            "R-DOOR2-R1REV-4",
            "kernel-written",
            "boot-image",
        ] {
            assert!(r.contains(needle), "REVIEW-DOOR2-R1.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod declared once at lib.rs END,
    /// successor_admits MODS/ROWS members present, ledger row at END,
    /// sidecar tails present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_door2_r1_rev1;").count(),
            1,
            "r_door2_r1_rev1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door2_r1_rev1;" || successor_admits(last_mod.trim()),
            "r_door2_r1_rev1 must be the lib.rs END decl"
        );
        for needle in ["\"r_door2_r1_rev1\"", "\"| door2-r1-rev-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        assert!(successor_admits("pub mod r_door2_r1_rev1"), "MODS missing");
        assert!(successor_admits("| door2-r1-rev-1 |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door2-r1-rev-1 |") || successor_admits(last),
            "door2-r1-rev-1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door2-r1-rev-1)` marker census — this lane's own sorted
    /// inserts in lib.rs: MODS entry + ROWS entry + END decl block.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door2-r1-rev-1)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
