//! Phase 27.4 — vblk `blk` service on the claim'd handle: driver-side
//! source pins.
//!
//! `crates/virtio-blk-driver` is a `no_std` binary — the host suite can
//! only pin its source contract. The ratified 27.4 behavior:
//!
//! * **Claim-arm provider role** (P27-R5 consumer): under the domain
//!   spawn (`corroborate_ddenv` resolved — `domain_arm`), the provider
//!   thread, the `blk` registration, and the evidence client's receive
//!   endpoint consume the `DOMAIN_SERVICE_*` band (96..99) minted by
//!   the 27.3 loader — the legacy `CHILD_CSPACE_*` slots cannot exist
//!   under a Minimal root (slot 1 is bootstrap Untyped). The legacy
//!   no-RDI arm keeps the CHILD_CSPACE_* set untouched.
//! * **ERR taxonomy** (P27-R4 / DQ-27-3): the wire keeps single-word
//!   `D3_OP_ERR`; every provider rejection names its cause on serial —
//!   `[D3] ERR op=… reason=no-hello|unknown-op|oversized-range`. A
//!   request that precedes the HELLO cap deposit has no requester to
//!   answer, so its wire ERR is owed to (flushed on) the first HELLO.
//! * **Write leg**: `D3_OP_STORE_RANGE` drives the real
//!   `write_sectors` → `VIRTIO_BLK_T_OUT` verb on the claim-minted
//!   handle (never a stub), and the claim-arm client session exercises
//!   STORE_CHUNK + STORE_RANGE + LOAD_RANGE read-back through `blk`
//!   before the name is published (single-requester discipline).
//! * **Slot sourcing**: the domain arm's device cap stays
//!   `dev.handle_slot` (corroborated DDENV) — never slot 320 — and the
//!   client surface stays read-only at the `vfs` boundary (DQ-27-7:
//!   no `D3_VFS_WRITE` anywhere).

#[cfg(test)]
mod tests {
    use crate::slot_layout;
    use crate::source_pins::read_anchor;

    const VBLK_MAIN: &str = "crates/virtio-blk-driver/src/main.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// The d3b module body (the whole provider + client surface).
    fn d3b() -> String {
        flat(&between(&read_anchor(VBLK_MAIN), "mod d3b {", "#[panic_handler]"))
    }

    // ── Claim-arm provider role ────────────────────────────────────

