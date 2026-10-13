//! Phase 28.2 (P28-R5 / DQ-28-2a / DQ-28-9a): the vfs_server domain
//! arm — the 27.4 `ServiceSlots` pattern ported to the claims-free
//! `vfs` service domain. Under the 28.1 `DRIVER_DOMAINS` spec
//! (`requests = &[]`, `service = Some{name:"vfs"}`) the ELF selects
//! the minted `DOMAIN_SERVICE_*` band (registry EP@96, svc door EP@97,
//! provider TCB@98 minted-unused, client EP@99), resolves `blk` by
//! `OP_LOOKUP` cap-deposit on the registry EP, rides provider hops as
//! direct reply-bound `SYS_CALL`/`D3_OP_NEXT` legs on the looked-up
//! door (the init-bridge mailbox is the agent arm's transport — the
//! domain arm never touches it), self-registers `vfs` by `OP_REGISTER`
//! carrying the service door cap, and serves on EP@97 from the MAIN
//! thread. DDENV consumption is magic/version + `device_count == 0`
//! corroboration only — nothing to resolve.
//!
//! Ordering is the plan's: `blk` lookup BEFORE `vfs` register (a name
//! published before its provider is mounted hands requesters a dead
//! door). The DQ-28-9a single-requester contract lands here too: the
//! first `D3_VFS_HELLO` binds the session to its `sender_tid`, a
//! foreign tid is the typed `busy` ERR, and any op ahead of the first
//! HELLO is the typed `no-session` ERR — both on the wire `D3_OP_ERR`.

#[cfg(test)]
mod tests {
    use crate::ddenv::{DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_VERSION};
    use crate::slot_layout;
    use crate::source_pins::read_anchor;

