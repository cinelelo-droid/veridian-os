//! Lane `corr/door-2` (r_door2_corr): the corrective for
//! `docs/audits/AUDIT-DOOR-1.md`'s two remaining door latents —
//! F-DOOR-4 (tmpfs fd-generation alias at the saturating horizon) and
//! F-DOOR-5 (llm_agent one-shot handshake, no sender discipline).
//! Production files in scope: `tmpfs/src/main.rs`,
//! `llm_agent/src/main.rs`. Report `docs/corr/DOOR2-CORRECTIVE.md`;
//! commit `door2-corr: ×N`.
//!
//! F-DOOR-4: the CREATE free-slot scan now refuses dead slots parked
//!      at `u32::MAX` (tombstone) — the generation bump still
//!      saturates, but it only runs on a slot proven below the
//!      ceiling, so two live fds can never alias the same
//!      (slot, generation) pair. A slot that spent its horizon answers
//!      the typed `D3_VFS_ERR_TOO_MANY_FILES` the ordinary slot bound
//!      already carries (the D3 alphabet is freeze-gated — no new wire
//!      code).
//! F-DOOR-5: `wait_for_vision_agent` no longer consumes the first
//!      message from any endpoint holder. The accepted sender is
//!      bounded by the vision contract's exact delivered shape —
//!      kernel-written nonzero `sender_tid` != self, `label == 0`,
//!      `badge == 0` (the registry's SEND-only mint), `length == 1`
//!      with `words[0] == OP_PROCESS` and a zeroed word tail, exactly
//!      one deposited cap that must map as a frame. Refusals are
//!      swept (every deposited cap revoked, window clamped to
//!      `MAX_EXTRA_CAPS`), counted, and re-armed under
//!      `VISION_RECV_BUDGET`; the accepted deposit is revoked after
//!      use — no cap outlives the handshake.
//! Residual (documented in DOOR2-CORRECTIVE.md): vision_agent has no
//!      stable identity reachable from an agent domain — the registry
//!      returns caps not tids, `BOOT_DOMAIN_TIDS` is init-internal,
//!      and llm_agent's CSpace holds no probe TCB — so sender identity
//!      is bounded by shape, not matched to a name. Wire unchanged:
//!      vision_agent's handshake bytes are identical.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const TMPFS: &str = "tmpfs/src/main.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_door1.rs";
    const LLM_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_llm_audit1.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door2-corr.cmd.txt";
    const REPORT: &str = "docs/corr/DOOR2-CORRECTIVE.md";

    /// F-DOOR-4 mechanism: the CREATE free-slot scan's predicate is
    /// `!e.used && e.generation != u32::MAX` — a saturated dead slot is
    /// a tombstone the scan skips, so `saturating_add` only ever runs
    /// below the ceiling. The arithmetic itself is unchanged (still 2
    /// saturating sites) and the D3 alphabet census is unchanged
    /// (no freeze-gated constant added).
    #[test]
    fn f_door4_tombstone_gate() {
        let s = read_anchor(TMPFS);
        assert!(
            s.contains("!e.used && e.generation != u32::MAX"),
            "CREATE free-slot scan lost its tombstone predicate"
        );
        assert_eq!(
            s.matches("saturating_add").count(),
            2,
            "generation arithmetic changed — re-audit the horizon"
        );
        assert_eq!(
            s.matches("D3_VFS_ERR_").count(),
            40, /* Re-aim (tmpfs-exec): +5 — ATTR arm err uses + PERMISSION import */
            "tmpfs error alphabet census drifted"
        );
        // Ordering: the tombstone predicate must precede the bump it
        // gates — find both inside the CREATE arm.
        let gate_at = s
            .find("e.generation != u32::MAX")
            .expect("tombstone predicate missing");
        let bump_at = s
            .find("files[f].generation.saturating_add(1)")
            .expect("CREATE generation bump missing");
        assert!(
            gate_at < bump_at,
            "tombstone gate must precede the saturating bump"
        );
    }

    /// F-DOOR-4 behavior model: simulate the slot lifecycle — create,
    /// free, recreate — driving a slot to the `u32::MAX` ceiling.
    /// Assert the tombstoned slot is never re-admitted (its occupant's
    /// generation is pinned forever, so a stale fd can never alias a
    /// later tenant) and the refusal is the typed too-many-files.
    #[test]
    fn f_door4_horizon_model() {
        struct Slot {
            used: bool,
            generation: u32,
        }
        const TOO_MANY_FILES: &str = "too-many-files";
        let create = |files: &mut [Slot]| -> Result<usize, &'static str> {
            match files
                .iter()
                .position(|e| !e.used && e.generation != u32::MAX)
            {
                Some(f) => {
                    files[f].used = true;
                    files[f].generation = files[f].generation.saturating_add(1);
                    Ok(f)
                }
                None => Err(TOO_MANY_FILES),
            }
        };
        // One live slot; bump it to the ceiling via free+create cycles.
        let mut files = [Slot {
            used: false,
            generation: 0,
        }];
        let f0 = create(&mut files).unwrap();
        files[f0].generation = u32::MAX; // drive to horizon
        files[f0].used = false; // fd dies at the ceiling
                                // The slot is now a tombstone: create must refuse, never alias.
        assert_eq!(
            create(&mut files),
            Err(TOO_MANY_FILES),
            "tombstoned slot re-admitted — fd generations alias"
        );
        assert!(!files[f0].used, "tombstone slot resurrected");
        // A non-saturated dead slot still recreates, generation bumped.
        let mut files = [
            Slot {
                used: false,
                generation: 41,
            },
            Slot {
                used: false,
                generation: u32::MAX,
            },
        ];
        let f = create(&mut files).unwrap();
        assert_eq!(f, 0, "scan skipped a usable slot for the tombstone");
        assert_eq!(files[f].generation, 42, "generation bump drifted");
        assert!(!files[1].used, "tombstone slot resurrected");
    }

    /// F-DOOR-5 accepted-sender shape: every conjunct of the vision
    /// contract's delivered form is checked before the deposit is
    /// mapped — unforgeable kernel `sender_tid` (nonzero, != self),
    /// label/badge zero, one-word `OP_PROCESS` body with a zeroed
    /// tail, exactly one cap.
    #[test]
    fn f_door5_sender_shape_exact() {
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
        ] {
            assert!(
                s.contains(needle),
                "sender-shape conjunct missing: {needle}"
            );
        }
        assert_eq!(
            s.matches("VISION_RECV_BUDGET").count(),
            4,
            "refusal budget decl/use census drifted" // Re-aim (door2-r1-corr): +1 — the nondelivery bound shares the budget
        );
        // The deposit is type-checked by the kernel map — a non-frame
        // cap rejoins the refusal path, never the read path.
        let gate = s
            .find("vspace_map_frame(frame_cptr, SHARED_VADDR, FRAME_MAP_WRITE) != u64::MAX")
            .expect("typed frame check missing");
        let accept = s.find("let shared_mem").expect("read-out path missing");
        assert!(gate < accept, "frame map must gate the read-out");
    }

    /// F-DOOR-5 deposit discipline: refused messages sweep the whole
    /// delivered window (clamped to `MAX_EXTRA_CAPS`), strikes bound
    /// the re-arm loop, and the accepted deposit is revoked after the
    /// frame is consumed — no cap outlives the handshake.
    #[test]
    fn f_door5_deposit_discipline() {
        let s = read_anchor(LLM);
        assert_eq!(
            s.matches("cnode_revoke").count(),
            3,
            "revoke census drifted (import + refusal sweep + accept release)"
        );
        assert!(
            s.contains("extra_caps_count.min(MAX_EXTRA_CAPS as u64)"),
            "refusal sweep lost its window clamp"
        );
        // Refusal leg: sweep, then strike, then re-arm — ordering
        // inside `if !mapped`.
        let refuse_at = s.find("if !mapped").expect("refusal leg missing");
        let strike_at = s.find("strikes += 1").expect("strike counter missing");
        assert!(refuse_at < strike_at, "sweep must precede the strike");
        let budget_at = s
            .find("strikes >= VISION_RECV_BUDGET")
            .expect("budget bound missing");
        assert!(
            strike_at < budget_at,
            "strike must precede the budget check"
        );
        // Accept leg: the consume reads before the release.
        let read_at = s
            .find("from_raw_parts(SHARED_VADDR as *const u8, 32)")
            .unwrap();
        let release_at = s.rfind("cnode_revoke(recv_out.cap_slots[0])").unwrap();
        assert!(
            read_at < release_at,
            "deposit released before the frame was consumed"
        );
    }

    /// Wire invariant: vision_agent's handshake bytes are unchanged —
    /// one `OP_PROCESS` word, one frame deposit, no reply expectation
    /// added on the llm side.
    #[test]
    fn wire_unchanged() {
        let v = read_anchor(VISION);
        assert!(
            v.contains("msg.words[0] = OP_PROCESS;"),
            "vision_agent handshake opcode drifted"
        );
        assert!(
            v.contains("msg.info.extra_caps = 1;"),
            "vision_agent deposit count drifted"
        );
        assert_eq!(v.lines().count(), 150, "vision_agent source drifted"); // Re-aim (userland-rt-r1): -18 — self-REGISTER migrated to the shared scoped helper // Re-aim (registry-tidpin): +41 — the member-binding self-REGISTER
        let s = read_anchor(LLM);
        assert_eq!(
            s.matches("SYS_REPLY").count(),
            0,
            "llm_agent gained a reply-bound channel — wire contract changed"
        );
        assert_eq!(
            s.matches("ipc_receive").count(),
            2,
            "llm recv surface changed"
        );
    }

    /// Residual pinned honest: no stable-identity probe exists — llm
    /// gained neither a `tcb_bind_thread` call nor a boot-tid table
    /// lookup; identity stays bounded by sender shape.
    #[test]
    fn deferred_identity_absent() {
        let s = read_anchor(LLM);
        assert_eq!(
            s.matches("tcb_bind_thread").count(),
            0,
            "llm_agent gained a probe TCB without the loader mint"
        );
        assert_eq!(
            s.matches("BOOT_DOMAIN_TIDS").count(),
            0,
            "llm_agent reached for init-internal identity"
        );
    }

    /// Report exists and names both closures, the wire invariant, and
    /// the identity residual.
    #[test]
    fn report_sections() {
        let p = anchor_path(REPORT);
        assert!(p.exists(), "docs/corr/DOOR2-CORRECTIVE.md missing");
        let r = read_anchor(REPORT);
        for needle in [
            "F-DOOR-4",
            "F-DOOR-5",
            "CLOSED",
            "tombstone",
            "sender",
            "check-abi-freeze",
            "stable identity",
        ] {
            assert!(r.contains(needle), "DOOR2-CORRECTIVE.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod declared once at lib.rs END,
    /// successor_admits MODS/ROWS members present, ledger row at END,
    /// sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_door2_corr;").count(),
            1,
            "r_door2_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door2_corr;" || crate::successor_admits(last_mod.trim()),
            "r_door2_corr must be the lib.rs END decl"
        );
        for needle in ["\"r_door2_corr\"", "\"| door2-corr |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        assert!(successor_admits("pub mod r_door2_corr"), "MODS missing");
        assert!(successor_admits("| door2-corr |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door2-corr |") || crate::successor_admits(last),
            "door2-corr must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (door2-corr)` marker census — every hand edit outside
    /// this pin file is marked: r_audit_door1.rs ×3 (latent-mechanism
    /// doc block + tmpfs line-census cell + llm line-census cell),
    /// r_llm_audit1.rs ×2 (llm census cell + cluster total),
    /// r_lo_audit1.rs / r_urt_audit1.rs ×1 each (tmpfs LoC cell),
    /// lib.rs ×3 (MODS insert, ROWS insert, END-decl block).
    #[test]
    fn reaim_census() {
        let audit = read_anchor(AUDIT_PIN);
        assert_eq!(
            audit.matches("Re-aim (door2-corr)").count(),
            3,
            "r_audit_door1 re-aim marker census drifted"
        );
        let llm_audit = read_anchor(LLM_AUDIT_PIN);
        assert_eq!(
            llm_audit.matches("Re-aim (door2-corr)").count(),
            2,
            "r_llm_audit1 re-aim marker census drifted"
        );
        for (f, want) in [
            ("kernel/tests/r01a-host/src/r_lo_audit1.rs", 1usize),
            ("kernel/tests/r01a-host/src/r_urt_audit1.rs", 1),
        ] {
            assert_eq!(
                read_anchor(f).matches("Re-aim (door2-corr)").count(),
                want,
                "{f} re-aim marker census drifted"
            );
        }
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (door2-corr)").count(),
            3,
            "lib.rs re-aim marker census drifted"
        );
    }
}
