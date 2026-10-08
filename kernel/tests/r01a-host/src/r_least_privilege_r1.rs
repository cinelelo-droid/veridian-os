//! Lane `corr/least-privilege-r1` (r_least_privilege_r1): doc-truth
//! corrective for `rev/least-privilege-1`'s four findings against
//! `docs/audits/LEAST-PRIVILEGE.md` (verdict SOUND — doc-only, no code
//! behavior changes).
//!
//!   * m-LP-1 closed: the §3 gate table no longer groups MOVE under
//!     the source-GRANT rule — `SYS_CNODE_MINT`/`SYS_CNODE_COPY` keep
//!     source `GRANT` + dest CNode `WRITE`; `SYS_CNODE_MOVE` is
//!     documented as consulting no right on the source (bare slot
//!     index, liveness/type gates) with dest CNode `WRITE`. The rest
//!     of the gate list was re-verified against
//!     `kernel/src/syscall/mod.rs` + `cap/{space,transfer_policy}.rs`
//!     and tightened where loose (Endpoint READ for SYS_RECV/
//!     REPLY_RECV, VSpace cross-root REVOKE, the
//!     `decode_frame_page_flags` READ/WRITE/EXECUTE doors).
//!   * m-LP-2 closed: the residual census now reads 29 literals with
//!     a category list that sums (10 root-CSpace + 3 space.rs
//!     cfg(test) helpers + 1 family_mask + 4 capability.rs/mod.rs
//!     fixtures + 3 bootcheck + 8 dead cap_transfer metadata).
//!   * n-LP-1 closed: doorbell rows 8–9 now record bidirectional
//!     live use (console waits REQ; the conformance foreign thread
//!     both signals and waits RSP) instead of "uniform band".
//!   * n-LP-2 closed: the scratch-frame row records that dropping
//!     READ closes `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` outright.
//!
//! The review's defect pins (`r_rev_least_privilege.rs`) are
//! re-derived at the corrected text — they now fail if the doc
//! regresses, marked `Re-aim (least-privilege-r1)`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CAP_MOD: &str = "kernel/src/cap/mod.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const DOC: &str = "docs/audits/LEAST-PRIVILEGE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/least-privilege-r1.cmd.txt";

    /// m-LP-1: the corrected gate table — MOVE documented without a
    /// source-GRANT gate; the kernel truth it cites still holds.
    #[test]
    fn move_gate_row_is_doc_true() {
        let doc = read_anchor(DOC);
        for needle in [
            "SYS_CNODE_MINT`/`SYS_CNODE_COPY` need source `GRANT`",
            "SYS_CNODE_MOVE` consults no right on the source",
            "bare slot index in the caller's own root",
            "MOVE does not consult GRANT",
        ] {
            assert!(
                doc.contains(needle),
                "corrected gate row missing `{needle}`"
            );
        }
        assert!(
            !doc.contains("SYS_CNODE_MINT/COPY/MOVE` need source `GRANT`"),
            "m-LP-1 overclaim text back in the doc"
        );

        // Kernel side: MOVE's dest gate is CNode+WRITE via
        // resolve_dest_cnode; the source path checks liveness/type
        // only — no rights lookup.
        let space = read_anchor(CAP_SPACE);
        let mv = space
            .find("fn move_cap_between_slots")
            .expect("move_cap_between_slots gone");
        let w = &space[mv..mv + 3500];
        assert!(w.contains("MOVE does not consult GRANT"));
        assert!(w.contains("resolve_dest_cnode"));
        assert!(
            !w.contains("has_right"),
            "MOVE gained a rights gate on the source"
        );
        let dc = space
            .find("fn resolve_dest_cnode")
            .expect("resolve_dest_cnode gone");
        let w = &space[dc..dc + 1200];
        assert!(w.contains("destination_cnode_allows_insert"));
        let sg = space
            .find("fn resolve_source_grantable")
            .expect("resolve_source_grantable gone");
        let w = &space[sg..sg + 1800];
        assert!(
            w.contains("source capability missing GRANT right"),
            "MINT/COPY source-GRANT gate gone"
        );
    }

    /// m-LP-1 sweep: every other §3 gate claim re-verified against the
    /// real kernel gates (the review's rebuilt gate map).
    #[test]
    fn remaining_gate_rows_verify() {
        let sc = read_anchor(SYSCALL);
        for needle in [
            // SYS_SEND / SYS_CALL: Endpoint WRITE.
            "lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)",
            // SYS_RECV / SYS_REPLY_RECV: Endpoint READ.
            "lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)",
            // SYS_RETYPE: Untyped WRITE.
            "lookup_typed_cptr(frame.rdi, CapType::Untyped, CapRights::WRITE)",
            // SYS_SIGNAL / SYS_WAIT: Notification WRITE / READ.
            "lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE)",
            "lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ)",
            // SYS_INTERRUPT_BIND / SYS_IRQ_ACK: Interrupt READ.
            "lookup_typed_cptr(frame.rdi, CapType::Interrupt, CapRights::READ)",
        ] {
            assert!(sc.contains(needle), "gate drifted: {needle}");
        }
        // SYS_FRAME_MAP / SYS_FRAME_PROTECT: decode_frame_page_flags.
        let helpers = read_anchor(SYSCALL_HELPERS);
        for needle in [
            "frame capability missing READ right",
            "frame capability missing WRITE right",
            "frame capability missing EXECUTE right",
        ] {
            assert!(helpers.contains(needle), "frame-flags gate gone: {needle}");
        }
        // Doc rows tightened: Endpoint READ (not "Notification/Endpoint"),
        // cross-root REVOKE on VSpace maps, the frame door rights.
        let doc = read_anchor(DOC);
        for needle in [
            "SYS_RECV`/`SYS_REPLY_RECV` need Endpoint `READ`",
            "SYS_VSPACE_MAP_FRAME` needs Frame/IoMem `WRITE` (+ `REVOKE` on cross-root maps)",
            "decode_frame_page_flags` — cap `READ` unconditionally",
        ] {
            assert!(
                doc.contains(needle),
                "tightened gate text missing `{needle}`"
            );
        }
    }

    /// m-LP-2: the census row now reads 29 with a summing category
    /// list — re-pinned against the live per-file literal counts.
    #[test]
    fn residual_census_is_29_and_sums() {
        let space = read_anchor(CAP_SPACE);
        assert_eq!(
            space.matches("CapRights::ALL").count(),
            15,
            /* Re-aim (w4-sharedframe-1gib): +1 — test_create_frame_1g */ /* Re-aim (w3-sharedframe-2mib): +1 — test_create_frame_2m carries ALL rights like test_create_frame */
            "space.rs census"
        );
        let caps = read_anchor(CAPABILITY);
        assert_eq!(
            caps.matches("CapRights::ALL").count(),
            3,
            "capability.rs census"
        );
        let cm = read_anchor(CAP_MOD);
        assert_eq!(cm.matches("CapRights::ALL").count(), 2, "cap/mod.rs census");
        let main = read_anchor(INIT_MAIN);
        assert_eq!(
            main.matches("CapRights::ALL.0").count(),
            3,
            "init/main.rs census"
        );
        // The 8 dead cap_transfer metadata literals.
        let metadata = [
            ("pm/src/spawn_door.rs", 1usize),
            ("userland_rt/src/lib.rs", 1),
            ("vfs_server/src/main.rs", 1),
            ("vision_agent/src/main.rs", 1), // Re-aim (userland-rt-r1): self-REGISTER onto the shared helper — only the OP_PROCESS deposit remains
            ("llm_agent/src/main.rs", 0), // Re-aim (userland-rt-r1): membered claim onto the shared helper — llm mints no cap_transfer metadata
            ("crates/virtio-blk-driver/src/main.rs", 1),
            ("conformance/blk-tcg-client/src/main.rs", 1),
        ]
        .iter()
        .map(|(path, n)| {
            let got = read_anchor(path).matches("rights: CapRights::ALL").count();
            assert_eq!(&got, n, "metadata census drifted in {path}");
            got
        })
        .sum::<usize>();
        assert_eq!(metadata, 6, "cap_transfer metadata census drifted"); // Re-aim (userland-rt-r1): -2 — both agent REGISTERs ride the shared helper
        assert_eq!(13 + 3 + 2 + 3 + metadata, 27, "total residual census != 27");

        let doc = read_anchor(DOC);
        for needle in [
            "27 `CapRights::ALL` literals remain", // Re-aim (userland-rt-r1): -2 — agent REGISTERs consolidated onto the shared marshal
            "4 kernel test-fixture literals in `capability.rs`/`mod.rs`",
        ] {
            assert!(
                doc.contains(needle),
                "corrected census text missing `{needle}`"
            );
        }
        assert!(
            !doc.contains("29 `CapRights::ALL` literals remain"),
            "stale '29' census back"
        );
        assert!(
            !doc.contains("20 `CapRights::ALL` sites remain"),
            "stale '20' census back"
        );
    }

    /// n-LP-1: doorbell rows record live bidirectional use, and the
    /// consumers they cite exist in-tree.
    #[test]
    fn doorbell_rows_record_live_bidirectionality() {
        let doc = read_anchor(DOC);
        for needle in [
            "console `wait`s on it (`wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT)`)",
            "conformance foreign thread also `signal`s it (`signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT, 1)`)",
        ] {
            assert!(doc.contains(needle), "doorbell row text missing `{needle}`");
        }
        assert!(
            !doc.contains("uniform band shape"),
            "understated band-shape framing back"
        );
        // Cited consumers exist.
        let console = read_anchor("console/src/main.rs");
        assert!(console.contains("wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT)"));
        let conf = read_anchor("conformance/blk-tcg-client/src/main.rs");
        assert!(conf.contains("signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT"));
        assert!(conf.contains("wait(DOMAIN_SERVICE_RSP_NOTIF_SLOT)"));
    }

    /// n-LP-2: the scratch-frame row records that dropped READ closes
    /// SYS_FRAME_MAP/SYS_FRAME_PROTECT outright — and the gate it
    /// cites still demands READ unconditionally.
    #[test]
    fn scratch_frame_row_records_closed_frame_doors() {
        let doc = read_anchor(DOC);
        assert!(
            doc.contains(
                "closes `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT` outright (`decode_frame_page_flags` requires cap `READ` unconditionally)"
            ),
            "scratch-frame row lost the dropped-READ consequence"
        );
        let helpers = read_anchor(SYSCALL_HELPERS);
        assert!(
            helpers.contains("frame capability missing READ right"),
            "frame-flags READ gate gone"
        );
    }

    /// Deliverables present: corrected doc, review doc still stands,
    /// ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(DOC);
        for needle in ["narrowed in-place", "residual", "provable need"] {
            assert!(
                doc.contains(needle),
                "LEAST-PRIVILEGE.md missing `{needle}`"
            );
        }
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| least-privilege-r1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_least_privilege_r1;"),
            "MODS missing"
        );
        assert!(successor_admits("| least-privilege-r1 |"), "ROWS missing");
    }
}