    const VFS_MAIN: &str = "vfs_server/src/main.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const DDENV: &str = "shared/src/ddenv.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start..end)` in FLATTENED form — both markers are
    /// flat tokens. Panics when absent.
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

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    // ── Entry-register capture + arm selection ────────────────────

    /// The RDI door is captured exactly like vblk's: a global-asm
    /// `_start` stores `rdi` into `ENTRY_RDI` as its FIRST instruction
    /// (before any Rust code can clobber it) and jumps `rust_entry`.
    #[test]
    fn entry_rdi_capture_source_pin() {
        let src = read_anchor(VFS_MAIN);
        let f = flat(&src);
        assert!(f.contains("staticmutENTRY_RDI:u64=0;"));
        let asm = flat_between(
            &src,
            "core::arch::global_asm!(",
            "///28.2(P28-R5consumer)",
        );
        assert_in_order(
            &asm,
            &[
                "\".global_start\"",
                "\"_start:\"",
                "\"movqwordptr[rip+{slot}],rdi\"",
                // Re-aim (userland-rt-r1): `call {entry}` — the call's
                // push gives rust_entry the ≡8 SysV entry alignment
                // the kernel's ≡0 stack would not deliver (F-AURT-4).
                "\"call{entry}\"",
            ],
        );
        assert!(asm.contains("slot=symENTRY_RDI"));
        assert!(asm.contains("entry=symrust_entry"));
        // No Rust `fn _start` remains — the asm stub is the ELF entry.
        assert!(!f.contains("fn_start()"));
    }

    /// Arm selection: `rdi == 0` selects the legacy agent arm
    /// (`VFS_LEGACY_MODE reason=no-rdi`); divergent doors
    /// (`rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR`) are a
    /// spawn-contract breach — `VFS_RDI_MISMATCH` + FAIL + park, never
    /// a fallback; corroboration gates the domain arm.
    #[test]
    fn arm_selection_source_pin() {
        let src = read_anchor(VFS_MAIN);
        let entry = flat_between(&src, "fnrust_entry()", "fnagent_boot()");
        assert_in_order(
            &entry,
            &[
                "letentry_rdi=unsafe{ENTRY_RDI};",
                "letarg0=thread_arg0();",
                "ifentry_rdi==0{",
                "VFS_LEGACY_MODEreason=no-rdi",
                "}elseifentry_rdi!=DDENV_MAP_VADDR||arg0!=DDENV_MAP_VADDR{",
                "VFS_RDI_MISMATCHrdi=",
                "}else{",
                "VFS_RDI_MATCHrdi=arg0=",
                "corroborate_ddenv_zero(entry_rdi)",
                "VFS_DDENV_CORROBORATEDdevices=0",
                "VFS_DDENV_FAILreason=nonzero-entry",
            ],
        );
        // Both arms route through the slot set — the consts are the
        // only slot declarations on this ELF.
        assert!(entry.contains("lets=ifdomain_arm{SLOTS_DOMAIN}else{SLOTS_LEGACY};"));
        assert_in_order(
            &entry,
            &["ifdomain_arm{", "domain_boot(s)", "}else{", "agent_boot()"],
        );
    }

    /// The domain arm's slot set is the `DOMAIN_SERVICE_*` band (the
    /// contract constants — never literals), and the agent arm keeps
    /// the `CHILD_CSPACE_*` set verbatim.
    #[test]
    fn service_slot_sets_source_pin() {
        let src = read_anchor(VFS_MAIN);
        let domain = flat_between(&src, "constSLOTS_DOMAIN", "///28.2:theclaims-free");
        for token in [
            "registry:DOMAIN_SERVICE_REGISTRY_SLOT",
            "service_ep:DOMAIN_SERVICE_SELF_ENDPOINT_SLOT",
            "provider_tcb:DOMAIN_SERVICE_PROVIDER_TCB_SLOT",
            "client_ep:DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT",
        ] {
            assert!(domain.contains(token), "SLOTS_DOMAIN missing {token}");
        }
        let legacy = flat_between(&src, "constSLOTS_LEGACY", "constSLOTS_DOMAIN");
        for token in [
            "registry:CHILD_CSPACE_REGISTRY_SLOT",
            "service_ep:CHILD_CSPACE_SELF_ENDPOINT_SLOT",
            "provider_tcb:CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT",
            "client_ep:0",
        ] {
            assert!(legacy.contains(token), "SLOTS_LEGACY missing {token}");
        }
        // The struct carries exactly the 27.4 four-cap set.
        let st = flat_between(&src, "structServiceSlots{", "}");
        assert_eq!(st.matches(":u64,").count(), 4, "ServiceSlots is the four-cap set");
        // Contract values (compile-time — the frozen band).
        assert_eq!(slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT, 96);
        assert_eq!(slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, 97);
        assert_eq!(slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 98);
        assert_eq!(slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, 99);
        assert_eq!(slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT, 100);
        assert_eq!(slot_layout::DOMAIN_SERVICE_RSP_NOTIF_SLOT, 101);
        assert_eq!(slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT, 102);
    }

    // ── Claims-free DDENV corroboration ───────────────────────────

    /// The domain arm's only DDENV read is the zero-entry
    /// corroboration: magic + version + `device_count == 0`. No entry
    /// iteration, no `devices[` indexing, no claim resolution — the
    /// claims-free spec authored an empty device list.
    #[test]
    fn zero_entry_corroborate_source_pin() {
        let body = flat_between(
            &read_anchor(VFS_MAIN),
            "fncorroborate_ddenv_zero",
            "extern\"C\"fnrust_entry",
        );
        for token in [
            "ddenv.magic==DDENV_MAGIC",
            "ddenv.version==DDENV_VERSION",
            "ddenv.device_count==0",
        ] {
            assert!(body.contains(token), "corroboration missing {token}");
        }
        for banned in ["devices[", "device_count>", "handle_slot", "claim("] {
            assert!(
                !body.contains(banned),
                "claims-free corroboration must not resolve entries ({banned})"
            );
        }
        // Behavioral half: the DDENV contract values are the frozen set.
        assert_eq!(DDENV_MAGIC, u32::from_le_bytes(*b"DDEV"));
        assert_eq!(DDENV_VERSION, 3); // Re-aim (spawn-runv): v3 carries DdenvArgs
        assert_eq!(DDENV_MAP_VADDR, 0x0000_7FFF_FD00_0000);
    }

    // ── Domain boot ordering ──────────────────────────────────────

    /// The pinned ordering: `blk` lookup → provider HELLO → mount →
    /// `vfs` register → serve. A name registered before its provider
    /// is mounted would hand requesters a dead door.
    #[test]
    fn lookup_then_register_ordering_pin() {
        let boot = flat_between(
            &read_anchor(VFS_MAIN),
            "fndomain_boot(s:ServiceSlots)->!{",
            "///OP_LOOKUP`name`",
        );
        assert_in_order(
            &boot,
            &[
                "VFS_DOMAIN_ARM",
                "lookup_service(s.registry,\"blk\")",
                "call_words(blk_ep,&hello)",
                "register_vfs(s)",
                "mount_and_serve(rd,wr,8,reg,s.service_ep)",
            ],
        );
        // The mount→register→serve ordering lives inside the shared
        // helper (A-U6-VFS: a single `serve` instantiation keeps the
        // ELF inside its stage span) — pin it there verbatim.
        let mount = flat_between(
            &read_anchor(VFS_MAIN),
            "fnmount_and_serve(",
            "fnserve(",
        );
        assert_in_order(
            &mount,
            &["BlockVfsTransport::new(", "on_mounted()", "serve(transport,door)"],
        );
    }

    /// `blk` resolution is the 27.4 cap-deposit lookup: `OP_LOOKUP` on
    /// the minted registry EP; a `status == 0` reply with
    /// `extra_caps_count > 0` deposits the provider door at
    /// `cap_slots[0]`. Deadline-armed + bounded.
    #[test]
    fn blk_lookup_cap_deposit_pin() {
        let f = flat(&read_anchor(VFS_MAIN));
        let lookup = flat_between(
            &read_anchor(VFS_MAIN),
            "fnlookup_service(registry:u64,name:&str)->u64{",
            "///Register`vfs`",
        );
        for token in [
            "msg.words[0]=OP_LOOKUP",
            "call_deadline(registry,&msg,&mutout)",
            "out.words[0]==0&&out.extra_caps_count>0",
            "out.cap_slots[0]",
            "BLK_LOOKUP_RETRIES",
        ] {
            assert!(lookup.contains(token), "lookup missing {token}");
        }
        // The whole file has exactly two `lookup_service(` tokens —
        // the decl and the one `blk` call site on the domain registry EP.
        assert_eq!(f.matches("lookup_service(").count(), 2);
        assert!(f.contains("lookup_service(s.registry,\"blk\")"));
    }

    /// `vfs` self-registers through the minted registry EP — the same
    /// wire shape as the vblk domain's `blk` registration: `OP_REGISTER`
    /// with the service door cap carried in `cap_transfer[0]`.
    #[test]
    fn vfs_self_register_source_pin() {
        let reg = flat_between(
            &read_anchor(VFS_MAIN),
            "fnregister_vfs(s:ServiceSlots){",
            "///Theclient-facingloop",
        );
        for token in [
            "reg_msg.words[0]=OP_REGISTER",
            "ServiceName::from_str(\"vfs\")",
            "reg_msg.info.length=5",
            "cap_type:CapType::Endpoint",
            "object_ref:s.service_ep",
            "rights:CapRights::ALL",
            "reg_msg.info.extra_caps=1",
            "call_deadline(s.registry,&reg_msg,&mutout)",
        ] {
            assert!(reg.contains(token), "register missing {token}");
        }
    }

    // ── Provider transport: reply-bound legs, no mailbox ──────────

    /// On the domain arm provider hops are direct reply-bound
    /// `SYS_CALL` legs on the looked-up door — `call_words` over the
    /// deadline-armed `call_deadline` (rax=33, r15=IPC_REPLY_TIMEOUT_US)
    /// — and the mailbox transport is never referenced on this arm.
    #[test]
    fn provider_transport_domain_arm_pin() {
        let src = read_anchor(VFS_MAIN);
        let boot = flat_between(&src, "fndomain_boot", "///OP_LOOKUP`name`");
        assert!(
            !boot.contains("mbx_") && !boot.contains("VFS_MBX"),
            "domain arm must not touch the mailbox transport"
        );
        assert!(boot.contains("domain_read_range(blk_ep"));
        assert!(boot.contains("domain_write_range(blk_ep"));
        // The reply-bound legs themselves.
        let call = flat_between(&src, "fncall_deadline(", "fnpark()");
        for token in [
            "inlateout(\"rax\")33u64=>ret", // SYS_CALL
            // U.2 hoisted the parametrized leg into userland_rt
            // (call_words_deadline → call_deadline_us); the local
            // pinned copy keeps the fixed IPC_REPLY_TIMEOUT_US arm.
            // Re-aim (ipc-fase5): the R15 value is now a DERIVED
            // absolute instant — `ipc_deadline_after(IPC_REPLY_TIMEOUT_US)`
            // computes sched_now + budget; the raw budget const is
            // revoked from the register.
            "inout(\"r15\")libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US)=>_",
            "out.cap_slots[0]=cap_slot",
        ] {
            assert!(call.contains(token), "call_deadline missing {token}");
        }
        // U51: actual tagged controller, same whole-range recovery rule.
        let rd = flat_between(&src, "fndomain_read_range(", "fndomain_write_range(");
        for token in [
            "block_read::read_range",
            "PROVIDER_RETRIES",
            "PULL_TIMEOUT_US",
            "call_words_deadline",
            "call_words",
        ] {
            assert!(rd.contains(token), "domain read adapter missing {token}");
        }
        let tagged = flat(&read_anchor("vfs_server/src/block_read.rs"));
        assert_in_order(
            &tagged,
            &[
                "d3::D3_OP_LOAD_RANGE_TAGGED,lba,count",
                "first!=d3::d3_vfs_val(d3::D3_OP_CHUNK,lenasu64)",
                "whileoff<len",
                "d3::D3_OP_NEXT_RANGE_TAGGED",
                "word&0xffff_ffff!=d3::D3_OP_CHUNK",
                "off+=4",
                "ifoff==len",
                "d3::d3_vfs_val(d3::D3_OP_DONE,0)",
            ],
        );
        let wr = flat_between(&src, "fndomain_write_range(", "///Adeadline-armedSYS_CALL");
        for token in [
            "D3_OP_STORE_CHUNK",
            "D3_OP_ACK",
            "D3_OP_STORE_RANGE",
            "D3_OP_DONE",
        ] {
            assert!(wr.contains(token), "write path missing {token}");
        }
    }

    // ── Serve loop: main thread, single-requester, typed ERR ──────

    /// DQ-28-2a: the serve loop runs on the svc door EP on the MAIN
    /// thread — the minted provider TCB@98 is never bound: the file
    /// carries no `tcb_*` call at all.
    #[test]
    fn main_thread_serves_pin() {
        let f = flat(&read_anchor(VFS_MAIN));
        for banned in ["tcb_create(", "tcb_configure(", "tcb_start("] {
            assert!(
                !f.contains(banned),
                "DQ-28-2a: provider TCB is minted-unused ({banned})"
            );
        }
        // The minted-unused evidence marker names the real slots.
        assert!(f.contains("providertcbminted-unusedslot="));
        // Both arms converge on the one serve body — `door` is a
        // parameter, not a baked-in slot.
        let serve = flat_between(&read_anchor(VFS_MAIN), "fnserve(", "///SYS_REPLY_RECV");
        assert!(serve.contains("recv_out(door,&mutout,0)"));
        assert!(serve.contains("reply_one(door,"));
    }

    /// A-U6-VFS (Track U.6) amendment of the DQ-28-9a pin: the
    /// single-requester flag is replaced by the bounded per-tid
    /// `D3SessionTable` — HELLO binds `sender_tid` (out[0]) into a
    /// slot (same-tid re-HELLO re-ACKs its own slot — the v1 resend
    /// rule); a full table is `sessions-full` ERR; every non-HELLO op
    /// resolves through `find(tid)` — `no-session` ERR on a miss —
    /// and `D3_OP_CLOSE` releases the caller's own session,
    /// idempotent on a dead epoch. The typed taxonomy is complete:
    /// every rejection carries a named reason on serial + a coded
    /// `D3_OP_ERR | code<<32` on the wire.
    #[test]
    fn multi_requester_contract_pin() {
        let serve = flat_between(&read_anchor(VFS_MAIN), "fnserve(", "///SYS_REPLY_RECV");
        assert!(!serve.contains("session_open"));
        assert!(!serve.contains("session_tid"));
        assert_in_order(
            &serve,
            &[
                // m-U-1: every message's cap deposits are revoked at
                // loop top, before any arm dispatches.
                "ifout[12]>0{",
                "cnode_revoke(out[13])",
                "D3_VFS_HELLO=>{",
                "sess.bind(tid)",
                "err_marker(w0,\"sessions-full\")",
                "D3_OP_CLOSE=>{",
                "sess.find(tid)",
                "sess.release(idx)",
                "err_marker(w0,\"no-session\")",
                "d3_vfs_err(D3_VFS_ERR_NO_SESSION)",
                "serve_op(",
            ],
        );
        // The typed taxonomy is complete: every rejection carries a
        // named reason on serial + the coded wire ERR.
        for reason in [
            "\"sessions-full\"",
            "\"no-session\"",
            "\"open-failed\"",
            "\"short-args\"",
            "\"read-failed\"",
            "\"bad-handle\"",
            "\"not-found\"",
            "\"too-many-fds\"",
            "\"malformed\"",
            "\"read-only\"",
            "\"unknown-op\"",
        ] {
            let hit = serve.contains(&format!("err_marker(w0,{reason})"))
                || serve.contains(&format!("err_marker(op,{reason})"));
            assert!(hit, "missing typed ERR {reason}");
        }
        assert!(
            serve.matches("d3_vfs_err(").count() >= 6,
            "every rejection replies a coded D3_OP_ERR"
        );
    }

    /// The wire stays reply-bound on both arms: `reply_one` is
    /// SYS_REPLY_RECV (rax=34) — the serve path carries no SYS_SEND
    /// helper at all (the dead `send_*` helpers were dropped with the
    /// port; SYS_SEND survives only inside `hello_deposit`-style code
    /// this ELF never had).
    #[test]
    fn reply_bound_wire_pin() {
        let reply = flat_between(&read_anchor(VFS_MAIN), "fnreply_one(", "///Rebuild");
        assert!(reply.contains("inlateout(\"rax\")34u64=>ret"));
        let serve = flat_between(&read_anchor(VFS_MAIN), "fnserve(", "///SYS_REPLY_RECV");
        assert!(
            !serve.contains("send_words") && !serve.contains("send_one"),
            "serve loop must stay reply-bound"
        );
    }

    // ── Agent arm retained + frozen-file discipline ───────────────

    /// The agent arm keeps its 27.5 shape intact: mbx HELLO, the
    /// init-bridge mailbox provider transport, the READY doorbell, and
    /// `serve` on the legacy self endpoint.
    #[test]
    fn agent_arm_retained_pin() {
        let agent = flat_between(
            &read_anchor(VFS_MAIN),
            "fnagent_boot()->!{",
            "///Thedomainarm",
        );
        assert_in_order(
            &agent,
            &[
                "mbx_call([D3_OP_HELLO",
                "provider_read_range(",
                "provider_write_range(",
                "signal(CHILD_CSPACE_READY_NOTIF_SLOT)", /* Re-aim (merge-w13-guest-oom union): ipc-fase4 badge-authenticated signals -- each stage word rides its own badged slot */
                "mount_and_serve(rd,wr,8,ready,SLOTS_LEGACY.service_ep)",
            ],
        );
        // The mailbox transport helpers survive verbatim — 28.5 owns
        // their retirement.
        let f = flat(&read_anchor(VFS_MAIN));
        for token in [
            "fnmbx_post(",
            "fnmbx_wait_rsp(",
            "fnmbx_call(",
            "VFS_MBX_CHILD_VADDR",
            "CHILD_CSPACE_MBX_REQ_NOTIF_SLOT",
            "CHILD_CSPACE_MBX_RSP_NOTIF_SLOT",
        ] {
            assert!(f.contains(token), "agent mailbox wiring missing {token}");
        }
    }

    /// Frozen-file discipline: every contract constant this lane
    /// consumed is declared in the frozen files with its ratified
    /// value (no renumber, no semantic shift), and the lane adds no
    /// contract surface — amended by A-U6-VFS: the v2 ops band was
    /// added at 0x44..0x49 (recorded values, additive, never
    /// renumbered; the blk mount stays read-only on them — the u6
    /// pins cover the provider-side refusal).
    #[test]
    fn frozen_contract_discipline_pin() {
        // d3_contract.rs: the op values vfs consumes are the frozen set.
        let d3 = flat(&read_anchor(D3_CONTRACT));
        for decl in [
            "pubconstD3_OP_HELLO:u64=0x30;",
            "pubconstD3_OP_LOAD_RANGE:u64=0x31;",
            "pubconstD3_OP_CHUNK:u64=0x32;",
            "pubconstD3_OP_STORE_CHUNK:u64=0x33;",
            "pubconstD3_OP_STORE_RANGE:u64=0x34;",
            "pubconstD3_OP_DONE:u64=0x35;",
            "pubconstD3_OP_ACK:u64=0x36;",
            "pubconstD3_OP_ERR:u64=0x37;",
            "pubconstD3_OP_NEXT:u64=0x38;",
            "pubconstD3_VFS_HELLO:u64=0x40;",
            "pubconstD3_VFS_OPEN:u64=0x41;",
            "pubconstD3_VFS_READ:u64=0x42;",
            "pubconstD3_VFS_CLOSE:u64=0x43;",
            "pubconstD3_CHUNK_DATA_WORDS:usize=6;",
        ] {
            assert!(d3.contains(decl), "d3_contract.rs renumbered: {decl}");
        }
        // A-U6-VFS additions land at their recorded values.
        for decl in [
            "pubconstD3_VFS_LS:u64=0x44;",
            "pubconstD3_VFS_STAT:u64=0x45;",
            "pubconstD3_VFS_SEEK:u64=0x46;",
            "pubconstD3_VFS_CREATE:u64=0x47;",
            "pubconstD3_VFS_WRITE:u64=0x48;",
            "pubconstD3_VFS_DELETE:u64=0x49;",
        ] {
            assert!(d3.contains(decl), "v2 ops drifted: {decl}");
        }
        // slot_layout.rs: the DOMAIN_SERVICE_* band is the frozen
        // 96..102 set (the compile-time value asserts live in the
        // slot-set pin; here: the source still declares them).
        let slots = flat(&read_anchor(SLOT_LAYOUT));
        for decl in [
            "pubconstDOMAIN_SERVICE_REGISTRY_SLOT:u64=96;",
            "pubconstDOMAIN_SERVICE_SELF_ENDPOINT_SLOT:u64=97;",
            "pubconstDOMAIN_SERVICE_PROVIDER_TCB_SLOT:u64=98;",
            "pubconstDOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT:u64=99;",
            "pubconstDOMAIN_SERVICE_REQ_NOTIF_SLOT:u64=100;",
            "pubconstDOMAIN_SERVICE_RSP_NOTIF_SLOT:u64=101;",
            "pubconstDOMAIN_SERVICE_IRQ_NOTIF_SLOT:u64=102;",
        ] {
            assert!(slots.contains(decl), "slot_layout.rs renumbered: {decl}");
        }
        // ddenv.rs: magic/version/map-vaddr frozen (the behavioral
        // asserts are the corroborate pin's; here the declarations).
        let ddenv = flat(&read_anchor(DDENV));
        assert!(ddenv.contains("pubconstDDENV_MAP_VADDR:u64=0x0000_7FFF_FD00_0000;"));
        assert!(ddenv.contains("pubconstDDENV_VERSION:u32=3;")); // Re-aim (spawn-runv)
        // Every DOMAIN_SERVICE_* name vfs references exists in the
        // frozen file — the lane consumed the contract, it didn't
        // grow it.
        let vfs = read_anchor(VFS_MAIN);
        for name in [
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_SELF_ENDPOINT_SLOT",
            "DOMAIN_SERVICE_PROVIDER_TCB_SLOT",
            "DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT",
        ] {
            assert!(
                slots.contains(&format!("pubconst{name}")),
                "vfs references undeclared slot {name}"
            );
            assert!(vfs.contains(name));
        }
    }
}
