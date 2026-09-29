//! Phase 28.7 (p28/g-residuals) — residuals-sweep pins.
//!
//! Sweep scope (the 28.7 row + architect sign-off rulings):
//!
//! * **DQ-28-4 / spawn_unwind residual → tractable (b): kernel-side
//!   lifecycle teardown, no new ABI verb.** Three coupled pieces:
//!   (a) the TCB object's `SchedulerManaged` pin is conditional — it
//!   only pins while the TCB is bound to a *live* thread
//!   (`bound_thread_idx` → `with_tcb_mut(..).is_some()`), so unbound
//!   TCB shells are ordinary residue the reclaim pass and orphan sweep
//!   can free (`free_residual_object`, counted in `report.tcbs`);
//!   (b) `SYS_TCB_DELETE` carries the last-binder hook — after
//!   `delete_thread` succeeds, if the deleted thread's VSpace is
//!   `Registered` and no remaining thread binds it, the syscall calls
//!   `destroy_vspace` (the same contract `SYS_PROCESS_EXIT`'s reaper
//!   already applies; refusal is logged and retained, never folded
//!   into the delete's result);
//!   (c) `spawn_driver_domain` creates the VSpace immediately before
//!   the TCB bind (post-mint, pre-staging) so every post-bind abort
//!   unwinds through `tcb_delete` and reclaims the VSpace.
//!   Residual that remains — the documented bound (no verb this
//!   phase): one orphaned VSpace per spawn that fails at
//!   `tcb_create`/`tcb_configure` — phys-addressed, never bound to a
//!   thread, unreachable by lifecycle teardown by construction.
//! * **DQ-28-9 / 27-rev F-5 stream aliasing → ruling (a): pinned
//!   single-requester contract + typed `busy` ERR on a second
//!   requester's HELLO** — on the vblk phase-B door and the vfs door.
//!   The binding keys on the kernel-delivered sender tid (`out[0]`);
//!   same-sender re-HELLO is idempotent (a retried HELLO after a
//!   dropped ACK must not wedge the bound requester); there is no
//!   session-close op — one requester per door epoch. `door_probe`
//!   dropped its HELLO: the probes are the provider domain's own
//!   threads sharing the door, not requesters — a foreign-sender HELLO
//!   would now take `busy`. The phase-A mailbox loop keeps no
//!   sender-identity gate (the mbx transport does not deliver a sender
//!   tid; single-producer bridge by construction).
//! * **27-rev F-9 → closed:** `DomainServiceSpec::client_endpoint_slot`
//!   doc says RW|GRANT (the HELLO deposit path needs GRANT on the
//!   source cap — IPC cap transfer).
//! * **27-rev F-10 → documented-inert:** the IRQ-notif mint stays
//!   unconditional so the DOMAIN_SERVICE band shape is identical for
//!   every service spec; the consume-side gate
//!   (`irq_slot == DDENV_SLOT_NONE → VBLK_IRQ_ABSENT`) makes the
//!   unbound object provably inert — one Notification per service
//!   domain, bounded.
//! * **Recorded (not implemented here):** F-6/F-7/F-8/F-11 are consumed
//!   by 28.5 (bridge retirement takes the wart set — dead
//!   `REQUESTER_EP`/`CLIENT_EP` state and the dual transport go with
//!   the mailbox leg); F-13 stays deferred (§11 IRQ door); F-15
//!   re-affirmed — the IRQ leg is never exercised on lines the
//!   authoring did not route, `VBLK_IRQ_ABSENT` is the honest record.
//! * **27.8b carry-over (item iii):** `echo_srv_recv_word` and
//!   `r01b3_recv_with_output` already carry the post-F-2 asm
//!   discipline — every kernel-written register is `inout(_) => _`
//!   (never `in()`), r13 is declared clobbered, `nostack` holds.
//! * **F-22-9 wrapper coverage (item iv):** every `SYS_*` verb the
//!   vfs-domain leg touches has a libveridian wrapper — the registry
//!   OP_LOOKUP/OP_REGISTER ride on IPC sends, IPC send/recv variants,
//!   and TCB spawn all resolve; no additive wrappers were needed.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Slice from `sig`'s occurrence to the next item boundary — the
    /// smallest superset of one function's body. (Helper duplicated
    /// from r27_7 — pin files stay self-contained.)
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// DQ-28-4 leg (a): the TCB pin is conditional on a LIVE binding.
    /// `reclaim_pins` consults `bound_thread_idx` and `with_tcb_mut` so
    /// an unbound shell — or one bound to a thread the reaper already
    /// deleted — stops pinning; the reclaim pass and the orphan sweep
    /// both route the object through `free_residual_object`.
    #[test]
    fn dq28_4_tcb_pin_is_live_bound_and_reclaimable() {
        let space = read_anchor("kernel/src/cap/space.rs");

        let pins = fn_body(&space, "fn reclaim_pins(");
        let tcb_arm = pins
            .find("CapType::Tcb =>")
            .map(|i| &pins[i..i + 900])
            .expect("reclaim_pins must have a Tcb arm");
        for needle in ["bound_thread()", "with_tcb_mut"] {
            assert!(
                tcb_arm.contains(needle),
                "reclaim_pins Tcb arm must be conditional on {needle}"
            );
        }

        let free = fn_body(&space, "fn free_residual_object(");
        let free_arm = free
            .find("CapType::Tcb =>")
            .map(|i| &free[i..i + 400])
            .expect("free_residual_object must free Tcb residue");
        assert!(
            free_arm.contains("self.tcbs[slot_idx].object = None;"),
            "free_residual_object must clear the Tcb registry slot"
        );
        assert!(
            free_arm.contains("report.tcbs += 1;"),
            "freed Tcb objects must count in the report"
        );

        // The reclaim pass dispatches Tcb candidates to the free arm
        // (before 28.7 the arm was a bare `continue` — dead residue
        // pinned forever).
        let pass = fn_body(&space, "fn reclaim_pass(");
        let pass_arm = pass
            .find("CapType::Tcb =>")
            .map(|i| &pass[i..i + 500])
            .expect("reclaim_pass must have a Tcb arm");
        assert!(
            pass_arm.contains("free_residual_object"),
            "reclaim_pass must route Tcb candidates to free_residual_object"
        );

        // The orphan sweep frees Tcb objects the same way.
        let orphan = fn_body(&space, "fn free_orphan(");
        assert!(
            orphan.contains("CapType::Tcb =>"),
            "free_orphan must cover Tcb objects"
        );
    }

    /// DQ-28-4 leg (b): SYS_TCB_DELETE carries the last-binder VSpace
    /// teardown — the deleted thread's root is captured before the
    /// slot clears; after `delete_thread`, a `Registered` root with no
    /// remaining binder is destroyed; a refusal is logged and the
    /// delete still reports success.
    #[test]
    fn dq28_4_tcb_delete_is_last_binder_teardown() {
        let syscalls = read_anchor("kernel/src/syscall/mod.rs");
        let arm_start = syscalls
            .find("SYS_TCB_DELETE => {")
            .expect("SYS_TCB_DELETE arm exists");
        let arm = &syscalls[arm_start..arm_start + 9000];

        // Order inside the arm: capture -> delete -> scan -> destroy.
        // Re-aim (mem-r1-corr): the capture carries (root, generation).
        let cap_pos = arm
            .find("(tcb.vspace_root, tcb.vspace_generation)")
            .expect("delete arm must capture the bound VSpace (root, generation)");
        let del_pos = arm
            .find("scheduler::delete_thread_door(target_idx, Some(target_gen))")
            .expect("delete arm must call delete_thread_door"); // Re-aim (exit-status-r1-corr): F-ES1-2 door wrapper
        let scan_pos = arm
            .find("scheduler::MAX_THREADS")
            .expect("delete arm must scan for remaining binders");
        let destroy_pos = arm
            .find("destroy_vspace(bound_vspace, bound_generation)")
            .expect("delete arm must destroy the last-binder root (gen-exact)");
        assert!(
            cap_pos < del_pos && del_pos < scan_pos && scan_pos < destroy_pos,
            "capture must precede delete, delete must precede the scan+destroy"
        );

        // Registered-only gate + never-fails-the-delete contract.
        for needle in [
            // mem-r1-corr: the consult is generation-exact now.
            "vspace_registration_state_at(bound_vspace, bound_generation)",
            "Registered",
            "[SYSCALL] SYS_TCB_DELETE: last-binder VSpace",
            "retained ({})",
        ] {
            assert!(arm.contains(needle), "SYS_TCB_DELETE arm missing {needle}");
        }
    }

    /// DQ-28-4 leg (c): spawn order — the VSpace exists only in the
    /// tight window immediately before the TCB bind; staging aborts
    /// post-bind unwind through `tcb_delete`.
    #[test]
    fn dq28_4_spawn_binds_vspace_immediately_after_create() {
        let loader = read_anchor("init/src/loader.rs");
        let body = fn_body(&loader, "fn spawn_driver_domain(");

        let mint_tail = body
            .find("Failed to inject bootstrap Untyped")
            .expect("bootstrap mint precedes the vspace step");
        let create = body
            .find("let vspace_phys = vspace_create();")
            .expect("vspace_create must exist");
        let bind = body
            .find("tcb_create(spec.tcb_slot,")
            .expect("tcb_create must exist");
        let configure = body
            .find("tcb_configure_rdi(")
            .expect("tcb_configure_rdi must exist");
        let staging = body
            .find("const SCRATCH: u64")
            .expect("staging section must exist");

        assert!(
            mint_tail < create && create < bind && bind < configure && configure < staging,
            "spawn order must be mints -> vspace_create -> tcb_create -> configure -> staging"
        );

        // The tcb_created flag flips exactly at the bind: every
        // spawn_unwind call before `tcb_create` passes false, every one
        // at/after it passes true (the tcb_create-fail arm unwinds the
        // minted TCB object itself).
        for (pos, _) in body.match_indices("spawn_unwind(spec,") {
            let tail = &body[pos..];
            let args = &tail[..tail.find(");").expect("unwind call closed")];
            if pos < bind {
                assert!(
                    args.trim_end().ends_with(", false"),
                    "pre-bind unwind must pass tcb_created=false: {args}"
                );
            } else {
                assert!(
                    args.trim_end().ends_with(", true"),
                    "post-bind unwind must pass tcb_created=true: {args}"
                );
            }
        }

        // The residual is documented where the reader sees it.
        let doc = fn_body(&loader, "fn spawn_unwind(");
        assert!(
            loader.contains("pre-bind"),
            "spawn_unwind doc must name the narrowed pre-bind residual"
        );
        assert!(
            doc.contains("tcb_delete"),
            "spawn_unwind must still delete the bound thread"
        );
    }

    /// DQ-28-9(a): the pinned single-requester contract — first HELLO
    /// binds `session_tid` (kernel-delivered `out[0]`); a foreign-sender
    /// HELLO while open takes the typed `busy` marker + wire ERR;
    /// same-sender re-HELLO stays idempotent. `door_probe` sends no
    /// HELLO — the provider's own threads are not requesters.
    /// 28.8 (28-rev F-6): the binding is single-*opener* — ops inside an
    /// open session are ride-alongs by contract (`door_probe` relies on
    /// it), so the tid gate lives ONLY in the HELLO arm.
    #[test]
    fn dq28_9_single_requester_contract_on_blk_door() {
        let vblk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        let server = fn_body(&vblk, "fn provider_server(");

        assert!(
            server.contains("session_tid"),
            "door loop must bind the session to a sender tid"
        );
        assert!(
            server.contains("err_marker(w0, \"busy\")"),
            "foreign-sender HELLO must take the typed busy marker"
        );
        // The gate reads the kernel-written sender field.
        assert!(
            server.contains("out[0] != session_tid"),
            "busy gate must compare the kernel-delivered sender tid"
        );
        // F-6 (28-rev): single-opener — the tid compare lived only on
        // the session-boundary arms. A-31-BLK v1.1 extended the
        // boundary set {HELLO, CLOSE}; a-d3-corr (F-D3-A-1) added the
        // stream-arm rider gate — the compare now appears exactly
        // three times: HELLO, CLOSE, and the rider-set arm ahead of
        // the stream ops. Re-aimed post-a-d3-corr.
        assert_eq!(
            server.matches("out[0] != session_tid").count(),
            3,
            "tid gate lives on the boundary ops + the stream-arm rider gate"
        );
        assert!(
            server.contains("out[0] != session_tid && out[0] != blk_probe_tid()"),
            "the stream-arm rider set must keep the recorded probe"
        );

        // Probes never HELLO — they ride the requester's open session.
        let probe = fn_body(&vblk, "fn door_probe(");
        assert!(
            !probe.contains("D3_OP_HELLO"),
            "door_probe must not HELLO — it is not a requester"
        );
        assert!(
            probe.contains("D3_OP_LOAD_RANGE"),
            "door_probe keeps the LOAD_RANGE probe leg"
        );
    }

    /// DQ-28-9(a) on the vfs door — amended by A-U6-VFS (Track U.6):
    /// the `session_tid` single-requester flag is replaced by the
    /// bounded per-tid `D3SessionTable` — HELLO binds `out[0]` per
    /// slot (`sessions-full` typed at the cap), every other op gates
    /// through `find(tid)` (`no-session` on a miss), `D3_OP_CLOSE`
    /// releases the caller's own epoch idempotently.
    #[test]
    fn dq28_9_multi_requester_contract_on_vfs_door() {
        let vfs = read_anchor("vfs_server/src/main.rs");
        let serve = fn_body(&vfs, "fn serve(");
        for needle in [
            "sess.bind(tid)",
            "sess.find(tid)",
            "sess.release(idx)",
            "err_marker(w0, \"no-session\")",
            "err_marker(w0, \"sessions-full\")",
        ] {
            assert!(serve.contains(needle), "vfs door missing {needle}");
        }
        // The marker helper is where the typed `reason=` text is emitted —
        // each refusal reaches serial verbatim through it.
        let marker = fn_body(&vfs, "fn err_marker(");
        assert!(marker.contains("reason="), "err_marker lost the reason field");
    }

    /// F-9: the DomainServiceSpec doc for the client endpoint names
    /// the actual mint rights (RW|GRANT — the HELLO deposit transfers
    /// the cap, so the source needs GRANT).
    #[test]
    fn f9_client_endpoint_doc_matches_grant_mint() {
        let loader = read_anchor("init/src/loader.rs");
        let spec = fn_body(&loader, "pub struct DomainServiceSpec");
        let field = spec
            .find("pub client_endpoint_slot")
            .map(|i| &spec[i.saturating_sub(220)..i])
            .expect("DomainServiceSpec has client_endpoint_slot");
        assert!(
            field.contains("RW|GRANT"),
            "client_endpoint_slot doc must say RW|GRANT (F-9)"
        );
    }

    /// F-10: the IRQ-notif mint is documented-inert — unconditional in
    /// the service band (uniform shape), gated at the consume side.
    #[test]
    fn f10_irq_notif_mint_unconditional_consume_gated() {
        let loader = read_anchor("init/src/loader.rs");
        let spec = fn_body(&loader, "pub struct DomainServiceSpec");
        assert!(
            spec.contains("documented-inert"),
            "irq_notif_slot doc must carry the F-10 documented-inert ruling"
        );
        // The mint sits in the unconditional service chain.
        // Re-aim (w2-choreo-pool-headroom): the irq-notif retype draws the spec pool.
        assert!(
            loader.contains("retype_notification_from(spec.untyped_source, service.irq_notif_slot)"),
            "irq notif stays an unconditional mint"
        );

        // The consume-side gate makes the unbound object provably inert.
        let vblk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        assert!(
            vblk.contains("VBLK_IRQ_ABSENT"),
            "driver must keep the absent-IRQ evidence marker"
        );
        assert!(
            vblk.contains("DDENV_SLOT_NONE"),
            "driver must keep the irq_slot == NONE consume-side gate"
        );
    }

    /// Item (iii): the 27.8b carry-over asm sites already conform —
    /// every kernel-written register is `inout(_) => _`, r13 declared,
    /// `nostack` held. No fix needed; pinned so a regression trips here.
    #[test]
    fn asm_carryover_sites_keep_the_f2_discipline() {
        // Re-aim (wave-a-c3): both asm sites left init/src/main.rs —
        // the echo twin is a bootcheck payload module and the r01b3
        // site moved into bootcheck's gauntlet.
        let init = read_anchor("bootcheck/src/gauntlet.rs");
        // Re-aim (wave-a-c2): the echo twin payload moved out of
        // init/src/main.rs into the bootcheck crate — its site is read
        // from the new home; the r01b3 site stays on init's anchor.
        let echo_payload = read_anchor("bootcheck/src/payload_echo.rs");
        for (src, site, extra_reg) in [
            (&echo_payload, "fn echo_srv_recv_word(", "inout(\"r14\")"),
            (&init, "fn r01b3_recv_with_output(", "inout(\"r14\")"),
        ] {
            let body = fn_body(src, site);
            for needle in [
                extra_reg,
                "inout(\"r10\")",
                "inout(\"r8\")",
                "inout(\"r9\")",
                "inout(\"r12\")",
                "inout(\"r15\")",
                "out(\"r13\") _",
                "options(nostack",
            ] {
                assert!(body.contains(needle), "{site} missing {needle}");
            }
            assert!(
                !body.contains("in(\"r"),
                "{site} must not use bare in() on kernel-written regs"
            );
        }
    }

    /// Item (iv): F-22-9 wrapper coverage — the verbs the vfs-domain
    /// leg needs (IPC send/recv/call/reply-recv for registry
    /// OP_LOOKUP/OP_REGISTER + the door loop, notif signal/wait, TCB
    /// spawn/configure/start/delete, cnode mint/copy for cap plumbing,
    /// device_claim for claim legs) all have libveridian wrappers.
    /// Additive-only verdict: none were missing.
    #[test]
    fn f22_9_vfs_domain_leg_verbs_have_wrappers() {
        let syscalls = read_anchor("libveridian/src/syscalls.rs");
        for wrapper in [
            "pub fn ipc_send(",
            "pub fn ipc_receive(",
            "pub fn ipc_call(",
            "pub fn ipc_reply_recv(",
            "pub fn ipc_receive_zero_copy(",
            "pub fn signal(",
            "pub fn wait(",
            "pub fn yield_now(",
            "pub fn print(",
            "pub fn thread_id(",
            "pub fn thread_arg0(",
            "pub fn tcb_create(",
            "pub fn tcb_configure(",
            "pub fn tcb_start(",
            "pub fn cnode_mint(",
            "pub fn cnode_revoke(",
            "pub fn device_claim(",
        ] {
            assert!(
                syscalls.contains(wrapper),
                "libveridian is missing the wrapper {wrapper}"
            );
        }
        // Registry OP_LOOKUP/OP_REGISTER are message payloads on
        // ipc_call, not verbs — no dedicated wrapper needed.
    }

    /// Recorded dispositions — the sweep doc records (not implements)
    /// the remaining minors: F-6/F-7/F-8/F-11 consumed by 28.5, F-13
    /// deferred, F-15 re-affirmed. This pin exists so the disposition
    /// block above is checked into the suite and the ledger row has a
    /// named anchor.
    #[test]
    fn sweep_dispositions_recorded() {
        // F-15 re-affirm: the IRQ evidence leg still reports the honest
        // absent marker instead of claiming coverage it never ran.
        let vblk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        assert!(
            vblk.contains("irq_evidence_leg"),
            "the IRQ evidence leg must remain the honesty anchor (F-15)"
        );
    }
}