    /// The spawn-door slot set is selected by `domain_arm`: the domain
    /// set binds exactly the DOMAIN_SERVICE_* constants, the legacy set
    /// the CHILD_CSPACE_* agent slots.
    #[test]
    fn service_slot_sets_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        for token in [
            "constSLOTS_LEGACY:ServiceSlots=ServiceSlots{",
            "registry:CHILD_CSPACE_REGISTRY_SLOT",
            "service_ep:CHILD_CSPACE_SELF_ENDPOINT_SLOT",
            "provider_tcb:CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT",
            "client_ep:CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT",
            "constSLOTS_DOMAIN:ServiceSlots=ServiceSlots{",
            "registry:DOMAIN_SERVICE_REGISTRY_SLOT",
            "service_ep:DOMAIN_SERVICE_SELF_ENDPOINT_SLOT",
            "provider_tcb:DOMAIN_SERVICE_PROVIDER_TCB_SLOT",
            "client_ep:DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT",
        ] {
            assert!(f.contains(token), "slot set missing {token}");
        }
        assert!(
            f.contains("SLOTS=ifdomain_arm{SLOTS_DOMAIN}else{SLOTS_LEGACY}"),
            "domain_arm must select the minted slot set"
        );
    }

    /// `domain_arm` is true only on the corroborated-DDENV arm — the
    /// claim-minted `dev.handle_slot` is the device cap there — and the
    /// legacy arm is the no-RDI fallback alone.
    #[test]
    fn claim_arm_selection_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let entry = flat(&between(&src, "fn rust_entry(", "mod d3b"));
        assert!(
            entry.contains("(dev.handle_slot,dev.irq_slot,true)"),
            "the corroborated DDENV entry supplies the claim handle + irq slot + domain arm"
        );
        assert!(
            entry.contains(
                "(CHILD_CSPACE_VIRTIO_DEVICE_SLOT,u64::from(DDENV_SLOT_NONE),false)"
            ),
            "the no-RDI arm keeps the broker slot + legacy arm"
        );
        assert!(
            entry.contains("run(driver,domain_arm)"),
            "the arm flag must reach the driver run"
        );
    }

    /// Provider reachability on the domain arm: the provider RECVs on
    /// the selected service door — never a hardcoded slot — and the
    /// spawn uses the selected TCB cap.
    #[test]
    fn provider_door_sourcing_pin() {
        let m = d3b();
        let server = between(
            &crate::source_pins::read_anchor(VBLK_MAIN),
            "pub extern \"C\" fn provider_server()",
            "fn send_chunked",
        );
        let fs = flat(&server);
        assert!(
            fs.contains("letdoor=slots().service_ep"),
            "provider must serve the spawn-selected door EP"
        );
        assert!(
            !fs.contains("CHILD_CSPACE") && !fs.contains("DOMAIN_SERVICE"),
            "provider may not hardcode either slot family"
        );
        assert!(
            m.contains("tcb_create(s.provider_tcb,0)")
                && m.contains("tcb_configure(s.provider_tcb,provider_server")
                && m.contains("tcb_start(s.provider_tcb)"),
            "provider spawn must consume the selected TCB cap"
        );
    }

    /// Registration deposits the spawn-selected door EP (the minted
    /// `DOMAIN_SERVICE_SELF_ENDPOINT_SLOT` on the claim arm) and the
    /// registry call goes through the selected registry EP.
    #[test]
    fn registration_slot_sourcing_pin() {
        let m = d3b();
        let reg = between(&m, "fnregister_blk(", "fnspawn_provider(");
        assert!(
            reg.contains("object_ref:s.service_ep"),
            "blk registration must carry the spawn door, not a constant"
        );
        assert!(
            reg.contains("call_deadline(s.registry,"),
            "registration must run on the minted registry EP"
        );
        // The CALL is deadline-armed: an unarmed ipc_call parks forever
        // on a dropped reply — the 27.5 runs hit exactly that wedge.
        assert!(
            !reg.contains("ipc_call("),
            "registry calls must carry an R15 deadline (call_deadline)"
        );
    }

    /// Ordering on the claim arm: provider spawn → direct service
    /// session → `blk` registration → vfs leg. Publishing the name only
    /// after the door's own session completes is what makes the ERR/
    /// write legs race-free under the single-requester discipline.
    /// The legacy arm keeps register → spawn.
    #[test]
    fn claim_arm_ordering_pin() {
        let m = d3b();
        let start = between(&m, "pubfnstart_provider_and_client(", "pubextern\"C\"fnprovider_server");
        let domain_arm_idx = start.find("ifdomain_arm{").unwrap();
        let spawn_idx = start.find("spawn_provider(s);").unwrap();
        let session_idx = start.find("direct_service_session(s,scratch_lba);").unwrap();
        let register_idx = start.find("register_blk(s);").unwrap();
        let legacy_register = start.rfind("register_blk(s);").unwrap();
        assert!(
            domain_arm_idx < spawn_idx
                && spawn_idx < session_idx
                && session_idx < register_idx,
            "domain arm order: spawn → session → register"
        );
        assert!(
            register_idx < legacy_register,
            "legacy arm keeps register-before-spawn"
        );
        let start_sig = between(&m, "pubfnstart_provider_and_client(", ")->!{");
        assert!(
            start_sig.contains("domain_arm:bool") && start_sig.contains("scratch_lba:u64"),
            "the entry point takes the arm flag + the write target"
        );
    }

    // ── ERR taxonomy ───────────────────────────────────────────────

    /// Every provider rejection is a typed marker + the wire ERR:
    /// `[D3] ERR op=… reason=…` for the three named causes, and
    /// `D3_OP_ERR` is SENDn to the requester for each — while a
    /// request before HELLO latches a pending ERR that the HELLO
    /// deposit flushes.
    #[test]
    fn err_taxonomy_source_pin() {
        let m = d3b();
        let server = flat(&between(
            &crate::source_pins::read_anchor(VBLK_MAIN),
            "pub extern \"C\" fn provider_server()",
            "fn send_chunked",
        ));
        for reason in ["no-hello", "unknown-op", "oversized-range", "device-io"] {
            let token = format!("err_marker(w0,\"{reason}\")");
            assert!(server.contains(&token), "provider missing reason={reason}");
        }
        assert!(
            m.contains("\"[D3]ERRop=\"") && m.contains("\"reason=\""),
            "the typed marker shape is [D3] ERR op=… reason=…"
        );
        // ── Phase A: the pre-registration session rides the minted
        // doorbell pair (DOMAIN_SERVICE 100/101) + the in-vspace mailbox
        // — no endpoint queues involved, so the legs can never wedge on
        // a consumed-stale entry. Session state is `session_open`.
        assert!(
            m.contains("constSVC_REQ_N:u64=DOMAIN_SERVICE_REQ_NOTIF_SLOT;")
                && m.contains("constSVC_RSP_N:u64=DOMAIN_SERVICE_RSP_NOTIF_SLOT;"),
            "the doorbell slots are the minted DOMAIN_SERVICE 100/101"
        );
        let phase_a = between(&server, "letmutsession_open=false;", "letdoor=slots().service_ep;");
        assert!(
            phase_a.contains("let_=wait(SVC_REQ_N);")
                && phase_a.contains("letreq=unsafe{SVC_REQ_MBX};"),
            "phase A waits the request doorbell and reads the mailbox"
        );
        assert!(
            phase_a.contains("ifw0==D3_SVC_HANDOFF{mbx_reply_word(d3::D3_OP_DONE);break;}"),
            "HANDOFF ends phase A and yields the door loop"
        );
        let hello_a = between(&phase_a, "ifw0==d3::D3_OP_HELLO{", "continue;");
        assert!(
            hello_a.contains("session_open=true;")
                && hello_a.contains("mbx_reply_word(d3::D3_OP_ACK);"),
            "mailbox HELLO opens the session with ACK"
        );
        let no_hello_a = between(&phase_a, "if!session_open{", "continue;");
        assert!(
            no_hello_a.contains("err_marker(w0,\"no-hello\")")
                && no_hello_a.contains("mbx_reply_word(d3::D3_OP_ERR);"),
            "pre-HELLO mailbox request: marker + wire ERR"
        );
        // 39.2-corr re-aim: each range leg now refuses twice — the
        // count bound ahead of `count * 512` and the byte_len bound —
        // same marker, same taxonomy: 3 → 5.
        assert_eq!(
            phase_a.matches("err_marker(w0,\"oversized-range\")").count(),
            5,
            "phase A oversized guards LOAD_RANGE(×2), STORE_CHUNK, STORE_RANGE(×2)"
        );
        // The streamed LOAD reply ping-pongs on the request doorbell so
        // a chunk never overwrites an unconsumed mailbox reply.
        assert!(
            server.contains("let_=wait(SVC_REQ_N);//consumed-ack"),
            "mbx_send_chunked waits the consumed-ack between chunks"
        );
        // ── Phase B: the registered door loop — reply-bound
        // (SYS_CALL+SYS_REPLY_RECV, the proven-reliable pair: the
        // kernel's endpoint-queue replies decay late-boot, so replies
        // ride the bound reply path and a staged LOAD_RANGE streams
        // one u64 per D3_OP_NEXT call).
        let door = between(&server, "letdoor=slots().service_ep;", "fnmbx_reply(");
        assert!(
            m.contains("staticmutSTREAM_LEN:usize=0;")
                && m.contains("staticmutSTREAM_OFF:usize=0;"),
            "the reply-bound NEXT-pull stream cursor must exist"
        );
        let hello_arm = between(&door, "d3::D3_OP_HELLO=>{", "d3::D3_OP_LOAD_RANGE=>{");
        assert!(
            hello_arm.contains("d3::D3_OP_ACK"),
            "HELLO still answers ACK (the write-only REQUESTER_EP record is gone — 28.5)"
        );
        assert!(
            door.contains("w0=reply_recv_word(door,reply,&mutout);"),
            "every dispatch replies via the bound SYS_REPLY_RECV"
        );
        assert!(
            door.contains("STREAM_LEN=byte_len;")
                && door.contains("d3::D3_OP_NEXT=>{")
                && door.contains("}else{d3::D3_OP_DONE}"),
            "LOAD_RANGE arms the NEXT pull terminated by DONE"
        );
        // Every reject path still answers with the wire ERR word.
        let catch_all = door.rfind("_=>{").expect("catch-all arm");
        let unknown = &door[catch_all..];
        assert!(
            unknown.contains("err_marker(w0,\"unknown-op\")")
                && unknown.contains("d3::D3_OP_ERR"),
            "unknown op: marker + wire ERR"
        );
        // 39.2-corr re-aim: each range leg refuses twice — count bound
        // ahead of `count * 512` plus the byte_len bound: 3 → 5.
        assert_eq!(
            door.matches("err_marker(w0,\"oversized-range\")").count(),
            5,
            "oversized range guards LOAD_RANGE(×2), STORE_CHUNK, STORE_RANGE(×2)"
        );
    }

    /// The claim-arm client session exercises all three ERR legs and
    /// asserts each wire `D3_OP_ERR`.
    #[test]
    fn err_legs_client_pin() {
        let m = d3b();
        let session = between(&m, "fndirect_service_session(", "//Writeleg");
        // Leg order: request-before-HELLO → HELLO → asserted ERR — all
        // on the mailbox transport (mbx_call), never the door endpoint.
        let pre_idx = session.find("letpre_hello=[d3::D3_OP_LOAD_RANGE").unwrap();
        let hello_idx = session.find("mbx_call(&[d3::D3_OP_HELLO").unwrap();
        let err1 = session.find("[D3]ERRlegno-hello:PASS").unwrap();
        assert!(
            pre_idx < hello_idx && hello_idx < err1,
            "the no-hello leg precedes the deposit; its ERR is asserted"
        );
        for token in [
            "[D3]ERRlegunknown-op:PASS",
            "[D3]ERRlegoversized-range:PASS",
            "g3::D3_MAX_SECTORS+1",
        ] {
            assert!(session.contains(token), "client ERR leg missing {token}");
        }
    }

    // ── Write leg ──────────────────────────────────────────────────

    /// STORE_RANGE is real-wired: the provider arm calls
    /// `write_sectors` (which programs `VIRTIO_BLK_T_OUT` on the
    /// claim-minted handle) — never a stub.
    #[test]
    fn store_range_real_wired_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        let server = flat(&between(
            &src,
            "pub extern \"C\" fn provider_server()",
            "fn send_chunked",
        ));
        let store_arm = between(&server, "d3::D3_OP_STORE_RANGE=>{", "_=>{");
        assert!(
            store_arm.contains("driver.write_sectors(lba,&PROVIDER_STAGE[..byte_len])"),
            "STORE_RANGE must program the real write verb"
        );
        assert!(
            f.contains("self.write::<u32>(g3::OFF_REQ_HDR,g3::VIRTIO_BLK_T_OUT);"),
            "write_sectors issues VIRTIO_BLK_T_OUT on the device"
        );
        // The claim arm does not swap in a stub: PROVIDER_DRIVER is the
        // same VirtioBlkDriver the claim handle built.
        let start = between(&f, "pubfnstart_provider_and_client(", "pubextern\"C\"fnprovider_server");
        assert!(
            start.contains("PROVIDER_DRIVER=Some(driver.into_inner());"),
            "the provider serves on the door-selected driver instance"
        );
    }

    /// The client write leg streams STORE_CHUNKs, STORE_RANGE, then a
    /// LOAD_RANGE read-back + byte-verify against the written pattern —
    /// a device write through the service boundary, not a buffer echo.
    #[test]
    fn write_leg_client_pin() {
        let m = d3b();
        let session = between(&m, "//Writeleg", "fnvfs_client_leg");
        let chunks_idx = session.find("msg[0]=d3::D3_OP_STORE_CHUNK;").unwrap();
        let store_idx = session.find("[d3::D3_OP_STORE_RANGE,scratch_lba,1").unwrap();
        let load_idx = session.find("[d3::D3_OP_LOAD_RANGE,scratch_lba,1").unwrap();
        let verify_idx = session.find("echo[..512]==pattern[..512]").unwrap();
        assert!(
            chunks_idx < store_idx && store_idx < load_idx && load_idx < verify_idx,
            "write leg: chunks → STORE_RANGE → LOAD_RANGE read-back → verify"
        );
        assert!(
            session.contains("[D3]writelegviablk:PASSbytes=512"),
            "the write-leg PASS marker must name the service boundary"
        );
        assert!(
            session.contains("reason=scratch-entry-missing"),
            "the write target is the designated writable entry's LBA"
        );
    }

    // ── Client leg stays read-only (DQ-27-7) ───────────────────────

    /// The vfs client leg carries OPEN/READ/CLOSE only — no write op
    /// is ever issued by the blk-driven leg. (Amended by A-U6-VFS:
    /// the contract file may now NAME the write-path ops — they serve
    /// only on the tmpfs provider and refuse typed on the blk mount,
    /// which is the R-U-4 disposition of DQ-27-7's read-only rule.)
    #[test]
    fn vfs_surface_read_only_pin() {
        let m = d3b();
        let client = between(&m, "fnvfs_client_leg(", "pubfnstart_provider_and_client");
        for token in ["d3::D3_VFS_HELLO", "d3::D3_VFS_OPEN", "d3::D3_VFS_READ", "d3::D3_VFS_CLOSE"] {
            assert!(client.contains(token), "vfs leg missing {token}");
        }
        assert!(
            !client.contains("D3_VFS_WRITE") && !client.contains("STORE_"),
            "the vfs client leg never issues a write-class op"
        );
    }

    /// The DOMAIN_SERVICE_* band values are the frozen contract values
    /// the 27.3 mint targets — re-pinned here so a drift in either file
    /// breaks the pin that wires them to the driver.
    #[test]
    fn domain_service_constants_pin() {
        assert_eq!(slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT, 96);
        assert_eq!(slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, 97);
        assert_eq!(slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 98);
        assert_eq!(slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, 99);
    }
}
