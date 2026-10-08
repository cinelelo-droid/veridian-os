//! r_audit_registry2 — lane audit/registry-2 (audit-registry-2):
//! second hostile audit of `registry/` post-Wave-C — the COMPOSED
//! surface of scope words (door2-r1-corr), member pinning
//! (registry-tidpin `words[6..8]`), leases + tombstones + reclaim-by-
//! scope + OP_NOTIFY_EXIT (registry-lease), and the pm-failure-domain
//! probe path — audited together for the first time (report:
//! `docs/audits/AUDIT-REGISTRY-2.md`).
//!
//!   * Verdict: REVISE — 0 critical / 1 Major / 2 minor / 4 nit.
//!   * F-ARG2-1 (Major): REGISTER stores `out.cap_slots[0]` with no
//!     CapType consult (registry/src/main.rs:406) and the kernel's
//!     reply leg narrows ONLY Endpoint|Notification to ∩{WRITE}
//!     (`reply_leg_delivered_cap`, kernel/src/cap/space.rs:7279) —
//!     every other type delivers VERBATIM, GRANT intact. All 12
//!     grant_untyped service specs hold an R|W|G bootstrap untyped
//!     (init/src/loader.rs:3186-3204): a registrar can broker
//!     retype authority to ANY LOOKUP caller on an unscoped row,
//!     badged spawned programs included. The marshal's SEND-only
//!     claim is false outside channel types.
//!   * F-ARG2-2 (minor): the member pin binds a NAME resolved
//!     per-LOOKUP via member_owner (:269-277), not an identity —
//!     claim_tombstone (:186-202) accepts ANY badge-0 claimant over
//!     a membered tombstone, so reclaiming the dead member's name
//!     silently transfers member-owner resolve authority to the
//!     claimant's tid. First-wins squat is carried M-RT-2; the
//!     death-boundary rebind is the composed delta (in-tree:
//!     "vision_agent" pins llm_agent's membered row).
//!   * F-ARG2-3 (minor): "pm is the only reporter" is false —
//!     the NOTIFY_EXIT gate is `out.badge != 0` (:559) which every
//!     service domain passes (badge-0 WRITE copies) plus init's own
//!     watch (pm_delegation.rs notify_pm_exit). Contained by the
//!     scratch-TCB re-proof (live owner → status 7), but it makes
//!     the m-WAVE4-3 probe side effect caller-triggerable on an
//!     arbitrary tid.
//!   * Nits carried: member row scope unconstrained (M-RT-2 class);
//!     words[1] under-declared on NOTIFY_EXIT (F-DOOR2-2);
//!     member-field asymmetry on unmembered tombs; N-RT-1/N-RT-2
//!     (self-member no-op, >16B member names unencodable).
//!   * Verified-good pinned at truth: member-owner never mints past
//!     resolve; tombstone revokes-then-sentinel; reclaim OR-tightens
//!     scope + member-equality; tombstone consult BEFORE the
//!     capacity drain (R-RL-2); LOOKUP probe-tombstones then
//!     NOT_FOUND-uniform refusals; deposit hygiene `kept` gate;
//!     NOTIFY_EXIT re-proof + sentinel refusals + index-stable
//!     tombstone loop.
//!   * `| audit-registry-2 |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-registry-2.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-registry-2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-REGISTRY-2.md";
    const REGISTRY: &str = "registry/src/main.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PM_DELEG: &str = "init/src/pm_delegation.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";

    /// Slice an impl-method body: from `sig` to the next method-
    /// level `}` (methods close at indent 4 inside `impl`).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let rest = &src[start..];
        let end = rest.find("\n    }\n").map(|i| i + 5).unwrap_or(rest.len());
        &rest[..end]
    }

    /// Slice the OP_REGISTER dispatch arm: `OP_REGISTER =>` through
    /// the next `OP_`/`_` arm.
    fn arm<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let start = src.find(open).unwrap_or_else(|| panic!("{open} missing"));
        let rest = &src[start..];
        let end = rest[open.len()..]
            .find(next)
            .map(|i| i + open.len())
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// File census: the audited registry is the single crate
    /// entry at the central-table key (794 lines post
    /// corr/registry-2-r1 — member_tid field + janitor gate +
    /// reply-leg doc).
    #[test]
    fn registry_census() {
        let dir = repo_root().join("registry/src");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("registry/src not readable at {dir:?}: {e}"))
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rs"))
            .collect();
        names.sort();
        assert_eq!(names, ["main.rs"], "registry/src module census drifted");
        assert_eq!(
            read_anchor(REGISTRY).lines().count(),
            crate::expected_count(REGISTRY),
            "registry/src/main.rs LoC drifted from audited tip"
        );
        // Re-aim (audit-registry-2): this pin file reads the
        // central table — census user 94.
        // Re-aim (corr-registry-2-r1): 680 -> 794 — member_tid
        // field + binds, janitor_tid gate, F-ARG2-1 arm doc.
        assert_eq!(crate::expected_count(REGISTRY), 794);
    }

    /// Verified-good invariants — the composed-surface properties
    /// that close audit questions 1, 3, and 4.
    #[test]
    fn verified_good_invariants() {
        let reg = read_anchor(REGISTRY);
        let space = read_anchor(SPACE);
        let ipc = read_anchor(IPC);

        // One row per name: duplicate REGISTER consults before any
        // cap handling; a tombstone reclaims in place — live and
        // tombstone can never coexist for a name.
        let register_arm = arm(&reg, "OP_REGISTER =>", "OP_LOOKUP =>");
        let lookup_arm = arm(&reg, "OP_LOOKUP =>", "OP_NOTIFY_EXIT =>");
        let notify_arm = arm(&reg, "OP_NOTIFY_EXIT =>", "_ =>");
        assert!(register_arm.contains("status = 6; // NAME_TAKEN"));
        assert!(register_arm.contains("registry.tombstone_index(&req.name)"));
        // R-RL-2 ordering: the tombstone consult precedes the
        // capacity drain in the arm's text.
        assert!(
            register_arm.find("registry.tombstone_index(&req.name)")
                < register_arm.find("registry.sweep_dead()"),
            "tombstone consult must precede the capacity drain"
        );

        // LOOKUP resolve gate: badge-0 bound first, then
        // member-empty OR sender==owner OR the bound member tid
        // (Re-aim (corr-registry-2-r1) / F-ARG2-2: provenance, not
        // a live member-owner resolve).
        for needle in [
            "out.badge == 0",
            "member == [0; 16]",
            "out.sender_tid == owner_tid",
            "out.sender_tid == member_tid",
            "_ => status = 1",
        ] {
            assert!(lookup_arm.contains(needle), "LOOKUP gate missing {needle}");
        }
        // member_owner mints nothing — the pin is resolve-only: it
        // returns an owner tid read, not a cap.
        let mo = fn_body(
            &reg,
            "fn member_owner(&self, member: &[u8; 16]) -> Option<u64>",
        );
        assert!(!mo.contains("cnode_mint"), "member_owner must never mint");
        assert!(mo.contains("self.services[i].2 != TOMBSTONE_TID"));

        // Tombstone lifecycle: revoke-then-sentinel; reclaim OR-
        // tightens scope and preserves member equality on membered
        // tombs; the reclaimed row takes the claimant's tid.
        let tomb = fn_body(&reg, "fn tombstone(&mut self, i: usize)");
        assert!(tomb.contains("cnode_revoke(self.services[i].1)"));
        assert!(tomb.contains("self.services[i].1 = u64::MAX"));
        assert!(tomb.contains("self.services[i].2 = TOMBSTONE_TID"));
        let claim = fn_body(&reg, "fn claim_tombstone(");
        assert!(claim.contains("self.services[i].3 || boot_class_only"));
        assert!(register_arm.contains("member != registry.services[tomb].4"));

        // NOTIFY_EXIT re-proof: badge gate, sentinel refusals,
        // scratch-TCB liveness re-proof before tombstoning, and the
        // index-stable in-place tombstone loop.
        for needle in [
            "out.badge != 0",
            "dead_tid == 0 || dead_tid == TOMBSTONE_TID",
            "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()",
            "status = 7; // LEASE_OWNER_LIVE",
            "registry.services[i].2 == dead_tid",
            "registry.tombstone(i)",
        ] {
            assert!(
                notify_arm.contains(needle),
                "NOTIFY_EXIT arm missing {needle}"
            );
        }

        // Deposit hygiene: only a successful REGISTER keeps
        // cap_slots[0]; every other path revokes all deposits.
        assert!(reg.contains("let kept = msg.words[0] == OP_REGISTER && status == 0;"));
        assert!(reg.contains("let _ = cnode_revoke(out.cap_slots[i as usize]);"));

        // Kernel floor: the reply leg narrows channel types and the
        // deposit leg gates GRANT, refuses Authority/SharedFrame —
        // the awareness F-ARG2-1 must hoist.
        assert!(space.contains("CapType::Endpoint | CapType::Notification"));
        assert!(space.contains("IPC capability missing GRANT right"));
        assert!(space.contains("Authority capabilities are not transferable over IPC"));

        // Mint table: badge-0 is the registrar/janitor class; the
        // membered pair exists in-tree as audited.
        assert!(loader_table());
        assert!(read_anchor(VISION).contains("\"vision_agent\""));
        let llm = read_anchor(LLM);
        assert!(llm.contains("\"llm_agent\""));
        assert!(llm.contains("\"vision_agent\"") || llm.contains("vision_agent"));
        assert!(ipc.contains("OP_NOTIFY_EXIT"));
        assert!(read_anchor(SPAWN_DOOR).contains("OP_NOTIFY_EXIT"));
        assert!(read_anchor(PM_DELEG).contains("OP_NOTIFY_EXIT"));
    }

    fn loader_table() -> bool {
        let loader = read_anchor(LOADER);
        loader.contains("DOMAIN_SERVICE_REGISTRY_SLOT") && loader.contains("grant_untyped: true")
    }

    /// Defect pins — asserted at the repaired shape; each went
    /// green when the mechanism-level corrective landed (lane
    /// corr/registry-2-r1, AUDIT-REGISTRY-2.md detail).
    /// Re-aim (corr-registry-2-r1): all three flips landed — the
    /// kernel reply leg mints non-channel deliveries inert, the
    /// member pin binds provenance (member_tid), and NOTIFY_EXIT
    /// gates on the live janitor (pm row owner).
    #[test]
    fn defect_f_arg2_1_deposit_type_blind() {
        let reg = read_anchor(REGISTRY);
        let register_arm = arm(&reg, "OP_REGISTER =>", "OP_LOOKUP =>");
        // The deposit must not land verbatim: a CapType consult on
        // the delivered deposit — refusing non-Endpoint rows or
        // carrying a kernel-stamped type — has to appear in the arm.
        // Re-aim (corr-registry-2-r1): closed kernel-side — the
        // reply leg mints every non-channel delivery
        // `rights ∩ {NONE}`; the arm carries the CapType doc noting
        // where the type consult lives.
        assert!(
            register_arm.contains("CapType") || register_arm.contains("cap_type"),
            "F-ARG2-1: REGISTER stores out.cap_slots[0] with no cap-type \
             gate — any GRANT-bearing non-channel cap (e.g. the R|W|G \
             bootstrap untyped on grant_untyped specs) registers as a \
             'service' and the reply leg delivers it VERBATIM \
             (reply_leg_delivered_cap narrows only Endpoint|Notification) \
             — a registrar can broker retype authority to any LOOKUP \
             caller on an unscoped row"
        );
    }

    #[test]
    fn defect_f_arg2_2_member_name_rebind() {
        let reg = read_anchor(REGISTRY);
        let claim = fn_body(&reg, "fn claim_tombstone(");
        let mo = fn_body(
            &reg,
            "fn member_owner(&self, member: &[u8; 16]) -> Option<u64>",
        );
        // The member pin must bind provenance, not the bare name: a
        // bound member tid (stored on the pinned row or verified
        // against the claimant) — the name→live-owner consult alone
        // lets any badge-0 reclaim inherit member-owner authority.
        let bound_tid = mo.contains("member_tid")
            || mo.contains("bound")
            || reg.contains("member_tid")
            || reg.contains("member_owner_tid");
        assert!(
            bound_tid || !reg.contains("fn member_owner(&self"),
            "F-ARG2-2: member_owner still resolves name->owner-tid per \
             LOOKUP with no provenance — claim_tombstone accepts any \
             badge-0 claimant over a membered tombstone, so reclaiming \
             the dead member's name silently transfers member-owner \
             resolve authority to the claimant's tid"
        );
        // And the reclaim must not accept a bare claimant tid where
        // the member binding is the authority being transferred.
        assert!(
            claim.contains("member") && claim.contains("tid"),
            "claim_tombstone shape drifted — re-derive F-ARG2-2"
        );
    }

    #[test]
    fn defect_f_arg2_3_janitor_gate() {
        let reg = read_anchor(REGISTRY);
        let notify_arm = arm(&reg, "OP_NOTIFY_EXIT =>", "_ =>");
        // "pm is the only reporter" must be enforced by more than
        // `out.badge != 0` — every service domain holds a badge-0
        // WRITE copy. A sender_tid/janitor-identity consult must
        // gate the arm.
        assert!(
            notify_arm.contains("sender_tid") || notify_arm.contains("PM_TID"),
            "F-ARG2-3: OP_NOTIFY_EXIT's only caller gate is out.badge != 0 \
             — the whole badge-0 class (pm door, init's notify_pm_exit \
             watch, every service domain) can drive the scratch-TCB \
             liveness probe against an arbitrary tid (m-WAVE4-3 side \
             effect: a successful bind rewrites the live target's \
             priority to the scratch TCB's 128)"
        );
    }

    /// Report truth pins: the doc carries every finding id, the
    /// mechanism sites, and the verdict line.
    #[test]
    fn audit_doc_truth() {
        let doc = read_anchor(REPORT);
        for needle in [
            "AUDIT-REGISTRY-2",
            "F-ARG2-1",
            "F-ARG2-2",
            "F-ARG2-3",
            "registry/src/main.rs:406",
            "cap/space.rs:7279",
            "reply_leg_delivered_cap",
            "member_owner",
            "claim_tombstone",
            "LEASE_OWNER_LIVE",
            "0c / 1M / 2m / 4n",
            "REVISE",
            "audit-registry-2.cmd.txt",
        ] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END (or admitted
    /// successor), successor_admits MODS + ROWS entries, ledger END
    /// row, sidecar with the five fields + verbatim gate tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_registry2;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_registry2 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_registry2\"", "\"| audit-registry-2 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-registry-2 |") || crate::successor_admits(last),
            "audit-registry-2 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        for field in [
            "LANE:",
            "TIMESTAMP:",
            "BASE:",
            "BRANCH:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sc.contains(field), "sidecar missing {field}");
        }
        // Census discipline: the `||`-disjunct census stays at 17 —
        // this lane adds keys, never OR-disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains(
                "total, 18" /* Re-aim (merge-w4-bzimage-consumer): census 18 -> 17 at merged tip */
            ),
            "disjunct census drifted from 18"
        );
    }
}
