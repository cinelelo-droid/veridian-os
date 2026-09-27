//! Phase 28.5 (p28/e-retire) — scaffolding retirement: the svc-profile
//! bridge wiring that 27.5 built to hide the agent endpoint-decay +
//! timer-liveness defects is retired now that the 28.4 milestone is
//! green (vfs mounts `blk` as a claims-free DRIVER_DOMAINS peer over
//! direct endpoint IPC) and 28.3 re-arms the LAPIC on every
//! `timer_queue` push (F-12 fixed).
//!
//! Retired on the milestone path, behind the P28-R7 evidence gate
//! (pacerless `run-r28-svc-tcg.sh` N=2 x intremap {0,1} stayed green
//! with `IPC_TIMEOUT_FIRED` lapses still firing — then deleted):
//!   * `SVC_PACER_TCB` mint + `svc_pacer_thread` yield loop — the
//!     keep-timer-warm workaround, dead after 28.3.
//!   * The svc-profile bridge wiring: `VFS_STAGE`/`stage_vfs_elf`
//!     staging, the choreo's paced `spawn_agent` + bridge spawn +
//!     `VFS_READY_NOTIF` wait + init-proxied `vfs` registration,
//!     `svc_vfs_bridge_thread` and its door-arg0 TCB, and the
//!     `svc_domain_up` deferred-spawn coupling in main (vfs is an
//!     ordinary DRIVER_DOMAINS entry — 27-rev F-11 closed by
//!     construction).
//!   * The bridge-only IPC helpers `init_call`/`init_send_words`/
//!     `init_send_cap`/`init_recv_out` and the registry pair
//!     `registry_lookup_hit`/`registry_register_cap` (choreo-only
//!     consumers).
//!   * 27-rev F-8 dead state: write-only `REQUESTER_EP` (+ the svc
//!     leg's vestigial save/restore), never-read `PENDING_ERR`, the
//!     dead `VFS_MBX_EP` retype, vfs_server's write-only `CLIENT_EP`.
//!
//! Retained (DQ-28-3a — the agent fallback is NOT deleted): the
//! `spawn_agent` VfsServer arm still mints the shared mailbox frame +
//! REQ/RSP doorbells (+ the ready-notif copy), vfs_server's agent arm
//! still runs the mailbox transport, and main still spawns
//! `AgentKind::VfsServer` directly when no spec claims the ELF. The
//! agent arm's forward progress awaits the 28.6 endpoint-decay
//! diagnosis; the transport contract itself is unchanged.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    // Re-aim (wave-a-c4): the svc choreo thread moved to the bootcheck
    // domain — thread needles read its choreo.rs.
    const CHOREO: &str = "bootcheck/src/choreo.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` on flattened text —
    /// panics when either anchor is absent.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// The F-12 workaround is gone outright — the pacer TCB slot, the
    /// yield-loop body, and the mint block no longer exist (P28-R7:
    /// deletion only after the pacerless gate ran green; the source
    /// must carry NO trace, not even disabled).
    #[test]
    fn pacer_retired_source_pin() {
        let loader = flat(&read_anchor(INIT_LOADER));
        for gone in [
            "SVC_PACER_TCB",
            "svc_pacer_thread",
            "paceralive",
            "pacerthread",
        ] {
            assert!(
                !loader.contains(gone),
                "pacer scaffolding must be fully deleted: {gone}"
            );
        }
    }

    /// The svc-profile bridge wiring is deleted: no staging static, no
    /// bridge thread, no choreo-paced spawn/registration, no
    /// bridge-only IPC helpers, no domain-path `VFS_MBX_EP`, and no
    /// `svc_domain_up` coupling in main.
    #[test]
    fn bridge_wiring_retired_source_pin() {
        let loader = flat(&read_anchor(INIT_LOADER));
        for gone in [
            "svc_vfs_bridge_thread",
            "SVC_VFS_BRIDGE_TCB",
            "VFS_MBX_INIT_VADDR",
            "VFS_MBX_REQ_POSTED",
            "VFS_MBX_REQ_ACKED",
            "VFS_MBX_EP",
            "VFS_STAGE",
            "stage_vfs_elf",
            "registry_lookup_hit",
            "registry_register_cap",
            "init_send_words",
            "init_send_cap",
            "init_recv_out",
            "init_call(",
        ] {
            assert!(
                !loader.contains(gone),
                "svc-profile bridge wiring must be deleted: {gone}"
            );
        }
        let main = flat(&read_anchor(INIT_MAIN));
        for gone in ["svc_domain_up", "stage_vfs_elf"] {
            assert!(
                !main.contains(gone),
                "deferred-spawn coupling must be deleted: {gone}"
            );
        }
    }

    /// The domain path mints no mailbox: `spawn_driver_domain` and the
    /// service-mint leg carry no `VFS_MBX_*` references (the mailbox is
    /// agent-profile transport, minted only by `spawn_agent`).
    #[test]
    fn domain_path_mints_no_vfs_mbx_pin() {
        let loader = flat(&read_anchor(INIT_LOADER));
        let body = flat_between(
            &loader,
            "pubfnspawn_driver_domain",
            "constTCG_I2D_SLOT",
        );
        assert!(
            !body.contains("VFS_MBX"),
            "domain spawn path must not touch the vfs mailbox: {body}"
        );
        // The spec table itself declares no mailbox slots.
        let table = flat_between(&loader, "pubstaticDRIVER_DOMAINS", "];");
        assert!(
            !table.contains("VFS_MBX"),
            "DRIVER_DOMAINS must not name VFS_MBX slots"
        );
    }

    /// DQ-28-3a retention: the agent-profile mailbox transport is
    /// intact — `spawn_agent`'s VfsServer arm still retypes/mints the
    /// shared frame + both doorbells + the ready notif, vfs_server
    /// keeps the mailbox call path, and main still falls back to a
    /// direct `spawn_agent` when the spec table drops the vfs entry.
    #[test]
    fn agent_path_mbx_retained_source_pin() {
        let loader = flat(&read_anchor(INIT_LOADER));
        let leg = flat_between(
            &loader,
            "ifagent_kind==AgentKind::VfsServer{",
            "ifagent_kind==AgentKind::Llm{",
        );
        for kept in [
            "VFS_READY_NOTIF_SLOT",
            "CHILD_CSPACE_READY_NOTIF_SLOT",
            "VFS_MBX_FRAME_SLOT",
            "VFS_MBX_CHILD_VADDR",
            "CHILD_CSPACE_MBX_FRAME_SLOT",
            "VFS_MBX_REQ_NOTIF",
            "VFS_MBX_RSP_NOTIF",
            "CHILD_CSPACE_MBX_REQ_NOTIF_SLOT",
            "CHILD_CSPACE_MBX_RSP_NOTIF_SLOT",
        ] {
            assert!(
                leg.contains(kept),
                "agent-profile mailbox transport must be retained: {kept}"
            );
        }
        let vfs = flat(&read_anchor(VFS_SERVER));
        for kept in [
            "VFS_MBX_CHILD_VADDR",
            "CHILD_CSPACE_MBX_REQ_NOTIF_SLOT",
            "CHILD_CSPACE_MBX_RSP_NOTIF_SLOT",
        ] {
            assert!(
                vfs.contains(kept),
                "vfs agent arm must keep the mailbox half: {kept}"
            );
        }
        let main = flat(&read_anchor(INIT_MAIN));
        assert!(main.contains("spec_claims_elf(\"vfs_server.elf\")"));
        assert!(main.contains("spawn_agent("));
        assert!(main.contains("AgentKind::VfsServer"));
    }

    /// 27-rev F-8 dead state is swept on the retired path: the
    /// write-only statics and dead helpers no longer exist anywhere.
    #[test]
    fn dead_state_swept_pin() {
        let vblk = flat(&read_anchor(VBLK));
        for gone in ["REQUESTER_EP", "PENDING_ERR", "requester_save"] {
            assert!(
                !vblk.contains(gone),
                "driver dead state must be deleted: {gone}"
            );
        }
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            !vfs.contains("CLIENT_EP"),
            "vfs write-only CLIENT_EP must be deleted"
        );
    }

    /// The svc choreo keeps only its load-bearing pacing edge: wait
    /// `BLK_LIVE` → release the driver's vfs leg via `SVC_I2D_VFS_UP` →
    /// the revoke-under-service tail. No spawn, no registration, no
    /// staged ELF consumption inside it.
    #[test]
    fn choreo_reduced_to_pacing_edge_pin() {
        // Re-aim (wave-a-c4): the thread body lives in bootcheck's
        // choreo.rs now — init's hook keeps none of it.
        let loader = flat(&read_anchor(CHOREO));
        let body = flat_between(
            &loader,
            "fnsvc_revoke_choreo_thread()->!{",
            "pubfnstart_domain_choreo",
        );
        for gone in [
            "VFS_STAGE",
            "spawn_agent(",
            "registry_register_cap",
            "VFS_READY_NOTIF_SLOT",
            "SVC_VFS_BRIDGE_TCB",
        ] {
            assert!(
                !body.contains(gone),
                "choreo must not carry the retired vfs block: {gone}"
            );
        }
        let blk_live = body
            .find("SVC_D2I_BLK_LIVE")
            .expect("choreo still waits BLK_LIVE");
        let vfs_up = body
            .find("SVC_I2D_VFS_UP")
            .expect("choreo still signals VFS_UP");
        assert!(
            blk_live < vfs_up,
            "BLK_LIVE wait must precede the VFS_UP release"
        );
        assert!(
            body.contains("sys_signal(sync.init_i2d_slot,SVC_I2D_VFS_UP)"),
            "the VFS_UP release stays unconditional — the driver's vfs leg waits on it"
        );
    }

    /// The frozen `shared/slot_layout.rs` constants stay (additive-only
    /// file) and are now documented as agent-profile transport — the
    /// mailbox only exists under `spawn_agent`'s VfsServer arm.
    #[test]
    fn slot_layout_agent_transport_doc_pin() {
        let layout = read_anchor(SLOT_LAYOUT);
        for kept in [
            "CHILD_CSPACE_MBX_REQ_NOTIF_SLOT",
            "CHILD_CSPACE_MBX_RSP_NOTIF_SLOT",
            "CHILD_CSPACE_MBX_FRAME_SLOT",
            "VFS_MBX_CHILD_VADDR",
        ] {
            assert!(
                layout.contains(kept),
                "frozen contract constant stays: {kept}"
            );
        }
        assert!(
            layout.contains("agent-profile") || layout.contains("agent profile"),
            "mailbox constants must be documented as agent-profile transport"
        );
    }
}
