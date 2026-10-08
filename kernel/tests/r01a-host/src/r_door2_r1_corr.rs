//! Lane `corr/door2-r1` (r_door2_r1_corr): corrective for REVIEW-DOOR2
//! (`rev/door-2`, verdict REVISE 0c/0M/1m/4n) — closes F-R-DOOR2-REV1-1
//! (m) to the reachable bound and triages R-DOOR2-REV1-2..5.
//! Report `docs/corr/DOOR2-R1-CORRECTIVE.md`; commit
//! `door2-r1-corr: ×N`.
//!
//! F-R-DOOR2-REV1-1 — the LOOKUP mint is now caller-class
//! authenticated: REGISTER's optional `words[5]` (declared
//! `length >= 6`) claims the row's resolve scope
//! (`REGISTER_SCOPE_BOOT_CLASS`); a scoped row's SEND cap mints only
//! to badge-0 callers. The badge is kernel-written on delivery —
//! spawned programs always arrive at
//! `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` and cannot remint it away
//! without GRANT — so the check authenticates the caller's class,
//! never a caller-asserted field. `llm_agent` registers scoped; the
//! spawned-program mint path behind the review's forged-handshake
//! scenario is closed. Residual (documented): the bound is the
//! boot-image class, not a per-name tid allowlist — that needs a
//! tid→name binding no in-band mechanism reaches (Wave C).
//! R-DOOR2-REV1-2 — non-delivery is its own bounded class: a
//! `sender_tid` sentinel re-poisoned each round marks every
//! no-frame return; `nondeliveries` is bounded separately and never
//! spends a shape strike. R-DOOR2-REV1-3 — the accepted frame's
//! SHARED_VADDR mapping is torn down (`frame_unmap`) before the cap
//! revoke. R-DOOR2-REV1-4/-5 are documented residuals (kernel-side
//! copyout-after-commit orphans; refusal-budget parity with the old
//! one-shot — silence was never bounded).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door2-r1-corr.cmd.txt";
    const REPORT: &str = "docs/corr/DOOR2-R1-CORRECTIVE.md";

    /// F-R-DOOR2-REV1-1 closed: the row carries the declared scope,
    /// the REGISTER arm decodes `words[5]` under `length >= 6`, the
    /// LOOKUP arm gates the mint on the kernel-written badge, and
    /// llm_agent claims `REGISTER_SCOPE_BOOT_CLASS` on its row.
    #[test]
    fn r1_scope_gate() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            // Re-aim (registry-tidpin): +member field — the row is a
            // 5-tuple; the LOOKUP gate is the member-pin disjunct under
            // the badge-0 class bound.
            // Re-aim (corr-registry-2-r1): +member_tid field — 6-tuple
            // now (F-ARG2-2 provenance); the arm passes the bound tid.
            "services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES]",
            "msg.info.length >= 6 && msg.words[5] != 0",
            "boot_class_only,\n                                member,\n                                member_tid,",
            "if !boot_class_only",
            "|| (out.badge == 0",
            "out.sender_tid == owner_tid",
            "registry.member_owner(&member)",
        ] {
            assert!(reg.contains(needle), "scope-gate needle missing: {needle}");
        }
        // Ordering: the scope is consulted before the mint — the
        // guarded arm precedes `reply_cap = Some(cap)`.
        let gate = reg.find("out.badge == 0").expect("badge gate missing");
        let mint = reg
            .find("reply_cap = Some(cap)")
            .expect("LOOKUP mint missing");
        assert!(gate < mint, "the badge gate must precede the mint");
        let l = read_anchor(LLM);
        // Re-aim (userland-rt-r1): the scoped+membered claim moved
        // onto the shared helper — the words[5] scope and the
        // words[6..8] member pair land inside
        // `register_service_boot_class`, narrowing resolvers to
        // {owner tid, vision_agent's owner tid} as before.
        for needle in [
            "userland_rt::register_service_boot_class(",
            "Some(\"vision_agent\")",
        ] {
            assert!(l.contains(needle), "llm scoped REGISTER missing: {needle}");
        }
        let i = read_anchor(IPC);
        assert!(
            i.contains("pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;"),
            "wire scope alphabet missing"
        );
        // vision_agent's own resolve path is untouched — it still
        // LOOKUPs by name and arrives badge-0, inside the class.
        let v = read_anchor(VISION);
        assert!(
            v.contains("ServiceName::from_str(\"llm_agent\")"),
            "vision_agent no longer resolves llm_agent by name"
        );
    }

    /// R-DOOR2-REV1-2 closed: every receive re-poisons the
    /// kernel-written `sender_tid` to u64::MAX — a surviving sentinel
    /// is a non-delivery wakeup (timeout / cancel / destroy /
    /// copyout / preserved-rax resume) and spends a `nondeliveries`
    /// unit, never a shape `strikes` unit; both classes are bounded
    /// by VISION_RECV_BUDGET.
    #[test]
    fn r2_delivery_classes() {
        let s = read_anchor(LLM);
        for needle in [
            "recv_out = RecvOutput::new();",
            "recv_out.sender_tid = u64::MAX;",
            "let mut nondeliveries: u32 = 0;",
            "nondeliveries += 1;",
            "nondeliveries >= VISION_RECV_BUDGET",
            "strikes >= VISION_RECV_BUDGET",
        ] {
            assert!(
                s.contains(needle),
                "delivery-class needle missing: {needle}"
            );
        }
        // Ordering: poison → receive → sentinel check → shape gate —
        // a non-delivery cannot reach the strike path.
        let poison = s.find("recv_out.sender_tid = u64::MAX;").unwrap();
        let recv = s
            .find("ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT")
            .unwrap();
        let nondel = s.find("nondeliveries += 1").unwrap();
        let shape = s.find("let shape_ok").unwrap();
        assert!(
            poison < recv && recv < nondel && nondel < shape,
            "sentinel must precede the receive, the class check the shape gate"
        );
        // The strike count only ever runs past the delivered-class
        // check — count and structure unchanged elsewhere.
        assert_eq!(s.matches("ipc_receive").count(), 2, "recv surface grew");
    }

    /// R-DOOR2-REV1-3 closed: the SHARED_VADDR mapping is torn down
    /// (`frame_unmap`) before the delivered cap's revoke — cap-level
    /// revoke alone would orphan the VSpace mapping.
    #[test]
    fn r3_unmap_before_revoke() {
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
    }

    /// Wire unchanged: vision_agent's handshake bytes and 168-line
    /// census intact; llm gained no reply channel and no probe.
    /// Re-aim (registry-tidpin): 127 -> 168 — the member-binding
    /// self-REGISTER is vision's only growth; the OP_PROCESS
    /// handshake shape is verbatim.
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
            "a probe-TCB identity landed half-done"
        );
    }

    /// Report exists and names the finding closure, the note
    /// dispositions, the residual class, and the deferral.
    #[test]
    fn report_sections() {
        let p = anchor_path(REPORT);
        assert!(p.exists(), "docs/corr/DOOR2-R1-CORRECTIVE.md missing");
        let r = read_anchor(REPORT);
        for needle in [
            "F-R-DOOR2-REV1-1",
            "R-DOOR2-REV1-2",
            "R-DOOR2-REV1-3",
            "R-DOOR2-REV1-4",
            "R-DOOR2-REV1-5",
            "REGISTER_SCOPE_BOOT_CLASS",
            "boot_class_only",
            "DEFERRED",
            "Wave C",
            "RESIDUAL",
        ] {
            assert!(r.contains(needle), "corrective doc missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod declared once at lib.rs END,
    /// successor_admits MODS/ROWS members present, ledger row at END,
    /// sidecar tails present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_door2_r1_corr;").count(),
            1,
            "r_door2_r1_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door2_r1_corr;" || successor_admits(last_mod.trim()),
            "r_door2_r1_corr must be the lib.rs END decl"
        );
        for needle in ["\"r_door2_r1_corr\"", "\"| door2-r1-corr |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        assert!(successor_admits("pub mod r_door2_r1_corr"), "MODS missing");
        assert!(successor_admits("| door2-r1-corr |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door2-r1-corr |") || successor_admits(last),
            "door2-r1-corr must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door2-r1-corr)` marker census — this lane's own
    /// sorted inserts in lib.rs: MODS entry + ROWS entry + END decl
    /// block.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door2-r1-corr)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
