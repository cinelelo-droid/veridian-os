//! Lane `corr/door-1` (r_door1_corr): the corrective for
//! `docs/audits/AUDIT-DOOR-1.md`'s bootstrap-registry latents
//! F-DOOR-2 + F-DOOR-3 (`audit/door-1`, 0c/0M/0m/10 latent-or-note).
//! Single production file in scope: `init/src/registry_srv.rs`.
//! Report `docs/corr/DOOR1-CORRECTIVE.md`; commit `door1-corr: ×N`.
//!
//! F-DOOR-2: every path that used to leave a deposited cap resident
//!      now runs `registry_srv_revoke_deposits` (SYS_CNODE_REVOKE over
//!      the delivered `cap_slots` window, clamped to
//!      IPC_MAX_EXTRA_CAPS): REGISTER refused (missing deposit or full
//!      table), REGISTER accepted (surplus deposits past the kept
//!      `cap_slots[0]`), LOOKUP after the reply send, and the default
//!      arm. No deposit outlives the message that carried it.
//! F-DOOR-3: a default arm revokes deposits and drops unknown op
//!      codes. The wire stays send-only — no reply path was added, so
//!      the wire contract is unchanged (a typed refusal would need a
//!      reply wire — a wire-contract change, out of scope).
//! Deferred to Wave C: name-owner liveness sweep — the registry_srv
//!      CSpace holds no probe TCB (REGISTRY_PROBE_TCB_SLOT is minted
//!      only into the registry crate's domain) and the table stores no
//!      owner tid; either prerequisite needs caps/wire changes or a
//!      second production file. Recorded in DOOR1-CORRECTIVE.md.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    // Re-aim (wave-a-c5): the registry twin moved to bootcheck
    // wholesale — verbatim copy, same contents.
    const SRV: &str = "bootcheck/src/payload_registry.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_door1.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door1-corr.cmd.txt";
    const REPORT: &str = "docs/corr/DOOR1-CORRECTIVE.md";

    /// F-DOOR-2 mechanism: one SYS_CNODE_REVOKE site behind
    /// `registry_srv_cnode_revoke`, driven by `registry_srv_revoke_deposits`
    /// — a `cap_slots` window sweep bounded by the delivered
    /// `extra_caps_count` AND `IPC_MAX_EXTRA_CAPS` (the out array is
    /// only three slots wide; a hostile count cannot read past it).
    #[test]
    fn revoke_mechanism_exact() {
        let s = read_anchor(SRV);
        assert_eq!(
            s.matches("SYS_CNODE_REVOKE").count(),
            1,
            "revoke syscall site drifted"
        );
        assert_eq!(
            s.matches("fn registry_srv_cnode_revoke(").count(),
            1,
            "cnode_revoke helper decl drifted"
        );
        assert_eq!(
            s.matches("fn registry_srv_revoke_deposits(").count(),
            1,
            "revoke_deposits helper decl drifted"
        );
        assert!(
            s.contains("while i < n && i < IPC_MAX_EXTRA_CAPS as u64"),
            "deposit sweep lost its window clamp"
        );
    }

    /// Every deposit-retaining hole closed: refuse path, LOOKUP tail,
    /// and default arm each sweep the full window (`skip = 0`); the
    /// accept path keeps `cap_slots[0]` and sweeps only the surplus
    /// (`skip = 1`). Exact call-site census, one per shape.
    #[test]
    fn revoke_call_sites_exact() {
        let s = read_anchor(SRV);
        assert_eq!(
            s.matches("registry_srv_revoke_deposits(out_ptr, 0)")
                .count(),
            3,
            "full-window revoke sites drifted (refuse + lookup + default)"
        );
        assert_eq!(
            s.matches("registry_srv_revoke_deposits(out_ptr, 1)")
                .count(),
            1,
            "accept-path surplus revoke drifted"
        );
    }

    /// F-DOOR-3 dispatch shape: REGISTER first, LOOKUP second, and a
    /// trailing catch-all `else` whose body is the revoke-only default
    /// arm — unknown `w0` no longer falls through silently.
    #[test]
    fn default_arm_present() {
        let s = read_anchor(SRV);
        let reg = s
            .find("if cmd == REGISTRY_CMD_REGISTER")
            .expect("REGISTER arm missing");
        let lookup = s
            .find("} else if cmd == REGISTRY_CMD_LOOKUP")
            .expect("LOOKUP arm missing");
        let default = s
            .find("} else {\n            // F-DOOR-3: default arm")
            .expect("default arm missing");
        assert!(
            reg < lookup && lookup < default,
            "dispatch arm order drifted"
        );
        // The default arm's only action is the deposit sweep.
        let tail = &s[default..];
        assert!(
            tail.contains("registry_srv_revoke_deposits(out_ptr, 0)"),
            "default arm does not revoke deposits"
        );
        assert_eq!(
            tail.matches("registry_srv_send_raw").count(),
            0,
            "default arm grew a reply — wire contract changed"
        );
    }

    /// No-reply invariant: the wire stays send-only. `SYS_REPLY*` never
    /// appears; `registry_srv_send_raw` has exactly its two LOOKUP
    /// uses (hit/miss legs) plus the def — REGISTER and the default arm
    /// carry none.
    #[test]
    fn send_only_wire_invariant() {
        let s = read_anchor(SRV);
        assert_eq!(
            s.matches("SYS_REPLY").count(),
            0,
            "registry_srv gained a reply-bound channel — wire contract changed"
        );
        assert_eq!(
            s.matches("registry_srv_send_raw").count(),
            3,
            "send_raw census drifted (def + LOOKUP hit + LOOKUP miss)"
        );
        let reg = s.find("if cmd == REGISTRY_CMD_REGISTER").unwrap();
        let lookup = s.find("} else if cmd == REGISTRY_CMD_LOOKUP").unwrap();
        assert_eq!(
            s[reg..lookup].matches("registry_srv_send_raw").count(),
            0,
            "REGISTER arm grew a reply"
        );
        // Refusal ordering: inside REGISTER the refuse `else` revokes
        // before the loop continues — the sweep sits inside the
        // `extra_caps_count >= 1 && count < CAPACITY` false branch.
        let arm = &s[reg..lookup];
        assert!(
            arm.contains("if extra_caps_count >= 1 && count < REGISTRY_SERVICE_CAPACITY"),
            "REGISTER accept gate drifted"
        );
        let accept_at = arm
            .find("count += 1;")
            .expect("REGISTER store path missing");
        let surplus_at = arm
            .find("registry_srv_revoke_deposits(out_ptr, 1)")
            .expect("accept-path surplus revoke missing");
        let refuse_at = arm
            .find("registry_srv_revoke_deposits(out_ptr, 0)")
            .expect("refusal-path revoke missing");
        assert!(
            accept_at < surplus_at && surplus_at < refuse_at,
            "REGISTER arm shape drifted — revoke ordering violated"
        );
        // LOOKUP's sweep trails both reply sends.
        let lookup_at = s.find("} else if cmd == REGISTRY_CMD_LOOKUP").unwrap();
        let default_at = s
            .find("} else {\n            // F-DOOR-3: default arm")
            .unwrap();
        let lk = &s[lookup_at..default_at];
        let send_at = lk
            .rfind("registry_srv_send_raw(reply_ep")
            .expect("LOOKUP reply send missing");
        let sweep_at = lk
            .find("registry_srv_revoke_deposits(out_ptr, 0)")
            .expect("LOOKUP deposit sweep missing");
        assert!(
            send_at < sweep_at,
            "LOOKUP sweeps before its reply send — deposit revoked too early"
        );
    }

    /// Deferred item pinned honest: registry_srv still holds no probe
    /// TCB and records no owner tid — the sweep must not appear here
    /// without a Wave-C caps/wire change (DOOR1-CORRECTIVE.md §deferred).
    #[test]
    fn deferred_sweep_absent() {
        let s = read_anchor(SRV);
        assert_eq!(
            s.matches("tcb_bind_thread").count(),
            0,
            "registry_srv gained a liveness probe without the deferred wire/cap work"
        );
        assert_eq!(
            s.matches("REGISTRY_PROBE_TCB_SLOT").count(),
            0,
            "registry_srv gained the probe slot without a loader mint"
        );
    }

    /// Report exists and names both closures, the wire invariant, and
    /// the Wave-C deferral.
    #[test]
    fn report_sections() {
        let p = anchor_path(REPORT);
        assert!(p.exists(), "docs/corr/DOOR1-CORRECTIVE.md missing");
        let r = read_anchor(REPORT);
        for needle in [
            "F-DOOR-2",
            "F-DOOR-3",
            "CLOSED",
            "send-only",
            "Wave C",
            "check-abi-freeze",
        ] {
            assert!(r.contains(needle), "DOOR1-CORRECTIVE.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod declared once at lib.rs END,
    /// successor_admits MODS/ROWS members present, ledger row at END,
    /// sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_door1_corr;").count(),
            1,
            "r_door1_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door1_corr;" || crate::successor_admits(last_mod.trim()),
            "r_door1_corr must be the lib.rs END decl"
        );
        for needle in ["\"r_door1_corr\"", "\"| door1-corr |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        assert!(successor_admits("pub mod r_door1_corr"), "MODS missing");
        assert!(successor_admits("| door1-corr |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door1-corr |") || crate::successor_admits(last),
            "door1-corr must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door1-corr)` marker census — every hand edit outside
    /// this pin file is marked: r_audit_door1.rs ×3 (latent-mechanism
    /// doc block + `cnode_revok` cell + line-census cell), lib.rs ×3
    /// (MODS insert, ROWS insert, END-decl block).
    #[test]
    fn reaim_census() {
        let audit = read_anchor(AUDIT_PIN);
        assert_eq!(
            audit.matches("Re-aim (door1-corr)").count(),
            3,
            "r_audit_door1 re-aim marker census drifted"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door1-corr)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
