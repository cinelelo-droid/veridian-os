//! r_rev_registry_tidpin — hostile review pins for
//! corr/registry-tidpin (name-keyed resolve members on scoped
//! registry rows).
//!
//! Verdict filed at docs/audits/REV-REGISTRY-TIDPIN.md:
//! **REVISE — 0c/0M/2m/4n**. The mechanism verifies clean — the
//! badge-0 gate runs before the member arm so a member can never
//! widen, every malformed member shape refuses BAD_REQUEST, the
//! tombstone member rule is a true preserve-or-tighten, tid
//! monotonicity holds (`NEXT_TID.fetch_add`), and the census claims
//! stand. The minors are doc-truth defects in the lane's own report:
//! its consumer audit misses the generic `[[tool:lookup]]` resolve
//! path (M-RT-1), and its "strictly worse for an attacker" framing
//! inverts the real residual — the member name's first-wins claim IS
//! the remaining attack surface (M-RT-2). Defect pins bind CURRENT
//! truth (the review lane is read-only on production files): they
//! pin what is, not what should be.
//!
//! Verified-closed pins: gate ordering, decode fail-closed matrix,
//! tombstone member rule, member_owner tombstone-skip/no-mint shape,
//! tid monotonicity, wire compat (zero-fill + length-gated decode),
//! scoped-row census (one member-less row), reader census.
//!
//! Findings: M-RT-1 (toolcall exec_lookup resolve path missed by the
//! doc's "only in-tree resolve" audit), M-RT-2 (member-name claim is
//! the trust root, not a degraded path), N-RT-1 (self-member
//! accepted as a redundant no-op), N-RT-2 (>16-byte member names
//! unencodable), N-RT-3 (pin binds tids, not domains), N-RT-4
//! (member consult unprobbed — sound iff tids never recycle).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const TYPES: &str = "libveridian/src/types.rs";
    const SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-tidpin-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT: &str = "docs/audits/REV-REGISTRY-TIDPIN.md";
    const LANE_DOC: &str = "docs/tracku/REGISTRY-TIDPIN.md";

    /// The LOOKUP gate is the verified shape: badge-0 inside the
    /// scoped conjunct, member arm nested strictly beneath it (a
    /// member can never widen past the class bound), NOT_FOUND
    /// catch-all identical to a missing row (no oracle). The member
    /// consult itself is a name→owner-tid read: it skips tombstoned
    /// member rows, mints nothing (so the member row's own pin is
    /// irrelevant to the consult), and answers the row's kernel-
    /// written owner field — the only read that can admit a caller.
    #[test]
    fn pin_gate_shape_verified_closed() {
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains(
                "if !boot_class_only\n                                || (out.badge == 0\n                                    && (member == [0; 16]\n                                        || out.sender_tid == owner_tid\n                                        || out.sender_tid == member_tid))"
            ),
            "LOOKUP pin gate shape changed — the member arm must stay inside the badge-0 conjunct"
        ); // Re-aim (corr-registry-2-r1): F-ARG2-2 bound-tid compare — marker outside the disjunct census's body window
        assert!(
            reg.contains("_ => status = 1, // NOT_FOUND (missing or out of caller class)"),
            "pin refusal must answer NOT_FOUND identically to a missing row"
        );
        // member_owner: tombstone-skipping name→owner consult; no
        // cap mint anywhere in the consult path.
        assert!(
            reg.contains(
                "self.services[i].2 != TOMBSTONE_TID && self.services[i].0.to_str() == target"
            ),
            "member_owner must skip tombstoned member rows"
        );
        let mo = reg
            .find("fn member_owner(&self, member: &[u8; 16]) -> Option<u64>")
            .expect("member_owner gone");
        let body = &reg[mo..mo + 700];
        assert!(
            body.contains(".map(|i| self.services[i].2)"),
            "member_owner must return the row's owner tid"
        );
        assert!(!body.contains("reply_cap"), "member_owner must never mint");
        // Both compared tids are kernel-written on delivery.
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("let sender_tid = current_entry.tcb.tid;")
                && sc.contains("rx_frame.rsi = sender_tid;"),
            "sender_tid must stay kernel-written on the receiver frame"
        );
    }

    /// The member decode refuses every malformed shape with
    /// BAD_REQUEST and is strictly length-gated (`>= 8`), so a
    /// member-less length-6 claim carries garbage words[6] inertly
    /// while a length-7 half-declaration refuses.
    #[test]
    fn member_decode_fail_closed_every_shape() {
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("let member: [u8; 16] = if msg.info.length >= 8 {"),
            "member decode must be length-gated at >= 8"
        );
        for needle in [
            "BAD_REQUEST — malformed member name",
            "BAD_REQUEST — member on an unscoped row",
            "BAD_REQUEST — half-declared member",
        ] {
            assert!(reg.contains(needle), "missing refusal arm: {needle}");
        }
        // The malformed test is the full three-way: leading NUL,
        // interior NUL (nonzero tail), non-UTF-8 prefix.
        assert!(
            reg.contains(
                "if len == 0\n                                || !member[len..].iter().all(|&b| b == 0)\n                                || core::str::from_utf8(&member[..len]).is_err()"
            ),
            "malformed-member test lost a shape"
        );
        // Refusals precede any table write: the tombstone consult sits
        // strictly after the status gate.
        let gate = reg.find("BAD_REQUEST — half-declared member").unwrap();
        let tomb = reg.find("registry.tombstone_index(&req.name)").unwrap();
        assert!(
            gate < tomb,
            "member refusals must precede the tombstone consult"
        );
        // N-RT-1 binds current truth: no self-member refusal exists.
        assert!(
            !reg.contains("member == req.name") && !reg.contains("member_words() == req.name"),
            "N-RT-1 closed — a self-member refusal now exists; update the audit"
        );
    }

    /// The tombstone member rule is a preserve-or-tighten: a
    /// membered tombstone reclaims only under the identical member
    /// (a differing member is unorderable → TOMBSTONE_SCOPE), while
    /// a member-less tombstone accepts a membered claim (narrowing,
    /// allowed). `tombstone()`/`claim_tombstone` carry the member
    /// field verbatim across the death boundary.
    #[test]
    fn tombstone_member_rule_preserves_pin() {
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains(
                "registry.services[tomb].4 != [0; 16]\n                                && member != registry.services[tomb].4"
            ),
            "membered tombstone must refuse a differing member (TOMBSTONE_SCOPE)"
        );
        // M-RT-2 binds current truth: the member check is skipped on
        // a member-less tombstone, so a scoped claim with ANY member
        // (or none) reclaims it — the first-wins claim of the member
        // name is the pin's residual trust root.
        assert!(
            reg.contains("self.services[i].3 || boot_class_only"),
            "claim_tombstone must keep the scope OR-fold"
        );
        assert!(
            reg.contains("member,\n            member_tid,\n        );"), // Re-aim (corr-registry-2-r1): +bound member tid write
            "claim_tombstone must write the claim's member verbatim"
        );
    }

    /// The pin's soundness under member death rests on tid
    /// monotonicity — `member_owner` spends no liveness probe and is
    /// correct iff a dead tid can never equal a live sender_tid.
    /// Pin the kernel's allocation shape.
    #[test]
    fn tid_monotonicity_is_the_dead_member_invariant() {
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("static NEXT_TID: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);"),
            "NEXT_TID must start at 1"
        );
        assert!(
            tcb.contains("let tid = NEXT_TID.fetch_add(1, core::sync::atomic::Ordering::Relaxed);"),
            "tids must be fetch_add-allocated — never recycled"
        );
        assert!(
            tcb.contains("pub const PLACEHOLDER_TID: u64 = 0;"),
            "tid 0 must remain reserved"
        );
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("TOMBSTONE_TID: u64 = u64::MAX"),
            "TOMBSTONE_TID must stay unreachable by fetch_add"
        );
    }

    /// Wire compat: the member field is additive words[6..8], every
    /// constructor zero-fills, the op alphabet is unchanged, and badged
    /// clients remain REGISTER_DENIED — the pin cannot be reached by
    /// the class it defends against.
    #[test]
    fn wire_compatibility_and_register_deny() {
        let ipc = read_anchor(IPC);
        for needle in [
            "pub const REGISTER_MEMBER_NAME_BYTES: usize = 16;",
            "pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;",
            "pub const OP_REGISTER: u64 = 1;",
            "pub const OP_LOOKUP: u64 = 2;",
            "pub const OP_PROCESS: u64 = 3;",
            "pub const OP_NOTIFY_EXIT: u64 = 4;",
        ] {
            assert!(ipc.contains(needle), "wire alphabet drifted: {needle}");
        }
        // N-RT-2 binds current truth: >16-byte member names are
        // unencodable (member_words → None).
        assert!(
            ipc.contains("if len > REGISTER_MEMBER_NAME_BYTES"),
            "member_words must refuse names over the 16-byte field"
        );
        let types = read_anchor(TYPES);
        assert!(
            types.contains("words: [0; 8],"),
            "MessageRegisters::empty() must zero-fill words — undeclared member stays inert"
        );
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("status = 5; // REGISTER_DENIED"),
            "badged clients must stay REGISTER_DENIED"
        );
    }

    /// Census claims verified: `REGISTER_SCOPE_BOOT_CLASS` is claimed
    /// at exactly two call sites — llm_agent membered (length 8) and
    /// vision_agent member-less (length 6, "the sole member-less
    /// scoped row"). Re-aim (userland-rt-r1): both sites emit through
    /// the shared `register_service_boot_class` helper now; every
    /// other in-tree REGISTER caller still declares length <= 5.
    #[test]
    fn scoped_row_census_verified() {
        // Re-aim (userland-rt-r1): both claims ride the shared
        // `register_service_boot_class` helper — llm membered,
        // vision member-less — the emitted words[5]/words[6..8]
        // shape is pinned inside userland_rt.
        let llm = read_anchor(LLM);
        assert!(llm.contains("userland_rt::register_service_boot_class("));
        assert!(
            llm.contains("Some(\"vision_agent\")"),
            "llm must keep the membered frame"
        );
        let vis = read_anchor(VISION);
        assert!(vis.contains("userland_rt::register_service_boot_class("));
        assert!(
            !vis.contains("Some(\""),
            "vision's claim must stay member-less (scope word only)"
        );
        // No other file may hold a scope claim — census every file
        // that issues OP_REGISTER besides the two claimants.
        for f in [
            "pm/src/main.rs",
            "pm/src/spawn_door.rs",
            "vfs_server/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/loader.rs",
            "shared/src/pm_pack.rs",
            "shared/src/slot_layout.rs",
            "shared/src/spawn_contract.rs",
            "crates/virtio-blk-driver/src/main.rs",
        ] {
            assert!(
                !read_anchor(f).contains("REGISTER_SCOPE_BOOT_CLASS"),
                "{f} claims a scoped row — member-less census broken"
            );
        }
    }

    /// M-RT-1 binds current truth: the doc's consumer audit misses
    /// `exec_lookup` — a generic badge-0 resolve path on an arbitrary
    /// name through DOMAIN_SERVICE_REGISTRY_SLOT, reachable from the
    /// boot shell's `[[tool:lookup <name>]]` arm.
    #[test]
    fn defect_m_rt_1_generic_probe_path_exists() {
        let tc = read_anchor(TOOLCALL);
        assert!(tc.contains("fn exec_lookup(name: &str, out: &mut [u8]) -> ExecOut {"));
        assert!(
            tc.contains("let slot = lookup_service(REG, name, 1);"),
            "exec_lookup must go through the domain-service registry slot"
        );
        assert!(
            tc.contains("tc::ToolCall::Lookup(name) => exec_lookup(name, out)"),
            "[[tool:lookup]] dispatch gone"
        );
    }

    /// Deliverables: the audit doc carries the REVISE verdict and the
    /// finding IDs; the ledger END row, sidecar fields, and lib.rs
    /// END decl stand.
    #[test]
    fn deliverables_present() {
        let audit = read_anchor(AUDIT);
        assert!(audit.contains("REVISE"), "audit must carry the verdict");
        for needle in ["M-RT-1", "M-RT-2", "N-RT-1", "N-RT-2", "N-RT-3", "N-RT-4"] {
            assert!(audit.contains(needle), "audit missing finding {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-tidpin-rev-1 |") || successor_admits(last),
            "registry-tidpin-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_registry_tidpin;").count(),
            1,
            "r_rev_registry_tidpin declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_registry_tidpin;"
                || successor_admits(last_mod.trim()),
            "r_rev_registry_tidpin is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_registry_tidpin"),
            "MODS missing r_rev_registry_tidpin"
        );
        assert!(
            successor_admits("| registry-tidpin-rev-1 |"),
            "ROWS missing | registry-tidpin-rev-1 |"
        );
    }
}
